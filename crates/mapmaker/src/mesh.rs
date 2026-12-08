//! Turns map contents into colored triangles.

use crate::{ornaments, relief, symbols};
use lyon::math::{Point as LyonPoint, point};
use lyon::path::Path;
use lyon::tessellation::{
    BuffersBuilder, FillOptions, FillTessellator, FillVertex, LineJoin, StrokeOptions,
    StrokeTessellator, StrokeVertex, VertexBuffers,
};
use map_core::Point;
use map_core::document::{CountryColor, Kind, Object, ObjectId, RoadStyle, Shape};
use map_core::geometry::{self, Bridge, Symbol, contains, noise, ribbon, river_widths, smooth};
use map_core::label::{self, Segment};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

pub type Color = [u8; 4];

pub const INK: Color = [62, 44, 30, 255];
pub const FAINT_INK: Color = [128, 124, 108, 255];
pub const LAND: Color = [236, 220, 182, 255];
pub const WATER: Color = [190, 198, 186, 255];
/// The surface of roads.
pub const ROAD: Color = [226, 203, 158, 255];
const LEAVES: Color = [205, 198, 148, 255];

/// Distance from the coast and width of each ripple, outermost first.
const RIPPLES: [(f32, f32); 3] = [(30.0, 0.8), (19.0, 1.0), (9.5, 1.2)];
const ROAD_WIDTH: f32 = 8.0;
/// Lengths of a trail's dashes and of the gaps between them.
const TRAIL_DASH: usize = 9;
const TRAIL_GAP: usize = 6;
/// Lengths of a border's long and short dashes, and of the gaps between them.
const BORDER_DASHES: [usize; 2] = [16, 3];
const BORDER_GAP: usize = 6;
/// Width of the edge around letters, for a font size of 1.
const LETTER_EDGE: f32 = 0.1;
/// Largest error of tessellated curves, in map units: below a quarter pixel in
/// a 4x export at full zoom.
const TOLERANCE: f32 = 0.01;

/// Drawing order, from the back. Everything in one layer is drawn before the
/// next, so that fills hide the edges between shapes that overlap.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Layer {
    /// Alternating lines and the water inside them.
    Ripple(usize),
    CoastInk,
    Land,
    Banks,
    LakeInk,
    Lake,
    RiverWater,
    RoadEdges,
    RoadSurfaces,
    Trails,
    Bridges,
    CountryBorder,
    CountryWash,
    Compasses,
    Places,
    LetterEdges,
    Letters,
    Titles,
    /// The border around the map.
    Frame,
}

/// The layer that trees and relief are drawn in front of.
pub const BEHIND_SYMBOLS: Layer = Layer::Bridges;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: Point,
    pub color: Color,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Instance {
    pub offset: Point,
    pub size: Point,
}

#[derive(Default)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

impl Mesh {
    pub fn triangles(&mut self, triangles: &[[Point; 3]], color: Color) {
        for position in triangles.iter().flatten() {
            self.indices.push(self.vertices.len() as u32);
            self.vertices.push(Vertex {
                position: *position,
                color,
            });
        }
    }

    fn append(&mut self, buffers: VertexBuffers<LyonPoint, u32>, color: Color) {
        let base = self.vertices.len() as u32;
        self.vertices
            .extend(buffers.vertices.iter().map(|p| Vertex {
                position: [p.x, p.y],
                color,
            }));
        self.indices
            .extend(buffers.indices.iter().map(|i| base + i));
    }

    pub fn fill(&mut self, path: &Path, color: Color) {
        let mut buffers = VertexBuffers::new();
        let result = FillTessellator::new().tessellate_path(
            path,
            &FillOptions::non_zero().with_tolerance(TOLERANCE),
            &mut BuffersBuilder::new(&mut buffers, |v: FillVertex| v.position()),
        );
        // A shape too strange to fill is left empty.
        if result.is_ok() {
            self.append(buffers, color);
        }
    }

    pub fn stroke(&mut self, path: &Path, width: f32, color: Color) {
        let mut buffers = VertexBuffers::new();
        let result = StrokeTessellator::new().tessellate_path(
            path,
            &StrokeOptions::default()
                .with_line_width(width)
                .with_line_join(LineJoin::Round)
                .with_tolerance(0.05),
            &mut BuffersBuilder::new(&mut buffers, |v: StrokeVertex| v.position()),
        );
        if result.is_ok() {
            self.append(buffers, color);
        }
    }
}

/// One object's triangles.
pub struct Part {
    object: Arc<Object>,
    /// The object's line. Shared by later versions with the same look, so that
    /// comparing pointers tells whether it changed.
    line: Arc<Vec<Point>>,
    /// The lines of nearby objects that affect this one: land for a river,
    /// rivers for a road, and roads for an area filled with symbols.
    neighbors: Vec<Arc<Vec<Point>>>,
    pub mesh: Mesh,
    /// Which of the mesh's indices belong to each layer.
    pub layers: Vec<(Layer, Range<u32>)>,
    /// Symbols filling the area, and which picture each is.
    pub symbols: Vec<(usize, Instance)>,
}

impl Part {
    fn new(object: &Arc<Object>, line: Arc<Vec<Point>>, neighbors: Vec<Arc<Vec<Point>>>) -> Self {
        let mut part = Self {
            object: object.clone(),
            line,
            neighbors,
            mesh: Mesh::default(),
            layers: Vec::new(),
            symbols: Vec::new(),
        };
        match &object.shape {
            Shape::Land => part.add_land(),
            Shape::Lake => part.add_lake(),
            Shape::River => part.add_river(),
            Shape::Forest | Shape::Mountains | Shape::Hills => part.add_symbols(),
            Shape::Road { style } => part.add_road(*style),
            Shape::Country { color, .. } => part.add_country(*color),
            Shape::Place { style, .. } => {
                let at = object.anchor;
                part.layer(Layer::Places, |mesh, _| symbols::draw(mesh, *style, at));
            }
            Shape::Compass { size } => {
                part.layer(Layer::Compasses, |mesh, _| {
                    ornaments::draw_compass(mesh, object.anchor, *size)
                });
            }
            Shape::Title { size, .. } => {
                part.add_title(*size);
                return part;
            }
            Shape::Border { style } => {
                if let Some(inside) = object.border_box() {
                    part.layer(Layer::Frame, |mesh, _| {
                        ornaments::draw_border(mesh, *style, inside)
                    });
                }
            }
            Shape::Label { .. } => {}
        }
        part.add_lettering();
        part
    }

    /// How far down the map the object is.
    pub fn height(&self) -> f32 {
        self.object.anchor[1]
    }

    /// Adds what `add` draws to a layer.
    fn layer(&mut self, layer: Layer, add: impl FnOnce(&mut Mesh, &[Point])) {
        let start = self.mesh.indices.len() as u32;
        add(&mut self.mesh, &self.line);
        let end = self.mesh.indices.len() as u32;
        if end > start {
            self.layers.push((layer, start..end));
        }
    }

    /// An ink line around an area, which the area's fill hides the inside of.
    fn add_edge(&mut self, layer: Layer, width: f32) {
        let (anchor, seed) = (self.object.anchor, self.object.seed.wrapping_add(100));
        self.layer(layer, |mesh, line| {
            let widths: Vec<f32> = noise(line, 25.0, anchor, seed)
                .into_iter()
                .map(|n| 2.0 * width * (1.0 + 0.4 * n))
                .collect();
            mesh.triangles(&ribbon(line, &widths, true), INK);
        });
    }

    fn add_land(&mut self) {
        // Ripples are strokes centered on the coast, hidden inland.
        let coarse: Vec<Point> = self.line.iter().step_by(3).copied().collect();
        let coarse = polygon(&coarse);
        for (k, (reach, width)) in RIPPLES.into_iter().enumerate() {
            self.layer(Layer::Ripple(k * 2), |mesh, _| {
                mesh.stroke(&coarse, reach * 2.0, FAINT_INK)
            });
            self.layer(Layer::Ripple(k * 2 + 1), |mesh, _| {
                mesh.stroke(&coarse, (reach - width) * 2.0, WATER)
            });
        }
        self.add_edge(Layer::CoastInk, 3.0);
        self.layer(Layer::Land, |mesh, line| mesh.fill(&polygon(line), LAND));
    }

    fn add_lake(&mut self) {
        self.add_edge(Layer::LakeInk, 2.0);
        self.layer(Layer::Lake, |mesh, line| mesh.fill(&polygon(line), WATER));
    }

    fn add_river(&mut self) {
        let widths = river_widths(self.line.len());
        // Banks are drawn only on land.
        let outlines: Vec<Vec<Point>> = self
            .neighbors
            .iter()
            .map(|line| line.iter().step_by(4).copied().collect())
            .collect();
        let on_land = |p: Point| outlines.iter().any(|outline| contains(outline, p));
        let dry = classify(&self.line, on_land);
        self.layer(Layer::Banks, |mesh, line| {
            let mut start = 0;
            for run in dry.chunk_by(|a, b| a == b) {
                let range = start..start + run.len();
                start = range.end;
                if run[0] && run.len() > 1 {
                    let outer: Vec<f32> = widths[range.clone()].iter().map(|w| w + 3.0).collect();
                    mesh.triangles(&ribbon(&line[range], &outer, false), INK);
                }
            }
        });
        self.layer(Layer::RiverWater, |mesh, line| {
            mesh.triangles(&ribbon(line, &widths, false), WATER)
        });
    }

    /// A border and a wash. Drawing limits them to land.
    fn add_country(&mut self, color: CountryColor) {
        self.layer(Layer::CountryBorder, |mesh, line| {
            let mut start = 0;
            for length in BORDER_DASHES.into_iter().cycle() {
                // Once around, to the first point again.
                let end = (start + length).min(line.len());
                let dash: Vec<Point> = (start..=end).map(|i| line[i % line.len()]).collect();
                mesh.triangles(&ribbon(&dash, &vec![3.4; dash.len()], false), INK);
                start = end + BORDER_GAP;
                if start >= line.len() {
                    break;
                }
            }
        });
        self.layer(Layer::CountryWash, |mesh, line| {
            mesh.fill(&polygon(line), wash(color))
        });
    }

    fn add_road(&mut self, style: RoadStyle) {
        let bridges: Vec<Bridge> = self
            .neighbors
            .iter()
            .flat_map(|river| geometry::bridges(&self.line, river))
            .collect();
        let count = self.line.len();
        match style {
            RoadStyle::Road => {
                for (layer, width, color) in [
                    (Layer::RoadEdges, ROAD_WIDTH, INK),
                    (Layer::RoadSurfaces, ROAD_WIDTH - 2.6, ROAD),
                ] {
                    self.layer(layer, |mesh, line| {
                        mesh.triangles(&ribbon(line, &vec![width; count], false), color)
                    });
                }
                self.layer(Layer::Bridges, |mesh, _| {
                    for bridge in &bridges {
                        symbols::draw_bridge(mesh, bridge, ROAD_WIDTH);
                    }
                });
            }
            RoadStyle::Trail => self.layer(Layer::Trails, |mesh, line| {
                let wet = |i: usize| {
                    let near = |b: &Bridge| i.abs_diff(b.index) as f32 <= b.span / 2.0;
                    bridges.iter().any(near)
                };
                for start in (0..count.saturating_sub(1)).step_by(TRAIL_DASH + TRAIL_GAP) {
                    let end = (start + TRAIL_DASH).min(count - 1);
                    let dry: Vec<Point> = (start..=end)
                        .filter(|&i| !wet(i))
                        .map(|i| line[i])
                        .collect();
                    if dry.len() > 2 {
                        mesh.triangles(&ribbon(&dry, &vec![2.3; dry.len()], false), INK);
                    }
                }
            }),
        }
    }

    /// Fills the area with symbols, except where they would cover a road.
    fn add_symbols(&mut self) {
        const CELL: f32 = 32.0;
        let cell = |v: f32| (v / CELL).floor() as i32;
        let mut road: HashMap<[i32; 2], Vec<Point>> = HashMap::new();
        for &p in self
            .neighbors
            .iter()
            .flat_map(|line| line.iter().step_by(2))
        {
            road.entry(p.map(cell)).or_default().push(p);
        }
        let kind = self.object.kind();
        let [half, height] = relief::extent(kind);
        let covers_road = |s: &Symbol| {
            let margin = ROAD_WIDTH / 2.0;
            let [x, y] = s.position;
            let (left, right) = (x - half * s.size - margin, x + half * s.size + margin);
            let (top, bottom) = (y - height * s.size - margin, y + margin);
            (cell(top)..=cell(bottom)).any(|cy| {
                (cell(left)..=cell(right)).any(|cx| {
                    road.get(&[cx, cy]).is_some_and(|points| {
                        points.iter().any(|p| {
                            (left..=right).contains(&p[0]) && (top..=bottom).contains(&p[1])
                        })
                    })
                })
            })
        };
        let mut symbols = self.object.symbols();
        symbols.retain(|s| !covers_road(s));
        self.symbols = symbols
            .iter()
            .map(|s| {
                let (picture, size) = relief::picture(kind, s);
                let offset = s.position;
                (picture, Instance { offset, size })
            })
            .collect();
    }

    fn add_title(&mut self, size: f32) {
        let object = self.object.clone();
        self.layer(Layer::Titles, |mesh, _| {
            if let Some(panel) = object.title_panel() {
                ornaments::draw_panel(mesh, panel, size);
            }
            for glyph in object.lettering() {
                mesh.fill(&glyph_path(&label::outline(&glyph)), INK);
            }
        });
    }

    fn add_lettering(&mut self) {
        let glyphs = self.object.lettering();
        let paths: Vec<(Path, f32)> = glyphs
            .iter()
            .map(|glyph| (glyph_path(&label::outline(glyph)), glyph.size))
            .collect();
        self.layer(Layer::LetterEdges, |mesh, _| {
            for (path, size) in &paths {
                mesh.stroke(path, size * LETTER_EDGE * 2.0, LAND);
            }
        });
        self.layer(Layer::Letters, |mesh, _| {
            for (path, _) in &paths {
                mesh.fill(path, INK);
            }
        });
    }
}

/// The triangles of every object on a map.
#[derive(Default)]
pub struct MapMesh {
    /// In the order of the map's objects.
    pub parts: Vec<Arc<Part>>,
}

impl MapMesh {
    /// Brings the triangles up to date, and returns whether the map looks different.
    pub fn refresh(&mut self, objects: &[Arc<Object>]) -> bool {
        let order =
            |mesh: &Self| -> Vec<ObjectId> { mesh.parts.iter().map(|p| p.object.id).collect() };
        let before = order(self);
        let changed = self.update(objects);
        !changed.is_empty() || before != order(self)
    }

    /// Brings the triangles up to date, and returns which objects changed.
    pub fn update(&mut self, objects: &[Arc<Object>]) -> Vec<ObjectId> {
        let old: HashMap<ObjectId, Arc<Part>> =
            self.parts.drain(..).map(|p| (p.object.id, p)).collect();
        let lines: Vec<Arc<Vec<Point>>> = objects
            .iter()
            .map(|object| match old.get(&object.id) {
                Some(part) if part.object.looks_like(object) => part.line.clone(),
                _ => Arc::new(object.line()),
            })
            .collect();
        let bounds: Vec<[Point; 2]> = objects.iter().map(|o| o.bounds()).collect();
        let of_kind = |kind| -> Vec<usize> {
            (0..objects.len())
                .filter(|&i| objects[i].kind() == kind)
                .collect()
        };
        let (land, rivers, roads) = (
            of_kind(Kind::Land),
            of_kind(Kind::River),
            of_kind(Kind::Road),
        );
        let mut changed: Vec<ObjectId> = Vec::new();
        for (i, object) in objects.iter().enumerate() {
            let affecting: &[usize] = match object.kind() {
                Kind::River => &land,
                Kind::Road => &rivers,
                kind if kind.spacing().is_some() => &roads,
                _ => &[],
            };
            let neighbors: Vec<_> = affecting
                .iter()
                .filter(|&&k| overlap(bounds[i], bounds[k]))
                .map(|&k| lines[k].clone())
                .collect();
            let part = match old.get(&object.id) {
                Some(part)
                    if part.object.looks_like(object)
                        && part.neighbors.len() == neighbors.len()
                        && part
                            .neighbors
                            .iter()
                            .zip(&neighbors)
                            .all(|(a, b)| Arc::ptr_eq(a, b)) =>
                {
                    part.clone()
                }
                _ => {
                    changed.push(object.id);
                    Arc::new(Part::new(object, lines[i].clone(), neighbors))
                }
            };
            self.parts.push(part);
        }
        changed
    }
}

/// Evaluates `test` at every point of a line, assuming that it rarely changes
/// along the way.
fn classify(line: &[Point], test: impl Fn(Point) -> bool) -> Vec<bool> {
    const STRIDE: usize = 8;
    let mut results = Vec::with_capacity(line.len());
    for start in (0..line.len()).step_by(STRIDE) {
        let end = (start + STRIDE).min(line.len());
        let (first, last) = (test(line[start]), test(line[end - 1]));
        if first == last {
            results.resize(end, first);
        } else {
            results.extend(line[start..end].iter().map(|&p| test(p)));
        }
    }
    results
}

fn overlap(a: [Point; 2], b: [Point; 2]) -> bool {
    (0..2).all(|k| a[0][k] <= b[1][k] && b[0][k] <= a[1][k])
}

/// What a country's color multiplies the map by.
pub fn wash(color: CountryColor) -> Color {
    let [r, g, b] = match color {
        CountryColor::Red => [249, 202, 190],
        CountryColor::Green => [206, 230, 178],
        CountryColor::Yellow => [255, 246, 172],
        CountryColor::Violet => [224, 200, 232],
        CountryColor::Teal => [180, 226, 214],
        CountryColor::Orange => [255, 214, 160],
        CountryColor::Blue => [158, 188, 246],
        CountryColor::Gray => [206, 204, 206],
    };
    [r, g, b, 255]
}

pub fn polygon(points: &[Point]) -> Path {
    let mut builder = Path::builder();
    builder.begin(point(points[0][0], points[0][1]));
    for p in &points[1..] {
        builder.line_to(point(p[0], p[1]));
    }
    builder.end(true);
    builder.build()
}

/// The sea, behind everything.
pub fn sea() -> Mesh {
    let mut mesh = Mesh::default();
    let far = 50_000.0;
    let corners = [[-far, -far], [far, -far], [-far, far], [far, far]];
    mesh.triangles(
        &[
            [corners[0], corners[1], corners[2]],
            [corners[2], corners[1], corners[3]],
        ],
        WATER,
    );
    mesh
}

pub fn glyph_path(segments: &[Segment]) -> Path {
    let p = |p: Point| point(p[0], p[1]);
    let mut builder = Path::builder();
    for segment in segments {
        match *segment {
            Segment::Move(a) => {
                builder.begin(p(a));
            }
            Segment::Line(a) => {
                builder.line_to(p(a));
            }
            Segment::Quadratic(a, b) => {
                builder.quadratic_bezier_to(p(a), p(b));
            }
            Segment::Cubic(a, b, c) => {
                builder.cubic_bezier_to(p(a), p(b), p(c));
            }
            Segment::Close => builder.end(true),
        }
    }
    builder.build()
}

/// A tree about one unit high, standing on the origin.
pub fn tree() -> Mesh {
    let mut mesh = Mesh::default();
    mesh.triangles(
        &ribbon(&[[0.0, -0.3], [0.01, 0.0]], &[0.07, 0.13], false),
        INK,
    );
    // A crown of rounded lobes.
    let crown: Vec<Point> = (0..120)
        .map(|i| {
            let a = i as f32 / 120.0 * std::f32::consts::TAU;
            let r = 0.34 + 0.06 * (a * 3.5 + 0.4).sin().abs();
            [r * 0.95 * a.cos(), -0.58 + r * 1.1 * a.sin()]
        })
        .collect();
    mesh.fill(&polygon(&crown), LEAVES);
    let widths: Vec<f32> = noise(&crown, 0.35, [0.0; 2], 3)
        .into_iter()
        .map(|n| 0.052 + n * 0.02)
        .collect();
    mesh.triangles(&ribbon(&crown, &widths, true), INK);
    // Shading strokes on one side.
    for (x, top, bottom) in [
        (0.23, -0.66, -0.42),
        (0.14, -0.50, -0.33),
        (0.04, -0.40, -0.28),
    ] {
        let middle = [x + 0.03, (top + bottom) / 2.0];
        let line = smooth(&[[x + 0.02, top], middle, [x - 0.03, bottom]], false, 0.02);
        let last = (line.len() - 1) as f32;
        let widths: Vec<f32> = (0..line.len())
            .map(|i| 0.035 * (i as f32 / last * std::f32::consts::PI).sin())
            .collect();
        mesh.triangles(&ribbon(&line, &widths, false), INK);
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    use map_core::document::Document;

    #[test]
    fn only_changed_objects_are_rebuilt() {
        let mut map = Document::demo();
        let mut mesh = MapMesh::default();
        assert_eq!(mesh.update(map.objects()).len(), map.objects().len());
        assert!(mesh.update(map.objects()).is_empty());

        let id_of =
            |map: &Document, kind| map.objects().iter().find(|o| o.kind() == kind).unwrap().id;
        let mut change = |kind, edit: fn(&mut Object)| {
            let mut object = map.get(id_of(&map, kind)).unwrap().as_ref().clone();
            edit(&mut object);
            map.replace(object);
            mesh.update(map.objects())
        };
        let shift = |o: &mut Object| o.points[0][0] += 5.0;
        let forest = change(Kind::Forest, shift);
        // Rivers' banks depend on land.
        let land = change(Kind::Land, shift);
        let notes = change(Kind::Land, |o| o.notes = "Old".to_owned());
        assert_eq!(forest, [id_of(&map, Kind::Forest)]);
        assert_eq!(land, [id_of(&map, Kind::Land), id_of(&map, Kind::River)]);
        assert!(notes.is_empty());
    }

    #[test]
    fn a_new_order_is_noticed() {
        let mut map = Document::demo();
        let mut mesh = MapMesh::default();
        assert!(mesh.refresh(map.objects()));
        assert!(!mesh.refresh(map.objects()));
        let countries = map.objects().iter().filter(|o| o.kind() == Kind::Country);
        let id = { countries }.next().unwrap().id;
        map.bring_to_front(id);
        assert!(mesh.refresh(map.objects()));
        map.remove(id);
        assert!(mesh.refresh(map.objects()));
    }

    const LINE: [Point; 2] = [[500.0, 700.0], [1500.0, 700.0]];

    fn symbol_count(map: &Document) -> usize {
        let mut mesh = MapMesh::default();
        mesh.update(map.objects());
        mesh.parts.iter().map(|p| p.symbols.len()).sum()
    }

    fn rectangle(min: Point, max: Point) -> [Point; 4] {
        [min, [max[0], min[1]], max, [min[0], max[1]]]
    }

    #[test]
    fn crossings_follow_changes() {
        let mut map = Document::default();
        let road = Shape::Road {
            style: RoadStyle::Road,
        };
        let road = map.add(road, &LINE, 0.0);
        let river = map.add(Shape::River, &[[1000.0, 400.0], [1000.0, 1000.0]], 0.0);
        let land = map.add(
            Shape::Land,
            &rectangle([300.0, 300.0], [1700.0, 1100.0]),
            0.0,
        );
        let mut mesh = MapMesh::default();
        mesh.update(map.objects());
        let has_bridge = |mesh: &MapMesh| {
            let part = mesh.parts.iter().find(|p| p.object.id == road).unwrap();
            part.layers
                .iter()
                .any(|(layer, _)| *layer == Layer::Bridges)
        };
        assert!(has_bridge(&mesh));
        // Land affects the river's banks but not the bridge.
        let mut object = map.get(land).unwrap().as_ref().clone();
        object.points[0][0] += 5.0;
        map.replace(object);
        assert_eq!(mesh.update(map.objects()), [river, land]);
        // Moving the river away removes the bridge, and back restores it.
        for (x, expected) in [(1600.0, false), (1200.0, true)] {
            let mut object = map.get(river).unwrap().as_ref().clone();
            object.anchor[0] = x;
            map.replace(object);
            assert!(mesh.update(map.objects()).contains(&road));
            assert_eq!(has_bridge(&mesh), expected);
        }
        map.remove(river);
        mesh.update(map.objects());
        assert!(!has_bridge(&mesh));
    }

    #[test]
    fn symbols_make_way_for_roads() {
        for shape in [Shape::Forest, Shape::Mountains, Shape::Hills] {
            let kind_name = format!("{shape:?}");
            let mut map = Document::default();
            let area = map.add(shape, &rectangle([600.0, 400.0], [1400.0, 1000.0]), 0.0);
            let all = map.get(area).unwrap().symbols();
            assert_eq!(symbol_count(&map), all.len());
            for style in RoadStyle::ALL {
                let road = map.add(Shape::Road { style }, &LINE, 0.0);
                let mut mesh = MapMesh::default();
                mesh.update(map.objects());
                let left = &mesh.parts[0].symbols;
                assert!(
                    left.len() < all.len() && left.len() > all.len() / 2,
                    "{kind_name}"
                );
                let [_, height] = relief::extent(map.get(area).unwrap().kind());
                for (_, s) in left {
                    let (top, bottom) = (s.offset[1] - height * s.size[1], s.offset[1]);
                    assert!(bottom < 700.0 || top > 700.0, "{kind_name} {s:?}");
                }
                // Symbols away from the road stay.
                let far = |y: f32| (y - 700.0).abs() > 100.0;
                let count = all.iter().filter(|s| far(s.position[1])).count();
                assert_eq!(left.iter().filter(|(_, s)| far(s.offset[1])).count(), count);
                map.remove(road);
                assert_eq!(symbol_count(&map), all.len());
            }
        }
    }
}
