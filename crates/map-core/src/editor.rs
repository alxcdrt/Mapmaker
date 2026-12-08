//! Drawing and changing objects, driven by pointer events in map positions.
//!
//! `scale` is always the number of screen pixels per map unit.

use crate::Point;
use crate::document::{Document, Kind, Object, ObjectId, Shape};
use crate::geometry::{contains, distance, distance_to_line, nearest_segment, simplify};
use std::sync::Arc;

/// How close to a line counts as on it, in screen pixels.
const LINE_REACH: f32 = 6.0;
/// How close to a point counts as on it, in screen pixels.
const POINT_REACH: f32 = 8.0;
/// Drawings smaller than this many screen pixels are ignored.
const SMALLEST_DRAWING: f32 = 8.0;
/// How far a drawing may be from the drawn line, in screen pixels.
const DRAWING_TOLERANCE: f32 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Select,
    Draw(Kind),
}

enum Gesture {
    None,
    Drawing(Vec<Point>),
    MovingPoint(usize),
    /// From a place on the object, given relative to its anchor.
    MovingObject(Point),
}

pub struct Editor {
    document: Document,
    tool: Tool,
    selection: Option<ObjectId>,
    gesture: Gesture,
}

impl Default for Editor {
    fn default() -> Self {
        Self::new(Document::default())
    }
}

impl Editor {
    pub fn new(document: Document) -> Self {
        Self {
            document,
            tool: Tool::Select,
            selection: None,
            gesture: Gesture::None,
        }
    }

    pub fn document(&self) -> &Document {
        &self.document
    }

    pub fn tool(&self) -> Tool {
        self.tool
    }

    pub fn selected(&self) -> Option<&Arc<Object>> {
        self.selection.and_then(|id| self.document.get(id))
    }

    /// The line being drawn.
    pub fn drawing(&self) -> Option<&[Point]> {
        match &self.gesture {
            Gesture::Drawing(points) => Some(points),
            _ => None,
        }
    }

    /// Whether the mouse is being used to draw or move something.
    pub fn is_busy(&self) -> bool {
        !matches!(self.gesture, Gesture::None)
    }

    pub fn set_tool(&mut self, tool: Tool) {
        if !self.is_busy() {
            self.tool = tool;
        }
    }

    pub fn select(&mut self, id: Option<ObjectId>) {
        self.document.commit();
        self.selection = id;
    }

    /// Starts a drag. Returns false if it should pan the map instead.
    pub fn press(&mut self, p: Point, scale: f32) -> bool {
        self.document.commit();
        if let Tool::Draw(_) = self.tool {
            self.gesture = Gesture::Drawing(vec![p]);
            return true;
        }
        let Some(object) = self.selected() else {
            return false;
        };
        self.gesture = if let Some(index) = point_at(object, p, scale) {
            Gesture::MovingPoint(index)
        } else if is_on(object, p, scale) {
            Gesture::MovingObject(object.from_map(p))
        } else {
            return false;
        };
        true
    }

    /// Continues a drag.
    pub fn drag(&mut self, p: Point, scale: f32) {
        let mut object = self.selected().map(|o| o.as_ref().clone());
        match (&mut self.gesture, &mut object) {
            (Gesture::Drawing(points), _) => {
                if points
                    .last()
                    .is_none_or(|&last| distance(last, p) * scale >= 1.0)
                {
                    points.push(p);
                }
                return;
            }
            (Gesture::MovingPoint(index), Some(object)) => {
                object.points[*index] = object.from_map(p)
            }
            (Gesture::MovingObject(grabbed), Some(object)) => {
                object.anchor = [p[0] - grabbed[0], p[1] - grabbed[1]];
            }
            _ => return,
        }
        if let Some(object) = object {
            self.document.replace(object);
        }
    }

    /// Ends a drag.
    pub fn release(&mut self, scale: f32) {
        if let Gesture::Drawing(points) = std::mem::replace(&mut self.gesture, Gesture::None) {
            self.finish_drawing(&points, scale);
        }
        self.document.commit();
    }

    fn finish_drawing(&mut self, drawn: &[Point], scale: f32) {
        let Tool::Draw(kind) = self.tool else { return };
        let extent = |k: usize| {
            let (min, max) = drawn.iter().fold((f32::MAX, f32::MIN), |(min, max), p| {
                (min.min(p[k]), max.max(p[k]))
            });
            (max - min) * scale
        };
        if extent(0).max(extent(1)) < SMALLEST_DRAWING {
            return;
        }
        let points = simplify(drawn, kind.is_area(), DRAWING_TOLERANCE / scale);
        if points.len() < kind.minimum_points() {
            return;
        }
        let shape = match kind {
            Kind::Land => Shape::Land,
            Kind::Lake => Shape::Lake,
            Kind::River => Shape::River,
            Kind::Forest => Shape::Forest,
            Kind::Label => return,
        };
        // Details drawn zoomed in keep a correspondingly fine line.
        let fineness = (0.8 / scale).clamp(0.1, 1.0);
        self.selection = Some(self.document.add(shape, &points, fineness));
    }

    /// Selects what is at `p`.
    pub fn click(&mut self, p: Point, scale: f32) {
        if self.tool != Tool::Select {
            return;
        }
        // Clicking the selected object's line keeps it, even behind another.
        if self
            .selected()
            .is_some_and(|o| is_on_line(o, p, scale) || point_at(o, p, scale).is_some())
        {
            return;
        }
        let front_to_back = [Kind::Forest, Kind::River, Kind::Lake, Kind::Land];
        let hit = front_to_back.iter().find_map(|&kind| {
            let mut objects = self.document.objects().iter().rev();
            objects
                .find(|o| o.kind() == kind && is_on(o, p, scale))
                .map(|o| o.id)
        });
        self.select(hit);
    }

    /// Adds a point to the selected object's line at `p`.
    pub fn double_click(&mut self, p: Point, scale: f32) {
        let Some(object) = self.selected() else {
            return;
        };
        if self.tool != Tool::Select
            || !is_on_line(object, p, scale)
            || point_at(object, p, scale).is_some()
        {
            return;
        }
        let mut object = object.as_ref().clone();
        let p = object.from_map(p);
        let segment = nearest_segment(&object.points, object.kind().is_area(), p);
        object.points.insert(segment + 1, p);
        self.document.replace(object);
        self.document.commit();
    }

    /// Removes the selected object's point at `p`.
    pub fn right_click(&mut self, p: Point, scale: f32) {
        let Some(object) = self.selected() else {
            return;
        };
        if self.tool != Tool::Select || object.points.len() <= object.kind().minimum_points() {
            return;
        }
        if let Some(index) = point_at(object, p, scale) {
            let mut object = object.as_ref().clone();
            object.points.remove(index);
            self.document.replace(object);
            self.document.commit();
        }
    }

    /// Abandons a drag, or else deselects.
    pub fn cancel(&mut self) {
        if self.is_busy() {
            self.gesture = Gesture::None;
            self.document.revert();
        } else {
            self.select(None);
        }
    }

    pub fn delete_selected(&mut self) {
        if self.is_busy() {
            return;
        }
        if let Some(id) = self.selection.take() {
            self.document.commit();
            self.document.remove(id);
            self.document.commit();
        }
    }

    /// Swaps the source and mouth of the selected river.
    pub fn reverse_selected(&mut self) {
        let Some(object) = self.selected() else {
            return;
        };
        if object.kind() != Kind::River || self.is_busy() {
            return;
        }
        let mut object = object.as_ref().clone();
        object.points.reverse();
        self.document.commit();
        self.document.replace(object);
        self.document.commit();
    }

    /// Changes the selected object's notes, as part of one step that ends
    /// with `finish_notes` or any other change.
    pub fn set_notes(&mut self, notes: String) {
        if let Some(object) = self.selected() {
            let mut object = object.as_ref().clone();
            object.notes = notes;
            self.document.replace(object);
        }
    }

    pub fn finish_notes(&mut self) {
        if !self.is_busy() {
            self.document.commit();
        }
    }

    pub fn undo(&mut self) {
        if !self.is_busy() {
            self.document.undo();
            self.forget_missing();
        }
    }

    pub fn redo(&mut self) {
        if !self.is_busy() {
            self.document.redo();
            self.forget_missing();
        }
    }

    fn forget_missing(&mut self) {
        if self.selected().is_none() {
            self.selection = None;
        }
    }

    /// Notes that the map has been saved.
    pub fn mark_saved(&mut self) {
        self.document.mark_saved();
    }
}

fn point_at(object: &Object, p: Point, scale: f32) -> Option<usize> {
    let near = |q: &Point| distance(object.to_map(*q), p) * scale;
    (0..object.points.len())
        .filter(|&i| near(&object.points[i]) <= POINT_REACH)
        .min_by(|&a, &b| near(&object.points[a]).total_cmp(&near(&object.points[b])))
}

fn may_be_near(object: &Object, p: Point, reach: f32) -> bool {
    let [min, max] = object.bounds();
    (0..2).all(|k| p[k] >= min[k] - reach && p[k] <= max[k] + reach)
}

fn is_on_line(object: &Object, p: Point, scale: f32) -> bool {
    let reach = LINE_REACH / scale;
    may_be_near(object, p, reach)
        && distance_to_line(&object.line(), object.kind().is_area(), p) <= reach
}

fn is_on(object: &Object, p: Point, scale: f32) -> bool {
    let reach = LINE_REACH / scale;
    if !may_be_near(object, p, reach) {
        return false;
    }
    let line = object.line();
    let area = object.kind().is_area();
    (area && contains(&line, p)) || distance_to_line(&line, area, p) <= reach
}

#[cfg(test)]
mod tests {
    use super::*;

    const SQUARE: [Point; 5] = [
        [100.0, 100.0],
        [500.0, 100.0],
        [500.0, 500.0],
        [100.0, 500.0],
        [100.0, 110.0],
    ];

    fn stroke(editor: &mut Editor, points: &[Point]) {
        editor.press(points[0], 1.0);
        for pair in points.windows(2) {
            for k in 1..=20 {
                let t = k as f32 / 20.0;
                let p = std::array::from_fn(|c| pair[0][c] + (pair[1][c] - pair[0][c]) * t);
                editor.drag(p, 1.0);
            }
        }
        editor.release(1.0);
    }

    fn draw(editor: &mut Editor, kind: Kind, points: &[Point]) -> ObjectId {
        editor.set_tool(Tool::Draw(kind));
        stroke(editor, points);
        editor.set_tool(Tool::Select);
        editor.selected().expect("a drawn object is selected").id
    }

    fn kinds(editor: &Editor) -> Vec<Kind> {
        editor
            .document()
            .objects()
            .iter()
            .map(|o| o.kind())
            .collect()
    }

    #[test]
    fn tools_draw_their_kind() {
        let mut editor = Editor::default();
        for kind in [Kind::Land, Kind::Lake, Kind::Forest] {
            draw(&mut editor, kind, &SQUARE);
            let object = editor.selected().unwrap();
            assert_eq!(object.kind(), kind);
            assert!(
                (4..=5).contains(&object.points.len()),
                "{:?}",
                object.points
            );
        }
        draw(
            &mut editor,
            Kind::River,
            &[[0.0, 0.0], [100.0, 10.0], [300.0, 300.0]],
        );
        assert_eq!(editor.selected().unwrap().map_points()[0], [0.0, 0.0]);
        assert_eq!(
            kinds(&editor),
            [Kind::Land, Kind::Lake, Kind::Forest, Kind::River]
        );
        editor.undo();
        assert_eq!(kinds(&editor).len(), 3);
    }

    #[test]
    fn drawing_can_be_cancelled() {
        let mut editor = Editor::default();
        editor.set_tool(Tool::Draw(Kind::Land));
        editor.press([0.0, 0.0], 1.0);
        editor.drag([300.0, 0.0], 1.0);
        assert_eq!(editor.drawing().unwrap().len(), 2);
        editor.cancel();
        assert!(editor.drawing().is_none());
        editor.drag([300.0, 300.0], 1.0);
        editor.release(1.0);
        assert!(kinds(&editor).is_empty() && !editor.document().is_unsaved());
    }

    #[test]
    fn tiny_drawings_are_ignored() {
        let mut editor = Editor::default();
        for kind in [Kind::Land, Kind::River] {
            editor.set_tool(Tool::Draw(kind));
            editor.click([0.0, 0.0], 1.0);
            stroke(
                &mut editor,
                &[[0.0, 0.0], [7.0, 0.0], [7.0, 7.0], [0.0, 7.0]],
            );
        }
        assert!(kinds(&editor).is_empty());
    }

    #[test]
    fn the_frontmost_object_is_selected() {
        let mut editor = Editor::default();
        let forest = draw(
            &mut editor,
            Kind::Forest,
            &SQUARE.map(|p| p.map(|v| v / 2.0 + 150.0)),
        );
        let land = draw(&mut editor, Kind::Land, &SQUARE);
        let mut pick = |p| {
            editor.select(None);
            editor.click(p, 1.0);
            editor.selected().map(|o| o.id)
        };
        assert_eq!(pick([300.0, 300.0]), Some(forest));
        assert_eq!(pick([150.0, 450.0]), Some(land));
        assert_eq!(pick([1500.0, 900.0]), None);
    }

    #[test]
    fn rivers_are_selected_from_nearby() {
        let mut editor = Editor::default();
        let land = draw(&mut editor, Kind::Land, &SQUARE);
        let river = draw(
            &mut editor,
            Kind::River,
            &[[200.0, 200.0], [300.0, 200.0], [400.0, 300.0]],
        );
        let middle = {
            let line = editor.document().get(river).unwrap().line();
            line[line.len() / 2]
        };
        for (scale, away, expected) in [(1.0, 5.0, river), (1.0, 9.0, land), (4.0, 5.0, land)] {
            editor.select(None);
            editor.click([middle[0] + away * 0.7, middle[1] - away * 0.7], scale);
            assert_eq!(editor.selected().unwrap().id, expected, "{scale} {away}");
        }
    }

    #[test]
    fn points_can_be_moved_in_one_step() {
        let mut editor = Editor::default();
        draw(&mut editor, Kind::Land, &SQUARE);
        let before = editor.selected().unwrap().map_points();
        assert!(editor.press([before[1][0] + 3.0, before[1][1]], 1.0));
        for k in 0..50 {
            editor.drag([before[1][0] + k as f32, 50.0], 1.0);
        }
        editor.release(1.0);
        let after = editor.selected().unwrap().map_points();
        assert_eq!(after[1], [before[1][0] + 49.0, 50.0]);
        assert_eq!(after[2], before[2]);
        editor.undo();
        assert_eq!(editor.selected().unwrap().map_points(), before);
        editor.redo();
        assert_eq!(editor.selected().unwrap().map_points(), after);
    }

    #[test]
    fn moving_can_be_cancelled() {
        let mut editor = Editor::default();
        draw(&mut editor, Kind::Land, &SQUARE);
        let before = editor.selected().unwrap().clone();
        editor.press([300.0, 300.0], 1.0);
        editor.drag([400.0, 400.0], 1.0);
        editor.cancel();
        editor.release(1.0);
        assert_eq!(editor.selected(), Some(&before));
    }

    #[test]
    fn points_can_be_added_and_removed() {
        let mut editor = Editor::default();
        draw(&mut editor, Kind::Land, &SQUARE);
        let before = editor.selected().unwrap().points.len();
        // Halfway between the second and third points, on the line as drawn.
        let line = editor.selected().unwrap().line();
        let p = *line
            .iter()
            .min_by(|a, b| distance(**a, [500.0, 300.0]).total_cmp(&distance(**b, [500.0, 300.0])))
            .unwrap();
        editor.double_click(p, 1.0);
        let object = editor.selected().unwrap();
        assert_eq!(object.points.len(), before + 1);
        assert!(distance(object.map_points()[2], p) < 0.01);
        editor.double_click([300.0, 300.0], 1.0);
        assert_eq!(editor.selected().unwrap().points.len(), before + 1);

        while editor.selected().unwrap().points.len() > 3 {
            let p = editor.selected().unwrap().map_points()[0];
            editor.right_click(p, 1.0);
        }
        let p = editor.selected().unwrap().map_points()[0];
        editor.right_click(p, 1.0);
        assert_eq!(editor.selected().unwrap().points.len(), 3);
    }

    #[test]
    fn rivers_keep_two_points() {
        let mut editor = Editor::default();
        draw(&mut editor, Kind::River, &[[0.0, 0.0], [300.0, 0.0]]);
        assert_eq!(editor.selected().unwrap().points.len(), 2);
        editor.right_click([0.0, 0.0], 1.0);
        assert_eq!(editor.selected().unwrap().points.len(), 2);
    }

    #[test]
    fn moving_land_leaves_rivers() {
        let mut editor = Editor::default();
        let land = draw(&mut editor, Kind::Land, &SQUARE);
        let river = draw(&mut editor, Kind::River, &[[200.0, 200.0], [300.0, 200.0]]);
        let points = |editor: &Editor, id| editor.document().get(id).unwrap().map_points();
        let (land_before, river_before) = (points(&editor, land), points(&editor, river));
        editor.select(Some(land));
        assert!(editor.press([300.0, 400.0], 1.0));
        editor.drag([340.0, 430.0], 1.0);
        editor.release(1.0);
        assert_eq!(points(&editor, river), river_before);
        for (a, b) in points(&editor, land).iter().zip(&land_before) {
            assert!(distance(*a, [b[0] + 40.0, b[1] + 30.0]) < 0.01);
        }
    }

    #[test]
    fn only_the_selected_object_can_be_dragged() {
        let mut editor = Editor::default();
        draw(&mut editor, Kind::Land, &SQUARE);
        assert!(!editor.press([1000.0, 1000.0], 1.0));
        editor.select(None);
        assert!(!editor.press([300.0, 300.0], 1.0));
        assert!(!editor.is_busy());
    }

    #[test]
    fn objects_can_be_deleted_and_restored() {
        let mut editor = Editor::default();
        let id = draw(&mut editor, Kind::Lake, &SQUARE);
        editor.delete_selected();
        assert!(kinds(&editor).is_empty() && editor.selected().is_none());
        editor.undo();
        assert_eq!(editor.document().objects()[0].id, id);
    }

    #[test]
    fn rivers_can_be_reversed() {
        let mut editor = Editor::default();
        draw(
            &mut editor,
            Kind::River,
            &[[0.0, 0.0], [100.0, 0.0], [200.0, 200.0]],
        );
        let mut points = editor.selected().unwrap().map_points();
        points.reverse();
        editor.reverse_selected();
        assert_eq!(editor.selected().unwrap().map_points(), points);
    }

    #[test]
    fn notes_are_one_step() {
        let mut editor = Editor::default();
        let first = draw(&mut editor, Kind::Land, &SQUARE);
        let second = draw(&mut editor, Kind::Lake, &SQUARE);
        editor.select(Some(first));
        for notes in ["O", "Ol", "Old"] {
            editor.set_notes(notes.to_owned());
        }
        editor.select(Some(second));
        editor.select(Some(first));
        assert_eq!(editor.selected().unwrap().notes, "Old");
        editor.undo();
        assert_eq!(editor.selected().unwrap().notes, "");
        assert_eq!(kinds(&editor).len(), 2);
    }
}
