//! What a map contains, and the history of changes to it.

use crate::Point;
use crate::geometry::{Symbol, scatter, smooth, wobble};
use crate::label::{self, PlacedGlyph};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Size of every map, in map units.
pub const MAP_SIZE: Point = [2000.0, 1400.0];
/// Distance between trees.
pub const TREE_SPACING: f32 = 21.5;
/// Distances between mountains and between hills. Like the trees', they decide
/// what saved maps look like.
const MOUNTAIN_SPACING: f32 = 52.0;
const HILL_SPACING: f32 = 40.0;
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
    Place,
    Road,
    Mountains,
    Hills,
    Country,
    Border,
    Compass,
    Title,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Land => "Land",
            Kind::Lake => "Lake",
            Kind::River => "River",
            Kind::Forest => "Forest",
            Kind::Label => "Label",
            Kind::Place => "Place",
            Kind::Road => "Road",
            Kind::Mountains => "Mountains",
            Kind::Hills => "Hills",
            Kind::Country => "Country",
            Kind::Border => "Border",
            Kind::Compass => "Compass Rose",
            Kind::Title => "Title",
        }
    }

    /// Whether the points form an outline rather than a line.
    pub fn is_area(self) -> bool {
        matches!(self, Kind::Land | Kind::Lake | Kind::Country | Kind::Border)
            || self.spacing().is_some()
    }

    /// Whether the only point is a position.
    pub fn is_point(self) -> bool {
        matches!(self, Kind::Place | Kind::Compass | Kind::Title)
    }

    /// Distance between the symbols that fill areas of this kind.
    pub fn spacing(self) -> Option<f32> {
        match self {
            Kind::Forest => Some(TREE_SPACING),
            Kind::Mountains => Some(MOUNTAIN_SPACING),
            Kind::Hills => Some(HILL_SPACING),
            _ => None,
        }
    }

    pub fn minimum_points(self) -> usize {
        match self {
            Kind::Land | Kind::Lake | Kind::Forest | Kind::Mountains | Kind::Hills => 3,
            Kind::Country => 3,
            Kind::River | Kind::Label | Kind::Road | Kind::Border => 2,
            Kind::Place | Kind::Compass | Kind::Title => 1,
        }
    }

    /// How irregular lines of this kind are unless drawn zoomed in.
    fn roughness(self) -> f32 {
        match self {
            Kind::Land => 1.0,
            Kind::Lake => 0.6,
            Kind::River => 0.45,
            Kind::Road => 0.25,
            Kind::Country => 0.4,
            _ => 0.0,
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
    /// A single point.
    Place {
        style: Style,
        name: String,
        /// From the anchor to the left end of the name's baseline.
        name_offset: Point,
    },
    Road {
        style: RoadStyle,
    },
    Mountains,
    Hills,
    Country {
        name: String,
        /// From the anchor to the middle of the name's baseline.
        name_offset: Point,
        /// Height of the name's font, in map units.
        size: f32,
        color: CountryColor,
    },
    /// Two opposite corners of what it surrounds. A map has at most one.
    Border {
        style: BorderStyle,
    },
    /// A single point.
    Compass {
        size: f32,
    },
    /// A single point, in the middle.
    Title {
        text: String,
        size: f32,
    },
}

/// Width of a border, outside what it surrounds.
pub const BORDER_WIDTH: f32 = 50.0;
/// Shortest side of what a border surrounds.
pub const SMALLEST_BORDER: f32 = 200.0;
/// Which sides each of a border's handles moves: -1 is left or top, and 1 is
/// right or bottom. Corners come first.
const BORDER_HANDLES: [[i8; 2]; 8] = [
    [-1, -1],
    [1, -1],
    [1, 1],
    [-1, 1],
    [0, -1],
    [1, 0],
    [0, 1],
    [-1, 0],
];
/// Sizes of compass roses, in map units.
pub const COMPASS_SIZES: std::ops::RangeInclusive<f32> = 80.0..=600.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BorderStyle {
    Lines,
    Scale,
    Ornate,
}

impl BorderStyle {
    pub const ALL: [BorderStyle; 3] = [BorderStyle::Lines, BorderStyle::Scale, BorderStyle::Ornate];

    pub fn name(self) -> &'static str {
        match self {
            BorderStyle::Lines => "Lines",
            BorderStyle::Scale => "Scale",
            BorderStyle::Ornate => "Ornate",
        }
    }
}

/// Sizes of labels and countries' names, in map units.
pub const LABEL_SIZES: std::ops::RangeInclusive<f32> = 16.0..=160.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CountryColor {
    Red,
    Green,
    Yellow,
    Violet,
    Teal,
    Orange,
    Blue,
    Gray,
}

impl CountryColor {
    pub const ALL: [CountryColor; 8] = [
        CountryColor::Red,
        CountryColor::Green,
        CountryColor::Yellow,
        CountryColor::Violet,
        CountryColor::Teal,
        CountryColor::Orange,
        CountryColor::Blue,
        CountryColor::Gray,
    ];

    pub fn name(self) -> &'static str {
        match self {
            CountryColor::Red => "Red",
            CountryColor::Green => "Green",
            CountryColor::Yellow => "Yellow",
            CountryColor::Violet => "Violet",
            CountryColor::Teal => "Teal",
            CountryColor::Orange => "Orange",
            CountryColor::Blue => "Blue",
            CountryColor::Gray => "Gray",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RoadStyle {
    Road,
    Trail,
}

impl RoadStyle {
    pub const ALL: [RoadStyle; 2] = [RoadStyle::Road, RoadStyle::Trail];

    pub fn name(self) -> &'static str {
        match self {
            RoadStyle::Road => "Road",
            RoadStyle::Trail => "Trail",
        }
    }
}

/// What a place looks like.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    City,
    Town,
    Castle,
    Ruins,
    Temple,
    Tower,
    Marker,
}

impl Style {
    pub const ALL: [Style; 7] = [
        Style::City,
        Style::Town,
        Style::Castle,
        Style::Ruins,
        Style::Temple,
        Style::Tower,
        Style::Marker,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Style::City => "City",
            Style::Town => "Town",
            Style::Castle => "Castle",
            Style::Ruins => "Ruins",
            Style::Temple => "Temple",
            Style::Tower => "Tower",
            Style::Marker => "Marker",
        }
    }

    /// A box around the symbol, relative to the place's position.
    pub fn symbol_box(self) -> [Point; 2] {
        let (half, size) = (self.half_width(), self.symbol_size());
        match self {
            Style::Marker => [[-half, -half], [half, half]],
            _ => [[-half, -1.05 * size], [half, 0.05 * size]],
        }
    }

    /// Height of the symbol, in map units.
    pub fn symbol_size(self) -> f32 {
        match self {
            Style::City => 66.0,
            Style::Castle | Style::Tower => 54.0,
            Style::Town | Style::Ruins | Style::Temple => 44.0,
            Style::Marker => 20.0,
        }
    }

    /// Size of the name's font, in map units.
    pub fn text_size(self) -> f32 {
        match self {
            Style::City => 40.0,
            Style::Town => 31.0,
            _ => 28.0,
        }
    }

    /// Half the symbol's width, in map units.
    fn half_width(self) -> f32 {
        let part = match self {
            Style::City => 0.85,
            Style::Tower => 0.35,
            Style::Marker => 0.55,
            _ => 0.75,
        };
        part * self.symbol_size()
    }

    /// Where a name goes unless it is moved: to the right of the symbol.
    pub fn default_name_offset(self) -> Point {
        let middle = match self {
            Style::Marker => 0.0,
            _ => -0.3 * self.symbol_size(),
        };
        [self.half_width() + 7.0, middle + 0.2 * self.text_size()]
    }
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
    /// Whether it is kept from being moved, reshaped and deleted.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
}

impl Object {
    pub fn kind(&self) -> Kind {
        match self.shape {
            Shape::Land => Kind::Land,
            Shape::Lake => Kind::Lake,
            Shape::River => Kind::River,
            Shape::Forest => Kind::Forest,
            Shape::Label { .. } => Kind::Label,
            Shape::Place { .. } => Kind::Place,
            Shape::Road { .. } => Kind::Road,
            Shape::Mountains => Kind::Mountains,
            Shape::Hills => Kind::Hills,
            Shape::Country { .. } => Kind::Country,
            Shape::Border { .. } => Kind::Border,
            Shape::Compass { .. } => Kind::Compass,
            Shape::Title { .. } => Kind::Title,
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
        if let Some([min, max]) = self.border_box() {
            return vec![min, [max[0], min[1]], max, [min[0], max[1]]];
        }
        if self.points.len() < 2 {
            return self.map_points();
        }
        let closed = self.kind().is_area();
        let smooth = smooth(&self.points, closed, STEP);
        wobble(&smooth, closed, self.roughness, [0.0; 2], self.seed)
            .into_iter()
            .map(|p| self.to_map(p))
            .collect()
    }

    /// The symbols that fill the area, in map positions.
    pub fn symbols(&self) -> Vec<Symbol> {
        let Some(spacing) = self.kind().spacing() else {
            return Vec::new();
        };
        let outline = smooth(&self.points, true, 4.0);
        let mut symbols = scatter(&outline, spacing, [0.0; 2], self.seed);
        if symbols.is_empty() {
            // Even the smallest area has one.
            symbols.push(Symbol {
                position: self.points[0],
                size: spacing * 1.3,
                mirrored: false,
                variant: 0,
            });
        }
        for symbol in &mut symbols {
            symbol.position = self.to_map(symbol.position);
        }
        symbols
    }

    /// Whether this is a label with nothing to show.
    pub fn is_blank_label(&self) -> bool {
        matches!(&self.shape, Shape::Label { text, .. } if text.trim().is_empty())
    }

    /// What a border surrounds, in map positions.
    pub fn border_box(&self) -> Option<[Point; 2]> {
        let (Kind::Border, [a, b]) = (self.kind(), &self.points[..]) else {
            return None;
        };
        let (a, b) = (self.to_map(*a), self.to_map(*b));
        Some([
            [a[0].min(b[0]), a[1].min(b[1])],
            [a[0].max(b[0]), a[1].max(b[1])],
        ])
    }

    /// Where a border lies, with its width.
    pub fn border_outside(&self) -> Option<[Point; 2]> {
        let [min, max] = self.border_box()?;
        Some([min.map(|v| v - BORDER_WIDTH), max.map(|v| v + BORDER_WIDTH)])
    }

    /// Positions on the map that change the object's shape when dragged.
    pub fn handles(&self) -> Vec<Point> {
        if let Some([min, max]) = self.border_box() {
            let middle: Point = std::array::from_fn(|k| (min[k] + max[k]) / 2.0);
            let at = |side: i8, k: usize| match side {
                -1 => min[k],
                1 => max[k],
                _ => middle[k],
            };
            return BORDER_HANDLES.map(|[x, y]| [at(x, 0), at(y, 1)]).to_vec();
        }
        if self.kind().is_point() {
            return Vec::new();
        }
        self.map_points()
    }

    /// Moves one of the handles.
    pub fn move_handle(&mut self, index: usize, p: Point) {
        let Some([mut min, mut max]) = self.border_box() else {
            self.points[index] = self.from_map(p);
            return;
        };
        for k in 0..2 {
            match BORDER_HANDLES[index][k] {
                -1 => min[k] = p[k].min(max[k] - SMALLEST_BORDER),
                1 => max[k] = p[k].max(min[k] + SMALLEST_BORDER),
                _ => {}
            }
        }
        self.set_corners(min, max);
    }

    /// Replaces the two points of a border.
    pub(crate) fn set_corners(&mut self, a: Point, b: Point) {
        self.anchor = a;
        self.points = vec![[0.0; 2], self.from_map(b)];
    }

    /// The part of a title's scroll that its text is on, in map positions.
    pub fn title_panel(&self) -> Option<[Point; 2]> {
        let Shape::Title { size, .. } = self.shape else {
            return None;
        };
        let [x, y] = self.anchor;
        let mut half = size * 0.5;
        for glyph in self.lettering() {
            let left = glyph.origin[0];
            half = half.max(x - left).max(left + glyph.advance - x);
        }
        half += size * 0.4;
        let height = size * 0.75;
        Some([[x - half, y - height], [x + half, y + height]])
    }

    /// A box around the symbol of a place or an ornament, in map positions.
    pub fn symbol_box(&self) -> Option<[Point; 2]> {
        match self.shape {
            Shape::Place { style, .. } => Some(style.symbol_box().map(|p| self.to_map(p))),
            Shape::Compass { size } => {
                let half = size / 2.0;
                Some([[-half; 2], [half; 2]].map(|p| self.to_map(p)))
            }
            Shape::Title { size, .. } => self.title_panel().map(|[min, max]| {
                // With the rolled up ends.
                let more = size * 0.34;
                [min.map(|v| v - more), max.map(|v| v + more)]
            }),
            _ => None,
        }
    }

    /// The letters of a label or title, or of the name of a place or country.
    pub fn lettering(&self) -> Vec<PlacedGlyph> {
        match &self.shape {
            Shape::Label {
                text,
                size,
                tracking,
            } => label::layout(text, &self.map_points(), *size, *tracking),
            Shape::Place {
                style,
                name,
                name_offset,
            } => label::layout_straight(name, self.to_map(*name_offset), style.text_size()),
            Shape::Country {
                name,
                name_offset,
                size,
                ..
            } => {
                // Text is centered on its path and continues past it.
                let [x, y] = self.to_map(*name_offset);
                label::layout(name, &[[x - 1.0, y], [x + 1.0, y]], *size, size * 0.3)
            }
            Shape::Title { text, size } => {
                let [x, y] = [self.anchor[0], self.anchor[1] + size * 0.24];
                label::layout(text, &[[x - 1.0, y], [x + 1.0, y]], *size, size * 0.06)
            }
            _ => Vec::new(),
        }
    }

    /// The area the object takes up on the map, without the name of a place or
    /// country.
    pub fn extent(&self) -> [Point; 2] {
        if let Some(area) = self.border_outside().or_else(|| self.symbol_box()) {
            return area;
        }
        let mut points = Vec::new();
        if self.kind() == Kind::Label {
            points.extend(self.lettering().iter().flat_map(|g| g.corners()));
        }
        if points.is_empty() {
            points = self.line();
        }
        let points = points.into_iter().map(|p| [p, p]);
        points.reduce(join).unwrap_or([self.anchor; 2])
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

/// The smallest box around two others.
pub(crate) fn join(a: [Point; 2], b: [Point; 2]) -> [Point; 2] {
    [
        std::array::from_fn(|k| a[0][k].min(b[0][k])),
        std::array::from_fn(|k| a[1][k].max(b[1][k])),
    ]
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
            locked: false,
        };
        object.points = points.iter().map(|&p| object.from_map(p)).collect();
        object.roughness = object.kind().roughness() * fineness;
        self.change().push(Arc::new(object));
        id
    }

    /// Adds an unlocked copy of an object, which may be from another map, moved
    /// by the given distance.
    pub fn add_copy(&mut self, object: &Object, by: Point) -> ObjectId {
        let id = ObjectId(self.next_id);
        self.next_id += 1;
        self.change().push(Arc::new(Object {
            id,
            anchor: object.to_map(by),
            locked: false,
            ..object.clone()
        }));
        id
    }

    /// Adds a country without a name yet, in the least used color.
    pub fn add_country(&mut self, points: &[Point], fineness: f32) -> ObjectId {
        let used = |color: CountryColor| {
            let same =
                |o: &&Arc<Object>| matches!(o.shape, Shape::Country { color: c, .. } if c == color);
            self.objects().iter().filter(same).count()
        };
        let color = CountryColor::ALL
            .into_iter()
            .min_by_key(|&color| used(color))
            .unwrap_or(CountryColor::Red);
        let ends = |k: usize| {
            points.iter().fold((f32::MAX, f32::MIN), |(min, max), p| {
                (min.min(p[k]), max.max(p[k]))
            })
        };
        let ((left, right), (top, bottom)) = (ends(0), ends(1));
        let size = ((right - left) * 0.08).clamp(*LABEL_SIZES.start(), *LABEL_SIZES.end());
        let shape = Shape::Country {
            name: String::new(),
            name_offset: [
                (left + right) / 2.0 - points[0][0],
                (top + bottom) / 2.0 + size * 0.25 - points[0][1],
            ],
            size,
            color,
        };
        self.add(shape, points, fineness)
    }

    /// The map's border.
    pub fn border(&self) -> Option<&Arc<Object>> {
        self.objects().iter().find(|o| o.kind() == Kind::Border)
    }

    /// Puts an object after all others.
    pub fn bring_to_front(&mut self, id: ObjectId) {
        let objects = self.change();
        if let Some(index) = objects.iter().position(|o| o.id == id) {
            let object = objects.remove(index);
            objects.push(object);
        }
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
        let places = [
            (Style::City, "Merrowgate", [690.0, 1050.0]),
            (Style::Town, "Ashford", [1290.0, 470.0]),
            (Style::Castle, "Ravenhold", [590.0, 420.0]),
            (Style::Temple, "Sunspire", [900.0, 350.0]),
            (Style::Ruins, "Old Keth", [1320.0, 810.0]),
            (Style::Tower, "Lorn Watch", [1330.0, 320.0]),
            (Style::Marker, "Drake's Rest", [1750.0, 700.0]),
        ];
        for (style, name, position) in places {
            let name = name.to_owned();
            let name_offset = style.default_name_offset();
            let place = Shape::Place {
                style,
                name,
                name_offset,
            };
            map.add(place, &[position], 1.0);
        }
        map.add(
            Shape::Mountains,
            &[
                [980.0, 300.0],
                [1100.0, 275.0],
                [1250.0, 290.0],
                [1290.0, 400.0],
                [1200.0, 455.0],
                [1080.0, 440.0],
                [1010.0, 390.0],
            ],
            1.0,
        );
        map.add(
            Shape::Hills,
            &[
                [430.0, 740.0],
                [540.0, 690.0],
                [610.0, 780.0],
                [580.0, 900.0],
                [460.0, 910.0],
            ],
            1.0,
        );
        let roads: [(RoadStyle, &[Point]); 3] = [
            (
                RoadStyle::Road,
                &[
                    [690.0, 1052.0],
                    [820.0, 985.0],
                    [940.0, 940.0],
                    [1050.0, 890.0],
                    [1180.0, 850.0],
                    [1320.0, 815.0],
                    [1370.0, 730.0],
                    [1345.0, 600.0],
                    [1290.0, 473.0],
                ],
            ),
            (
                RoadStyle::Trail,
                &[
                    [590.0, 424.0],
                    [740.0, 400.0],
                    [900.0, 354.0],
                    [1040.0, 315.0],
                    [1180.0, 312.0],
                    [1330.0, 322.0],
                ],
            ),
            (
                RoadStyle::Trail,
                &[
                    [1290.0, 473.0],
                    [1190.0, 500.0],
                    [1080.0, 480.0],
                    [980.0, 420.0],
                    [900.0, 354.0],
                ],
            ),
        ];
        for (style, points) in roads {
            map.add(Shape::Road { style }, points, 1.0);
        }
        let countries: [(&str, f32, Point, &[Point]); 3] = [
            (
                "Valdren",
                58.0,
                [715.0, 690.0],
                &[
                    [300.0, 180.0],
                    [980.0, 170.0],
                    [1080.0, 280.0],
                    [1040.0, 470.0],
                    [930.0, 640.0],
                    [1000.0, 800.0],
                    [960.0, 980.0],
                    [1010.0, 1250.0],
                    [400.0, 1250.0],
                    [250.0, 700.0],
                ],
            ),
            (
                "Ostmere",
                46.0,
                [1480.0, 530.0],
                &[
                    [1000.0, 120.0],
                    [1700.0, 180.0],
                    [1750.0, 600.0],
                    [1560.0, 640.0],
                    [1380.0, 560.0],
                    [1200.0, 650.0],
                    [900.0, 660.0],
                    [880.0, 400.0],
                ],
            ),
            (
                "Thale",
                46.0,
                [1125.0, 765.0],
                &[
                    [880.0, 560.0],
                    [1200.0, 560.0],
                    [1500.0, 540.0],
                    [1760.0, 600.0],
                    [1760.0, 1200.0],
                    [1000.0, 1260.0],
                    [900.0, 900.0],
                ],
            ),
        ];
        // The first is in front, as countries claim land from the front.
        for (text, height, [x, y], points) in countries.into_iter().rev() {
            let id = map.add_country(points, 1.0);
            let mut country = map.get(id).expect("just added").as_ref().clone();
            let offset = country.from_map([x, y]);
            if let Shape::Country {
                name,
                name_offset,
                size,
                ..
            } = &mut country.shape
            {
                (*name, *name_offset, *size) = (text.to_owned(), offset, height);
            }
            map.replace(country);
        }
        let style = BorderStyle::Scale;
        map.add(
            Shape::Border { style },
            &[[60.0, 60.0], [1940.0, 1340.0]],
            1.0,
        );
        map.add(Shape::Compass { size: 250.0 }, &[[1745.0, 1150.0]], 1.0);
        let title = Shape::Title {
            text: "The Realm of Eldermere".to_owned(),
            size: 56.0,
        };
        map.add(title, &[[430.0, 155.0]], 1.0);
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
        let extras = if count > 3 { 3 } else { 0 };
        for i in 1..count - extras.min(count) {
            // Roads and mountains share the cells of forests.
            let at = match i % 9 {
                6 => i - 3,
                7 => i - 4,
                _ => i,
            };
            let center = [
                (at % columns) as f32 * cell + cell / 2.0,
                (at / columns) as f32 * cell + cell / 2.0,
            ];
            let text = format!("Number {i}");
            let (shape, radius) = match i % 9 {
                4 if i % 18 == 13 => (
                    Shape::Country {
                        name: text,
                        name_offset: [0.0; 2],
                        size: 40.0,
                        color: CountryColor::ALL[i / 18 % 8],
                    },
                    cell * 3.0,
                ),
                0 => (Shape::Land, cell * 0.45),
                1 => (Shape::Lake, cell * 0.3),
                2 => (Shape::River, cell * 0.45),
                3 => (Shape::Forest, cell * 1.2),
                4 => (
                    Shape::Label {
                        text,
                        size: 40.0,
                        tracking: 4.0,
                    },
                    cell * 0.45,
                ),
                6 => (
                    Shape::Road {
                        style: RoadStyle::ALL[i / 9 % 2],
                    },
                    cell * 0.7,
                ),
                7 => (Shape::Mountains, cell * 1.2),
                8 => (Shape::Hills, cell * 0.8),
                _ => {
                    let style = Style::ALL[i / 9 % Style::ALL.len()];
                    let place = Shape::Place {
                        style,
                        name: text,
                        name_offset: style.default_name_offset(),
                    };
                    map.add(place, &[center], 1.0);
                    continue;
                }
            };
            let points: Vec<Point> = (0..8)
                .map(|k| {
                    let a = k as f32 / 8.0 * std::f32::consts::TAU;
                    [center[0] + radius * a.cos(), center[1] + radius * a.sin()]
                })
                .collect();
            map.add(shape, &points, 0.3);
        }
        if extras > 0 {
            let style = BorderStyle::Ornate;
            map.add(Shape::Border { style }, &[[0.0; 2], MAP_SIZE], 1.0);
            map.add(Shape::Compass { size: 250.0 }, &[[1700.0, 1100.0]], 1.0);
            let text = "Many Objects".to_owned();
            map.add(Shape::Title { text, size: 60.0 }, &[[400.0, 150.0]], 1.0);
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
            Kind::Place,
            Kind::Road,
            Kind::Mountains,
            Kind::Hills,
            Kind::Country,
            Kind::Border,
            Kind::Compass,
            Kind::Title,
        ] {
            assert!(map.objects().iter().any(|o| o.kind() == kind), "{kind:?}");
        }
        assert!(!map.is_unsaved() && !map.can_undo());
    }

    #[test]
    fn borders_have_any_two_opposite_corners() {
        let mut map = Document::default();
        for points in [
            [[100.0, 50.0], [900.0, 650.0]],
            [[900.0, 50.0], [100.0, 650.0]],
        ] {
            let style = BorderStyle::Lines;
            let id = map.add(Shape::Border { style }, &points, 1.0);
            let border = map.get(id).unwrap();
            assert_eq!(border.border_box(), Some([[100.0, 50.0], [900.0, 650.0]]));
            assert_eq!(border.line().len(), 4);
        }
        let land = add(&mut map);
        assert_eq!(map.get(land).unwrap().border_box(), None);
    }

    #[test]
    fn titles_fit_their_text() {
        let mut map = Document::default();
        let mut widths = Vec::new();
        for text in ["", "Oz", "The Wonderful Land of Oz"] {
            let text = text.to_owned();
            let id = map.add(Shape::Title { text, size: 50.0 }, &[[500.0, 300.0]], 1.0);
            let title = map.get(id).unwrap();
            let [min, max] = title.title_panel().unwrap();
            for p in title.lettering().iter().flat_map(|g| g.corners()) {
                assert!((0..2).all(|k| min[k] < p[k] && p[k] < max[k]), "{p:?}");
            }
            let [outer_min, outer_max] = title.symbol_box().unwrap();
            assert!(outer_min[0] < min[0] && outer_max[1] > max[1]);
            widths.push(max[0] - min[0]);
        }
        assert!(widths[0] > 0.0 && widths[0] <= widths[1] && widths[1] < widths[2]);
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
    fn places_are_single_points() {
        let mut map = Document::default();
        for style in Style::ALL {
            let place = Shape::Place {
                style,
                name: "Ashford".to_owned(),
                name_offset: style.default_name_offset(),
            };
            let id = map.add(place, &[[300.0, 200.0]], 1.0);
            let object = map.get(id).unwrap();
            assert_eq!(object.line(), [[300.0, 200.0]]);
            let [min, max] = object.bounds();
            assert!(min[0] < 300.0 && max[1] > 200.0);
            // The name starts clear of the symbol.
            let letters = object.lettering();
            assert_eq!(letters.len(), 7);
            assert!(letters[0].origin[0] > 300.0 + style.half_width());
        }
    }

    #[test]
    fn new_kinds_have_lines_and_areas() {
        let map = Document::demo();
        for object in map.objects() {
            let (kind, line) = (object.kind(), object.line());
            let (area, points) = match kind {
                Kind::Road => (false, 2),
                Kind::Mountains | Kind::Hills => (true, 3),
                _ => continue,
            };
            assert_eq!((kind.is_area(), kind.minimum_points()), (area, points));
            assert!(line.len() > 100);
            assert_eq!(object.symbols().is_empty(), !area, "{kind:?}");
        }
        // Even tiny areas have a symbol.
        let mut map = Document::default();
        for shape in [Shape::Forest, Shape::Mountains, Shape::Hills] {
            let id = map.add(shape, &[[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]], 1.0);
            assert_eq!(map.get(id).unwrap().symbols().len(), 1);
        }
    }

    #[test]
    fn enlarged_areas_keep_their_symbols() {
        for shape in [Shape::Mountains, Shape::Hills] {
            let mut map = Document::default();
            let corners = [[0.0, 0.0], [600.0, 0.0], [600.0, 400.0], [0.0, 400.0]];
            let id = map.add(shape, &corners, 1.0);
            let mut object = map.get(id).unwrap().as_ref().clone();
            let before = object.symbols();
            object.points[2] = [900.0, 700.0];
            let after = object.symbols();
            assert!(after.len() > before.len());
            // The curve changes a little at the neighboring corners too.
            let inside = |s: &&Symbol| s.position[0] < 400.0 && s.position[1] < 300.0;
            let kept: Vec<_> = before.iter().filter(inside).collect();
            assert!(kept.len() > 10 && kept.iter().all(|s| after.contains(s)));
            assert!(kept.iter().any(|s| s.variant % 3 != kept[0].variant % 3));
        }
    }

    #[test]
    fn countries_have_names_and_colors() {
        let mut map = Document::default();
        let mut colors = Vec::new();
        for _ in 0..CountryColor::ALL.len() {
            let id = map.add_country(&TRIANGLE, 1.0);
            let mut country = map.get(id).unwrap().as_ref().clone();
            assert!(country.kind().is_area() && country.lettering().is_empty());
            let Shape::Country {
                name, size, color, ..
            } = &mut country.shape
            else {
                panic!("not a country")
            };
            assert!(LABEL_SIZES.contains(size));
            assert!(!colors.contains(color));
            colors.push(*color);
            *name = "nnnnn".to_owned();
            // The name is in the middle.
            let letters = country.lettering();
            let middle = letters[2].origin[0] + letters[2].advance / 2.0;
            assert!((middle - 50.0).abs() < 1.0, "{middle}");
        }
        // Then colors are used again, the rarest first.
        map.remove(map.objects()[3].id);
        let id = map.add_country(&TRIANGLE, 1.0);
        let shape = &map.get(id).unwrap().shape;
        assert!(matches!(shape, Shape::Country { color, .. } if *color == colors[3]));
    }

    #[test]
    fn objects_can_be_brought_to_the_front() {
        let mut map = Document::default();
        let ids = [add(&mut map), add(&mut map), add(&mut map)];
        let order = |map: &Document| map.objects().iter().map(|o| o.id).collect::<Vec<_>>();
        map.bring_to_front(ids[0]);
        map.commit();
        assert_eq!(order(&map), [ids[1], ids[2], ids[0]]);
        map.undo();
        assert_eq!(order(&map), ids);
        map.redo();
        assert_eq!(order(&map), [ids[1], ids[2], ids[0]]);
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
