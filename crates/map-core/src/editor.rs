//! Drawing and changing objects, driven by pointer events in map positions.
//!
//! `scale` is always the number of screen pixels per map unit.

use crate::Point;
use crate::document::{
    BorderStyle, COMPASS_SIZES, CountryColor, Document, Kind, LABEL_SIZES, Object, ObjectId,
    RoadStyle, SMALLEST_BORDER, Shape, Style, join,
};
use crate::file;
use crate::geometry::{contains, distance, distance_to_line, nearest_segment, simplify};
use crate::label::PlacedGlyph;
use std::sync::Arc;

/// How close to a line counts as on it, in screen pixels.
const LINE_REACH: f32 = 6.0;
/// How close to letters and symbols counts as on them, in screen pixels.
const TEXT_REACH: f32 = 3.0;
/// How close to a point counts as on it, in screen pixels.
const POINT_REACH: f32 = 8.0;
/// Drawings smaller than this many screen pixels are ignored.
const SMALLEST_DRAWING: f32 = 8.0;
/// How far a drawing may be from the drawn line, in screen pixels.
const DRAWING_TOLERANCE: f32 = 3.0;

/// Sizes of new objects, in screen pixels.
const NEW_LABEL_SIZE: f32 = 36.0;
const NEW_TITLE_SIZE: f32 = 44.0;
const NEW_COMPASS_SIZE: f32 = 200.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Select,
    Draw(Kind),
    Place(Style),
    Compass,
    Title,
}

impl Tool {
    /// Whether a click adds an object.
    pub fn is_for_clicking(self) -> bool {
        matches!(self, Tool::Place(_) | Tool::Compass | Tool::Title)
    }
}

enum Gesture {
    None,
    Drawing(Vec<Point>),
    /// Adding a place or ornament here.
    Placing(Point),
    MovingPoint(usize),
    /// From a place on the map, and where the anchors of the objects were.
    MovingObjects(Point, Vec<(ObjectId, Point)>),
    /// Selecting what lies between two corners.
    Boxing([Point; 2]),
    /// From a place on the name, given relative to its start.
    MovingName(Point),
}

pub struct Editor {
    document: Document,
    tool: Tool,
    selection: Vec<ObjectId>,
    gesture: Gesture,
    /// Whether a new object is waiting to be named.
    naming: bool,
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
            selection: Vec::new(),
            gesture: Gesture::None,
            naming: false,
        }
    }

    /// Whether the selected object was just added and should be named.
    pub fn is_naming(&self) -> bool {
        self.naming
    }

    /// Returns `is_naming` once.
    pub fn take_naming(&mut self) -> bool {
        std::mem::take(&mut self.naming)
    }

    pub fn document(&self) -> &Document {
        &self.document
    }

    pub fn tool(&self) -> Tool {
        self.tool
    }

    /// The selected object, if there is only one.
    pub fn selected(&self) -> Option<&Arc<Object>> {
        match self.selection[..] {
            [id] => self.document.get(id),
            _ => None,
        }
    }

    /// All selected objects, in the map's order.
    pub fn selection(&self) -> impl Iterator<Item = &Arc<Object>> {
        let objects = self.document.objects().iter();
        objects.filter(|o| self.is_selected(o.id))
    }

    pub fn is_selected(&self, id: ObjectId) -> bool {
        self.selection.contains(&id)
    }

    /// The selected object, unless it is locked.
    fn unlocked(&self) -> Option<&Arc<Object>> {
        self.selected().filter(|o| !o.locked)
    }

    /// The line being drawn.
    pub fn drawing(&self) -> Option<&[Point]> {
        match &self.gesture {
            Gesture::Drawing(points) => Some(points),
            _ => None,
        }
    }

    /// Two corners of the box being dragged to select what is inside.
    pub fn boxing(&self) -> Option<[Point; 2]> {
        match self.gesture {
            Gesture::Boxing(corners) => Some(corners),
            _ => None,
        }
    }

    /// Whether several objects are being moved.
    pub fn is_moving_several(&self) -> bool {
        matches!(&self.gesture, Gesture::MovingObjects(_, anchors) if anchors.len() > 1)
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
        self.selection = id.into_iter().collect();
    }

    /// Selects everything that is not locked.
    pub fn select_all(&mut self) {
        if self.is_busy() {
            return;
        }
        self.document.commit();
        self.tool = Tool::Select;
        let objects = self.document.objects().iter();
        self.selection = objects.filter(|o| !o.locked).map(|o| o.id).collect();
    }

    /// Whether the selected object can have others on it.
    pub fn can_select_on_it(&self) -> bool {
        self.selected()
            .is_some_and(|o| matches!(o.kind(), Kind::Land | Kind::Country))
    }

    /// Selects the selected land or country with everything that is mostly on
    /// it, except what is locked.
    pub fn select_on_it(&mut self) {
        let Some(area) = self.selected().cloned() else {
            return;
        };
        if !self.can_select_on_it() || self.is_busy() {
            return;
        }
        let (outline, extent) = (area.line(), area.extent());
        let objects = self.document.objects().iter().filter(|o| !o.locked);
        let on_it = objects.filter(|o| {
            o.id == area.id || (o.kind() != Kind::Border && is_mostly_on(o, &outline, extent))
        });
        let ids: Vec<ObjectId> = on_it.map(|o| o.id).collect();
        self.document.commit();
        if !ids.is_empty() {
            self.tool = Tool::Select;
            self.selection = ids;
        }
    }

    /// Starts a drag that adds what is in a box to the selection. Returns false
    /// if the tool does not select.
    pub fn press_to_box(&mut self, p: Point) -> bool {
        if self.tool != Tool::Select {
            return false;
        }
        self.document.commit();
        self.gesture = Gesture::Boxing([p, p]);
        true
    }

    /// Starts a drag. Returns false if it should pan the map instead.
    pub fn press(&mut self, p: Point, scale: f32) -> bool {
        self.document.commit();
        match self.tool {
            Tool::Draw(_) => self.gesture = Gesture::Drawing(vec![p]),
            Tool::Place(_) | Tool::Compass | Tool::Title => self.gesture = Gesture::Placing(p),
            Tool::Select => return self.grab(p, scale),
        }
        true
    }

    /// Starts moving the selected object or part of it, if `p` is on it.
    fn grab(&mut self, p: Point, scale: f32) -> bool {
        if self.selection.len() > 1 {
            let on_it = self
                .selection()
                .any(|o| !o.locked && is_on_any_part(o, p, scale));
            if on_it {
                self.gesture = self.moving(p);
            }
            return on_it;
        }
        let Some(object) = self.unlocked() else {
            return false;
        };
        self.gesture = if let Some(index) = point_at(object, p, scale) {
            Gesture::MovingPoint(index)
        } else if let Shape::Country { name_offset, .. } = &object.shape
            && is_in_name_box(object, p, TEXT_REACH / scale)
        {
            let p = object.from_map(p);
            Gesture::MovingName([p[0] - name_offset[0], p[1] - name_offset[1]])
        } else if let Shape::Place { name_offset, .. } = &object.shape
            && (is_on_letters(object, p, 0.0)
                || (!is_on(object, p, scale) && is_on_text(object, p, scale)))
        {
            let p = object.from_map(p);
            Gesture::MovingName([p[0] - name_offset[0], p[1] - name_offset[1]])
        } else if is_on_any_part(object, p, scale) {
            self.moving(p)
        } else {
            return false;
        };
        true
    }

    /// The drag that moves all selected objects from `p`.
    fn moving(&self, p: Point) -> Gesture {
        let unlocked = self.selection().filter(|o| !o.locked);
        Gesture::MovingObjects(p, unlocked.map(|o| (o.id, o.anchor)).collect())
    }

    /// Continues a drag.
    pub fn drag(&mut self, p: Point, scale: f32) {
        if let (Tool::Draw(Kind::Border), Gesture::Drawing(points)) = (self.tool, &mut self.gesture)
        {
            let a = points[0];
            *points = vec![a, [p[0], a[1]], p, [a[0], p[1]], a];
            return;
        }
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
            (Gesture::Placing(position), _) => {
                *position = p;
                return;
            }
            (Gesture::Boxing(corners), _) => {
                corners[1] = p;
                return;
            }
            (Gesture::MovingObjects(from, anchors), _) => {
                for (id, anchor) in anchors {
                    if let Some(object) = self.document.get(*id) {
                        let mut object = object.as_ref().clone();
                        object.anchor = std::array::from_fn(|k| anchor[k] + (p[k] - from[k]));
                        self.document.replace(object);
                    }
                }
                return;
            }
            (Gesture::MovingName(grabbed), Some(object)) => {
                let p = object.from_map(p);
                if let Shape::Place { name_offset, .. } | Shape::Country { name_offset, .. } =
                    &mut object.shape
                {
                    *name_offset = [p[0] - grabbed[0], p[1] - grabbed[1]];
                }
            }
            (Gesture::MovingPoint(index), Some(object)) => object.move_handle(*index, p),
            _ => return,
        }
        if let Some(object) = object {
            self.document.replace(object);
        }
    }

    /// Ends a drag.
    pub fn release(&mut self, scale: f32) {
        match std::mem::replace(&mut self.gesture, Gesture::None) {
            Gesture::Drawing(points) => self.finish_drawing(&points, scale),
            Gesture::Placing(p) => self.add_at(p, scale),
            Gesture::Boxing(corners) => self.add_box(corners),
            _ => {}
        }
        self.document.commit();
    }

    /// Adds what is entirely in a box to the selection.
    fn add_box(&mut self, [a, b]: [Point; 2]) {
        let area = join([a, a], [b, b]);
        for object in self.document.objects() {
            if !object.locked
                && !self.selection.contains(&object.id)
                && object.extent().iter().all(|&p| is_in_box(area, p, 0.0))
            {
                self.selection.push(object.id);
            }
        }
    }

    fn add_at(&mut self, p: Point, scale: f32) {
        let size = |pixels: f32, sizes: std::ops::RangeInclusive<f32>| {
            (pixels / scale).clamp(*sizes.start(), *sizes.end())
        };
        let shape = match self.tool {
            Tool::Place(style) => Shape::Place {
                style,
                name: String::new(),
                name_offset: style.default_name_offset(),
            },
            Tool::Compass => Shape::Compass {
                size: size(NEW_COMPASS_SIZE, COMPASS_SIZES),
            },
            Tool::Title => Shape::Title {
                text: "New map".to_owned(),
                size: size(NEW_TITLE_SIZE, LABEL_SIZES),
            },
            Tool::Select | Tool::Draw(_) => return,
        };
        self.naming = self.tool != Tool::Compass;
        self.selection = vec![self.document.add(shape, &[p], 1.0)];
    }

    /// Draws the map's border, or moves the one it has.
    fn frame(&mut self, a: Point, b: Point) {
        if (0..2).any(|k| (a[k] - b[k]).abs() < SMALLEST_BORDER) {
            return;
        }
        if let Some(border) = self.document.border() {
            let mut border = border.as_ref().clone();
            self.selection = vec![border.id];
            if !border.locked {
                border.set_corners(a, b);
                self.document.replace(border);
            }
        } else {
            let style = BorderStyle::Ornate;
            let border = Shape::Border { style };
            self.selection = vec![self.document.add(border, &[a, b], 1.0)];
        }
    }

    fn finish_drawing(&mut self, drawn: &[Point], scale: f32) {
        let Tool::Draw(kind) = self.tool else { return };
        if kind == Kind::Border {
            if let [a, _, b, ..] = *drawn {
                self.frame(a, b);
            }
            return;
        }
        let extent = |k: usize| {
            let (min, max) = drawn.iter().fold((f32::MAX, f32::MIN), |(min, max), p| {
                (min.min(p[k]), max.max(p[k]))
            });
            (max - min) * scale
        };
        if extent(0).max(extent(1)) < SMALLEST_DRAWING {
            return;
        }
        let mut points = simplify(drawn, kind.is_area(), DRAWING_TOLERANCE / scale);
        if points.len() < kind.minimum_points() {
            return;
        }
        // Details drawn zoomed in keep a correspondingly fine line.
        let fineness = (0.8 / scale).clamp(0.1, 1.0);
        let shape = match kind {
            Kind::Land => Shape::Land,
            Kind::Lake => Shape::Lake,
            Kind::River => Shape::River,
            Kind::Forest => Shape::Forest,
            Kind::Mountains => Shape::Mountains,
            Kind::Hills => Shape::Hills,
            Kind::Road => Shape::Road {
                style: RoadStyle::Road,
            },
            Kind::Label => {
                // Text reads from left to right.
                if points[points.len() - 1][0] < points[0][0] {
                    points.reverse();
                }
                let size = (NEW_LABEL_SIZE / scale).clamp(*LABEL_SIZES.start(), *LABEL_SIZES.end());
                self.naming = true;
                Shape::Label {
                    text: "New label".to_owned(),
                    size,
                    tracking: size * 0.08,
                }
            }
            Kind::Country => {
                self.selection = vec![self.document.add_country(&points, fineness)];
                self.naming = true;
                return;
            }
            Kind::Place | Kind::Border | Kind::Compass | Kind::Title => return,
        };
        self.selection = vec![self.document.add(shape, &points, fineness)];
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
        self.select(self.object_at(p, scale));
    }

    /// Adds what is at `p` to the selection, or takes it out.
    pub fn click_to_add(&mut self, p: Point, scale: f32) {
        if self.tool != Tool::Select {
            return;
        }
        self.document.commit();
        let Some(id) = self.object_at(p, scale) else {
            return;
        };
        if self.is_selected(id) {
            self.selection.retain(|&s| s != id);
        } else {
            self.selection.push(id);
        }
    }

    /// The frontmost object at `p`.
    fn object_at(&self, p: Point, scale: f32) -> Option<ObjectId> {
        if let Some(border) = self.document.border() {
            if is_on(border, p, scale) {
                return Some(border.id);
            }
            if !border
                .border_box()
                .is_some_and(|area| is_in_box(area, p, 0.0))
            {
                return None;
            }
        }
        let title = self.first_on(Kind::Title, p, scale);
        let text = self.document.objects().iter().rev();
        let text = text.filter(|o| is_on_text(o, p, scale)).map(|o| o.id);
        let symbols = self.document.objects().iter().rev();
        let symbols = symbols.filter(|o| o.kind() == Kind::Place && is_on(o, p, scale));
        // The lowest is in front, and the last of several at the same height.
        let symbol = symbols
            .rev()
            .max_by(|a, b| a.anchor[1].total_cmp(&b.anchor[1]));
        let in_front = title
            .or_else(|| { text }.next())
            .or(symbol.map(|o| o.id))
            .or_else(|| self.first_on(Kind::Compass, p, scale));
        if in_front.is_some() {
            return in_front;
        }
        let areas = [
            Kind::Forest,
            Kind::Hills,
            Kind::Mountains,
            Kind::River,
            Kind::Lake,
        ];
        self.first_on(Kind::Road, p, scale)
            .or_else(|| self.border_at(p, scale))
            .or_else(|| areas.iter().find_map(|&k| self.first_on(k, p, scale)))
            .or_else(|| self.coast_at(p, scale))
            .or_else(|| self.country_at(p))
            .or_else(|| self.first_on(Kind::Land, p, scale))
    }

    /// Objects of a kind, frontmost first.
    fn of_kind(&self, kind: Kind) -> impl Iterator<Item = &Arc<Object>> {
        let objects = self.document.objects().iter().rev();
        objects.filter(move |o| o.kind() == kind)
    }

    fn first_on(&self, kind: Kind, p: Point, scale: f32) -> Option<ObjectId> {
        let mut objects = self.of_kind(kind);
        objects.find(|o| is_on(o, p, scale)).map(|o| o.id)
    }

    /// Whether `p` is on land rather than in the sea or a lake.
    fn is_dry(&self, p: Point) -> bool {
        self.of_kind(Kind::Land).any(|o| is_inside(o, p))
            && !self.of_kind(Kind::Lake).any(|o| is_inside(o, p))
    }

    /// The country whose border is visible at `p`.
    fn border_at(&self, p: Point, scale: f32) -> Option<ObjectId> {
        if !self.is_dry(p) {
            return None;
        }
        for country in self.of_kind(Kind::Country) {
            if is_on_line(country, p, scale) {
                return Some(country.id);
            }
            // It hides the borders of countries behind it.
            if is_inside(country, p) {
                return None;
            }
        }
        None
    }

    /// The land whose coast is visible at `p`.
    fn coast_at(&self, p: Point, scale: f32) -> Option<ObjectId> {
        let coast = self.of_kind(Kind::Land).find(|o| is_on_line(o, p, scale))?;
        let mut others = self.of_kind(Kind::Land).filter(|o| o.id != coast.id);
        let hidden = others.any(|o| is_inside(o, p) && !is_on_line(o, p, scale));
        (!hidden).then_some(coast.id)
    }

    /// The country that has the land at `p`.
    fn country_at(&self, p: Point) -> Option<ObjectId> {
        let country = self.of_kind(Kind::Country).find(|o| is_inside(o, p))?;
        self.is_dry(p).then_some(country.id)
    }

    /// Adds a point to the selected object's line at `p`.
    pub fn double_click(&mut self, p: Point, scale: f32) {
        let Some(object) = self.unlocked() else {
            return;
        };
        if self.tool != Tool::Select
            || object.kind() == Kind::Border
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
        let Some(object) = self.unlocked() else {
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
        self.document.commit();
        let unlocked = self.selection().filter(|o| !o.locked).map(|o| o.id);
        for id in unlocked.collect::<Vec<_>>() {
            self.document.remove(id);
        }
        self.document.commit();
        self.forget_missing();
    }

    /// The selected objects as text to paste, if any can be copied.
    pub fn copied(&self) -> Option<String> {
        let objects = || self.selection().filter(|o| o.kind() != Kind::Border);
        objects().next()?;
        file::encode_objects(&self.document, objects()).ok()
    }

    /// Adds the objects in text given by `copied`, with their middle at `p`.
    pub fn paste(&mut self, text: &str, p: Point) {
        let Ok(source) = file::decode(text) else {
            return;
        };
        let objects = source.objects();
        let copyable = objects.iter().filter(|o| o.kind() != Kind::Border);
        if let Some([min, max]) = copyable.map(|o| o.extent()).reduce(join) {
            let by = std::array::from_fn(|k| p[k] - (min[k] + max[k]) / 2.0);
            self.add_copies(objects, by);
        }
    }

    /// Copies the selected objects to a place nearby.
    pub fn duplicate(&mut self, by: Point) {
        let objects: Vec<_> = self.selection().cloned().collect();
        self.add_copies(&objects, by);
    }

    /// Adds copies of objects other than borders, and selects them.
    fn add_copies(&mut self, objects: &[Arc<Object>], by: Point) {
        if self.is_busy() || objects.iter().all(|o| o.kind() == Kind::Border) {
            return;
        }
        self.document.commit();
        self.tool = Tool::Select;
        self.selection = objects
            .iter()
            .filter(|o| o.kind() != Kind::Border)
            .map(|o| self.document.add_copy(o, by))
            .collect();
        self.document.commit();
    }

    /// Reverses the selected river or label.
    pub fn reverse_selected(&mut self) {
        let Some(object) = self.unlocked() else {
            return;
        };
        if !matches!(object.kind(), Kind::River | Kind::Label) || self.is_busy() {
            return;
        }
        let mut object = object.as_ref().clone();
        object.points.reverse();
        self.document.commit();
        self.document.replace(object);
        self.document.commit();
    }

    /// Locks or unlocks the selected objects.
    pub fn set_locked(&mut self, locked: bool) {
        if self.is_busy() {
            return;
        }
        self.document.commit();
        for object in self.selection().cloned().collect::<Vec<_>>() {
            let mut object = object.as_ref().clone();
            object.locked = locked;
            self.document.replace(object);
        }
        self.document.commit();
    }

    /// Changes the selected object's notes, as part of one step that ends
    /// with `finish_change` or any other change.
    pub fn set_notes(&mut self, notes: String) {
        if let Some(object) = self.selected() {
            let mut object = object.as_ref().clone();
            object.notes = notes;
            self.document.replace(object);
        }
    }

    /// Changes the selected object's shape, in the same way.
    pub fn set_shape(&mut self, shape: Shape) {
        if let Some(object) = self.selected() {
            let mut object = object.as_ref().clone();
            object.shape = shape;
            self.document.replace(object);
        }
    }

    /// Changes what the selected place is. A name that has not been moved goes
    /// beside the new symbol.
    pub fn set_style(&mut self, new: Style) {
        let Some(object) = self.selected() else {
            return;
        };
        let mut shape = object.shape.clone();
        let Shape::Place {
            style, name_offset, ..
        } = &mut shape
        else {
            return;
        };
        if *name_offset == style.default_name_offset() {
            *name_offset = new.default_name_offset();
        }
        *style = new;
        self.finish_change();
        self.set_shape(shape);
        self.finish_change();
    }

    /// Changes the selected road into a trail or back.
    pub fn set_road_style(&mut self, style: RoadStyle) {
        if self.selected().is_some_and(|o| o.kind() == Kind::Road) {
            self.finish_change();
            self.set_shape(Shape::Road { style });
            self.finish_change();
        }
    }

    pub fn set_color(&mut self, new: CountryColor) {
        let Some(object) = self.selected() else {
            return;
        };
        let mut shape = object.shape.clone();
        if let Shape::Country { color, .. } = &mut shape {
            *color = new;
            self.finish_change();
            self.set_shape(shape);
            self.finish_change();
        }
    }

    pub fn set_border_style(&mut self, style: BorderStyle) {
        if self.selected().is_some_and(|o| o.kind() == Kind::Border) {
            self.finish_change();
            self.set_shape(Shape::Border { style });
            self.finish_change();
        }
    }

    /// Whether another country may have some of the selected country's land.
    pub fn can_bring_to_front(&self) -> bool {
        let front = self.of_kind(Kind::Country).next();
        self.selected()
            .is_some_and(|o| o.kind() == Kind::Country && front.is_some_and(|f| f.id != o.id))
    }

    /// Gives the selected country the land it shares with others.
    pub fn bring_to_front(&mut self) {
        if let Some(id) = self.selected().map(|o| o.id)
            && self.can_bring_to_front()
            && !self.is_busy()
        {
            self.document.commit();
            self.document.bring_to_front(id);
            self.document.commit();
        }
    }

    pub fn finish_change(&mut self) {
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
        let document = &self.document;
        self.selection.retain(|&id| document.get(id).is_some());
    }

    /// Notes that the map has been saved.
    pub fn mark_saved(&mut self) {
        self.document.mark_saved();
    }
}

fn point_at(object: &Object, p: Point, scale: f32) -> Option<usize> {
    let handles = object.handles();
    let near = |i: usize| distance(handles[i], p) * scale;
    (0..handles.len())
        .filter(|&i| near(i) <= POINT_REACH)
        .min_by(|&a, &b| near(a).total_cmp(&near(b)))
}

fn is_on_letters(object: &Object, p: Point, reach: f32) -> bool {
    object.lettering().iter().any(|g| g.contains(p, reach))
}

/// Whether `p` is on the name of a country or between its letters.
fn is_in_name_box(object: &Object, p: Point, reach: f32) -> bool {
    let corners: Vec<Point> = object
        .lettering()
        .iter()
        .flat_map(|g| g.corners())
        .collect();
    !corners.is_empty()
        && (0..2).all(|k| {
            let min = corners.iter().map(|c| c[k]).fold(f32::MAX, f32::min);
            let max = corners.iter().map(|c| c[k]).fold(f32::MIN, f32::max);
            p[k] >= min - reach && p[k] <= max + reach
        })
}

/// Whether `p` is on a label or on the name of a place or country.
fn is_on_text(object: &Object, p: Point, scale: f32) -> bool {
    if object.is_blank_label() {
        return is_on_line(object, p, scale);
    }
    let gap = match object.shape {
        Shape::Label { tracking, .. } => tracking.max(0.0) / 2.0,
        _ => 0.0,
    };
    is_on_letters(object, p, gap + TEXT_REACH / scale)
}

fn is_in_box([min, max]: [Point; 2], p: Point, reach: f32) -> bool {
    (0..2).all(|k| p[k] >= min[k] - reach && p[k] <= max[k] + reach)
}

/// Whether `p` is on a border, rather than inside or outside it.
fn is_on_border(border: &Object, p: Point, scale: f32) -> bool {
    let reach = LINE_REACH / scale;
    border
        .border_box()
        .is_some_and(|area| !is_in_box(area, p, -reach))
        && border
            .border_outside()
            .is_some_and(|area| is_in_box(area, p, 0.0))
}

fn may_be_near(object: &Object, p: Point, reach: f32) -> bool {
    is_in_box(object.bounds(), p, reach)
}

/// Whether `p` is inside an area's outline.
fn is_inside(object: &Object, p: Point) -> bool {
    may_be_near(object, p, 0.0) && contains(&object.line(), p)
}

fn is_on_line(object: &Object, p: Point, scale: f32) -> bool {
    if object.kind() == Kind::Border {
        return is_on_border(object, p, scale);
    }
    let reach = LINE_REACH / scale;
    !object.kind().is_point()
        && may_be_near(object, p, reach)
        && distance_to_line(&object.line(), object.kind().is_area(), p) <= reach
}

/// Whether dragging an object from `p` moves it.
fn is_on_any_part(object: &Object, p: Point, scale: f32) -> bool {
    is_on(object, p, scale) || is_on_text(object, p, scale) || is_on_line(object, p, scale)
}

/// Whether more than half of an object is inside an outline with the given
/// extent.
fn is_mostly_on(object: &Object, outline: &[Point], extent: [Point; 2]) -> bool {
    /// How many positions to test along a line, or across an area.
    const LINE_TESTS: usize = 100;
    const GRID: usize = 16;
    let own = object.extent();
    if (0..2).any(|k| own[0][k] > extent[1][k] || own[1][k] < extent[0][k]) {
        return false;
    }
    let grid = (0..GRID * GRID).map(|i| -> Point {
        let cell = [i % GRID, i / GRID].map(|c| (c as f32 + 0.5) / GRID as f32);
        std::array::from_fn(|k| own[0][k] + (own[1][k] - own[0][k]) * cell[k])
    });
    let mut parts: Vec<Point> = if object.kind().is_point() {
        grid.collect()
    } else if object.kind().is_area() {
        let line = object.line();
        grid.filter(|&p| contains(&line, p)).collect()
    } else {
        let middle = |g: &PlacedGlyph| {
            let corners = g.corners();
            std::array::from_fn(|k| corners.iter().map(|c| c[k]).sum::<f32>() / 4.0)
        };
        object.lettering().iter().map(middle).collect()
    };
    if parts.is_empty() {
        let line = object.line();
        let stride = (line.len() / LINE_TESTS).max(1);
        parts = line.into_iter().step_by(stride).collect();
    }
    let inside = parts.iter().filter(|&&p| contains(outline, p)).count();
    inside * 2 > parts.len()
}

/// Whether `p` is on an area, a line, a symbol or a border.
fn is_on(object: &Object, p: Point, scale: f32) -> bool {
    if let Shape::Compass { size } = object.shape {
        return distance(object.anchor, p) <= size / 2.0;
    }
    if let Some(symbol) = object.symbol_box() {
        return is_in_box(symbol, p, TEXT_REACH / scale);
    }
    if object.kind() == Kind::Border {
        return is_on_border(object, p, scale);
    }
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
    fn places_cannot_be_reshaped() {
        let mut document = Document::default();
        let place = Shape::Place {
            style: Style::Town,
            name: String::new(),
            name_offset: [10.0, 0.0],
        };
        let id = document.add(place, &[[200.0, 200.0]], 1.0);
        let mut editor = Editor::new(document);
        editor.select(Some(id));
        let before = editor.selected().unwrap().points.clone();
        editor.right_click([200.0, 200.0], 1.0);
        editor.double_click([200.0, 200.0], 1.0);
        editor.reverse_selected();
        assert_eq!(editor.selected().unwrap().points, before);
    }

    fn place(editor: &mut Editor, style: Style, p: Point) -> ObjectId {
        editor.set_tool(Tool::Place(style));
        assert!(editor.press(p, 1.0));
        editor.release(1.0);
        editor.set_tool(Tool::Select);
        editor.selected().expect("a new place is selected").id
    }

    fn named(editor: &mut Editor, style: Style, p: Point, name: &str) -> ObjectId {
        let id = place(editor, style, p);
        rename(editor, name);
        editor.finish_change();
        id
    }

    fn rename(editor: &mut Editor, new: &str) {
        let mut shape = editor.selected().unwrap().shape.clone();
        match &mut shape {
            Shape::Place { name, .. } => *name = new.to_owned(),
            Shape::Label { text, .. } => *text = new.to_owned(),
            Shape::Country { name, .. } => *name = new.to_owned(),
            Shape::Title { text, .. } => *text = new.to_owned(),
            _ => panic!("not something with a name"),
        }
        editor.set_shape(shape);
    }

    /// The middle of the first letter of an object.
    fn letter(editor: &Editor, id: ObjectId) -> Point {
        let corners = editor.document().get(id).unwrap().lettering()[0].corners();
        std::array::from_fn(|k| corners.iter().map(|c| c[k]).sum::<f32>() / 4.0)
    }

    fn label(editor: &mut Editor, from: Point, to: Point) -> ObjectId {
        draw(editor, Kind::Label, &[from, to])
    }

    #[test]
    fn places_are_added_where_released() {
        let mut editor = Editor::default();
        for style in [Style::City, Style::Town, Style::Castle] {
            editor.set_tool(Tool::Place(style));
            editor.press([100.0, 100.0], 1.0);
            editor.release(1.0);
            let object = editor.selected().unwrap().clone();
            assert!(matches!(object.shape, Shape::Place { style: s, .. } if s == style));
            assert_eq!(object.map_points(), [[100.0, 100.0]]);
            assert!(editor.take_naming() && !editor.take_naming());

            editor.press([100.0, 100.0], 1.0);
            editor.drag([150.0, 120.0], 1.0);
            editor.drag([300.0, 200.0], 1.0);
            editor.release(1.0);
            assert_eq!(editor.selected().unwrap().anchor, [300.0, 200.0]);
        }
        assert_eq!(kinds(&editor).len(), 6);
        editor.undo();
        assert_eq!(kinds(&editor).len(), 5);
    }

    #[test]
    fn placing_can_be_cancelled() {
        let mut editor = Editor::default();
        editor.set_tool(Tool::Place(Style::City));
        editor.press([100.0, 100.0], 1.0);
        editor.cancel();
        editor.drag([120.0, 100.0], 1.0);
        editor.release(1.0);
        assert!(kinds(&editor).is_empty() && !editor.document().is_unsaved());
        assert!(!editor.is_naming());
    }

    #[test]
    fn labels_are_drawn_from_left_to_right() {
        let mut editor = Editor::default();
        for (from, to) in [
            ([100.0, 50.0], [500.0, 90.0]),
            ([500.0, 90.0], [100.0, 50.0]),
        ] {
            label(&mut editor, from, to);
            assert!(editor.take_naming());
            let points = editor.selected().unwrap().map_points();
            assert_eq!((points[0], points[1]), ([100.0, 50.0], [500.0, 90.0]));
        }
        // Too short a drag adds nothing.
        editor.set_tool(Tool::Draw(Kind::Label));
        stroke(&mut editor, &[[0.0, 0.0], [5.0, 0.0]]);
        assert!(kinds(&editor).len() == 2 && !editor.is_naming());
    }

    #[test]
    fn labels_start_at_a_similar_size_on_screen() {
        for (scale, expected) in [
            (0.1, 160.0),
            (0.5, 72.0),
            (1.0, 36.0),
            (2.0, 18.0),
            (8.0, 16.0),
        ] {
            let mut editor = Editor::default();
            editor.set_tool(Tool::Draw(Kind::Label));
            editor.press([0.0, 0.0], scale);
            editor.drag([100.0, 0.0], scale);
            editor.drag([300.0, 0.0], scale);
            editor.release(scale);
            let Shape::Label { size, .. } = editor.selected().unwrap().shape else {
                panic!("not a label")
            };
            assert_eq!(size, expected);
        }
    }

    #[test]
    fn text_and_symbols_are_in_front() {
        let mut editor = Editor::default();
        let label = label(&mut editor, [150.0, 450.0], [450.0, 450.0]);
        let town = named(&mut editor, Style::Town, [200.0, 300.0], "Ashford");
        // Lower, so in front of the next one.
        let low = place(&mut editor, Style::Castle, [300.0, 220.0]);
        let high = place(&mut editor, Style::Castle, [300.0, 200.0]);
        let forest = draw(&mut editor, Kind::Forest, &SQUARE);
        draw(&mut editor, Kind::Land, &SQUARE);
        for (p, expected) in [
            ([200.0, 290.0], town),
            (letter(&editor, town), town),
            (letter(&editor, label), label),
            ([300.0, 190.0], low),
            ([300.0, 150.0], high),
            ([400.0, 350.0], forest),
        ] {
            editor.select(None);
            editor.click(p, 1.0);
            assert_eq!(editor.selected().unwrap().id, expected, "{p:?}");
        }

        // A label in front of a symbol.
        editor.select(Some(label));
        let over = label_at(&mut editor, [300.0, 200.0]);
        editor.select(None);
        editor.click(letter(&editor, over), 1.0);
        assert_eq!(editor.selected().unwrap().id, over);
    }

    fn label_at(editor: &mut Editor, p: Point) -> ObjectId {
        label(editor, [p[0] - 20.0, p[1]], [p[0] + 20.0, p[1]])
    }

    #[test]
    fn blank_labels_are_selected_by_their_line() {
        let mut editor = Editor::default();
        for text in ["", "  "] {
            let id = label(&mut editor, [100.0, 100.0], [500.0, 100.0]);
            rename(&mut editor, text);
            editor.select(None);
            editor.click([150.0, 103.0], 1.0);
            assert_eq!(editor.selected().unwrap().id, id);
            editor.delete_selected();
        }
        // With text, only the letters count.
        label(&mut editor, [100.0, 100.0], [500.0, 100.0]);
        editor.select(None);
        editor.click([110.0, 100.0], 1.0);
        assert!(editor.selected().is_none());
    }

    #[test]
    fn names_move_separately() {
        let mut editor = Editor::default();
        let id = named(&mut editor, Style::Town, [200.0, 300.0], "Ashford");
        let start = |editor: &Editor| editor.document().get(id).unwrap().lettering()[0].origin;
        let before = start(&editor);
        let p = letter(&editor, id);
        assert!(editor.press(p, 1.0));
        for k in 1..=10 {
            editor.drag([p[0] - 10.0 * k as f32, p[1] + 5.0 * k as f32], 1.0);
        }
        editor.release(1.0);
        let moved = start(&editor);
        assert!(distance(moved, [before[0] - 100.0, before[1] + 50.0]) < 0.1);
        assert_eq!(editor.selected().unwrap().anchor, [200.0, 300.0]);
        editor.undo();
        assert_eq!(start(&editor), before);
        editor.redo();

        // The symbol takes the name with it.
        assert!(editor.press([200.0, 290.0], 1.0));
        editor.drag([260.0, 290.0], 1.0);
        editor.release(1.0);
        assert_eq!(editor.selected().unwrap().anchor, [260.0, 300.0]);
        assert!(distance(start(&editor), [moved[0] + 60.0, moved[1]]) < 0.1);
    }

    #[test]
    fn labels_can_be_moved_and_reshaped() {
        let mut editor = Editor::default();
        let id = label(&mut editor, [100.0, 100.0], [500.0, 100.0]);
        let points = |editor: &Editor| editor.selected().unwrap().map_points();
        // Two points must remain.
        editor.right_click([100.0, 100.0], 1.0);
        assert_eq!(points(&editor).len(), 2);

        editor.double_click([300.0, 100.0], 1.0);
        assert_eq!(points(&editor).len(), 3);
        editor.press([300.0, 100.0], 1.0);
        editor.drag([300.0, 60.0], 1.0);
        editor.release(1.0);
        assert_eq!(points(&editor)[1], [300.0, 60.0]);
        assert!(letter(&editor, id)[1] < 80.0, "the letters follow");
        editor.undo();
        assert_eq!(points(&editor)[1], [300.0, 100.0]);
        editor.right_click([300.0, 100.0], 1.0);
        assert_eq!(points(&editor).len(), 2);

        let p = letter(&editor, id);
        assert!(editor.press(p, 1.0));
        editor.drag([p[0], p[1] + 70.0], 1.0);
        editor.release(1.0);
        assert!(points(&editor).iter().all(|p| (p[1] - 170.0).abs() < 0.1));

        editor.reverse_selected();
        assert!(editor.selected().unwrap().lettering()[0].direction[0] < -0.9);
    }

    #[test]
    fn text_changes_are_one_step() {
        let mut editor = Editor::default();
        place(&mut editor, Style::Town, [200.0, 300.0]);
        label(&mut editor, [100.0, 100.0], [500.0, 100.0]);
        for object in editor.document().objects().to_vec() {
            editor.select(Some(object.id));
            for text in ["A", "As", "Ash"] {
                rename(&mut editor, text);
            }
            editor.finish_change();
            let changed = editor.selected().unwrap().clone();
            assert_eq!(changed.lettering().len(), 3);
            editor.undo();
            assert_eq!(editor.selected(), Some(&object));
            editor.redo();
            assert_eq!(editor.selected(), Some(&changed));
        }
    }

    #[test]
    fn size_and_spacing_changes_are_one_step() {
        let mut editor = Editor::default();
        label(&mut editor, [100.0, 100.0], [500.0, 100.0]);
        let before = editor.selected().unwrap().shape.clone();
        for k in 0..10 {
            let mut shape = editor.selected().unwrap().shape.clone();
            if let Shape::Label { size, tracking, .. } = &mut shape {
                (*size, *tracking) = (50.0 + k as f32, k as f32);
            }
            editor.set_shape(shape);
        }
        editor.finish_change();
        assert_ne!(editor.selected().unwrap().shape, before);
        editor.undo();
        assert_eq!(editor.selected().unwrap().shape, before);
    }

    #[test]
    fn changing_style_keeps_everything_else() {
        let mut editor = Editor::default();
        let id = named(&mut editor, Style::Town, [200.0, 300.0], "Ashford");
        editor.set_notes("Old".to_owned());
        editor.finish_change();
        let before = editor.selected().unwrap().clone();
        editor.set_style(Style::City);
        let after = editor.selected().unwrap().clone();
        let Shape::Place {
            style,
            name,
            name_offset,
        } = &after.shape
        else {
            panic!("not a place")
        };
        assert_eq!((*style, name.as_str()), (Style::City, "Ashford"));
        assert_eq!(*name_offset, Style::City.default_name_offset());
        assert_eq!((after.id, after.notes.as_str()), (id, "Old"));
        assert_eq!(after.anchor, before.anchor);
        editor.undo();
        assert_eq!(editor.selected(), Some(&before));

        // A name that was moved stays.
        let p = letter(&editor, id);
        editor.press(p, 1.0);
        editor.drag([p[0], p[1] + 80.0], 1.0);
        editor.release(1.0);
        let moved = editor.selected().unwrap().lettering()[0].origin;
        editor.set_style(Style::Marker);
        assert_eq!(editor.selected().unwrap().lettering()[0].origin, moved);
    }

    const PATH: [Point; 3] = [[120.0, 300.0], [300.0, 330.0], [480.0, 300.0]];

    #[test]
    fn roads_and_relief_are_drawn() {
        let mut editor = Editor::default();
        for (kind, line) in [
            (Kind::Mountains, &SQUARE[..]),
            (Kind::Hills, &SQUARE),
            (Kind::Road, &PATH),
        ] {
            draw(&mut editor, kind, line);
            let object = editor.selected().unwrap().clone();
            assert_eq!(object.kind(), kind);
            assert!(!editor.is_naming());

            // Cancelled or too small.
            let count = kinds(&editor).len();
            editor.set_tool(Tool::Draw(kind));
            editor.press(line[0], 1.0);
            editor.drag(line[1], 1.0);
            editor.cancel();
            editor.release(1.0);
            stroke(&mut editor, &[[0.0, 0.0], [6.0, 0.0], [6.0, 6.0]]);
            editor.set_tool(Tool::Select);
            assert_eq!(kinds(&editor).len(), count);
        }
        let Shape::Road { style } = editor.selected().unwrap().shape else {
            panic!("not a road")
        };
        assert_eq!(style, RoadStyle::Road);
    }

    #[test]
    fn roads_are_in_front_of_areas() {
        let mut editor = Editor::default();
        let road = draw(&mut editor, Kind::Road, &PATH);
        let town = place(&mut editor, Style::Town, [480.0, 300.0]);
        let mountains = draw(&mut editor, Kind::Mountains, &SQUARE);
        draw(&mut editor, Kind::Land, &SQUARE);
        let mut pick = |p: Point| {
            editor.select(None);
            editor.click(p, 1.0);
            editor.selected().unwrap().id
        };
        assert_eq!(pick([300.0, 334.0]), road);
        assert_eq!(pick([480.0, 290.0]), town);
        assert_eq!(pick([300.0, 400.0]), mountains);

        // Trees are in front of relief, and hills in front of mountains.
        for kind in [Kind::Hills, Kind::Forest] {
            let id = draw(&mut editor, kind, &SQUARE);
            editor.select(None);
            editor.click([300.0, 400.0], 1.0);
            assert_eq!(editor.selected().unwrap().id, id);
            editor.select(None);
            editor.click([300.0, 334.0], 1.0);
            assert_eq!(editor.selected().unwrap().id, road);
        }
    }

    #[test]
    fn roads_and_relief_can_be_reshaped() {
        for (kind, line, minimum) in [
            (Kind::Road, &PATH[..], 2),
            (Kind::Mountains, &SQUARE, 3),
            (Kind::Hills, &SQUARE, 3),
        ] {
            let mut editor = Editor::default();
            draw(&mut editor, kind, line);
            let points = |editor: &Editor| editor.selected().unwrap().map_points();
            let [x, y] = points(&editor)[1];
            editor.press([x, y], 1.0);
            editor.drag([x + 30.0, y + 20.0], 1.0);
            editor.release(1.0);
            assert_eq!(points(&editor)[1], [x + 30.0, y + 20.0]);
            editor.undo();
            assert_eq!(points(&editor)[1], [x, y]);
            for _ in 0..6 {
                let p = points(&editor)[0];
                editor.right_click(p, 1.0);
            }
            assert_eq!(points(&editor).len(), minimum);
        }
    }

    #[test]
    fn roads_become_trails() {
        let mut editor = Editor::default();
        draw(&mut editor, Kind::Road, &PATH);
        editor.set_notes("The king's way".to_owned());
        editor.finish_change();
        let before = editor.selected().unwrap().clone();
        editor.set_road_style(RoadStyle::Trail);
        let after = editor.selected().unwrap().clone();
        let mut expected = before.as_ref().clone();
        expected.shape = Shape::Road {
            style: RoadStyle::Trail,
        };
        assert_eq!(*after, expected);
        editor.undo();
        assert_eq!(editor.selected(), Some(&before));

        // Nothing else can become one.
        draw(&mut editor, Kind::River, &PATH);
        editor.set_road_style(RoadStyle::Trail);
        assert_eq!(editor.selected().unwrap().kind(), Kind::River);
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

    /// A rectangle, with points close enough together to have straight sides.
    fn outline(min: Point, max: Point) -> Vec<Point> {
        let corners = [min, [max[0], min[1]], max, [min[0], max[1]]];
        (0..40)
            .map(|i| {
                let (a, b, t) = (
                    corners[i / 10],
                    corners[(i / 10 + 1) % 4],
                    (i % 10) as f32 / 10.0,
                );
                std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t)
            })
            .collect()
    }

    /// Land from 0 to 1000 each way.
    fn mainland() -> Document {
        let mut map = Document::default();
        map.add(Shape::Land, &outline([0.0, 0.0], [1000.0, 1000.0]), 0.0);
        map
    }

    fn pick(editor: &mut Editor, p: Point) -> Option<ObjectId> {
        editor.select(None);
        editor.click(p, 1.0);
        editor.selected().map(|o| o.id)
    }

    fn color(editor: &Editor) -> CountryColor {
        match editor.selected().unwrap().shape {
            Shape::Country { color, .. } => color,
            _ => panic!("not a country"),
        }
    }

    #[test]
    fn countries_are_drawn() {
        let mut editor = Editor::default();
        let mut colors = Vec::new();
        for _ in 0..8 {
            draw(&mut editor, Kind::Country, &SQUARE);
            assert_eq!(editor.selected().unwrap().kind(), Kind::Country);
            assert!(editor.take_naming());
            assert!(!colors.contains(&color(&editor)));
            colors.push(color(&editor));
        }
        editor.undo();
        assert_eq!(kinds(&editor).len(), 7);

        let mut editor = Editor::default();
        editor.set_tool(Tool::Draw(Kind::Country));
        stroke(&mut editor, &[[0.0, 0.0], [7.0, 0.0], [7.0, 7.0]]);
        editor.press([0.0, 0.0], 1.0);
        editor.drag([300.0, 0.0], 1.0);
        editor.drag([300.0, 300.0], 1.0);
        editor.cancel();
        editor.release(1.0);
        assert!(kinds(&editor).is_empty() && !editor.is_naming());
        assert!(!editor.document().is_unsaved());
    }

    #[test]
    fn countries_are_selected_by_their_land() {
        let mut map = mainland();
        let land = map.objects()[0].id;
        let back = map.add_country(&outline([-300.0, 100.0], [600.0, 900.0]), 0.0);
        let front = map.add_country(&outline([400.0, 100.0], [900.0, 900.0]), 0.0);
        let forest = map.add(Shape::Forest, &outline([100.0, 200.0], [300.0, 400.0]), 0.0);
        let lake = map.add(Shape::Lake, &outline([100.0, 500.0], [300.0, 800.0]), 0.0);
        let river = map.add(Shape::River, &[[500.0, 200.0], [700.0, 200.0]], 0.0);
        let style = RoadStyle::Road;
        let road = map.add(
            Shape::Road { style },
            &[[500.0, 300.0], [700.0, 300.0]],
            0.0,
        );
        let woods = map.add(Shape::Forest, &outline([850.0, 400.0], [950.0, 600.0]), 0.0);
        let mut editor = Editor::new(map);
        let town = named(&mut editor, Style::Town, [700.0, 600.0], "");
        for (p, expected) in [
            // Bare land, also where the countries overlap.
            ([50.0, 450.0], Some(back)),
            ([750.0, 450.0], Some(front)),
            ([500.0, 450.0], Some(front)),
            ([950.0, 800.0], Some(land)),
            // Things on the land.
            ([200.0, 300.0], Some(forest)),
            ([200.0, 650.0], Some(lake)),
            ([600.0, 200.0], Some(river)),
            ([600.0, 300.0], Some(road)),
            ([700.0, 590.0], Some(town)),
            // The coast.
            ([4.0, 450.0], Some(land)),
            ([-4.0, 450.0], Some(land)),
            // The sea, both inside the outline and on it.
            ([-150.0, 450.0], None),
            ([-300.0, 450.0], None),
            // A border in a forest, beside it, and one hidden by the front country.
            ([904.0, 500.0], Some(front)),
            ([920.0, 500.0], Some(woods)),
            ([600.0, 450.0], Some(front)),
            // A border with the other country beyond it.
            ([397.0, 450.0], Some(front)),
            ([200.0, 103.0], Some(back)),
        ] {
            assert_eq!(pick(&mut editor, p), expected, "{p:?}");
        }
    }

    #[test]
    fn countries_are_selected_by_their_names() {
        let mut editor = Editor::new(mainland());
        let id = draw(&mut editor, Kind::Country, &SQUARE);
        rename(&mut editor, "Oz");
        editor.finish_change();
        let p = letter(&editor, id);
        draw(&mut editor, Kind::Forest, &SQUARE);
        assert_eq!(pick(&mut editor, p), Some(id));
    }

    #[test]
    fn countries_can_be_changed_with_the_mouse() {
        let mut editor = Editor::new(mainland());
        let id = draw(&mut editor, Kind::Country, &SQUARE);
        rename(&mut editor, "Far Oz");
        editor.finish_change();
        let name = |editor: &Editor| editor.document().get(id).unwrap().lettering()[0].origin;
        let points = |editor: &Editor| editor.document().get(id).unwrap().map_points();
        let before = editor.selected().unwrap().clone();
        let (old_name, old_points) = (name(&editor), points(&editor));
        let drag = |editor: &mut Editor, from: Point, by: Point| {
            assert!(editor.press(from, 1.0));
            for k in 1..=10 {
                let t = k as f32 / 10.0;
                editor.drag([from[0] + by[0] * t, from[1] + by[1] * t], 1.0);
            }
            editor.release(1.0);
        };
        let near = |a: Point, b: Point, by: Point| distance(a, [b[0] + by[0], b[1] + by[1]]) < 0.1;

        // The name, by a letter or by the space between its words.
        let letters = before.lettering();
        let gap = (3..letters.len())
            .map(|i| {
                [
                    (letters[i - 1].corners()[1][0] + letters[i].origin[0]) / 2.0,
                    letters[i].origin[1] - 5.0,
                ]
            })
            .next()
            .unwrap();
        for p in [letter(&editor, id), gap] {
            drag(&mut editor, p, [-20.0, 60.0]);
            assert!(near(name(&editor), old_name, [-20.0, 60.0]));
            assert_eq!(points(&editor), old_points);
            editor.undo();
            assert_eq!(editor.selected(), Some(&before));
        }
        // All of it.
        drag(&mut editor, [300.0, 450.0], [50.0, 30.0]);
        assert!(near(name(&editor), old_name, [50.0, 30.0]));
        let moved = points(&editor);
        assert!(
            moved
                .iter()
                .zip(&old_points)
                .all(|(a, b)| near(*a, *b, [50.0, 30.0]))
        );
        assert!(editor.document().objects()[0] == mainland().objects()[0]);
        editor.undo();
        // A point.
        drag(&mut editor, old_points[1], [40.0, -40.0]);
        assert!(near(points(&editor)[1], old_points[1], [40.0, -40.0]));
        assert!(near(name(&editor), old_name, [0.0, 0.0]));
        editor.undo();
        assert_eq!(editor.selected(), Some(&before));

        for _ in 0..4 {
            let p = points(&editor)[0];
            editor.right_click(p, 1.0);
        }
        assert_eq!(points(&editor).len(), 3);
        let count = kinds(&editor).len();
        editor.delete_selected();
        assert_eq!(kinds(&editor).len(), count - 1);
        editor.undo();
        assert_eq!(points(&editor).len(), 3);
    }

    #[test]
    fn changes_to_countries_are_one_step() {
        let mut editor = Editor::default();
        let first = draw(&mut editor, Kind::Country, &SQUARE);
        editor.set_notes("Old kingdom".to_owned());
        editor.finish_change();
        draw(&mut editor, Kind::Country, &SQUARE);
        editor.select(Some(first));
        let before = editor.document().objects().to_vec();
        let changes: [fn(&mut Editor); 4] = [
            |e| {
                rename(e, "O");
                rename(e, "Oz");
                e.finish_change();
            },
            |e| {
                for new in [30.0, 50.0] {
                    let mut shape = e.selected().unwrap().shape.clone();
                    if let Shape::Country { size, .. } = &mut shape {
                        *size = new;
                    }
                    e.set_shape(shape);
                }
                e.finish_change();
            },
            |e| e.set_color(CountryColor::Gray),
            |e| e.bring_to_front(),
        ];
        for (i, change) in changes.into_iter().enumerate() {
            change(&mut editor);
            assert_ne!(editor.document().objects(), before, "{i}");
            let object = editor.selected().unwrap();
            assert_eq!((object.id, &*object.notes), (first, "Old kingdom"));
            assert_eq!(object.points, before[0].points);
            editor.undo();
            assert_eq!(editor.document().objects(), before, "{i}");
        }
        assert!(editor.can_bring_to_front());
        editor.bring_to_front();
        assert!(!editor.can_bring_to_front());
        assert_eq!(pick(&mut editor, [300.0, 300.0]), None, "it has no land");
    }

    fn drag_by(editor: &mut Editor, from: Point, by: Point) {
        assert!(editor.press(from, 1.0));
        for k in 1..=10 {
            let t = k as f32 / 10.0;
            editor.drag([from[0] + by[0] * t, from[1] + by[1] * t], 1.0);
        }
        editor.release(1.0);
    }

    /// Draws a border from (100, 100) to (900, 700).
    fn framed(map: Document) -> Editor {
        let mut editor = Editor::new(map);
        editor.set_tool(Tool::Draw(Kind::Border));
        drag_by(&mut editor, [900.0, 100.0], [-800.0, 600.0]);
        editor.set_tool(Tool::Select);
        editor
    }

    fn area(editor: &Editor) -> [Point; 2] {
        editor.document().border().unwrap().border_box().unwrap()
    }

    #[test]
    fn borders_are_drawn() {
        let mut editor = framed(Document::default());
        assert_eq!(area(&editor), [[100.0, 100.0], [900.0, 700.0]]);
        assert_eq!(editor.selected().unwrap().kind(), Kind::Border);
        editor.set_border_style(BorderStyle::Lines);
        editor.set_notes("Frame".to_owned());
        editor.finish_change();
        let first = editor.selected().unwrap().clone();

        // Drawing again moves it.
        editor.select(None);
        editor.set_tool(Tool::Draw(Kind::Border));
        drag_by(&mut editor, [0.0, 0.0], [400.0, 300.0]);
        assert_eq!(area(&editor), [[0.0, 0.0], [400.0, 300.0]]);
        let second = editor.selected().unwrap();
        assert_eq!(
            (second.id, &second.shape, &second.notes),
            (first.id, &first.shape, &first.notes)
        );
        assert_eq!(kinds(&editor), [Kind::Border]);
        editor.undo();
        assert_eq!(editor.document().border(), Some(&first));

        // Too small, cancelled or not dragged at all.
        drag_by(&mut editor, [0.0, 0.0], [190.0, 900.0]);
        editor.press([0.0, 0.0], 1.0);
        editor.release(1.0);
        editor.press([0.0, 0.0], 1.0);
        editor.drag([500.0, 400.0], 1.0);
        assert_eq!(editor.drawing().unwrap().len(), 5);
        editor.cancel();
        editor.release(1.0);
        assert_eq!(editor.document().border(), Some(&first));
    }

    #[test]
    fn borders_can_be_resized() {
        let mut editor = framed(mainland());
        let before = editor.document().objects().to_vec();
        let handles = editor.selected().unwrap().handles();
        assert_eq!(handles.len(), 8);
        for p in handles {
            drag_by(&mut editor, p, [30.0, 20.0]);
            // Sides at the handle have moved.
            let moved =
                |v: f32, side: f32, k: usize| side + if v == side { [30.0, 20.0][k] } else { 0.0 };
            let expected = [
                [moved(p[0], 100.0, 0), moved(p[1], 100.0, 1)],
                [moved(p[0], 900.0, 0), moved(p[1], 700.0, 1)],
            ];
            assert_eq!(area(&editor), expected, "{p:?}");
            assert_eq!(editor.document().objects()[0], before[0]);
            editor.undo();
            assert_eq!(editor.document().objects(), before);
        }
        // Neither side can pass the other.
        drag_by(&mut editor, [100.0, 100.0], [2000.0, 2000.0]);
        assert_eq!(area(&editor), [[700.0, 500.0], [900.0, 700.0]]);
        editor.undo();
        drag_by(&mut editor, [900.0, 400.0], [-2000.0, 0.0]);
        assert_eq!(area(&editor), [[100.0, 100.0], [300.0, 700.0]]);
    }

    #[test]
    fn borders_can_be_moved_and_changed() {
        let mut editor = framed(mainland());
        let before = editor.document().objects().to_vec();
        let changes: [fn(&mut Editor); 3] = [
            |e| drag_by(e, [300.0, 80.0], [50.0, -40.0]),
            |e| e.set_border_style(BorderStyle::Scale),
            |e| e.delete_selected(),
        ];
        for (i, change) in changes.into_iter().enumerate() {
            change(&mut editor);
            assert_ne!(editor.document().objects(), before, "{i}");
            if i == 0 {
                assert_eq!(area(&editor), [[150.0, 60.0], [950.0, 660.0]]);
            }
            editor.undo();
            assert_eq!(editor.document().objects(), before, "{i}");
            editor.select(Some(before[1].id));
        }
        // It stays a rectangle.
        editor.double_click([300.0, 100.0], 1.0);
        editor.right_click([100.0, 100.0], 1.0);
        assert_eq!(editor.document().objects(), before);
        // Dragging inside it pans.
        assert!(!editor.press([500.0, 400.0], 1.0));
    }

    #[test]
    fn only_what_is_inside_the_border_is_selected() {
        let mut editor = framed(mainland());
        let objects = editor.document().objects();
        let (land, border) = (objects[0].id, objects[1].id);
        for (p, expected) in [
            ([500.0, 400.0], Some(land)),
            ([110.0, 400.0], Some(land)),
            ([103.0, 400.0], Some(border)),
            ([80.0, 400.0], Some(border)),
            ([920.0, 720.0], Some(border)),
            ([30.0, 400.0], None),
            ([500.0, 900.0], None),
        ] {
            assert_eq!(pick(&mut editor, p), expected, "{p:?}");
        }
    }

    #[test]
    fn ornaments_are_added_and_changed() {
        let mut editor = Editor::default();
        for (tool, kind) in [(Tool::Compass, Kind::Compass), (Tool::Title, Kind::Title)] {
            editor.set_tool(tool);
            editor.press([300.0, 300.0], 1.0);
            editor.drag([400.0, 350.0], 1.0);
            editor.release(1.0);
            editor.set_tool(Tool::Select);
            let new = editor.selected().unwrap().clone();
            assert_eq!((new.kind(), new.anchor), (kind, [400.0, 350.0]));
            assert_eq!(editor.take_naming(), kind == Kind::Title);

            drag_by(&mut editor, [410.0, 355.0], [100.0, 100.0]);
            assert_eq!(editor.selected().unwrap().anchor, [500.0, 450.0]);
            editor.undo();
            for larger in [90.0, 120.0] {
                let mut shape = editor.selected().unwrap().shape.clone();
                if let Shape::Compass { size } | Shape::Title { size, .. } = &mut shape {
                    *size = larger;
                }
                editor.set_shape(shape);
            }
            editor.finish_change();
            assert_ne!(editor.selected(), Some(&new));
            editor.undo();
            assert_eq!(editor.selected(), Some(&new));
            if kind == Kind::Title {
                for text in ["", "O", "Oz"] {
                    rename(&mut editor, text);
                }
                editor.finish_change();
                assert_eq!(editor.selected().unwrap().lettering().len(), 2);
                editor.undo();
                assert_eq!(editor.selected(), Some(&new));
            }
            // Its only point cannot be changed.
            editor.double_click([400.0, 350.0], 1.0);
            editor.right_click([400.0, 350.0], 1.0);
            assert_eq!(editor.selected(), Some(&new));
            editor.delete_selected();
            assert!(kinds(&editor).is_empty());
        }
    }

    #[test]
    fn ornaments_are_selected_in_order() {
        let mut map = mainland();
        let compass = map.add(Shape::Compass { size: 300.0 }, &[[300.0, 300.0]], 1.0);
        let title = Shape::Title {
            text: String::new(),
            size: 60.0,
        };
        let title = map.add(title, &[[700.0, 700.0]], 1.0);
        let land = map.objects()[0].id;
        let mut editor = Editor::new(map);
        let town = named(&mut editor, Style::Town, [300.0, 300.0], "");
        let hidden = named(&mut editor, Style::Town, [700.0, 710.0], "");
        let name = label(&mut editor, [200.0, 400.0], [400.0, 400.0]);
        let letter = letter(&editor, name);
        for (p, expected) in [
            ([220.0, 250.0], compass),
            // A corner of its box.
            ([160.0, 160.0], land),
            ([300.0, 290.0], town),
            (letter, name),
            ([700.0, 700.0], title),
        ] {
            assert_eq!(pick(&mut editor, p), Some(expected), "{p:?}");
        }
        assert_ne!(pick(&mut editor, [700.0, 700.0]), Some(hidden));
    }

    #[test]
    fn locking_is_one_step() {
        let mut editor = Editor::default();
        draw(&mut editor, Kind::Land, &SQUARE);
        editor.set_notes("Old".to_owned());
        editor.set_locked(true);
        let locked = editor.selected().unwrap().clone();
        assert!(locked.locked && locked.notes == "Old");
        editor.set_locked(false);
        let unlocked = editor.selected().unwrap().clone();
        assert!(!unlocked.locked && unlocked.id == locked.id);
        editor.undo();
        assert_eq!(editor.selected(), Some(&locked));
        editor.undo();
        assert_eq!(editor.selected(), Some(&unlocked));
        editor.undo();
        assert_eq!(editor.selected().unwrap().notes, "");
    }

    /// One object of each sort, and a position to drag it from.
    fn lockable() -> Vec<(Editor, Point)> {
        let mut all = Vec::new();
        for (kind, line) in [
            (Kind::Land, &SQUARE[..]),
            (Kind::Country, &SQUARE[..]),
            (
                Kind::River,
                &[[100.0, 100.0], [300.0, 110.0], [500.0, 300.0]],
            ),
            (
                Kind::Label,
                &[[100.0, 100.0], [300.0, 140.0], [500.0, 100.0]],
            ),
        ] {
            let mut editor = Editor::default();
            draw(&mut editor, kind, line);
            let mut from = editor.selected().unwrap().map_points()[1];
            if kind == Kind::Country {
                rename(&mut editor, "Oz");
                editor.finish_change();
                let id = editor.selected().unwrap().id;
                from = letter(&editor, id);
            }
            all.push((editor, from));
        }
        let mut editor = Editor::default();
        let id = named(&mut editor, Style::Town, [300.0, 300.0], "Oz");
        let name = letter(&editor, id);
        all.push((editor, name));
        for tool in [Tool::Compass, Tool::Title] {
            let mut editor = Editor::default();
            editor.set_tool(tool);
            editor.press([300.0, 300.0], 1.0);
            editor.release(1.0);
            editor.set_tool(Tool::Select);
            all.push((editor, [300.0, 300.0]));
        }
        all.push((framed(Document::default()), [100.0, 100.0]));
        all
    }

    #[test]
    fn locked_objects_do_not_change() {
        for (mut editor, from) in lockable() {
            editor.set_locked(true);
            let locked = editor.selected().unwrap().clone();
            let kind = locked.kind();
            // Anywhere on it: its name or a point, its middle and its line.
            let mut on_it = locked.map_points();
            on_it.extend(locked.line().into_iter().step_by(40));
            on_it.extend([from, [300.0, 300.0], [300.0, 440.0]]);
            for p in on_it {
                assert!(!editor.press(p, 1.0), "{kind:?} pans from {p:?}");
                editor.drag([p[0] + 50.0, p[1] + 50.0], 1.0);
                editor.release(1.0);
                editor.double_click(p, 1.0);
                editor.right_click(p, 1.0);
            }
            editor.reverse_selected();
            editor.delete_selected();
            if kind == Kind::Border {
                editor.select(None);
                editor.set_tool(Tool::Draw(Kind::Border));
                drag_by(&mut editor, [0.0, 0.0], [500.0, 400.0]);
                editor.set_tool(Tool::Select);
            }
            assert_eq!(editor.selected(), Some(&locked), "{kind:?}");
            assert_eq!(editor.document().objects().len(), 1);

            // All of it works again once unlocked.
            editor.set_locked(false);
            let before = editor.selected().unwrap().clone();
            drag_by(&mut editor, from, [30.0, 20.0]);
            assert_ne!(editor.selected(), Some(&before), "{kind:?}");
            editor.delete_selected();
            assert!(kinds(&editor).is_empty(), "{kind:?}");
        }
    }

    #[test]
    fn locked_objects_can_be_selected_and_described() {
        let mut editor = Editor::new(mainland());
        editor.select(Some(editor.document().objects()[0].id));
        editor.set_locked(true);
        let land = editor.selected().unwrap().id;
        assert_eq!(pick(&mut editor, [500.0, 500.0]), Some(land));
        // Drawing on top of it still works.
        let country = draw(&mut editor, Kind::Country, &SQUARE);
        editor.set_locked(true);
        assert_eq!(pick(&mut editor, [300.0, 300.0]), Some(country));

        rename(&mut editor, "Oz");
        editor.set_notes("Emerald".to_owned());
        editor.finish_change();
        editor.set_color(CountryColor::Gray);
        let object = editor.selected().unwrap();
        assert!(object.locked && object.notes == "Emerald");
        assert!(
            matches!(&object.shape, Shape::Country { name, color: CountryColor::Gray, .. } if name == "Oz")
        );
        for (mut editor, _) in lockable() {
            editor.set_locked(true);
            let mut shape = editor.selected().unwrap().shape.clone();
            match &mut shape {
                Shape::Label { size, .. }
                | Shape::Country { size, .. }
                | Shape::Title { size, .. }
                | Shape::Compass { size } => *size += 5.0,
                Shape::Place { style, .. } => *style = Style::Castle,
                Shape::Border { style } => *style = BorderStyle::Lines,
                _ => continue,
            }
            editor.set_shape(shape.clone());
            editor.finish_change();
            let object = editor.selected().unwrap();
            assert!(object.locked && object.shape == shape);
        }
    }

    fn ids(editor: &Editor) -> Vec<ObjectId> {
        editor.selection().map(|o| o.id).collect()
    }

    /// Land, a forest and a town on it, and a distant river, none selected.
    fn several() -> (Editor, [ObjectId; 4]) {
        let mut map = Document::default();
        let land = map.add(Shape::Land, &SQUARE[..4], 1.0);
        let wood = [
            [150.0, 150.0],
            [300.0, 150.0],
            [300.0, 300.0],
            [150.0, 300.0],
        ];
        let forest = map.add(Shape::Forest, &wood, 1.0);
        let town = Shape::Place {
            style: Style::Town,
            name: "Harbor".to_owned(),
            name_offset: [60.0, 0.0],
        };
        let town = map.add(town, &[[460.0, 400.0]], 1.0);
        let river = map.add(Shape::River, &[[900.0, 100.0], [1100.0, 300.0]], 1.0);
        map.commit();
        (Editor::new(map), [land, forest, town, river])
    }

    #[test]
    fn several_objects_are_selected() {
        let (mut editor, [land, forest, town, river]) = several();
        editor.click_to_add([200.0, 200.0], 1.0);
        assert_eq!(editor.selected().unwrap().id, forest);
        editor.click_to_add([460.0, 400.0], 1.0);
        assert_eq!(ids(&editor), [forest, town]);
        assert!(editor.selected().is_none());
        editor.click_to_add([1500.0, 900.0], 1.0);
        assert_eq!(ids(&editor), [forest, town]);
        editor.click_to_add([200.0, 200.0], 1.0);
        assert_eq!(ids(&editor), [town]);
        editor.set_locked(true);
        // Other tools do not select.
        editor.set_tool(Tool::Draw(Kind::Lake));
        editor.click_to_add([200.0, 200.0], 1.0);
        assert_eq!(ids(&editor), [town]);
        editor.select_all();
        assert_eq!(editor.tool(), Tool::Select);
        assert_eq!(ids(&editor), [land, forest, river]);
        editor.click_to_add([460.0, 400.0], 1.0);
        assert_eq!(ids(&editor), [land, forest, town, river]);
        editor.click([200.0, 200.0], 1.0);
        assert_eq!(ids(&editor), [forest]);
        editor.cancel();
        assert!(ids(&editor).is_empty());
    }

    #[test]
    fn undoing_keeps_the_rest_of_the_selection() {
        let (mut editor, all) = several();
        let lake = draw(&mut editor, Kind::Lake, &SQUARE);
        editor.select_all();
        assert!(editor.is_selected(lake));
        editor.undo();
        assert_eq!(ids(&editor), all);
    }

    #[test]
    fn several_objects_move_together() {
        let (mut editor, [_, _, town, river]) = several();
        editor.select(Some(river));
        editor.set_locked(true);
        let before = editor.document().objects().to_vec();
        editor.select_all();
        editor.click_to_add([900.0, 100.0], 1.0);
        assert_eq!(ids(&editor).len(), 4);
        assert!(!editor.press([900.0, 100.0], 1.0), "a locked object pans");
        assert!(!editor.press([700.0, 700.0], 1.0), "the sea pans");
        // From a point, the middle and a name.
        let corner = before[0].map_points()[2];
        for from in [corner, [400.0, 200.0], letter(&editor, town)] {
            drag_by(&mut editor, from, [30.0, 20.0]);
            for (old, new) in before.iter().zip(editor.document().objects()) {
                let by = if old.id == river {
                    [0.0; 2]
                } else {
                    [30.0, 20.0]
                };
                let to = old.anchor;
                let to = [to[0] + by[0], to[1] + by[1]];
                assert!(distance(new.anchor, to) < 1e-3, "{from:?}");
                assert!(new.points == old.points && new.shape == old.shape);
            }
            editor.undo();
            assert_eq!(editor.document().objects(), before);
        }
        // Points cannot be added or removed.
        editor.double_click(before[0].line()[20], 1.0);
        editor.right_click(corner, 1.0);
        editor.reverse_selected();
        assert!(editor.press(corner, 1.0));
        editor.drag([900.0, 900.0], 1.0);
        editor.cancel();
        editor.release(1.0);
        assert_eq!(editor.document().objects(), before);
        assert_eq!(ids(&editor).len(), 4);
    }

    #[test]
    fn several_objects_are_deleted_and_locked() {
        let (mut editor, [land, forest, town, river]) = several();
        let before = editor.document().objects().to_vec();
        editor.select_all();
        editor.set_locked(true);
        assert!(editor.document().objects().iter().all(|o| o.locked));
        editor.delete_selected();
        assert_eq!(ids(&editor), [land, forest, town, river]);
        editor.undo();
        assert_eq!(editor.document().objects(), before);

        editor.select(Some(land));
        editor.set_locked(true);
        let before = editor.document().objects().to_vec();
        editor.select_all();
        editor.click_to_add([400.0, 200.0], 1.0);
        assert_eq!(ids(&editor), [land, forest, town, river]);
        editor.delete_selected();
        assert_eq!(kinds(&editor), [Kind::Land]);
        assert_eq!(ids(&editor), [land]);
        editor.undo();
        assert_eq!(editor.document().objects(), before);
    }

    fn select_box(editor: &mut Editor, a: Point, b: Point) {
        assert!(editor.press_to_box(a));
        editor.drag(b, 1.0);
        assert_eq!(editor.boxing(), Some([a, b]));
        editor.release(1.0);
    }

    #[test]
    fn boxes_select_what_is_inside() {
        let (mut editor, [land, forest, town, river]) = several();
        // The town's name sticks out, and so does the land.
        select_box(&mut editor, [530.0, 480.0], [120.0, 120.0]);
        assert_eq!(ids(&editor), [forest, town]);
        // Adds to the selection, and crossing is not enough.
        select_box(&mut editor, [850.0, 50.0], [1000.0, 350.0]);
        assert_eq!(ids(&editor), [forest, town]);
        select_box(&mut editor, [850.0, 50.0], [1150.0, 350.0]);
        assert_eq!(ids(&editor), [forest, town, river]);
        editor.press_to_box([0.0, 0.0]);
        editor.drag([2000.0, 2000.0], 1.0);
        editor.cancel();
        editor.release(1.0);
        assert_eq!(ids(&editor), [forest, town, river]);
        editor.select(Some(land));
        editor.set_locked(true);
        editor.select(None);
        select_box(&mut editor, [-50.0, -50.0], [600.0, 600.0]);
        assert_eq!(ids(&editor), [forest, town]);
        editor.set_tool(Tool::Draw(Kind::Land));
        assert!(!editor.press_to_box([0.0, 0.0]));

        for (mut editor, _) in lockable() {
            let object = editor.selected().unwrap().clone();
            let [min, max] = object.extent();
            editor.select(None);
            select_box(&mut editor, min.map(|v| v + 1.0), max);
            assert!(ids(&editor).is_empty(), "{:?}", object.kind());
            select_box(&mut editor, min, max);
            assert_eq!(ids(&editor), [object.id], "{:?}", object.kind());
        }
    }

    #[test]
    fn everything_on_land_is_selected() {
        let (mut editor, [land, forest, town, _]) = several();
        // Past the coast, to another island, and entirely on land.
        let line = [[300.0, 350.0], [400.0, 340.0], [560.0, 350.0]];
        let river = draw(&mut editor, Kind::River, &line);
        let line = [[400.0, 250.0], [600.0, 240.0], [900.0, 250.0]];
        let far = draw(&mut editor, Kind::Road, &line);
        let line = [[200.0, 400.0], [300.0, 450.0], [400.0, 450.0]];
        let near = draw(&mut editor, Kind::Road, &line);
        let outline = SQUARE.map(|p| [p[0] - 40.0, p[1]]);
        let country = draw(&mut editor, Kind::Country, &outline);
        let outline = SQUARE.map(|p| p.map(|v| v * 2.0 - 150.0));
        let empire = draw(&mut editor, Kind::Country, &outline);
        let name = label(&mut editor, [150.0, 350.0], [350.0, 350.0]);
        let sea = label(&mut editor, [480.0, 600.0], [900.0, 600.0]);
        editor.set_tool(Tool::Draw(Kind::Border));
        drag_by(&mut editor, [-100.0, -100.0], [2000.0, 1500.0]);
        editor.set_tool(Tool::Select);
        assert!(!editor.can_select_on_it(), "the border is selected");
        editor.select(Some(land));
        editor.select_on_it();
        let on_it = [land, forest, town, river, near, country, name];
        assert_eq!(ids(&editor), on_it);
        assert!(![far, empire, sea].iter().any(|&id| editor.is_selected(id)));
        assert!(!editor.can_select_on_it(), "several are selected");
        // A country can have land on it.
        editor.select(Some(empire));
        editor.select_on_it();
        assert!(editor.is_selected(land) && editor.is_selected(town));

        // What is locked is left out.
        for id in [forest, land] {
            editor.select(Some(id));
            editor.set_locked(true);
        }
        editor.select_on_it();
        assert_eq!(ids(&editor), [town, river, near, country, name]);
        let mut editor = Editor::default();
        let land = draw(&mut editor, Kind::Land, &SQUARE);
        editor.set_locked(true);
        editor.select_on_it();
        assert_eq!(ids(&editor), [land]);
    }

    #[test]
    fn objects_are_copied_and_pasted() {
        let (mut editor, all) = several();
        editor.select(Some(all[1]));
        editor.set_notes("Dark".to_owned());
        editor.set_locked(true);
        editor.set_tool(Tool::Draw(Kind::Border));
        drag_by(&mut editor, [-100.0, -100.0], [2000.0, 1500.0]);
        editor.set_tool(Tool::Select);
        assert_eq!(editor.copied(), None);
        editor.select_all();
        editor.click_to_add([200.0, 200.0], 1.0);
        assert_eq!(ids(&editor).len(), 5);
        let text = editor.copied().unwrap();
        let originals = editor.document().objects()[..4].to_vec();
        // Into the same map and into another.
        for mut editor in [editor, Editor::default()] {
            editor.set_tool(Tool::Draw(Kind::Land));
            let before = editor.document().objects().to_vec();
            editor.paste(&text, [3000.0, 2000.0]);
            assert_eq!(editor.tool(), Tool::Select);
            let copies: Vec<_> = editor.selection().cloned().collect();
            assert_eq!(editor.document().objects()[before.len()..], copies);
            let [min, max] = copies.iter().map(|o| o.extent()).reduce(join).unwrap();
            let middle = [(min[0] + max[0]) / 2.0, (min[1] + max[1]) / 2.0];
            assert!(distance(middle, [3000.0, 2000.0]) < 0.1, "{middle:?}");
            let by = originals[0].from_map(copies[0].anchor);
            assert_eq!(copies.len(), originals.len());
            for (copy, original) in copies.iter().zip(&originals) {
                let expected = Object {
                    id: copy.id,
                    anchor: copy.anchor,
                    locked: false,
                    ..original.as_ref().clone()
                };
                assert_eq!(**copy, expected);
                assert!(distance(copy.anchor, original.to_map(by)) < 1e-2);
                assert!(before.iter().all(|o| o.id != copy.id));
            }
            // They can be dragged at once, but nothing is pasted meanwhile.
            let on_it = copies[0].line()[0];
            if editor.document().border().is_none() {
                assert!(editor.press(on_it, 1.0));
                editor.paste(&text, [0.0, 0.0]);
                editor.cancel();
            }
            editor.undo();
            assert_eq!(editor.document().objects(), before);

            let newer = text.replace("\"version\": 5", "\"version\": 6");
            assert_ne!(newer, text);
            let empty = file::encode_objects(&Document::default(), [].iter()).unwrap();
            for wrong in [
                "",
                "Hello",
                "{\"version\": 5}",
                &text[..200],
                &newer,
                &empty,
            ] {
                editor.paste(wrong, [0.0, 0.0]);
            }
            assert_eq!(editor.document().objects(), before);
            editor.select(None);
            assert_eq!(editor.copied(), None);
        }
    }

    #[test]
    fn objects_are_duplicated() {
        let (mut editor, [_, forest, ..]) = several();
        editor.duplicate([20.0, 20.0]);
        assert_eq!(kinds(&editor).len(), 4);
        editor.select(Some(forest));
        editor.set_locked(true);
        let original = editor.selected().unwrap().clone();
        editor.duplicate([20.0, 20.0]);
        let copy = editor.selected().unwrap();
        assert!(copy.id != forest && !copy.locked && copy.kind() == Kind::Forest);
        assert_eq!(copy.anchor, original.to_map([20.0, 20.0]));
        assert_eq!(copy.symbols().len(), original.symbols().len());
        editor.undo();
        assert_eq!(kinds(&editor).len(), 4);

        let mut editor = framed(Document::default());
        editor.duplicate([20.0, 20.0]);
        assert_eq!(kinds(&editor), [Kind::Border]);
        assert!(editor.selected().is_some());
    }
}
