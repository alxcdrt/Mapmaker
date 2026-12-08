//! Which part of the map is visible.

use crate::Point;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// Map point in the middle of the visible area.
    pub center: Point,
    /// Pixels per map unit.
    pub scale: f32,
}

impl View {
    pub const MAX_ZOOM: f32 = 8.0;

    /// Shows a whole map of the given size in an area of `pixels`.
    pub fn fit(map_size: Point, pixels: Point) -> Self {
        Self {
            center: [map_size[0] / 2.0, map_size[1] / 2.0],
            scale: (pixels[0] / map_size[0])
                .min(pixels[1] / map_size[1])
                .max(1e-3),
        }
    }

    /// Moves the map by a number of pixels.
    pub fn pan(&mut self, pixels: Point) {
        self.center[0] -= pixels[0] / self.scale;
        self.center[1] -= pixels[1] / self.scale;
    }

    /// Map point at an offset in pixels from the middle of the visible area.
    pub fn map_point(&self, offset: Point) -> Point {
        [
            self.center[0] + offset[0] / self.scale,
            self.center[1] + offset[1] / self.scale,
        ]
    }

    /// Zooms, keeping the map point at `offset` in place. `fit_scale` is the
    /// scale that shows the whole map, which zooming cannot go below.
    pub fn zoom_at(&mut self, offset: Point, factor: f32, fit_scale: f32) {
        let fixed = self.map_point(offset);
        self.scale = (self.scale * factor).clamp(fit_scale, fit_scale * Self::MAX_ZOOM);
        self.center = [
            fixed[0] - offset[0] / self.scale,
            fixed[1] - offset[1] / self.scale,
        ];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_keeps_the_point_under_the_cursor() {
        let fit = View::fit([2000.0, 1400.0], [1000.0, 700.0]);
        for factor in [0.1, 0.8, 1.3, 100.0] {
            let mut view = fit;
            view.scale *= 2.0;
            let cursor = [220.0, -130.0];
            let before = view.map_point(cursor);
            view.zoom_at(cursor, factor, fit.scale);
            let after = view.map_point(cursor);
            assert!(crate::geometry::distance(before, after) < 1e-2);
            assert!(view.scale >= fit.scale && view.scale <= fit.scale * View::MAX_ZOOM);
        }
    }

    #[test]
    fn pan_moves_the_map_with_the_cursor() {
        let mut view = View {
            center: [100.0, 100.0],
            scale: 2.0,
        };
        let grabbed = view.map_point([0.0, 0.0]);
        view.pan([30.0, -10.0]);
        assert_eq!(view.map_point([30.0, -10.0]), grabbed);
    }
}
