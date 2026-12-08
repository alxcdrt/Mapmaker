//! Names drawn along curves, as vector outlines.

use crate::Point;
use crate::geometry::{Polyline, distance, smooth};
use rustybuzz::{Face, GlyphBuffer, UnicodeBuffer};
use std::sync::LazyLock;
use ttf_parser::{GlyphId, OutlineBuilder};

/// IM Fell English Italic, under the license in `assets/OFL.txt`.
static FACE: LazyLock<Face<'static>> = LazyLock::new(|| {
    let font = include_bytes!("../assets/IMFeENit28P.ttf");
    Face::from_slice(font, 0).expect("the bundled font is valid")
});

/// How far letters reach above and below the baseline, for a size of 1.
const ABOVE: f32 = 0.72;
const BELOW: f32 = 0.24;

/// A letter placed on the map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedGlyph {
    pub glyph: u16,
    /// Left end of the letter's baseline.
    pub origin: Point,
    /// Unit direction of the letter's baseline.
    pub direction: Point,
    /// Distance along the baseline to the next letter, without extra space.
    pub advance: f32,
    /// Height of the font.
    pub size: f32,
}

impl PlacedGlyph {
    /// The corners of the letter's box, in order around it.
    pub fn corners(&self) -> [Point; 4] {
        let (d, size) = (self.direction, self.size);
        let at = |along: f32, up: f32| {
            [
                self.origin[0] + d[0] * along + d[1] * up,
                self.origin[1] + d[1] * along - d[0] * up,
            ]
        };
        let (bottom, top) = (-BELOW * size, ABOVE * size);
        [
            at(0.0, bottom),
            at(self.advance, bottom),
            at(self.advance, top),
            at(0.0, top),
        ]
    }

    /// Whether `p` is on the letter or within `reach` of it.
    pub fn contains(&self, p: Point, reach: f32) -> bool {
        let d = [p[0] - self.origin[0], p[1] - self.origin[1]];
        let along = d[0] * self.direction[0] + d[1] * self.direction[1];
        let up = d[0] * self.direction[1] - d[1] * self.direction[0];
        (-reach..=self.advance + reach).contains(&along)
            && (-BELOW * self.size - reach..=ABOVE * self.size + reach).contains(&up)
    }
}

/// Part of a letter's outline, in map units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Segment {
    Move(Point),
    Line(Point),
    Quadratic(Point, Point),
    Cubic(Point, Point, Point),
    Close,
}

fn shape(text: &str) -> GlyphBuffer {
    let mut buffer = UnicodeBuffer::new();
    buffer.push_str(text);
    buffer.guess_segment_properties();
    rustybuzz::shape(&FACE, &[], buffer)
}

fn font_scale(size: f32) -> f32 {
    size / FACE.units_per_em() as f32
}

/// Places `text` in a straight line from the left end of its baseline.
pub fn layout_straight(text: &str, start: Point, size: f32) -> Vec<PlacedGlyph> {
    let shaped = shape(text);
    let units: i32 = shaped.glyph_positions().iter().map(|p| p.x_advance).sum();
    // The text exactly fills the path, so it starts at its start.
    let width = (units as f32 * font_scale(size)).max(1e-3);
    place(shaped, &[start, [start[0] + width, start[1]]], size, 0.0)
}

/// Places `text` in the middle of a smooth curve through `path`, continuing
/// straight past its ends if needed. `size` is the height of the font and
/// `tracking` the extra space between letters.
pub fn layout(text: &str, path: &[Point], size: f32, tracking: f32) -> Vec<PlacedGlyph> {
    place(shape(text), path, size, tracking)
}

fn place(shaped: GlyphBuffer, path: &[Point], size: f32, tracking: f32) -> Vec<PlacedGlyph> {
    let scale = font_scale(size);
    let advances: Vec<f32> = shaped
        .glyph_positions()
        .iter()
        .map(|p| p.x_advance as f32 * scale)
        .collect();
    let line = Polyline::new(smooth(path, false, 1.0));
    let gaps = tracking * advances.len().saturating_sub(1) as f32;
    let total = advances.iter().sum::<f32>() + gaps;

    // The direction at each end, over enough of the line to be steady.
    let length = line.length();
    let steady = (size * 0.5).min(length);
    let (first, last) = (line.at(0.0), line.at(length));
    let into = unit(first, line.at(steady));
    let out = unit(line.at(length - steady), last);
    let at = |s: f32| {
        let (end, direction, beyond) = if s < 0.0 {
            (first, into, s)
        } else if s > length {
            (last, out, s - length)
        } else {
            return line.at(s);
        };
        [
            end[0] + direction[0] * beyond,
            end[1] + direction[1] * beyond,
        ]
    };

    let mut start = (length - total) / 2.0;
    let mut glyphs = Vec::new();
    for ((info, position), advance) in shaped
        .glyph_infos()
        .iter()
        .zip(shaped.glyph_positions())
        .zip(advances)
    {
        let (middle, half) = (start + advance / 2.0, (advance / 2.0).max(size * 0.2));
        let direction = unit(at(middle - half), at(middle + half));
        let along = position.x_offset as f32 * scale - advance / 2.0;
        let up = position.y_offset as f32 * scale;
        let center = at(middle);
        glyphs.push(PlacedGlyph {
            glyph: info.glyph_id as u16,
            origin: [
                center[0] + direction[0] * along + direction[1] * up,
                center[1] + direction[1] * along - direction[0] * up,
            ],
            direction,
            advance,
            size,
        });
        start += advance + tracking;
    }
    glyphs
}

/// The unit direction from one point to another.
fn unit(from: Point, to: Point) -> Point {
    let length = distance(from, to);
    if length < 1e-4 {
        return [1.0, 0.0];
    }
    [(to[0] - from[0]) / length, (to[1] - from[1]) / length]
}

/// The outline of a placed letter.
pub fn outline(glyph: &PlacedGlyph) -> Vec<Segment> {
    struct Builder<'a> {
        glyph: &'a PlacedGlyph,
        scale: f32,
        segments: Vec<Segment>,
    }
    impl Builder<'_> {
        fn map(&self, x: f32, y: f32) -> Point {
            let PlacedGlyph {
                origin, direction, ..
            } = self.glyph;
            // Font outlines have y upwards.
            [
                origin[0] + (direction[0] * x + direction[1] * y) * self.scale,
                origin[1] + (direction[1] * x - direction[0] * y) * self.scale,
            ]
        }
    }
    impl OutlineBuilder for Builder<'_> {
        fn move_to(&mut self, x: f32, y: f32) {
            self.segments.push(Segment::Move(self.map(x, y)));
        }
        fn line_to(&mut self, x: f32, y: f32) {
            self.segments.push(Segment::Line(self.map(x, y)));
        }
        fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
            self.segments
                .push(Segment::Quadratic(self.map(x1, y1), self.map(x, y)));
        }
        fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
            let (a, b, c) = (self.map(x1, y1), self.map(x2, y2), self.map(x, y));
            self.segments.push(Segment::Cubic(a, b, c));
        }
        fn close(&mut self) {
            self.segments.push(Segment::Close);
        }
    }
    let mut builder = Builder {
        glyph,
        scale: font_scale(glyph.size),
        segments: Vec::new(),
    };
    FACE.outline_glyph(GlyphId(glyph.glyph), &mut builder);
    builder.segments
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arc() -> Vec<Point> {
        (0..=16)
            .map(|i| {
                let a = std::f32::consts::PI * (1.0 + i as f32 / 16.0);
                [400.0 * a.cos(), 400.0 * a.sin()]
            })
            .collect()
    }

    /// The middle of a letter, halfway up.
    fn middle(g: &PlacedGlyph, up: f32) -> Point {
        let (d, half) = (g.direction, g.advance / 2.0);
        [
            g.origin[0] + d[0] * half + d[1] * up,
            g.origin[1] + d[1] * half - d[0] * up,
        ]
    }

    #[test]
    fn straight_labels_are_level_and_even() {
        let glyphs = layout("nnnnnn", &[[0.0, 0.0], [500.0, 0.0]], 40.0, 5.0);
        assert_eq!(glyphs.len(), 6);
        let step = distance(glyphs[0].origin, glyphs[1].origin);
        for pair in glyphs.windows(2) {
            assert!((distance(pair[0].origin, pair[1].origin) - step).abs() < 0.01);
        }
        assert!(
            glyphs
                .iter()
                .all(|g| g.direction[1].abs() < 1e-4 && g.origin[1].abs() < 1e-3)
        );
    }

    #[test]
    fn curved_labels_follow_the_curve_evenly() {
        let glyphs = layout("nnnnnnnnnnnn", &arc(), 60.0, 10.0);
        let steps: Vec<f32> = glyphs
            .windows(2)
            .map(|w| distance(w[0].origin, w[1].origin))
            .collect();
        assert!(steps.iter().all(|s| (s - steps[0]).abs() < steps[0] * 0.02));
        // The text rises on the left of the arch and falls on the right.
        assert!(glyphs[0].direction[1] < -0.5 && glyphs[11].direction[1] > 0.5);
        for glyph in &glyphs {
            let middle = middle(glyph, 0.0);
            let radius = distance(middle, [0.0, 0.0]);
            assert!((radius - 400.0).abs() < 2.0);
            let along = (middle[0] * glyph.direction[0] + middle[1] * glyph.direction[1]) / radius;
            assert!(
                along.abs() < 0.02,
                "letters are perpendicular to the radius"
            );
        }
    }

    #[test]
    fn long_labels_continue_straight() {
        // A path rising to the right, much shorter than the text.
        let path = [[100.0, 100.0], [140.0, 60.0]];
        let glyphs = layout("nnnnnnnnnnnnnnnnnnnnnnnnn", &path, 40.0, 0.0);
        assert_eq!(glyphs.len(), 25);
        let step = distance(glyphs[0].origin, glyphs[1].origin);
        for pair in glyphs.windows(2) {
            assert!((distance(pair[0].origin, pair[1].origin) - step).abs() < 0.1);
        }
        for g in &glyphs {
            assert!(
                (g.direction[0] + g.direction[1]).abs() < 0.01 && g.direction[0] > 0.0,
                "{:?}",
                g.direction
            );
        }
        // Centered on the path.
        assert!(distance(middle(&glyphs[12], 0.0), [120.0, 80.0]) < 0.5);
        // Even where the path has no length.
        assert_eq!(layout("ab", &[[5.0, 5.0], [5.0, 5.0]], 40.0, 0.0).len(), 2);
    }

    #[test]
    fn letters_can_be_hit() {
        for glyph in layout("nnnnnnnn", &arc(), 60.0, 10.0) {
            assert!(glyph.contains(middle(&glyph, 15.0), 0.0));
            assert!(!glyph.contains(middle(&glyph, 60.0), 0.0));
            assert!(!glyph.contains(middle(&glyph, -30.0), 0.0));
            assert!(glyph.contains(middle(&glyph, -30.0), 20.0));
        }
    }

    #[test]
    fn straight_names_start_where_asked() {
        let glyphs = layout_straight("Ashford", [50.0, 70.0], 30.0);
        assert!(distance(glyphs[0].origin, [50.0, 70.0]) < 0.5);
        assert!(glyphs.iter().all(|g| (g.origin[1] - 70.0).abs() < 0.01));
    }

    #[test]
    fn empty_text_has_no_letters() {
        assert!(layout("", &arc(), 40.0, 5.0).is_empty());
        assert!(layout_straight("", [0.0, 0.0], 40.0).is_empty());
    }
}
