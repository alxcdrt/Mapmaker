//! Ink drawings of borders, compass roses and the panels of titles.

use crate::mesh::{Color, INK, LAND, Mesh, glyph_path, polygon};
use lyon::math::point;
use lyon::path::Path;
use map_core::Point;
use map_core::document::{BORDER_WIDTH, BorderStyle};
use map_core::geometry::wobble;
use map_core::label;
use std::f32::consts::TAU;

/// Around the border, and in it.
const PAGE: Color = [224, 206, 166, 255];
pub const RED: Color = [172, 92, 66, 255];
/// The edges of scrolls.
const CURL: Color = [214, 192, 148, 255];
/// As far as the sea reaches.
const FAR: f32 = 50_000.0;

type Area = [Point; 2];

fn grow([min, max]: Area, by: f32) -> Area {
    [min.map(|v| v - by), max.map(|v| v + by)]
}

fn corners([min, max]: Area) -> [Point; 4] {
    [min, [max[0], min[1]], max, [min[0], max[1]]]
}

fn fill_area(mesh: &mut Mesh, area: Area, color: Color) {
    let [a, b, c, d] = corners(area);
    mesh.triangles(&[[a, b, c], [a, c, d]], color);
}

pub fn circle(center: Point, radius: f32) -> Vec<Point> {
    (0..96)
        .map(|i| {
            let a = i as f32 / 96.0 * TAU;
            [center[0] + radius * a.cos(), center[1] + radius * a.sin()]
        })
        .collect()
}

pub fn open_path(points: &[Point]) -> Path {
    let mut builder = Path::builder();
    builder.begin(point(points[0][0], points[0][1]));
    for p in &points[1..] {
        builder.line_to(point(p[0], p[1]));
    }
    builder.end(false);
    builder.build()
}

/// A nearly straight line around a rectangle.
fn frame(mesh: &mut Mesh, area: Area, width: f32) {
    let sides = corners(area);
    let mut points = Vec::new();
    for i in 0..4 {
        let (a, b) = (sides[i], sides[(i + 1) % 4]);
        let length = (b[0] - a[0]).abs() + (b[1] - a[1]).abs();
        let count = (length / 4.0).ceil().max(1.0) as usize;
        points.extend((0..count).map(|k| -> Point {
            let t = k as f32 / count as f32;
            std::array::from_fn(|c| a[c] + (b[c] - a[c]) * t)
        }));
    }
    let points = wobble(&points, true, 0.09, [0.0; 2], 11);
    mesh.stroke(&polygon(&points), width, INK);
}

/// The sides of a rectangle: where each starts, its direction, the direction
/// out of the rectangle, and its length.
fn sides([min, max]: Area) -> [(Point, Point, Point, f32); 4] {
    let [width, height] = [max[0] - min[0], max[1] - min[1]];
    [
        (min, [1.0, 0.0], [0.0, -1.0], width),
        ([max[0], min[1]], [0.0, 1.0], [1.0, 0.0], height),
        (max, [-1.0, 0.0], [0.0, 1.0], width),
        ([min[0], max[1]], [0.0, -1.0], [-1.0, 0.0], height),
    ]
}

/// Draws a border around a rectangle, and hides everything outside it.
pub fn draw_border(mesh: &mut Mesh, style: BorderStyle, inside: Area) {
    let [min, max] = inside;
    for hidden in [
        [[-FAR, -FAR], [FAR, min[1]]],
        [[-FAR, max[1]], [FAR, FAR]],
        [[-FAR, min[1]], [min[0], max[1]]],
        [[max[0], min[1]], [FAR, max[1]]],
    ] {
        fill_area(mesh, hidden, PAGE);
    }
    match style {
        BorderStyle::Lines => {
            frame(mesh, grow(inside, 2.0), 2.0);
            frame(mesh, grow(inside, 12.0), 7.0);
            frame(mesh, grow(inside, 22.0), 2.0);
        }
        BorderStyle::Scale => draw_scale(mesh, inside),
        BorderStyle::Ornate => draw_ornate(mesh, inside),
    }
}

/// Alternating blocks, as on sea charts.
fn draw_scale(mesh: &mut Mesh, inside: Area) {
    const NEAR: f32 = 7.0;
    const BLOCKS: f32 = 13.0;
    frame(mesh, grow(inside, 1.5), 2.5);
    for (start, along, out, length) in sides(inside) {
        let at = |a: f32, o: f32| -> Point {
            std::array::from_fn(|k| start[k] + along[k] * a + out[k] * (NEAR + o))
        };
        // An odd number, so that both ends look the same.
        let count = ((length / 56.0 / 2.0).floor() as usize) * 2 + 1;
        let step = length / count as f32;
        for i in (0..count).step_by(2) {
            let (a, b) = (step * i as f32, step * (i + 1) as f32);
            let block = [at(a, 0.0), at(b, 0.0), at(b, BLOCKS), at(a, BLOCKS)];
            mesh.fill(&polygon(&block), INK);
        }
        // A line along the middle of the light blocks.
        for i in (1..count).step_by(2) {
            let (a, b) = (step * i as f32 + 4.0, step * (i + 1) as f32 - 4.0);
            let line = open_path(&[at(a, BLOCKS / 2.0), at(b, BLOCKS / 2.0)]);
            mesh.stroke(&line, 1.0, INK);
        }
    }
    frame(mesh, grow(inside, NEAR), 2.0);
    frame(mesh, grow(inside, NEAR + BLOCKS), 2.0);
    // Corners, which the blocks stop short of.
    let signs = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
    for (corner, sign) in corners(inside).into_iter().zip(signs) {
        let half = (NEAR + BLOCKS) / 2.0 + 1.0;
        let [x, y] = std::array::from_fn(|k| corner[k] + sign[k] * half);
        let square = grow([[x, y]; 2], half);
        fill_area(mesh, square, PAGE);
        frame(mesh, square, 2.0);
        let r = half * 0.65;
        let diamond = polygon(&[[x - r, y], [x, y - r], [x + r, y], [x, y + r]]);
        mesh.fill(&diamond, RED);
        mesh.stroke(&diamond, 1.2, INK);
    }
    frame(mesh, grow(inside, 29.0), 5.0);
}

/// A braid with a flower at each corner.
fn draw_ornate(mesh: &mut Mesh, inside: Area) {
    const MIDDLE: f32 = 18.0;
    const SWING: f32 = 7.0;
    const { assert!(MIDDLE + 29.0 <= BORDER_WIDTH) };
    frame(mesh, grow(inside, 2.0), 3.0);
    frame(mesh, grow(inside, 7.0), 1.2);
    for (start, along, out, length) in sides(inside) {
        // A whole number of waves per side.
        let waves = (length / 48.0).round().max(1.0);
        let count = (waves * 24.0) as usize;
        for sign in [-1.0, 1.0] {
            let line: Vec<Point> = (0..=count)
                .map(|i| {
                    let t = i as f32 / count as f32;
                    let o = MIDDLE + sign * SWING * (t * waves * TAU).sin();
                    std::array::from_fn(|k| start[k] + along[k] * t * length + out[k] * o)
                })
                .collect();
            mesh.stroke(&open_path(&line), 2.2, INK);
        }
        for i in 0..(waves * 2.0) as usize {
            let t = (i as f32 + 0.5) / (waves * 2.0) * length;
            let center = std::array::from_fn(|k| start[k] + along[k] * t + out[k] * MIDDLE);
            mesh.fill(&polygon(&circle(center, 2.6)), RED);
        }
    }
    frame(mesh, grow(inside, 2.0 * MIDDLE - 7.0), 1.2);
    frame(mesh, grow(inside, 2.0 * MIDDLE - 3.0), 4.0);
    for center in corners(grow(inside, MIDDLE)) {
        let disc = polygon(&circle(center, 27.0));
        mesh.fill(&disc, LAND);
        mesh.stroke(&disc, 3.5, INK);
        mesh.stroke(&polygon(&circle(center, 22.5)), 1.0, INK);
        for i in 0..8 {
            // Four large petals over four small ones.
            let large = i >= 4;
            let a = (i % 4) as f32 * TAU / 4.0 + if large { 0.0 } else { TAU / 8.0 };
            let (reach, color) = if large { (20.0, RED) } else { (18.0, PAGE) };
            let petal: Vec<Point> = (0..40)
                .map(|k| {
                    let u = k as f32 / 40.0 * TAU;
                    let along = reach * (0.5 - 0.5 * u.cos());
                    let across = 6.0 * u.sin() * (along / reach).sqrt();
                    [
                        center[0] + a.cos() * along - a.sin() * across,
                        center[1] + a.sin() * along + a.cos() * across,
                    ]
                })
                .collect();
            mesh.fill(&polygon(&petal), color);
            mesh.stroke(&polygon(&petal), 1.4, INK);
        }
        let heart = polygon(&circle(center, 4.5));
        mesh.fill(&heart, LAND);
        mesh.stroke(&heart, 1.6, INK);
    }
}

/// Draws a compass rose, `size` across.
pub fn draw_compass(mesh: &mut Mesh, center: Point, size: f32) {
    // Clockwise from north.
    let at = |turn: f32, radius: f32| -> Point {
        let a = turn * TAU;
        [
            center[0] + a.sin() * radius * size,
            center[1] - a.cos() * radius * size,
        ]
    };
    let ring = |mesh: &mut Mesh, radius: f32, width: f32| {
        mesh.stroke(&polygon(&circle(center, radius * size)), width * size, INK);
    };
    mesh.fill(&polygon(&circle(center, 0.3 * size)), LAND);
    ring(mesh, 0.3, 0.010);
    ring(mesh, 0.265, 0.004);
    for i in 0..64 {
        let t = i as f32 / 64.0;
        let long = if i % 2 == 0 { 0.265 } else { 0.282 };
        mesh.stroke(&open_path(&[at(t, long), at(t, 0.3)]), 0.004 * size, INK);
    }
    ring(mesh, 0.19, 0.004);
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
        mesh.stroke(&polygon(&outline), 0.006 * size, INK);
        mesh.stroke(&open_path(&[center, tip]), 0.004 * size, INK);
    };
    for i in 0..4 {
        star((i as f32 + 0.5) / 4.0, 0.245, 0.09, 1.0 / 16.0, RED);
    }
    for i in 0..4 {
        star(i as f32 / 4.0, 0.38, 0.075, 1.0 / 8.0, INK);
    }
    let hub = polygon(&circle(center, 0.022 * size));
    mesh.fill(&hub, LAND);
    mesh.stroke(&hub, 0.007 * size, INK);
    let [x, y] = at(0.0, 0.395);
    for glyph in label::layout("N", &[[x - 1.0, y], [x + 1.0, y]], 0.14 * size, 0.0) {
        let path = glyph_path(&label::outline(&glyph));
        mesh.stroke(&path, 0.025 * size, LAND);
        mesh.fill(&path, INK);
    }
}

/// Draws the scroll behind a title. `size` is that of its letters.
pub fn draw_panel(mesh: &mut Mesh, panel: Area, size: f32) {
    let [min, max] = panel;
    let line = 0.045 * size;
    let outline = polygon(&corners(panel));
    mesh.fill(&outline, LAND);
    mesh.stroke(&outline, line, INK);
    for y in [min[1] + 0.14 * size, max[1] - 0.14 * size] {
        mesh.stroke(&open_path(&[[min[0], y], [max[0], y]]), 0.018 * size, INK);
    }
    // Rolled up at both ends.
    let (half, over) = (0.16 * size, 0.2 * size);
    for (x, sign) in [(min[0], -1.0), (max[0], 1.0)] {
        let x = x + sign * half;
        let (top, bottom) = (min[1] - over, max[1] + over);
        // Around the top, then around the bottom.
        let roll: Vec<Point> = (0..50)
            .map(|k| {
                let (y, part) = if k < 25 {
                    (top, 0.5 + k as f32 / 48.0)
                } else {
                    (bottom, (k - 25) as f32 / 48.0)
                };
                let a = TAU * part;
                [x + half * a.cos(), y + half * 0.7 * a.sin()]
            })
            .collect();
        let roll = polygon(&roll);
        mesh.fill(&roll, CURL);
        mesh.stroke(&roll, line, INK);
        // The spiral seen at the top, and shading down the side.
        let spiral: Vec<Point> = (0..=60)
            .map(|k| {
                let t = k as f32 / 60.0;
                let (a, r) = (t * TAU * 1.75, half * (1.0 - 0.8 * t));
                [x - sign * r * a.cos(), top + 0.7 * r * a.sin()]
            })
            .collect();
        mesh.stroke(&open_path(&spiral), 0.022 * size, INK);
        for (k, shade) in [0.45, 0.7].into_iter().enumerate() {
            let x = x + half * shade;
            let inset = size * (0.25 + 0.12 * k as f32);
            let shading = open_path(&[[x, top + inset], [x, bottom - inset * 0.4]]);
            mesh.stroke(&shading, 0.016 * size, INK);
        }
    }
}
