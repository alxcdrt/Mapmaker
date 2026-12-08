//! Turns map contents into colored triangles.

use crate::symbols;
use lyon::math::{Point as LyonPoint, point};
use lyon::path::Path;
use lyon::tessellation::{
    BuffersBuilder, FillOptions, FillTessellator, FillVertex, LineJoin, StrokeOptions,
    StrokeTessellator, StrokeVertex, VertexBuffers,
};
use map_core::Point;
use map_core::document::{Kind, Object, ObjectId, Shape, TREE_SPACING};
use map_core::geometry::{contains, noise, ribbon, river_widths, scatter, smooth};
use map_core::label::{self, Segment};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

pub type Color = [u8; 4];

pub const INK: Color = [62, 44, 30, 255];
const FAINT_INK: Color = [128, 124, 108, 255];
pub const LAND: Color = [236, 220, 182, 255];
const WATER: Color = [190, 198, 186, 255];
const LEAVES: Color = [205, 198, 148, 255];

/// Distance from the coast and width of each ripple, outermost first.
const RIPPLES: [(f32, f32); 3] = [(30.0, 0.8), (19.0, 1.0), (9.5, 1.2)];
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
    Places,
    LetterEdges,
    Letters,
}

/// The layer that trees are drawn in front of.
pub const BEHIND_TREES: Layer = Layer::RiverWater;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: Point,
    pub color: Color,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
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
    fn triangles(&mut self, triangles: &[[Point; 3]], color: Color) {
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
    /// For a river, the land it may run through.
    land: Vec<Arc<Part>>,
    line: Vec<Point>,
    pub mesh: Mesh,
    /// Which of the mesh's indices belong to each layer.
    pub layers: Vec<(Layer, Range<u32>)>,
    pub trees: Vec<Instance>,
}

impl Part {
    fn new(object: &Arc<Object>, land: Vec<Arc<Part>>) -> Self {
        let mut part = Self {
            object: object.clone(),
            land,
            line: object.line(),
            mesh: Mesh::default(),
            layers: Vec::new(),
            trees: Vec::new(),
        };
        match &object.shape {
            Shape::Land => part.add_land(),
            Shape::Lake => part.add_lake(),
            Shape::River => part.add_river(),
            Shape::Forest => part.add_forest(),
            Shape::Place { style, .. } => {
                let at = object.anchor;
                part.layer(Layer::Places, |mesh, _| symbols::draw(mesh, *style, at));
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
            .land
            .iter()
            .map(|part| part.line.iter().step_by(4).copied().collect())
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

    fn add_forest(&mut self) {
        let object = &self.object;
        let outline = smooth(&object.points, true, 4.0);
        let mut symbols = scatter(&outline, TREE_SPACING, [0.0; 2], object.seed);
        if symbols.is_empty() {
            // Even the smallest forest has a tree.
            symbols = vec![map_core::geometry::Symbol {
                position: object.points[0],
                size: TREE_SPACING * 1.3,
                mirrored: false,
            }];
        }
        self.trees = symbols
            .into_iter()
            .map(|s| Instance {
                offset: object.to_map(s.position),
                size: [if s.mirrored { -s.size } else { s.size }, s.size],
            })
            .collect();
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
    /// Brings the triangles up to date, and returns which objects changed.
    pub fn update(&mut self, objects: &[Arc<Object>]) -> Vec<ObjectId> {
        let old: HashMap<ObjectId, Arc<Part>> =
            self.parts.drain(..).map(|p| (p.object.id, p)).collect();
        let mut changed: Vec<ObjectId> = Vec::new();
        let mut current = |object: &Arc<Object>, land: Vec<Arc<Part>>| {
            if let Some(part) = old.get(&object.id)
                && part.object.looks_like(object)
                && part.land.len() == land.len()
                && part.land.iter().zip(&land).all(|(a, b)| Arc::ptr_eq(a, b))
            {
                return part.clone();
            }
            changed.push(object.id);
            Arc::new(Part::new(object, land))
        };
        let land: Vec<_> = objects
            .iter()
            .filter(|o| o.kind() == Kind::Land)
            .map(|o| (o.id, o.bounds(), current(o, Vec::new())))
            .collect();
        self.parts = objects
            .iter()
            .map(|o| match o.kind() {
                Kind::Land => {
                    let (.., part) = land
                        .iter()
                        .find(|(id, ..)| *id == o.id)
                        .expect("built above");
                    part.clone()
                }
                Kind::River => {
                    let bounds = o.bounds();
                    let near = land.iter().filter(|(_, b, _)| overlap(*b, bounds));
                    current(o, near.map(|(.., part)| part.clone()).collect())
                }
                _ => current(o, Vec::new()),
            })
            .collect();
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

fn glyph_path(segments: &[Segment]) -> Path {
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
}
