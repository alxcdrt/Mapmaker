//! Pictures of the tools, in the style of the map.

use crate::mesh::{
    Color, FAINT_INK, INK, LAND, Mesh, ROAD, WATER, glyph_path, polygon, tree, wash,
};
use crate::ornaments::{self, RED, circle, open_path};
use crate::{relief, symbols};
use map_core::Point;
use map_core::document::{CountryColor, Kind, Style};
use map_core::editor::Tool;
use map_core::geometry::{ribbon, smooth, wobble};
use map_core::label;
use std::f32::consts::TAU;

/// Width and height of an icon.
pub const SIZE: f32 = 32.0;
/// Width of the main lines.
const LINE: f32 = 1.5;
/// Deeper than the map's water, to stand out on a small tile.
const POND: Color = [150, 176, 180, 255];
const CORNER: f32 = 4.0;

/// Draws a tool's icon on a tile with a corner at the origin.
pub fn draw(tool: Tool) -> Mesh {
    let mut mesh = Mesh::default();
    let paper = match tool {
        Tool::Draw(Kind::Land) => WATER,
        _ => LAND,
    };
    mesh.fill(&polygon(&tile()), paper);
    match tool {
        Tool::Select => select(&mut mesh),
        Tool::Draw(kind) => match kind {
            Kind::Land => land(&mut mesh),
            Kind::Lake => lake(&mut mesh),
            Kind::River => river(&mut mesh),
            Kind::Forest => forest(&mut mesh),
            Kind::Mountains => {
                add(&mut mesh, &relief::mountain_icon(1), [21.5, 22.5], 14.0);
                add(&mut mesh, &relief::mountain_icon(0), [13.0, 26.5], 19.0);
            }
            Kind::Hills => {
                add(&mut mesh, &relief::hill_icon(1), [20.5, 19.0], 16.5);
                add(&mut mesh, &relief::hill_icon(0), [12.0, 25.0], 17.5);
            }
            Kind::Road => road(&mut mesh),
            Kind::Country => country(&mut mesh),
            Kind::Label => lettering(&mut mesh),
            Kind::Border => border(&mut mesh),
            Kind::Place | Kind::Compass | Kind::Title => {}
        },
        Tool::Place(style) => {
            let (at, size) = match style {
                Style::City => ([16.0, 27.0], 16.0),
                Style::Town => ([16.0, 26.0], 18.0),
                _ => ([16.0, 26.5], 18.5),
            };
            symbols::draw_icon(&mut mesh, style, at, size);
        }
        Tool::Compass => compass(&mut mesh),
        Tool::Title => title(&mut mesh),
    }
    mesh
}

/// The outline of the tile.
fn tile() -> Vec<Point> {
    (0..32)
        .map(|k| {
            let a = (k as f32 + 0.5) / 32.0 * TAU;
            let at = |v: f32| {
                let corner = if v > 0.0 { SIZE - CORNER } else { CORNER };
                corner + v * CORNER
            };
            [at(a.cos()), at(a.sin())]
        })
        .collect()
}

/// Adds a picture that stands on the origin and is about one unit high.
fn add(mesh: &mut Mesh, picture: &Mesh, at: Point, size: f32) {
    let base = mesh.vertices.len() as u32;
    mesh.vertices
        .extend(picture.vertices.iter().map(|v| crate::mesh::Vertex {
            position: [at[0] + v.position[0] * size, at[1] + v.position[1] * size],
            color: v.color,
        }));
    mesh.indices
        .extend(picture.indices.iter().map(|i| base + i));
}

fn line(mesh: &mut Mesh, points: &[Point], width: f32, color: Color) {
    mesh.stroke(&open_path(&smooth(points, false, 0.5)), width, color);
}

/// A filled shape with an ink outline.
fn shape(mesh: &mut Mesh, points: &[Point], color: Color) {
    let outline = polygon(points);
    mesh.fill(&outline, color);
    mesh.stroke(&outline, LINE, INK);
}

fn select(mesh: &mut Mesh) {
    let arrow = [
        [10.0, 5.0],
        [10.0, 24.0],
        [14.6, 20.0],
        [17.6, 27.0],
        [21.2, 25.4],
        [18.2, 18.6],
        [24.2, 18.2],
    ];
    mesh.fill(&polygon(&arrow), INK);
    mesh.stroke(&polygon(&arrow), 1.0, INK);
}

fn land(mesh: &mut Mesh) {
    let coast = smooth(
        &[
            [8.0, 13.0],
            [13.0, 7.5],
            [18.0, 9.5],
            [24.0, 9.0],
            [24.5, 16.0],
            [22.0, 19.5],
            [23.0, 24.0],
            [16.0, 24.0],
            [12.0, 21.5],
            [7.5, 20.0],
        ],
        true,
        0.5,
    );
    let coast: Vec<Point> = coast
        .into_iter()
        .map(|p| p.map(|v| 16.0 + (v - 16.0) * 1.2))
        .collect();
    let coast: Vec<Point> = wobble(&coast, true, 0.25, [0.0; 2], 4);
    let outline = polygon(&coast);
    mesh.stroke(&outline, 7.6, FAINT_INK);
    mesh.stroke(&outline, 5.8, WATER);
    mesh.fill(&outline, LAND);
    mesh.stroke(&outline, LINE, INK);
}

fn lake(mesh: &mut Mesh) {
    let shore = [
        [6.0, 17.0],
        [11.0, 10.0],
        [19.0, 9.5],
        [26.0, 13.0],
        [25.0, 20.5],
        [18.0, 23.5],
        [10.0, 22.5],
    ];
    shape(mesh, &smooth(&shore, true, 0.5), POND);
    for [x, y] in [[11.0, 15.0], [16.0, 19.0]] {
        let wave = [[x, y], [x + 1.5, y - 1.0], [x + 3.0, y], [x + 4.5, y]];
        line(mesh, &wave, 0.9, INK);
    }
}

/// A band of water or road between two ink lines.
fn band(mesh: &mut Mesh, points: &[Point], [from, to]: [f32; 2], color: Color) {
    let points = smooth(points, false, 0.5);
    let last = (points.len() - 1) as f32;
    for (extra, color) in [(2.0 * LINE, INK), (0.0, color)] {
        let widths: Vec<f32> = (0..points.len())
            .map(|i| from + (to - from) * i as f32 / last + extra)
            .collect();
        mesh.triangles(&ribbon(&points, &widths, false), color);
    }
}

fn river(mesh: &mut Mesh) {
    let course = [
        [7.0, 5.0],
        [14.0, 8.0],
        [15.0, 14.0],
        [13.0, 19.0],
        [18.0, 24.0],
        [24.0, 26.0],
    ];
    band(mesh, &course, [0.6, 6.0], POND);
}

fn forest(mesh: &mut Mesh) {
    let tree = tree();
    for (x, y, size) in [(9.5, 21.0, 16.0), (22.5, 21.0, 16.0), (16.0, 28.0, 18.5)] {
        add(mesh, &tree, [x, y], size);
    }
}

fn road(mesh: &mut Mesh) {
    let course = [
        [25.0, 5.0],
        [22.0, 12.0],
        [13.0, 14.0],
        [10.0, 20.0],
        [8.0, 27.0],
    ];
    band(mesh, &course, [5.0, 5.0], ROAD);
    let middle = smooth(&course, false, 1.0);
    for dash in middle.chunks(5).skip(1) {
        if dash.len() >= 4 {
            mesh.stroke(&open_path(&dash[..3]), 1.2, INK);
        }
    }
}

/// Two countries with a border between them.
fn country(mesh: &mut Mesh) {
    let tint = |color| {
        let wash = wash(color);
        std::array::from_fn(|k| (LAND[k] as u16 * wash[k] as u16 / 255) as u8)
    };
    let border = smooth(
        &[
            [19.0, 2.0],
            [15.0, 9.0],
            [19.0, 16.0],
            [14.0, 23.0],
            [16.0, 30.0],
        ],
        false,
        0.5,
    );
    let inside = tile();
    let half = |sign: f32| {
        let mut points: Vec<Point> = inside
            .iter()
            .copied()
            .filter(|p| (p[0] - 16.0) * sign > 0.0)
            .collect();
        points.sort_by(|a, b| a[1].total_cmp(&b[1]));
        points.insert(0, [19.0, 0.0]);
        points.push([16.0, SIZE]);
        points.extend(border.iter().rev());
        points
    };
    mesh.fill(&polygon(&half(-1.0)), tint(CountryColor::Yellow));
    mesh.fill(&polygon(&half(1.0)), tint(CountryColor::Red));
    for dash in border.chunks(9) {
        if dash.len() >= 6 {
            mesh.stroke(&open_path(&dash[..6]), 2.0, INK);
        }
    }
}

fn letters(mesh: &mut Mesh, text: &str, path: &[Point], size: f32) {
    for glyph in label::layout(text, path, size, 0.0) {
        let outline = glyph_path(&label::outline(&glyph));
        mesh.fill(&outline, INK);
        mesh.stroke(&outline, 0.5, INK);
    }
}

/// Letters along a curve.
fn lettering(mesh: &mut Mesh) {
    letters(
        mesh,
        "Abc",
        &[[4.0, 21.0], [16.0, 18.0], [28.0, 21.0]],
        17.0,
    );
    line(mesh, &[[5.0, 26.0], [16.0, 23.0], [27.0, 26.0]], 1.0, RED);
}

fn title(mesh: &mut Mesh) {
    ornaments::draw_panel(mesh, [[8.0, 10.0], [24.0, 22.0]], 17.0);
    letters(mesh, "T", &[[15.0, 20.5], [17.0, 20.5]], 15.0);
}

fn compass(mesh: &mut Mesh) {
    let center = [16.0, 16.0];
    let at = |turn: f32, radius: f32| -> Point {
        let a = turn * TAU;
        [center[0] + a.sin() * radius, center[1] - a.cos() * radius]
    };
    mesh.stroke(&polygon(&circle(center, 8.5)), 1.2, INK);
    let mut star = |turn: f32, long: f32, base: f32, spread: f32, dark: Color| {
        let tip = at(turn, long);
        for (side, color) in [(-spread, LAND), (spread, dark)] {
            mesh.fill(&polygon(&[center, tip, at(turn + side, base)]), color);
        }
        let outline = [
            center,
            at(turn - spread, base),
            tip,
            at(turn + spread, base),
        ];
        mesh.stroke(&polygon(&outline), 0.8, INK);
    };
    for k in 0..4 {
        star((k as f32 + 0.5) / 4.0, 8.0, 4.0, 1.0 / 16.0, RED);
    }
    for k in 0..4 {
        star(k as f32 / 4.0, 13.0, 3.6, 1.0 / 8.0, INK);
    }
}

fn border(mesh: &mut Mesh) {
    let square = |inset: f32| {
        let far = SIZE - inset;
        [[inset, inset], [far, inset], [far, far], [inset, far]]
    };
    mesh.fill(&polygon(&square(7.0)), WATER);
    // Dark parts of the frame, along each side.
    for k in 0..3 {
        let from = 7.0 + 18.0 * (k as f32 * 2.0 + 0.5) / 6.0;
        let to = from + 3.0;
        for (a, b) in [(3.0, 7.0), (25.0, 29.0)] {
            mesh.fill(&polygon(&[[from, a], [to, a], [to, b], [from, b]]), INK);
            mesh.fill(&polygon(&[[a, from], [b, from], [b, to], [a, to]]), INK);
        }
    }
    for inset in [3.0, 7.0] {
        mesh.stroke(&polygon(&square(inset)), 1.2, INK);
    }
    for x in [5.0, 27.0] {
        for y in [5.0, 27.0] {
            let corner = [
                [x - 2.0, y - 2.0],
                [x + 2.0, y - 2.0],
                [x + 2.0, y + 2.0],
                [x - 2.0, y + 2.0],
            ];
            mesh.fill(&polygon(&corner), RED);
            mesh.stroke(&polygon(&corner), 1.2, INK);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::palette::tools;
    use std::collections::HashSet;

    #[test]
    fn icons_stay_on_their_tiles() {
        for (tool, name, _) in tools() {
            let mesh = draw(tool);
            for vertex in &mesh.vertices {
                let inside = vertex.position.iter().all(|v| (0.0..=SIZE).contains(v));
                assert!(inside, "{name} at {:?}", vertex.position);
            }
        }
    }

    /// What an icon looks like on a background, with `scale` pixels per unit.
    fn pixels(mesh: &Mesh, background: [u8; 3], scale: usize) -> Vec<[u8; 3]> {
        const FINE: usize = 4;
        let width = SIZE as usize * scale;
        let fine = width * FINE;
        let unit = (scale * FINE) as f32;
        let mut samples = vec![background; fine * fine];
        for corners in mesh.indices.chunks(3) {
            let vertex = |k: usize| mesh.vertices[corners[k] as usize];
            let p: [Point; 3] = std::array::from_fn(|k| vertex(k).position.map(|v| v * unit));
            let side = |a: Point, b: Point, p: Point| {
                (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
            };
            let from = |c: usize| p.iter().fold(f32::MAX, |m, p| m.min(p[c])).max(0.0) as usize;
            let to = |c: usize| {
                let most = p.iter().fold(0.0_f32, |m, p| m.max(p[c]));
                (most.ceil() as usize).min(fine)
            };
            for y in from(1)..to(1) {
                for x in from(0)..to(0) {
                    let at = [x as f32 + 0.5, y as f32 + 0.5];
                    let sides = [
                        side(p[0], p[1], at),
                        side(p[1], p[2], at),
                        side(p[2], p[0], at),
                    ];
                    if sides.iter().all(|&s| s >= 0.0) || sides.iter().all(|&s| s <= 0.0) {
                        let [r, g, b, _] = vertex(0).color;
                        samples[y * fine + x] = [r, g, b];
                    }
                }
            }
        }
        let pixel = |i: usize| {
            let (x, y) = (i % width * FINE, i / width * FINE);
            std::array::from_fn(|c| {
                let sum: u32 = (0..FINE * FINE)
                    .map(|k| samples[(y + k / FINE) * fine + x + k % FINE][c] as u32)
                    .sum();
                (sum / (FINE * FINE) as u32) as u8
            })
        };
        (0..width * width).map(pixel).collect()
    }

    #[test]
    fn icons_differ() {
        let names: Vec<_> = tools().map(|t| t.1).collect();
        let icons: Vec<_> = tools().map(|t| pixels(&draw(t.0), [0; 3], 1)).collect();
        for (i, a) in icons.iter().enumerate() {
            for (j, b) in icons.iter().enumerate().skip(i + 1) {
                let differs = |(a, b): &(&[u8; 3], &[u8; 3])| a[1].abs_diff(b[1]) > 40;
                let count = a.iter().zip(b).filter(differs).count();
                assert!(count > 100, "{} and {}: {count}", names[i], names[j]);
            }
        }
        assert_eq!(icons.iter().collect::<HashSet<_>>().len(), names.len());
    }
}
