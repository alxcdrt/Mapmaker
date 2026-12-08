//! Ink drawings of places.
//!
//! Each is drawn standing on the origin, with x to the right and y downwards,
//! about one unit high.

use crate::mesh::{Color, INK, LAND, Mesh, polygon};
use lyon::math::point;
use lyon::path::Path;
use map_core::Point;
use map_core::document::Style;
use map_core::geometry::{Bridge, ribbon, wobble_small};

const ROOF: Color = [186, 128, 96, 255];
const SHADE: Color = [206, 186, 148, 255];
const LINE: f32 = 0.042;
const THIN: f32 = 0.026;
/// Width of the parchment edge, in map units.
const EDGE: f32 = 2.5;

/// Draws a place's symbol at a position on the map.
pub fn draw(mesh: &mut Mesh, style: Style, at: Point) {
    // A parchment edge first, to separate the symbol from what is behind.
    for edge in [true, false] {
        let mut pen = Pen {
            mesh,
            at,
            size: style.symbol_size(),
            weight: 1.0,
            edge,
        };
        picture(&mut pen, style);
    }
}

/// Draws a place's symbol with lines that are visible when it is small.
pub fn draw_icon(mesh: &mut Mesh, style: Style, at: Point, size: f32) {
    let mut pen = Pen {
        mesh,
        at,
        size,
        weight: 1.5,
        edge: false,
    };
    match style {
        // With fewer and larger buildings.
        Style::City => {
            pen.spire(0.0, -0.1, 0.34, 1.3);
            pen.battlements(0.0, 0.0, 1.2, 0.36, 5);
            pen.gate(0.0, 0.0, 0.26, 0.28);
            pen.spire(-0.6, 0.0, 0.34, 0.95);
            pen.spire(0.6, 0.0, 0.34, 0.95);
        }
        Style::Town => {
            pen.house(0.32, -0.1, 0.68, 0.9);
            pen.house(-0.28, 0.0, 0.76, 0.86);
        }
        _ => picture(&mut pen, style),
    }
}

fn picture(pen: &mut Pen, style: Style) {
    match style {
        Style::City => city(pen),
        Style::Town => town(pen),
        Style::Castle => castle(pen),
        Style::Ruins => ruins(pen),
        Style::Temple => temple(pen),
        Style::Tower => lone_tower(pen),
        Style::Marker => marker(pen),
    }
}

/// Draws a bridge over a river for a road of the given width.
pub fn draw_bridge(mesh: &mut Mesh, bridge: &Bridge, width: f32) {
    let (d, half) = (bridge.direction, bridge.span / 2.0);
    let at = |along: f32, across: f32| {
        [
            bridge.center[0] + d[0] * along - d[1] * across,
            bridge.center[1] + d[1] * along + d[0] * across,
        ]
    };
    let side = width / 2.0 + 0.6;
    let deck = [
        at(-half, -side),
        at(half, -side),
        at(half, side),
        at(-half, side),
    ];
    mesh.fill(&polygon(&deck), LAND);
    // Planks.
    let count = (bridge.span / 4.0).ceil().max(2.0) as usize;
    for k in 1..count {
        let x = -half + bridge.span * k as f32 / count as f32;
        let plank = [at(x, -side), at(x, side)];
        mesh.triangles(&ribbon(&plank, &[0.7; 2], false), INK);
    }
    // Railings that open out at the ends.
    for sign in [-1.0, 1.0] {
        let rail = [
            at(-half - 3.0, sign * (side + 3.0)),
            at(-half, sign * side),
            at(half, sign * side),
            at(half + 3.0, sign * (side + 3.0)),
        ];
        let mut builder = Path::builder();
        builder.begin(point(rail[0][0], rail[0][1]));
        for p in &rail[1..] {
            builder.line_to(point(p[0], p[1]));
        }
        builder.end(false);
        mesh.stroke(&builder.build(), 2.2, INK);
    }
}

struct Pen<'a> {
    mesh: &'a mut Mesh,
    at: Point,
    size: f32,
    /// How thick lines are, compared with those on the map.
    weight: f32,
    /// Whether the edge around the symbol is being drawn.
    edge: bool,
}

impl Pen<'_> {
    /// Makes corners and lines slightly irregular, then places them.
    fn place(&self, points: &[Point], closed: bool) -> Vec<Point> {
        wobble_small(points, closed, 0.06, 0.011)
            .into_iter()
            .map(|p| [self.at[0] + p[0] * self.size, self.at[1] + p[1] * self.size])
            .collect()
    }

    fn fill(&mut self, path: &Path, color: Color) {
        self.mesh.fill(path, if self.edge { LAND } else { color });
    }

    /// Draws a line whose width is in map units.
    fn stroke(&mut self, path: &Path, width: f32) {
        if self.edge {
            self.mesh.stroke(path, width + 2.0 * EDGE, LAND);
        } else {
            self.mesh.stroke(path, width * self.weight, INK);
        }
    }

    /// A filled shape with an ink outline.
    fn shape(&mut self, points: &[Point], color: Color) {
        let outline = polygon(&self.place(points, true));
        self.fill(&outline, color);
        self.stroke(&outline, LINE * self.size);
    }

    fn line(&mut self, points: &[Point], width: f32) {
        let points = self.place(points, false);
        let mut builder = Path::builder();
        builder.begin(point(points[0][0], points[0][1]));
        for p in &points[1..] {
            builder.line_to(point(p[0], p[1]));
        }
        builder.end(false);
        self.stroke(&builder.build(), width * self.size);
    }

    fn solid(&mut self, points: &[Point]) {
        let outline = polygon(&self.place(points, true));
        self.fill(&outline, INK);
    }

    /// A rectangle from its bottom middle.
    fn block(&mut self, x: f32, y: f32, width: f32, height: f32) {
        let (l, r) = (x - width / 2.0, x + width / 2.0);
        self.shape(&[[l, y], [r, y], [r, y - height], [l, y - height]], LAND);
        // Shading on the right.
        let edge = r - width * 0.3;
        for k in 1..4 {
            let shade = y - height * k as f32 / 4.0;
            self.line(&[[edge, shade], [r, shade - height * 0.04]], THIN);
        }
    }

    fn house(&mut self, x: f32, y: f32, width: f32, height: f32) {
        let (l, r) = (x - width / 2.0, x + width / 2.0);
        let eaves = y - height * 0.5;
        self.shape(&[[l, y], [r, y], [r, eaves], [l, eaves]], LAND);
        let out = width * 0.12;
        self.shape(&[[l - out, eaves], [x, y - height], [r + out, eaves]], ROOF);
        let (w, top) = (width * 0.11, y - height * 0.27);
        self.solid(&[[x - w, y], [x + w, y], [x + w, top], [x - w, top]]);
    }

    /// A wall or tower with battlements.
    fn battlements(&mut self, x: f32, y: f32, width: f32, height: f32, teeth: usize) {
        let (l, r) = (x - width / 2.0, x + width / 2.0);
        let top = y - height;
        let steps = teeth * 2 - 1;
        let step = width / steps as f32;
        let rise = (step * 0.9).min(0.08);
        let mut points = vec![[r, y], [l, y]];
        for k in 0..steps {
            let y = if k % 2 == 0 { top - rise } else { top };
            let x = l + step * k as f32;
            points.extend([[x, y], [x + step, y]]);
        }
        self.shape(&points, LAND);
    }

    /// A round tower with a pointed roof.
    fn spire(&mut self, x: f32, y: f32, width: f32, height: f32) {
        let wall = height * 0.6;
        self.block(x, y, width, wall);
        let (out, eaves) = (width * 0.68, y - wall);
        self.shape(&[[x - out, eaves], [x, y - height], [x + out, eaves]], ROOF);
    }

    fn gate(&mut self, x: f32, y: f32, width: f32, height: f32) {
        let half = width / 2.0;
        let arch = (0..=8).map(|k| {
            let a = std::f32::consts::PI * k as f32 / 8.0;
            [x + half * a.cos(), y - height + half - half * a.sin()]
        });
        let mut points = vec![[x + half, y]];
        points.extend(arch);
        points.push([x - half, y]);
        self.solid(&points);
    }

    fn flag(&mut self, x: f32, y: f32) {
        self.line(&[[x, y], [x, y - 0.2]], THIN);
        let top = y - 0.2;
        self.shape(&[[x, top], [x + 0.14, top + 0.045], [x, top + 0.09]], ROOF);
    }

    fn ground(&mut self, from: f32, to: f32) {
        self.line(&[[from, 0.02], [to, 0.02]], THIN);
    }
}

fn city(pen: &mut Pen) {
    pen.ground(-0.88, 0.9);
    // Roofs behind the wall, farthest first.
    pen.spire(0.02, -0.2, 0.2, 0.85);
    pen.house(-0.3, -0.24, 0.26, 0.42);
    pen.house(0.34, -0.24, 0.26, 0.45);
    pen.house(-0.47, -0.17, 0.24, 0.34);
    pen.house(0.14, -0.15, 0.24, 0.36);
    pen.house(0.5, -0.15, 0.22, 0.32);
    pen.house(-0.14, -0.15, 0.25, 0.38);
    pen.battlements(0.0, 0.0, 1.3, 0.27, 9);
    pen.gate(0.0, 0.0, 0.17, 0.21);
    pen.spire(-0.68, 0.0, 0.2, 0.62);
    pen.spire(0.68, 0.0, 0.2, 0.62);
}

fn town(pen: &mut Pen) {
    pen.ground(-0.78, 0.8);
    pen.spire(0.06, -0.14, 0.2, 0.86);
    pen.house(-0.4, -0.06, 0.42, 0.55);
    pen.house(0.46, -0.05, 0.42, 0.52);
    pen.house(0.0, 0.0, 0.42, 0.5);
}

fn castle(pen: &mut Pen) {
    pen.ground(-0.75, 0.78);
    pen.battlements(0.0, 0.0, 0.46, 0.78, 4);
    pen.flag(0.0, -0.85);
    pen.line(&[[-0.09, -0.6], [-0.09, -0.5]], LINE);
    pen.line(&[[0.09, -0.6], [0.09, -0.5]], LINE);
    pen.battlements(0.0, 0.0, 1.0, 0.34, 7);
    pen.battlements(-0.52, 0.0, 0.27, 0.58, 3);
    pen.battlements(0.52, 0.0, 0.27, 0.58, 3);
    pen.line(&[[-0.52, -0.42], [-0.52, -0.32]], LINE);
    pen.line(&[[0.52, -0.42], [0.52, -0.32]], LINE);
    pen.gate(0.0, 0.0, 0.2, 0.26);
}

fn ruins(pen: &mut Pen) {
    pen.ground(-0.72, 0.75);
    // A broken wall with an empty window.
    pen.shape(
        &[
            [-0.55, 0.0],
            [-0.55, -0.78],
            [-0.45, -0.68],
            [-0.38, -0.82],
            [-0.27, -0.6],
            [-0.18, -0.64],
            [-0.1, -0.4],
            [0.02, -0.34],
            [0.06, -0.14],
            [0.16, 0.0],
        ],
        LAND,
    );
    pen.gate(-0.33, -0.16, 0.17, 0.3);
    pen.line(&[[-0.5, -0.12], [-0.4, -0.12]], THIN);
    pen.line(&[[-0.15, -0.2], [-0.04, -0.2]], THIN);
    // A broken column and fallen stones.
    pen.shape(
        &[
            [0.36, 0.0],
            [0.36, -0.5],
            [0.43, -0.42],
            [0.47, -0.54],
            [0.54, -0.46],
            [0.54, 0.0],
        ],
        LAND,
    );
    pen.line(&[[0.45, -0.38], [0.45, -0.06]], THIN);
    pen.shape(
        &[[0.18, 0.02], [0.16, -0.09], [0.25, -0.12], [0.31, 0.02]],
        SHADE,
    );
    pen.shape(
        &[[0.6, 0.02], [0.6, -0.07], [0.69, -0.08], [0.72, 0.02]],
        SHADE,
    );
}

fn temple(pen: &mut Pen) {
    pen.shape(
        &[[-0.68, 0.0], [0.68, 0.0], [0.68, -0.1], [-0.68, -0.1]],
        LAND,
    );
    pen.shape(
        &[[-0.54, -0.1], [0.54, -0.1], [0.54, -0.55], [-0.54, -0.55]],
        SHADE,
    );
    for x in [-0.48, -0.16, 0.16, 0.48] {
        pen.shape(
            &[
                [x - 0.07, -0.1],
                [x + 0.07, -0.1],
                [x + 0.06, -0.55],
                [x - 0.06, -0.55],
            ],
            LAND,
        );
    }
    pen.shape(
        &[[-0.64, -0.55], [0.64, -0.55], [0.64, -0.64], [-0.64, -0.64]],
        LAND,
    );
    pen.shape(&[[-0.7, -0.64], [0.7, -0.64], [0.0, -0.98]], ROOF);
}

fn lone_tower(pen: &mut Pen) {
    pen.ground(-0.4, 0.42);
    pen.shape(
        &[[-0.23, 0.0], [0.23, 0.0], [0.17, -0.78], [-0.17, -0.78]],
        LAND,
    );
    for (x, y) in [(0.1, -0.2), (0.09, -0.36), (0.07, -0.52)] {
        pen.line(&[[x, y], [x + 0.09, y]], THIN);
    }
    pen.battlements(0.0, -0.76, 0.46, 0.15, 3);
    pen.gate(0.0, 0.0, 0.15, 0.22);
    pen.line(&[[-0.02, -0.58], [-0.02, -0.46]], LINE);
}

/// A ring around a dot, centered on the origin.
fn marker(pen: &mut Pen) {
    let circle = |radius: f32| -> Vec<Point> {
        (0..20)
            .map(|k| {
                let a = k as f32 / 20.0 * std::f32::consts::TAU;
                [radius * a.cos(), radius * a.sin()]
            })
            .collect()
    };
    let outline = polygon(&pen.place(&circle(0.45), true));
    pen.fill(&outline, LAND);
    pen.stroke(&outline, 0.13 * pen.size);
    pen.solid(&circle(0.19));
}
