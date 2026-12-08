//! Pictures that fill areas: trees, mountains and hills.
//!
//! Each stands on the origin, with x to the right and y downwards. Trees and
//! mountains are about one unit high.

use crate::mesh::{Color, INK, LAND, Mesh, polygon, tree};
use map_core::Point;
use map_core::document::Kind;
use map_core::geometry::{Symbol, noise, ribbon, smooth, wobble_small};
use std::ops::Range;

/// How thick the lines of icons are, compared with those on the map.
const ICON_WEIGHT: f32 = 2.0;
const SHADE: Color = [211, 190, 150, 255];

const MOUNTAINS: [Mountain; 3] = [
    Mountain {
        left: &[
            [-0.58, 0.0],
            [-0.43, -0.22],
            [-0.34, -0.31],
            [-0.19, -0.65],
            [-0.11, -0.77],
        ],
        peak: [0.0, -1.0],
        ridge: &[
            [0.04, -0.82],
            [-0.04, -0.62],
            [0.07, -0.4],
            [0.0, -0.2],
            [0.06, 0.0],
        ],
        right: &[
            [0.09, -0.83],
            [0.2, -0.62],
            [0.28, -0.52],
            [0.41, -0.24],
            [0.58, 0.0],
        ],
    },
    Mountain {
        left: &[
            [-0.62, 0.0],
            [-0.46, -0.3],
            [-0.31, -0.6],
            [-0.23, -0.7],
            [-0.13, -0.55],
            [-0.03, -0.68],
        ],
        peak: [0.1, -0.94],
        ridge: &[
            [0.12, -0.74],
            [0.04, -0.54],
            [0.15, -0.34],
            [0.08, -0.16],
            [0.14, 0.0],
        ],
        right: &[[0.2, -0.72], [0.32, -0.48], [0.43, -0.2], [0.6, 0.0]],
    },
    Mountain {
        left: &[
            [-0.64, 0.0],
            [-0.5, -0.19],
            [-0.36, -0.43],
            [-0.26, -0.49],
            [-0.14, -0.71],
        ],
        peak: [-0.03, -0.82],
        ridge: &[[-0.04, -0.64], [0.04, -0.46], [-0.05, -0.26], [0.03, 0.0]],
        right: &[
            [0.08, -0.77],
            [0.16, -0.62],
            [0.3, -0.47],
            [0.4, -0.27],
            [0.5, -0.19],
            [0.66, 0.0],
        ],
    },
];

struct Mountain {
    /// The left slope, upwards.
    left: &'static [Point],
    peak: Point,
    /// The edge between the light and dark sides, downwards.
    ridge: &'static [Point],
    /// The right slope, downwards.
    right: &'static [Point],
}

const HILLS: [&[Point]; 2] = [
    &[
        [-0.56, 0.0],
        [-0.4, -0.24],
        [-0.14, -0.4],
        [0.12, -0.39],
        [0.38, -0.22],
        [0.56, 0.0],
    ],
    &[
        [-0.58, 0.0],
        [-0.46, -0.16],
        [-0.26, -0.25],
        [-0.04, -0.28],
        [0.14, -0.36],
        [0.34, -0.3],
        [0.58, 0.0],
    ],
];

/// Every picture in one mesh, and which of its indices belong to each.
pub fn pictures() -> (Mesh, Vec<Range<u32>>) {
    let mut all = Mesh::default();
    let mut ranges = Vec::new();
    let mountains = MOUNTAINS.iter().map(|shape| mountain(shape, 1.0));
    let hills = HILLS.iter().map(|line| hill(line, 1.0));
    for mesh in std::iter::once(tree()).chain(mountains).chain(hills) {
        let start = all.indices.len() as u32;
        let base = all.vertices.len() as u32;
        all.vertices.extend(mesh.vertices);
        all.indices.extend(mesh.indices.iter().map(|i| base + i));
        ranges.push(start..all.indices.len() as u32);
    }
    (all, ranges)
}

/// A mountain with lines that are visible when it is small.
pub fn mountain_icon(index: usize) -> Mesh {
    mountain(&MOUNTAINS[index], ICON_WEIGHT)
}

/// A hill with lines that are visible when it is small.
pub fn hill_icon(index: usize) -> Mesh {
    hill(HILLS[index], ICON_WEIGHT)
}

/// Which of the pictures a symbol is, and its width if it is mirrored.
pub fn picture(kind: Kind, symbol: &Symbol) -> (usize, Point) {
    let variant = symbol.variant as usize;
    let size = symbol.size;
    match kind {
        Kind::Mountains => (1 + variant % MOUNTAINS.len(), [size; 2]),
        Kind::Hills => (1 + MOUNTAINS.len() + variant % HILLS.len(), [size; 2]),
        _ => (0, [if symbol.mirrored { -size } else { size }, size]),
    }
}

/// Half the width and the height of what a picture hides, for a size of 1.
pub fn extent(kind: Kind) -> Point {
    match kind {
        Kind::Mountains => [0.4, 0.82],
        Kind::Hills => [0.45, 0.36],
        _ => [0.36, 0.95],
    }
}

/// An ink line of varying width.
fn ink(mesh: &mut Mesh, line: &[Point], width: f32, seed: u64) {
    let widths: Vec<f32> = noise(line, 0.2, [0.0; 2], seed)
        .into_iter()
        .map(|n| width * (1.0 + 0.35 * n))
        .collect();
    mesh.triangles(&ribbon(line, &widths, false), INK);
}

/// A stroke that is thick at first and ends in a point.
fn hatch(mesh: &mut Mesh, from: Point, to: Point, weight: f32) {
    let middle = [(from[0] + to[0]) / 2.0 + 0.012, (from[1] + to[1]) / 2.0];
    let line = smooth(&[from, middle, to], false, 0.03);
    let last = (line.len() - 1).max(1) as f32;
    let widths: Vec<f32> = (0..line.len())
        .map(|i| 0.022 * weight * (1.0 - i as f32 / last).sqrt())
        .collect();
    mesh.triangles(&ribbon(&line, &widths, false), INK);
}

/// The point on a line with a height of `y`, if it has one.
fn at_height(line: &[Point], y: f32) -> Option<Point> {
    line.windows(2).find_map(|w| {
        let (a, b) = (w[0], w[1]);
        let inside = (a[1]..=b[1]).contains(&y) || (b[1]..=a[1]).contains(&y);
        let t = (y - a[1]) / (b[1] - a[1]);
        (inside && t.is_finite()).then(|| [a[0] + (b[0] - a[0]) * t, y])
    })
}

fn mountain(shape: &Mountain, weight: f32) -> Mesh {
    let uneven = |points: &[Point]| wobble_small(points, false, 0.05, 0.014);
    let peak = std::slice::from_ref(&shape.peak);
    let outline = uneven(&[shape.left, peak, shape.right].concat());
    let ridge = uneven(&[peak, shape.ridge].concat());
    let slope = [peak, shape.right].concat();

    let mut mesh = Mesh::default();
    mesh.fill(&polygon(&outline), LAND);
    // The ridge and the shade fade out before the bottom.
    let visible = ridge.len() * 3 / 4;
    let mut dark: Vec<Point> = ridge[..visible].to_vec();
    let (from, to) = (dark[visible - 1], shape.right[shape.right.len() - 1]);
    for k in 1..8 {
        let t = k as f32 / 8.0;
        let y = if k % 2 == 0 { -0.13 } else { -0.02 } * (1.0 - t);
        dark.push([
            from[0] + (to[0] - from[0]) * t,
            from[1] + (to[1] - from[1]) * t + y,
        ]);
    }
    let slope_down = outline.iter().skip_while(|p| p[0] < shape.peak[0] + 0.02);
    let slope_down: Vec<Point> = slope_down.copied().collect();
    dark.extend(slope_down.iter().rev());
    mesh.fill(&polygon(&dark), SHADE);
    // Strokes on the dark side, along the slope.
    for k in 1..6 {
        let y = shape.peak[1] * (1.0 - k as f32 / 6.5);
        let (Some(slope), Some(ridge)) = (at_height(&slope, y), at_height(&ridge, y)) else {
            continue;
        };
        let start = [slope[0] + (ridge[0] - slope[0]) * 0.22, y + 0.02];
        let long = (slope[0] - ridge[0]) * 0.6;
        hatch(
            &mut mesh,
            start,
            [start[0] - long * 0.45, (y + long).min(-0.02)],
            weight,
        );
    }
    ink(&mut mesh, &ridge[..visible], 0.02 * weight, 5);
    ink(&mut mesh, &outline, 0.037 * weight, 7);
    mesh
}

fn hill(points: &[Point], weight: f32) -> Mesh {
    let line = smooth(points, false, 0.02);
    let mut mesh = Mesh::default();
    mesh.fill(&polygon(&line), LAND);
    for k in 0..4 {
        let index = line.len() * (62 + k * 8) / 100;
        let from = line[index];
        let long = 0.15 - 0.02 * k as f32;
        let end = [
            from[0] - 0.03 + 0.02 * k as f32,
            (from[1] + 0.03 + long).min(-0.01),
        ];
        if from[1] + 0.06 < end[1] {
            hatch(&mut mesh, [from[0] - 0.02, from[1] + 0.04], end, weight);
        }
    }
    ink(&mut mesh, &line, 0.042 * weight, 9);
    mesh
}
