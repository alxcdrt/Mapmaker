//! What a map contains, and the history of changes to it.

use crate::Point;
use crate::geometry::{smooth, wobble};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Size of every map, in map units.
pub const MAP_SIZE: Point = [2000.0, 1400.0];
/// Distance between trees.
pub const TREE_SPACING: f32 = 21.5;
/// Distance between samples on drawn lines.
const STEP: f32 = 1.0;
const UNDO_LIMIT: usize = 500;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ObjectId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Land,
    Lake,
    River,
    Forest,
    Label,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Land => "Land",
            Kind::Lake => "Lake",
            Kind::River => "River",
            Kind::Forest => "Forest",
            Kind::Label => "Label",
        }
    }

    /// Whether the points form an outline rather than a line.
    pub fn is_area(self) -> bool {
        matches!(self, Kind::Land | Kind::Lake | Kind::Forest)
    }

    pub fn minimum_points(self) -> usize {
        if self.is_area() { 3 } else { 2 }
    }

    /// How irregular lines of this kind are unless drawn zoomed in.
    fn roughness(self) -> f32 {
        match self {
            Kind::Land => 1.0,
            Kind::Lake => 0.6,
            Kind::River => 0.45,
            Kind::Forest | Kind::Label => 0.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Shape {
    Land,
    Lake,
    /// From source to mouth.
    River,
    Forest,
    Label {
        text: String,
        size: f32,
        tracking: f32,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Object {
    pub id: ObjectId,
    #[serde(flatten)]
    pub shape: Shape,
    /// Position on the map.
    pub anchor: Point,
    /// Points relative to the anchor.
    pub points: Vec<Point>,
    /// Strength of the line's irregularities.
    pub roughness: f32,
    /// Chooses the line's irregularities and the positions of symbols.
    pub seed: u64,
    #[serde(default)]
    pub notes: String,
}

impl Object {
    pub fn kind(&self) -> Kind {
        match self.shape {
            Shape::Land => Kind::Land,
            Shape::Lake => Kind::Lake,
            Shape::River => Kind::River,
            Shape::Forest => Kind::Forest,
            Shape::Label { .. } => Kind::Label,
        }
    }

    pub fn to_map(&self, p: Point) -> Point {
        [self.anchor[0] + p[0], self.anchor[1] + p[1]]
    }

    pub fn from_map(&self, p: Point) -> Point {
        [p[0] - self.anchor[0], p[1] - self.anchor[1]]
    }

    /// The points' positions on the map.
    pub fn map_points(&self) -> Vec<Point> {
        self.points.iter().map(|&p| self.to_map(p)).collect()
    }

    /// The object's line or outline as drawn, in map positions.
    pub fn line(&self) -> Vec<Point> {
        let closed = self.kind().is_area();
        let smooth = smooth(&self.points, closed, STEP);
        wobble(&smooth, closed, self.roughness, [0.0; 2], self.seed)
            .into_iter()
            .map(|p| self.to_map(p))
            .collect()
    }

    /// A box that surely contains the object's line.
    pub fn bounds(&self) -> [Point; 2] {
        let points = self.map_points();
        let min = points
            .iter()
            .fold([f32::MAX; 2], |m, p| [m[0].min(p[0]), m[1].min(p[1])]);
        let max = points
            .iter()
            .fold([f32::MIN; 2], |m, p| [m[0].max(p[0]), m[1].max(p[1])]);
        // Curves bulge past their points by less than the size of the shape.
        let margin = 40.0 + 0.5 * (max[0] - min[0]).max(max[1] - min[1]);
        [min.map(|v| v - margin), max.map(|v| v + margin)]
    }

    pub fn looks_like(&self, other: &Object) -> bool {
        self.shape == other.shape
            && self.anchor == other.anchor
            && self.points == other.points
            && self.roughness == other.roughness
            && self.seed == other.seed
    }
}

type Objects = Vec<Arc<Object>>;

/// One state in the history.
#[derive(Clone)]
struct State {
    objects: Objects,
    revision: u64,
}

/// A map and the history of changes to it.
///
/// Changes made by `add`, `replace` and `remove` become one step that can be
/// undone when `commit` is called.
pub struct Document {
    current: State,
    /// The state before changes that have not been committed.
    before: Option<Objects>,
    undo: Vec<State>,
    redo: Vec<State>,
    next_id: u64,
    last_revision: u64,
    saved_revision: u64,
}

impl Default for Document {
    fn default() -> Self {
        Self::from_parts(Vec::new(), 1)
    }
}

impl Document {
    pub(crate) fn from_parts(objects: Vec<Object>, next_id: u64) -> Self {
        Self {
            current: State {
                objects: objects.into_iter().map(Arc::new).collect(),
                revision: 0,
            },
            before: None,
            undo: Vec::new(),
            redo: Vec::new(),
            next_id,
            last_revision: 0,
            saved_revision: 0,
        }
    }

    pub fn objects(&self) -> &[Arc<Object>] {
        &self.current.objects
    }

    pub fn get(&self, id: ObjectId) -> Option<&Arc<Object>> {
        self.current.objects.iter().find(|o| o.id == id)
    }

    pub(crate) fn next_id(&self) -> u64 {
        self.next_id
    }

    fn change(&mut self) -> &mut Objects {
        if self.before.is_none() {
            self.before = Some(self.current.objects.clone());
        }
        &mut self.current.objects
    }

    /// Adds an object with the given map positions. `fineness` below 1 makes
    /// its line less irregular than usual.
    pub fn add(&mut self, shape: Shape, points: &[Point], fineness: f32) -> ObjectId {
        let id = ObjectId(self.next_id);
        self.next_id += 1;
        let anchor = points[0];
        let mut object = Object {
            id,
            shape,
            anchor,
            points: Vec::new(),
            roughness: 0.0,
            seed: id.0 * 1000,
            notes: String::new(),
        };
        object.points = points.iter().map(|&p| object.from_map(p)).collect();
        object.roughness = object.kind().roughness() * fineness;
        self.change().push(Arc::new(object));
        id
    }

    /// Replaces the object that has the same ID.
    pub fn replace(&mut self, object: Object) {
        if let Some(index) = self.current.objects.iter().position(|o| o.id == object.id) {
            self.change()[index] = Arc::new(object);
        }
    }

    pub fn remove(&mut self, id: ObjectId) {
        self.change().retain(|o| o.id != id);
    }

    /// Makes all changes since the last commit one step.
    pub fn commit(&mut self) {
        let Some(before) = self.before.take() else {
            return;
        };
        if before == self.current.objects {
            return;
        }
        self.last_revision += 1;
        self.undo.push(State {
            objects: before,
            revision: self.current.revision,
        });
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
        self.current.revision = self.last_revision;
        self.redo.clear();
    }

    /// Drops all changes since the last commit.
    pub fn revert(&mut self) {
        if let Some(before) = self.before.take() {
            self.current.objects = before;
        }
    }

    pub fn undo(&mut self) {
        self.commit();
        if let Some(state) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.current, state));
        }
    }

    pub fn redo(&mut self) {
        self.commit();
        if let Some(state) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.current, state));
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty() || self.before.is_some()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty() && self.before.is_none()
    }

    pub fn mark_saved(&mut self) {
        self.commit();
        self.saved_revision = self.current.revision;
    }

    pub fn is_unsaved(&self) -> bool {
        let changing = self
            .before
            .as_ref()
            .is_some_and(|b| *b != self.current.objects);
        changing || self.current.revision != self.saved_revision
    }

    /// The prototype's map.
    pub fn demo() -> Self {
        let mut map = Self::default();
        map.add(
            Shape::Land,
            &[
                [420.0, 380.0],
                [640.0, 250.0],
                [900.0, 270.0],
                [1080.0, 200.0],
                [1350.0, 240.0],
                [1560.0, 360.0],
                [1620.0, 560.0],
                [1520.0, 680.0],
                [1640.0, 850.0],
                [1540.0, 1040.0],
                [1300.0, 1120.0],
                [1120.0, 1060.0],
                [940.0, 1160.0],
                [700.0, 1140.0],
                [560.0, 1000.0],
                [420.0, 960.0],
                [380.0, 800.0],
                [480.0, 660.0],
                [350.0, 540.0],
            ],
            1.6,
        );
        map.add(
            Shape::River,
            &[
                [1180.0, 380.0],
                [1120.0, 480.0],
                [1180.0, 580.0],
                [1090.0, 680.0],
                [1010.0, 780.0],
                [1040.0, 900.0],
                [1090.0, 980.0],
                [1122.0, 1090.0],
            ],
            1.0,
        );
        map.add(
            Shape::Lake,
            &[
                [680.0, 760.0],
                [780.0, 730.0],
                [840.0, 790.0],
                [800.0, 880.0],
                [690.0, 890.0],
                [640.0, 830.0],
            ],
            1.0,
        );
        map.add(
            Shape::Forest,
            &[
                [1260.0, 640.0],
                [1400.0, 600.0],
                [1480.0, 700.0],
                [1500.0, 860.0],
                [1420.0, 960.0],
                [1280.0, 940.0],
                [1220.0, 800.0],
            ],
            1.0,
        );
        let labels: [(&str, f32, f32, &[Point]); 5] = [
            (
                "Eldermere",
                100.0,
                14.0,
                &[[480.0, 620.0], [760.0, 500.0], [1070.0, 500.0]],
            ),
            (
                "River Aldwyn",
                34.0,
                2.0,
                &[
                    [970.0, 860.0],
                    [980.0, 770.0],
                    [1060.0, 665.0],
                    [1150.0, 575.0],
                ],
            ),
            (
                "Thornwood",
                46.0,
                6.0,
                &[[1200.0, 1020.0], [1340.0, 1035.0], [1520.0, 985.0]],
            ),
            (
                "The Broken Coast",
                46.0,
                8.0,
                &[
                    [600.0, 185.0],
                    [860.0, 195.0],
                    [1080.0, 135.0],
                    [1380.0, 165.0],
                ],
            ),
            (
                "Sea of Whispers",
                64.0,
                10.0,
                &[
                    [110.0, 1050.0],
                    [330.0, 1230.0],
                    [620.0, 1300.0],
                    [940.0, 1280.0],
                ],
            ),
        ];
        for (text, size, tracking, points) in labels {
            let text = text.to_owned();
            map.add(
                Shape::Label {
                    text,
                    size,
                    tracking,
                },
                points,
                1.0,
            );
        }
        map.mark_saved();
        map.undo.clear();
        map
    }

    /// A map with many objects, for measuring speed: one landmass like a
    /// continent, then a mixture.
    pub fn stress(count: usize) -> Self {
        let mut map = Self::demo();
        let first = map.objects()[0].as_ref().clone();
        map = Self::default();
        map.add(Shape::Land, &first.map_points(), 1.6);
        let columns = (count as f32 * 1.4).sqrt().ceil().max(1.0) as usize;
        let cell = MAP_SIZE[0] / columns as f32;
        for i in 1..count {
            let center = [
                (i % columns) as f32 * cell + cell / 2.0,
                (i / columns) as f32 * cell + cell / 2.0,
            ];
            let (shape, radius) = match i % 4 {
                0 => (Shape::Land, cell * 0.45),
                1 => (Shape::Lake, cell * 0.3),
                2 => (Shape::River, cell * 0.45),
                _ => (Shape::Forest, cell * 0.7),
            };
            let points: Vec<Point> = (0..8)
                .map(|k| {
                    let a = k as f32 / 8.0 * std::f32::consts::TAU;
                    [center[0] + radius * a.cos(), center[1] + radius * a.sin()]
                })
                .collect();
            map.add(shape, &points, 0.3);
        }
        map.mark_saved();
        map.undo.clear();
        map
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TRIANGLE: [Point; 3] = [[0.0, 0.0], [100.0, 0.0], [0.0, 100.0]];

    fn add(map: &mut Document) -> ObjectId {
        let id = map.add(Shape::Land, &TRIANGLE, 1.0);
        map.commit();
        id
    }

    #[test]
    fn demo_has_every_kind_of_object() {
        let map = Document::demo();
        for kind in [
            Kind::Land,
            Kind::Lake,
            Kind::River,
            Kind::Forest,
            Kind::Label,
        ] {
            assert!(map.objects().iter().any(|o| o.kind() == kind), "{kind:?}");
        }
        assert!(!map.is_unsaved() && !map.can_undo());
    }

    #[test]
    fn the_stress_map_is_demanding() {
        let map = Document::stress(200);
        assert_eq!(map.objects().len(), 200);
        let trees: usize = map
            .objects()
            .iter()
            .filter(|o| o.kind() == Kind::Forest)
            .map(|o| {
                let outline = smooth(&o.points, true, 4.0);
                crate::geometry::scatter(&outline, TREE_SPACING, [0.0; 2], o.seed).len()
            })
            .sum();
        assert!(trees >= 2000, "{trees}");
    }

    #[test]
    fn ids_are_never_reused() {
        let mut map = Document::default();
        let first = add(&mut map);
        map.remove(first);
        map.commit();
        let second = add(&mut map);
        assert_ne!(first, second);
        map.undo();
        map.undo();
        assert_eq!(map.objects()[0].id, first);
        map.undo();
        assert!(map.objects().is_empty());
        let third = add(&mut map);
        assert!(third != first && third != second);
    }

    #[test]
    fn a_hundred_changes_can_be_undone_and_redone() {
        let mut map = Document::default();
        for _ in 0..100 {
            add(&mut map);
        }
        for left in (0..100).rev() {
            map.undo();
            assert_eq!(map.objects().len(), left);
        }
        map.undo();
        for count in 1..=100 {
            map.redo();
            assert_eq!(map.objects().len(), count);
        }
    }

    #[test]
    fn a_new_change_replaces_undone_ones() {
        let mut map = Document::default();
        add(&mut map);
        map.undo();
        let kept = add(&mut map);
        map.redo();
        assert_eq!(map.objects().len(), 1);
        assert_eq!(map.objects()[0].id, kept);
    }

    #[test]
    fn unsaved_follows_undo() {
        let mut map = Document::default();
        assert!(!map.is_unsaved());
        add(&mut map);
        assert!(map.is_unsaved());
        map.mark_saved();
        assert!(!map.is_unsaved());
        add(&mut map);
        map.undo();
        assert!(!map.is_unsaved());
        map.undo();
        assert!(map.is_unsaved());
        // A different change is not the saved state.
        add(&mut map);
        assert!(map.is_unsaved());
    }

    #[test]
    fn reverting_is_not_a_step() {
        let mut map = Document::default();
        let id = add(&mut map);
        map.remove(id);
        map.revert();
        map.commit();
        assert_eq!(map.objects().len(), 1);
        map.undo();
        assert!(map.objects().is_empty());
    }
}
