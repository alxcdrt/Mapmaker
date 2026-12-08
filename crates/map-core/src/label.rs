//! Names drawn along curves, as vector outlines.

use crate::Point;
use crate::geometry::{Polyline, smooth};
use rustybuzz::{Face, UnicodeBuffer};
use ttf_parser::{GlyphId, OutlineBuilder};

/// IM Fell English Italic, under the license in `assets/OFL.txt`.
pub const FONT: &[u8] = include_bytes!("../assets/IMFeENit28P.ttf");

/// A letter placed on the map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedGlyph {
    pub glyph: u16,
    /// Left end of the letter's baseline.
    pub origin: Point,
    /// Unit direction of the letter's baseline.
    pub direction: Point,
    /// Map units per font unit.
    pub scale: f32,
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PathTooShort;

/// Places `text` in the middle of a smooth curve through `path`. `size` is the
/// height of the font and `tracking` the extra space between letters.
pub fn layout(
    face: &Face,
    text: &str,
    path: &[Point],
    size: f32,
    tracking: f32,
) -> Result<Vec<PlacedGlyph>, PathTooShort> {
    let scale = size / face.units_per_em() as f32;
    let mut buffer = UnicodeBuffer::new();
    buffer.push_str(text);
    buffer.guess_segment_properties();
    let shaped = rustybuzz::shape(face, &[], buffer);
    let advances: Vec<f32> = shaped
        .glyph_positions()
        .iter()
        .map(|p| p.x_advance as f32 * scale)
        .collect();

    let line = Polyline::new(smooth(path, false, 1.0));
    let gaps = tracking * advances.len().saturating_sub(1) as f32;
    let total = advances.iter().sum::<f32>() + gaps;
    if total > line.length() {
        return Err(PathTooShort);
    }
    let mut start = (line.length() - total) / 2.0;
    let mut glyphs = Vec::new();
    for ((info, position), advance) in shaped
        .glyph_infos()
        .iter()
        .zip(shaped.glyph_positions())
        .zip(advances)
    {
        let (middle, half) = (start + advance / 2.0, (advance / 2.0).max(size * 0.2));
        let (from, to) = (line.at(middle - half), line.at(middle + half));
        let length = crate::geometry::distance(from, to).max(1e-6);
        let direction = [(to[0] - from[0]) / length, (to[1] - from[1]) / length];
        let along = position.x_offset as f32 * scale - advance / 2.0;
        let up = position.y_offset as f32 * scale;
        let center = line.at(middle);
        glyphs.push(PlacedGlyph {
            glyph: info.glyph_id as u16,
            origin: [
                center[0] + direction[0] * along + direction[1] * up,
                center[1] + direction[1] * along - direction[0] * up,
            ],
            direction,
            scale,
        });
        start += advance + tracking;
    }
    Ok(glyphs)
}

/// The outline of a placed letter.
pub fn outline(face: &Face, glyph: &PlacedGlyph) -> Vec<Segment> {
    struct Builder<'a> {
        glyph: &'a PlacedGlyph,
        segments: Vec<Segment>,
    }
    impl Builder<'_> {
        fn map(&self, x: f32, y: f32) -> Point {
            let PlacedGlyph {
                origin,
                direction,
                scale,
                ..
            } = self.glyph;
            // Font outlines have y upwards.
            [
                origin[0] + (direction[0] * x + direction[1] * y) * scale,
                origin[1] + (direction[1] * x - direction[0] * y) * scale,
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
        segments: Vec::new(),
    };
    face.outline_glyph(GlyphId(glyph.glyph), &mut builder);
    builder.segments
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::distance;

    fn arc() -> Vec<Point> {
        (0..=16)
            .map(|i| {
                let a = std::f32::consts::PI * (1.0 + i as f32 / 16.0);
                [400.0 * a.cos(), 400.0 * a.sin()]
            })
            .collect()
    }

    #[test]
    fn straight_labels_are_level_and_even() {
        let face = Face::from_slice(FONT, 0).unwrap();
        let glyphs = layout(&face, "nnnnnn", &[[0.0, 0.0], [500.0, 0.0]], 40.0, 5.0).unwrap();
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
        let face = Face::from_slice(FONT, 0).unwrap();
        let glyphs = layout(&face, "nnnnnnnnnnnn", &arc(), 60.0, 10.0).unwrap();
        let steps: Vec<f32> = glyphs
            .windows(2)
            .map(|w| distance(w[0].origin, w[1].origin))
            .collect();
        assert!(steps.iter().all(|s| (s - steps[0]).abs() < steps[0] * 0.02));
        // The text rises on the left of the arch and falls on the right.
        assert!(glyphs[0].direction[1] < -0.5 && glyphs[11].direction[1] > 0.5);
        for glyph in &glyphs {
            let half =
                face.glyph_hor_advance(GlyphId(glyph.glyph)).unwrap() as f32 * glyph.scale / 2.0;
            let middle: Point =
                std::array::from_fn(|k| glyph.origin[k] + glyph.direction[k] * half);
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
    fn labels_longer_than_their_path_are_refused() {
        let face = Face::from_slice(FONT, 0).unwrap();
        let path = [[0.0, 0.0], [20.0, 0.0]];
        assert_eq!(
            layout(&face, "Eldermere", &path, 40.0, 0.0),
            Err(PathTooShort)
        );
    }
}
