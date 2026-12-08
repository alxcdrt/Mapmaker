//! Line shaping: smoothing, hand-drawn wobble, ribbons and symbol scatter.

use crate::Point;

fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}

pub fn distance(a: Point, b: Point) -> f32 {
    let d = sub(a, b);
    d[0].hypot(d[1])
}

fn lerp(a: Point, b: Point, t: f32) -> Point {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

/// Mixes a seed and a grid cell into random-looking bits (SplitMix64). Saved
/// maps rely on the result, so it must never change.
fn hash(seed: u64, x: i32, y: i32) -> u64 {
    let mix = |mut z: u64| {
        z = z.wrapping_add(0x9e37_79b9_7f4a_7c15);
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    };
    mix(mix(seed) ^ ((x as u32 as u64) << 32 | y as u32 as u64))
}

/// The `n`th number in `0.0..1.0` from the bits of a hash, for `n` up to 3.
fn unit(hash: u64, n: u32) -> f32 {
    (hash >> (n * 16) & 0xffff) as f32 / 65536.0
}

const SUBDIVISIONS: usize = 32;

/// A smooth curve through `points`, with `SUBDIVISIONS` samples for each
/// segment and then its end. Points close together do not cause loops
/// (centripetal Catmull-Rom).
fn curve(points: &[Point], closed: bool) -> Vec<Point> {
    let n = points.len() as isize;
    let at = |i: isize| -> Point {
        if closed {
            points[i.rem_euclid(n) as usize]
        } else if i < 0 {
            std::array::from_fn(|k| 2.0 * points[0][k] - points[1][k])
        } else if i >= n {
            let last = n as usize - 1;
            std::array::from_fn(|k| 2.0 * points[last][k] - points[last - 1][k])
        } else {
            points[i as usize]
        }
    };
    let mut dense = Vec::new();
    for i in 0..if closed { n } else { n - 1 } {
        let (a, b, c, d) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        let knot = |p, q| distance(p, q).sqrt().max(1e-3);
        let (t0, t1, t2) = (knot(a, b), knot(b, c), knot(c, d));
        let start: Point = std::array::from_fn(|k| {
            t1 * ((b[k] - a[k]) / t0 - (c[k] - a[k]) / (t0 + t1) + (c[k] - b[k]) / t1)
        });
        let end: Point = std::array::from_fn(|k| {
            t1 * ((c[k] - b[k]) / t1 - (d[k] - b[k]) / (t1 + t2) + (d[k] - c[k]) / t2)
        });
        for j in 0..SUBDIVISIONS {
            let t = j as f32 / SUBDIVISIONS as f32;
            let (t2, t3) = (t * t, t * t * t);
            dense.push(std::array::from_fn(|k| {
                b[k] * (2.0 * t3 - 3.0 * t2 + 1.0)
                    + start[k] * (t3 - 2.0 * t2 + t)
                    + c[k] * (3.0 * t2 - 2.0 * t3)
                    + end[k] * (t3 - t2)
            }));
        }
    }
    dense.push(if closed {
        points[0]
    } else {
        points[points.len() - 1]
    });
    dense
}

/// Passes a smooth curve through at least two `points` and samples it about
/// every `step` units. Closed curves do not repeat their first point.
pub fn smooth(points: &[Point], closed: bool, step: f32) -> Vec<Point> {
    let line = Polyline::new(curve(points, closed));
    let count = (line.length() / step).round().max(3.0) as usize;
    let last = if closed { count - 1 } else { count };
    (0..=last)
        .map(|i| line.at(line.length() * i as f32 / count as f32))
        .collect()
}

/// Which segment of the smooth curve through `points` is nearest to `p`.
pub fn nearest_segment(points: &[Point], closed: bool, p: Point) -> usize {
    let curve = curve(points, closed);
    let nearest = (0..curve.len() - 1)
        .min_by(|&a, &b| {
            let gap = |i: usize| distance_to_segment(curve[i], curve[i + 1], p);
            gap(a).total_cmp(&gap(b))
        })
        .unwrap_or(0);
    nearest / SUBDIVISIONS
}

fn distance_to_segment(a: Point, b: Point, p: Point) -> f32 {
    let (d, e) = (sub(b, a), sub(p, a));
    let t = (d[0] * e[0] + d[1] * e[1]) / (d[0] * d[0] + d[1] * d[1]).max(1e-9);
    distance(p, lerp(a, b, t.clamp(0.0, 1.0)))
}

pub fn distance_to_line(line: &[Point], closed: bool, p: Point) -> f32 {
    let n = line.len();
    (0..if closed { n } else { n - 1 })
        .map(|i| distance_to_segment(line[i], line[(i + 1) % n], p))
        .fold(f32::MAX, f32::min)
}

/// Keeps only the points needed to stay within `tolerance` of a drawn line
/// (Ramer-Douglas-Peucker). Closed lines are joined where they end.
pub fn simplify(points: &[Point], closed: bool, tolerance: f32) -> Vec<Point> {
    fn add(points: &[Point], tolerance: f32, kept: &mut Vec<Point>) {
        let (first, last) = (points[0], points[points.len() - 1]);
        let farthest = (1..points.len() - 1)
            .map(|i| (i, distance_to_segment(first, last, points[i])))
            .max_by(|a, b| a.1.total_cmp(&b.1));
        match farthest {
            Some((i, gap)) if gap > tolerance => {
                add(&points[..=i], tolerance, kept);
                add(&points[i..], tolerance, kept);
            }
            _ => kept.push(last),
        }
    }
    if points.len() < 2 {
        return points.to_vec();
    }
    let mut kept = vec![points[0]];
    if closed {
        let mut outline = points.to_vec();
        outline.push(points[0]);
        // Start from the farthest point, as the ends are in the same place.
        let middle = (0..points.len())
            .max_by(|&a, &b| {
                distance(points[0], points[a]).total_cmp(&distance(points[0], points[b]))
            })
            .unwrap_or(0)
            .max(1);
        add(&outline[..=middle], tolerance, &mut kept);
        add(&outline[middle..], tolerance, &mut kept);
        kept.pop();
        if kept.len() > 3 && distance(kept[0], kept[kept.len() - 1]) < tolerance * 4.0 {
            kept.pop();
        }
    } else {
        add(points, tolerance, &mut kept);
    }
    kept
}

/// A line that can be looked up by distance from its start.
pub struct Polyline {
    points: Vec<Point>,
    distances: Vec<f32>,
}

impl Polyline {
    pub fn new(points: Vec<Point>) -> Self {
        let mut total = 0.0;
        let distances = (0..points.len())
            .map(|i| {
                if i > 0 {
                    total += distance(points[i - 1], points[i]);
                }
                total
            })
            .collect();
        Self { points, distances }
    }

    pub fn length(&self) -> f32 {
        self.distances.last().copied().unwrap_or(0.0)
    }

    pub fn at(&self, s: f32) -> Point {
        let i = self
            .distances
            .partition_point(|&d| d < s)
            .clamp(1, self.points.len() - 1);
        let (start, end) = (self.distances[i - 1], self.distances[i]);
        let t = if end > start {
            ((s - start) / (end - start)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        lerp(self.points[i - 1], self.points[i], t)
    }
}

/// Unit normals, each averaged over the neighbouring points.
fn normals(points: &[Point], closed: bool) -> Vec<Point> {
    let n = points.len();
    (0..n)
        .map(|i| {
            let (before, after) = if closed {
                ((i + n - 1) % n, (i + 1) % n)
            } else {
                (i.saturating_sub(1), (i + 1).min(n - 1))
            };
            let d = sub(points[after], points[before]);
            let len = d[0].hypot(d[1]).max(1e-6);
            [-d[1] / len, d[0] / len]
        })
        .collect()
}

/// Smooth seeded noise in `-1.0..1.0` over the map.
fn noise_at(p: Point, seed: u64) -> f32 {
    let cell = p.map(|v| v.floor() as i32);
    let t: Point = std::array::from_fn(|k| {
        let t = p[k] - p[k].floor();
        t * t * (3.0 - 2.0 * t)
    });
    let value = |x, y| unit(hash(seed, cell[0] + x, cell[1] + y), 0) * 2.0 - 1.0;
    let top = value(0, 0) + (value(1, 0) - value(0, 0)) * t[0];
    let bottom = value(0, 1) + (value(1, 1) - value(0, 1)) * t[0];
    top + (bottom - top) * t[1]
}

/// Smooth seeded noise in `-1.0..1.0` at each point, depending only on the
/// point's position relative to `anchor`.
pub fn noise(points: &[Point], wavelength: f32, anchor: Point, seed: u64) -> Vec<f32> {
    points
        .iter()
        .map(|&p| noise_at(sub(p, anchor).map(|v| v / wavelength), seed))
        .collect()
}

/// Makes a line look drawn by hand. The irregularities depend only on position
/// relative to `anchor`, so editing the line elsewhere does not affect them.
pub fn wobble(
    points: &[Point],
    closed: bool,
    strength: f32,
    anchor: Point,
    seed: u64,
) -> Vec<Point> {
    let layers = [(90.0, 9.0), (34.0, 5.0), (12.0, 1.8), (5.0, 0.5)];
    let mut offsets = vec![0.0; points.len()];
    for (k, (wavelength, height)) in layers.into_iter().enumerate() {
        let layer = noise(points, wavelength, anchor, seed.wrapping_add(k as u64));
        for (offset, value) in offsets.iter_mut().zip(layer) {
            *offset += value * height * strength;
        }
    }
    let normals = normals(points, closed);
    (0..points.len())
        .map(|i| {
            [
                points[i][0] + normals[i][0] * offsets[i],
                points[i][1] + normals[i][1] * offsets[i],
            ]
        })
        .collect()
}

/// Makes the straight lines of a small drawing slightly irregular, adding points
/// about every `step`. The result stays within `strength` of the original.
pub fn wobble_small(points: &[Point], closed: bool, step: f32, strength: f32) -> Vec<Point> {
    let n = points.len();
    let mut result = Vec::new();
    let mut add = |p: Point| {
        let q = p.map(|v| v / (step * 2.0));
        let shift: Point = std::array::from_fn(|k| noise_at(q, 71 + k as u64) * strength * 0.7);
        result.push([p[0] + shift[0], p[1] + shift[1]]);
    };
    for i in 0..if closed { n } else { n - 1 } {
        let (a, b) = (points[i], points[(i + 1) % n]);
        let count = (distance(a, b) / step).ceil().max(1.0) as usize;
        (0..count).for_each(|k| add(lerp(a, b, k as f32 / count as f32)));
    }
    if !closed {
        add(points[n - 1]);
    }
    result
}

/// Widths for a river of `count` points a unit apart, from source to mouth.
pub fn river_widths(count: usize) -> Vec<f32> {
    const SOURCE: f32 = 2.0;
    let mouth = (SOURCE + count as f32 * 0.014).clamp(3.0, 16.0);
    let last = count.saturating_sub(1).max(1) as f32;
    (0..count)
        .map(|i| SOURCE + (mouth - SOURCE) * (i as f32 / last).powf(0.8))
        .collect()
}

/// Triangles covering a line whose width changes along its length.
pub fn ribbon(points: &[Point], widths: &[f32], closed: bool) -> Vec<[Point; 3]> {
    let n = points.len();
    let normals = normals(points, closed);
    let side = |i: usize, sign: f32| {
        let w = widths[i] * 0.5 * sign;
        [
            points[i][0] + normals[i][0] * w,
            points[i][1] + normals[i][1] * w,
        ]
    };
    let mut triangles = Vec::new();
    for i in 0..if closed { n } else { n.saturating_sub(1) } {
        let j = (i + 1) % n;
        let (a, b, c, d) = (side(i, 1.0), side(i, -1.0), side(j, 1.0), side(j, -1.0));
        triangles.extend([[a, b, c], [c, b, d]]);
    }
    triangles
}

/// Where two segments cross, if they do.
fn segments_cross(a: [Point; 2], b: [Point; 2]) -> Option<Point> {
    let cross = |u: Point, v: Point| u[0] * v[1] - u[1] * v[0];
    let (u, v, w) = (sub(a[1], a[0]), sub(b[1], b[0]), sub(b[0], a[0]));
    let d = cross(u, v);
    if d == 0.0 {
        return None;
    }
    let (s, t) = (cross(w, v) / d, cross(w, u) / d);
    // Each segment has its start but not its end, so that none count twice.
    ((0.0..1.0).contains(&s) && (0.0..1.0).contains(&t)).then(|| lerp(a[0], a[1], s))
}

/// Where a line crosses another: the place, and the index in each line of the
/// segment there. In order along the first line.
pub fn crossings(a: &[Point], b: &[Point]) -> Vec<(Point, usize, usize)> {
    const CHUNK: usize = 32;
    // Pieces of the line with a box around each.
    let pieces = |line: &[Point]| -> Vec<(usize, usize, [Point; 2])> {
        let last = line.len().saturating_sub(1);
        (0..last)
            .step_by(CHUNK)
            .map(|start| {
                let end = (start + CHUNK).min(last);
                let points = &line[start..=end];
                let min = std::array::from_fn(|k| points.iter().fold(f32::MAX, |m, p| m.min(p[k])));
                let max = std::array::from_fn(|k| points.iter().fold(f32::MIN, |m, p| m.max(p[k])));
                (start, end, [min, max])
            })
            .collect()
    };
    let others = pieces(b);
    let mut found = Vec::new();
    for (start, end, [min, max]) in pieces(a) {
        for &(from, to, [low, high]) in &others {
            if (0..2).any(|k| min[k] > high[k] || low[k] > max[k]) {
                continue;
            }
            for i in start..end {
                for j in from..to {
                    if let Some(p) = segments_cross([a[i], a[i + 1]], [b[j], b[j + 1]]) {
                        found.push((p, i, j));
                    }
                }
            }
        }
    }
    found.sort_by_key(|&(_, i, _)| i);
    found
}

/// Where a road crosses a river.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bridge {
    pub center: Point,
    /// Unit direction of the road.
    pub direction: Point,
    /// Length from one end to the other.
    pub span: f32,
    /// Index in the road's line.
    pub index: usize,
}

/// The unit direction of a line near one of its points.
fn direction_at(line: &[Point], i: usize) -> Point {
    let (a, b) = (i.saturating_sub(5), (i + 6).min(line.len() - 1));
    let d = sub(line[b], line[a]);
    let length = d[0].hypot(d[1]).max(1e-6);
    d.map(|v| v / length)
}

/// The bridges needed for a road to cross a river, given the lines of both.
pub fn bridges(road: &[Point], river: &[Point]) -> Vec<Bridge> {
    /// Room on both banks together.
    const BANKS: f32 = 11.0;
    let widths = river_widths(river.len());
    let mut result: Vec<Bridge> = Vec::new();
    let mut last_crossing = [0.0; 2];
    for (center, i, j) in crossings(road, river) {
        let (along, flow) = (direction_at(road, i), direction_at(river, j));
        // Longer at an angle, but not endless where they are nearly parallel.
        let sine = (along[0] * flow[1] - along[1] * flow[0]).abs();
        let span = (widths[j] + BANKS) / sine.max(1.0 / 3.0);
        if let Some(bridge) = result.last_mut()
            && distance(last_crossing, center) < bridge.span.max(span)
        {
            // Close together: one bridge over both.
            let apart = distance(bridge.center, center);
            let start = bridge.center;
            bridge.center = lerp(start, center, 0.5);
            bridge.index = (bridge.index + i) / 2;
            if apart > 1.0 {
                bridge.direction = sub(center, start).map(|v| v / apart);
            }
            bridge.span = bridge.span.max(span) + apart;
        } else {
            result.push(Bridge {
                center,
                direction: along,
                span,
                index: i,
            });
        }
        last_crossing = center;
    }
    result
}

pub fn contains(polygon: &[Point], p: Point) -> bool {
    let mut inside = false;
    for i in 0..polygon.len() {
        let (a, b) = (polygon[i], polygon[(i + 1) % polygon.len()]);
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            inside = !inside;
        }
    }
    inside
}

pub fn area(polygon: &[Point]) -> f32 {
    let twice: f32 = (0..polygon.len())
        .map(|i| {
            let (a, b) = (polygon[i], polygon[(i + 1) % polygon.len()]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    twice.abs() / 2.0
}

/// One symbol placed on the map. `position` is the middle of its base.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Symbol {
    pub position: Point,
    pub size: f32,
    pub mirrored: bool,
    /// Random bits for choosing between pictures.
    pub variant: u32,
}

/// Fills an outline with symbols about `spacing` apart, sorted so that drawing
/// them in order puts lower symbols in front. Each symbol depends only on its
/// position relative to `anchor`, so reshaping the outline keeps the others.
pub fn scatter(outline: &[Point], spacing: f32, anchor: Point, seed: u64) -> Vec<Symbol> {
    let cell_of = |p: Point| sub(p, anchor).map(|v| (v / spacing).floor() as i32);
    let min = std::array::from_fn(|k| outline.iter().fold(f32::MAX, |m, p| m.min(p[k])));
    let max = std::array::from_fn(|k| outline.iter().fold(f32::MIN, |m, p| m.max(p[k])));
    let (first, last) = (cell_of(min), cell_of(max));
    let mut symbols = Vec::new();
    for y in first[1] - 1..=last[1] + 1 {
        for x in first[0] - 1..=last[0] + 1 {
            let bits = hash(seed, x, y);
            let jitter = |n| 0.5 + (unit(bits, n) - 0.5) * 0.8;
            // Shifting every other row hides the grid.
            let shift = if y.rem_euclid(2) == 0 { 0.0 } else { 0.5 };
            let position = [
                anchor[0] + (x as f32 + shift + jitter(0)) * spacing,
                anchor[1] + (y as f32 + jitter(1)) * spacing,
            ];
            if contains(outline, position) {
                symbols.push(Symbol {
                    position,
                    size: spacing * 1.3 * (0.85 + 0.3 * unit(bits, 2)),
                    mirrored: unit(bits, 3) < 0.5,
                    variant: (hash(seed.wrapping_add(1), x, y) >> 40) as u32,
                });
            }
        }
    }
    symbols.sort_by(|a, b| a.position[1].total_cmp(&b.position[1]));
    symbols
}

#[cfg(test)]
mod tests {
    use super::*;

    fn circle() -> Vec<Point> {
        let points: Vec<Point> = (0..12)
            .map(|i| {
                let a = i as f32 / 12.0 * std::f32::consts::TAU;
                [300.0 * a.cos(), 300.0 * a.sin()]
            })
            .collect();
        smooth(&points, true, 1.0)
    }

    const ORIGIN: Point = [0.0, 0.0];

    #[test]
    fn wobble_is_repeatable_and_seeded() {
        for closed in [true, false] {
            let line = circle();
            let wobbled = |seed| wobble(&line, closed, 1.0, ORIGIN, seed);
            assert_eq!(wobbled(7), wobbled(7));
            assert_ne!(wobbled(7), wobbled(8));
            assert_ne!(wobbled(7), line);
        }
    }

    #[test]
    fn closed_wobble_joins() {
        for seed in 0..20 {
            let line = wobble(&circle(), true, 1.0, ORIGIN, seed);
            let largest_step = line
                .windows(2)
                .map(|w| distance(w[0], w[1]))
                .fold(0.0, f32::max);
            assert!(distance(line[0], line[line.len() - 1]) <= largest_step * 1.1);
        }
    }

    #[test]
    fn reshaping_leaves_the_rest_of_a_line_alone() {
        let points: Vec<Point> = (0..12)
            .map(|i| {
                let a = i as f32 / 12.0 * std::f32::consts::TAU;
                [300.0 * a.cos(), 300.0 * a.sin()]
            })
            .collect();
        let mut moved = points.clone();
        moved[0] = [380.0, 40.0];
        let line = |points: &[Point]| wobble(&smooth(points, true, 1.0), true, 1.6, ORIGIN, 4);
        let (before, after) = (line(&points), line(&moved));
        // Points 0 to 2 away on each side shape the curve around the moved one.
        let far: Vec<_> = before.iter().filter(|p| p[0] < 100.0).collect();
        assert!(far.len() > 500);
        for p in far {
            let gap = distance_to_line(&after, true, *p);
            assert!(gap < 0.15, "moved by {gap}");
        }
    }

    #[test]
    fn moving_keeps_shape_and_symbols() {
        let shift = |p: &Point| [p[0] + 512.0, p[1] - 256.0];
        let (line, anchor) = (circle(), [10.0, 20.0]);
        let moved: Vec<Point> = line.iter().map(shift).collect();
        let close = |a: Point, b: Point| distance(a, b) < 0.05;

        let before = wobble(&line, true, 1.0, anchor, 3);
        let after = wobble(&moved, true, 1.0, shift(&anchor), 3);
        assert!(before.iter().zip(after).all(|(a, b)| close(shift(a), b)));

        let before = scatter(&line, 20.0, anchor, 3);
        let after = scatter(&moved, 20.0, shift(&anchor), 3);
        assert_eq!(before.len(), after.len());
        for (a, b) in before.iter().zip(after) {
            assert!(close(shift(&a.position), b.position) && a.size == b.size);
        }
    }

    #[test]
    fn rivers_widen_downstream() {
        let widths = river_widths(200);
        assert!(widths.windows(2).all(|w| w[1] >= w[0]));
        assert!(widths[199] > widths[0]);
    }

    #[test]
    fn scatter_is_repeatable_ordered_and_inside() {
        let outline = circle();
        let symbols = scatter(&outline, 20.0, ORIGIN, 5);
        assert!(!symbols.is_empty());
        assert_eq!(symbols, scatter(&outline, 20.0, ORIGIN, 5));
        assert!(
            symbols
                .windows(2)
                .all(|w| w[0].position[1] <= w[1].position[1])
        );
        assert!(symbols.iter().all(|s| contains(&outline, s.position)));
        assert_ne!(symbols, scatter(&outline, 20.0, ORIGIN, 6));
    }

    #[test]
    fn enlarging_an_outline_keeps_its_symbols() {
        let small = circle();
        let large: Vec<Point> = small
            .iter()
            .map(|p| if p[0] > 0.0 { [p[0] * 1.8, p[1]] } else { *p })
            .collect();
        let after = scatter(&large, 20.0, ORIGIN, 5);
        let before = scatter(&small, 20.0, ORIGIN, 5);
        assert!(after.len() > before.len());
        assert!(before.iter().all(|s| after.contains(s)));
    }

    #[test]
    fn density_is_constant() {
        for scale in [0.5, 1.0, 2.0] {
            let outline: Vec<Point> = circle().iter().map(|p| p.map(|v| v * scale)).collect();
            let expected = area(&outline) / (20.0 * 20.0);
            let count = scatter(&outline, 20.0, ORIGIN, 5).len() as f32;
            assert!(
                (count / expected - 1.0).abs() < 0.1,
                "{count} of {expected}"
            );
        }
    }

    #[test]
    fn drawn_lines_become_few_points() {
        let drawn: Vec<Point> = (0..400)
            .map(|i| {
                let a = i as f32 / 400.0 * std::f32::consts::TAU;
                [200.0 * a.cos(), 200.0 * a.sin()]
            })
            .collect();
        let points = simplify(&drawn, true, 3.0);
        assert!((8..=40).contains(&points.len()), "{}", points.len());
        let line = smooth(&points, true, 1.0);
        assert!(
            drawn
                .iter()
                .all(|p| distance_to_line(&line, true, *p) < 4.0)
        );
        assert_eq!(
            simplify(&[[0.0, 0.0], [5.0, 0.1], [10.0, 0.0]], false, 1.0).len(),
            2
        );
    }

    #[test]
    fn uneven_points_do_not_cause_loops() {
        let points = [[0.0, 0.0], [300.0, 0.0], [304.0, 4.0], [304.0, 300.0]];
        let line = smooth(&points, false, 1.0);
        assert!(line.iter().all(|p| p[0] < 315.0 && p[1] > -15.0));
    }

    fn straight(from: Point, to: Point) -> Vec<Point> {
        smooth(&[from, to], false, 1.0)
    }

    #[test]
    fn bridges_are_where_lines_cross() {
        let river = straight([0.0, 100.0], [400.0, 100.0]);
        let across = bridges(&straight([203.3, 0.0], [203.3, 200.0]), &river);
        assert_eq!(across.len(), 1);
        assert!(distance(across[0].center, [203.3, 100.0]) < 0.5);
        assert!(across[0].direction[1] > 0.99);
        let width = river_widths(river.len())[203];
        assert!(across[0].span > width + 6.0);

        // Longer at an angle, within a limit.
        let slanted = bridges(&straight([100.0, 0.0], [300.0, 200.0]), &river);
        assert!(slanted[0].span > across[0].span * 1.2);
        let shallow = bridges(&straight([0.0, 90.0], [400.0, 110.0]), &river);
        assert_eq!(shallow.len(), 1);
        assert!(shallow[0].span < across[0].span * 3.1);

        // None where they do not meet.
        assert!(bridges(&straight([0.0, 0.0], [400.0, 90.0]), &river).is_empty());
    }

    #[test]
    fn repeated_crossings_have_their_own_bridges() {
        let river = straight([0.0, 100.0], [400.0, 100.0]);
        let road = smooth(
            &[[50.0, 0.0], [100.0, 200.0], [200.0, 0.0], [300.0, 200.0]],
            false,
            1.0,
        );
        assert_eq!(bridges(&road, &river).len(), 3);
        // Unless they are close.
        let road = [[200.0, 80.0], [202.0, 104.0], [206.0, 96.0], [208.0, 120.0]];
        let road = smooth(&road, false, 1.0);
        assert_eq!(crossings(&road, &river).len(), 3);
        assert_eq!(bridges(&road, &river).len(), 1);
    }
}
