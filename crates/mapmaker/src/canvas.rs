//! The area showing the map, where the mouse draws and edits.

use eframe::egui::{self, Color32, PointerButton, Pos2, Rect, Stroke};
use map_core::Point;
use map_core::document::{Kind, MAP_SIZE, Object};
use map_core::editor::{Editor, Tool};
use map_core::view::View;

const FAINT: Color32 = Color32::from_rgb(150, 125, 100);
const HIGHLIGHT: Color32 = Color32::from_rgb(190, 60, 30);
/// The selection, if it is locked.
const LOCKED: Color32 = Color32::from_rgb(40, 90, 190);

/// How far duplicates are from their originals, in points on screen.
const DUPLICATE_OFFSET: f32 = 20.0;

#[derive(Clone, Copy, PartialEq)]
enum Drag {
    None,
    Pan,
    Edit,
    /// A press that only left a text field.
    Ignored,
}

pub struct Canvas {
    pub editor: Editor,
    pub view: Option<View>,
    /// Size on screen.
    pub pixels: [u32; 2],
    /// Where the mouse is on the map.
    cursor: Option<Point>,
    drag: Drag,
    /// Whether something was being typed at the end of the last frame.
    typing: bool,
}

impl Canvas {
    pub fn new(editor: Editor) -> Self {
        Self {
            editor,
            view: None,
            pixels: [1, 1],
            cursor: None,
            drag: Drag::None,
            typing: false,
        }
    }

    /// Replaces the map being edited.
    pub fn open(&mut self, editor: Editor) {
        *self = Self {
            pixels: self.pixels,
            ..Self::new(editor)
        };
    }

    /// The view of the whole map, or of its border if it has one.
    pub fn fit(&self) -> View {
        let pixels = self.pixels.map(|p| p as f32);
        match self.editor.document().border() {
            Some(border) => match border.border_outside() {
                Some(area) => View::fit_area(area, pixels),
                None => View::fit(MAP_SIZE, pixels),
            },
            None => View::fit(MAP_SIZE, pixels),
        }
    }

    /// How far the map can be zoomed out and in.
    fn scales(&self) -> [f32; 2] {
        let usual = View::fit(MAP_SIZE, self.pixels.map(|p| p as f32)).scale;
        [
            usual.min(self.fit().scale) * View::MIN_ZOOM,
            usual * View::MAX_ZOOM,
        ]
    }

    /// Pastes objects at the mouse, or else in the middle.
    pub fn paste(&mut self, text: &str) {
        let middle = self.view.map(|v| v.center);
        if let Some(p) = self.cursor.or(middle) {
            self.editor.paste(text, p);
        }
    }

    /// Duplicates the selected objects, with `ratio` pixels per point.
    pub fn duplicate(&mut self, ratio: f32) {
        if let Some(view) = self.view {
            self.editor
                .duplicate([DUPLICATE_OFFSET * ratio / view.scale; 2]);
        }
    }

    /// Shows the map, drawn by `paint_map`, and handles the mouse.
    pub fn show(&mut self, ui: &mut egui::Ui, paint_map: impl FnOnce(&egui::Painter, Rect, &Self)) {
        let (rect, response) =
            ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
        let ratio = ui.ctx().pixels_per_point();
        let size = rect.size() * ratio;
        self.pixels = [size.x, size.y].map(|v| v.round().max(1.0) as u32);
        let fit = self.fit();
        let mut view = *self.view.get_or_insert(fit);

        if let Some(cursor) = response.hover_pos() {
            let offset = (cursor - rect.center()) * ratio;
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 {
                view.zoom_at([offset.x, offset.y], (scroll * 0.004).exp(), self.scales());
            }
        }

        let to_map = |view: &View, p: Pos2| {
            let offset = (p - rect.center()) * ratio;
            view.map_point([offset.x, offset.y])
        };
        // Distances to aim at are the same size on every monitor.
        let scale = view.scale / ratio;
        let (origin, position, space, shift) = ui.input(|i| {
            let space = i.key_down(egui::Key::Space);
            let pointer = &i.pointer;
            let shift = i.modifiers.shift;
            (pointer.press_origin(), pointer.interact_pos(), space, shift)
        });
        let (pressed, released) =
            ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_released()));
        let pressed = pressed && response.is_pointer_button_down_on();
        if pressed || response.clicked() {
            ui.ctx().memory_mut(|m| m.stop_text_input());
        }
        let space = space && !ui.ctx().egui_wants_keyboard_input();

        // Places are added by a click, so they start when the button goes down.
        // A press and release within one frame is only seen as a click.
        let placing = self.editor.tool().is_for_clicking() && !space;
        if placing
            && (pressed || response.clicked())
            && self.drag == Drag::None
            && let Some(position) = origin.or(position)
        {
            // Clicking the map after typing a name should not add another place.
            self.drag = Drag::Ignored;
            if !self.typing && self.editor.press(to_map(&view, position), scale) {
                self.drag = Drag::Edit;
            }
        }
        if self.drag != Drag::None {
            // Already decided.
        } else if response.drag_started_by(PointerButton::Middle) {
            self.drag = Drag::Pan;
        } else if response.drag_started_by(PointerButton::Primary)
            && let Some(origin) = origin
        {
            let p = to_map(&view, origin);
            let edits =
                !space && ((shift && self.editor.press_to_box(p)) || self.editor.press(p, scale));
            self.drag = if edits { Drag::Edit } else { Drag::Pan };
        }
        if response.dragged() {
            match (self.drag, position) {
                (Drag::Pan, _) => {
                    let moved = response.drag_delta() * ratio;
                    view.pan([moved.x, moved.y]);
                }
                (Drag::Edit, Some(position)) => self.editor.drag(to_map(&view, position), scale),
                _ => {}
            }
        }
        if response.drag_stopped() || released {
            if self.drag == Drag::Edit {
                // The second click of a double click adds nothing.
                if placing && response.double_clicked() && self.editor.is_busy() {
                    self.editor.cancel();
                }
                self.editor.release(scale);
            }
            self.drag = Drag::None;
        }
        if let Some(position) = response.interact_pointer_pos()
            && !space
        {
            let p = to_map(&view, position);
            if shift && response.clicked() {
                self.editor.click_to_add(p, scale);
            } else if response.double_clicked() {
                self.editor.double_click(p, scale);
            } else if response.clicked() {
                self.editor.click(p, scale);
            } else if response.secondary_clicked() {
                self.editor.right_click(p, scale);
            }
        }
        self.view = Some(view);
        self.cursor = response.hover_pos().map(|p| to_map(&view, p));
        if self.editor.is_naming() {
            // The panel gives its text field the focus.
            ui.ctx().request_repaint();
        }
        self.typing = ui.ctx().text_edit_focused();
        let cursor = match self.editor.tool() {
            _ if space || self.drag == Drag::Pan => egui::CursorIcon::Grab,
            Tool::Select => egui::CursorIcon::Default,
            _ => egui::CursorIcon::Crosshair,
        };
        response.on_hover_cursor(cursor);

        let painter = ui.painter_at(rect);
        paint_map(&painter, rect, self);
        self.paint_overlay(&painter, rect, ratio, view);
    }

    /// Shows the selection and the line being drawn.
    fn paint_overlay(&self, painter: &egui::Painter, rect: Rect, ratio: f32, view: View) {
        let to_screen = |p: Point| {
            let offset = egui::vec2(p[0] - view.center[0], p[1] - view.center[1]);
            rect.center() + offset * (view.scale / ratio)
        };
        for object in self.editor.document().objects() {
            if object.is_blank_label() && !self.editor.is_selected(object.id) {
                let line = object
                    .line()
                    .into_iter()
                    .step_by(2)
                    .map(to_screen)
                    .collect();
                painter.line(line, Stroke::new(1.5, FAINT));
            }
        }
        if let Some(points) = self.editor.drawing() {
            let line = points.iter().map(|&p| to_screen(p)).collect();
            painter.line(line, Stroke::new(2.0, HIGHLIGHT));
            return;
        }
        for object in self.editor.selection() {
            paint_selected(painter, object, to_screen);
        }
        if let Some(object) = self.editor.selected()
            && !object.locked
        {
            for (i, p) in object.handles().into_iter().enumerate() {
                // A river's source or a label's start stands out.
                let source = i == 0 && matches!(object.kind(), Kind::River | Kind::Label);
                let fill = if source { HIGHLIGHT } else { Color32::WHITE };
                painter.circle(to_screen(p), 4.5, fill, Stroke::new(1.5, HIGHLIGHT));
            }
        }
        if let Some(corners) = self.editor.boxing() {
            let area = Rect::from_points(&corners.map(to_screen));
            let stroke = Stroke::new(1.0, HIGHLIGHT);
            let fill = HIGHLIGHT.gamma_multiply(0.1);
            painter.rect(area, 0.0, fill, stroke, egui::StrokeKind::Middle);
        }
    }
}

/// Shows the outline of a selected object.
fn paint_selected(painter: &egui::Painter, object: &Object, to_screen: impl Fn(Point) -> Pos2) {
    let stroke = if object.locked {
        Stroke::new(2.0, LOCKED)
    } else {
        Stroke::new(1.5, HIGHLIGHT)
    };
    if let Some(symbol) = object.symbol_box() {
        let mut boxes = vec![Rect::from_points(&symbol.map(&to_screen))];
        let letters = object.lettering();
        if object.kind() == Kind::Place && !letters.is_empty() {
            let corners: Vec<Pos2> = letters
                .iter()
                .flat_map(|g| g.corners().map(&to_screen))
                .collect();
            boxes.push(Rect::from_points(&corners));
        }
        for shape in boxes {
            painter.rect_stroke(shape.expand(2.0), 3.0, stroke, egui::StrokeKind::Outside);
        }
        return;
    }
    let step = if object.kind() == Kind::Border { 1 } else { 2 };
    let line = object
        .line()
        .into_iter()
        .step_by(step)
        .map(to_screen)
        .collect();
    painter.add(if object.kind().is_area() {
        egui::Shape::closed_line(line, stroke)
    } else {
        egui::Shape::line(line, stroke)
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, pos2, vec2};
    use map_core::document::Document;

    /// A canvas of 1000 x 700 points, where the map has a scale of one half.
    struct Screen {
        ctx: egui::Context,
        canvas: Canvas,
        time: f64,
        modifiers: Modifiers,
    }

    impl Screen {
        fn new(document: Document) -> Self {
            let mut screen = Self {
                ctx: egui::Context::default(),
                canvas: Canvas::new(Editor::new(document)),
                time: 0.0,
                modifiers: Modifiers::NONE,
            };
            screen.frame(vec![]);
            screen.frame(vec![]);
            screen
        }

        fn frame(&mut self, mut events: Vec<Event>) {
            events.insert(0, Event::ModifiersChanged(self.modifiers));
            self.time += 1.0 / 60.0;
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 700.0))),
                time: Some(self.time),
                events,
                ..Default::default()
            };
            let mut output = self.ctx.run_ui(input, |ui| {
                egui::CentralPanel::no_frame().show(ui, |ui| self.canvas.show(ui, |_, _, _| ()));
            });
            output.textures_delta.clear();
        }

        fn button(&mut self, pos: Pos2, button: PointerButton, pressed: bool) {
            let modifiers = self.modifiers;
            self.frame(vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    modifiers,
                },
            ]);
        }

        fn drag(&mut self, button: PointerButton, path: &[Pos2]) {
            self.frame(vec![Event::PointerMoved(path[0])]);
            self.button(path[0], button, true);
            for pair in path.windows(2) {
                for k in 1..=10 {
                    let pos = pair[0].lerp(pair[1], k as f32 / 10.0);
                    self.frame(vec![Event::PointerMoved(pos)]);
                }
            }
            self.button(path[path.len() - 1], button, false);
            self.frame(vec![]);
            // Not part of a double click.
            self.time += 1.0;
        }

        fn click(&mut self, pos: Pos2, button: PointerButton) {
            self.frame(vec![Event::PointerMoved(pos)]);
            self.button(pos, button, true);
            self.button(pos, button, false);
            self.frame(vec![]);
            self.time += 1.0;
        }

        fn space(&mut self, pressed: bool) {
            self.frame(vec![Event::Key {
                key: egui::Key::Space,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            }]);
        }

        fn center(&self) -> Point {
            self.canvas.view.unwrap().center
        }
    }

    const LOOP: [Pos2; 5] = [
        pos2(300.0, 200.0),
        pos2(600.0, 200.0),
        pos2(600.0, 500.0),
        pos2(300.0, 500.0),
        pos2(300.0, 205.0),
    ];

    #[test]
    fn the_mouse_draws_where_it_is() {
        let mut screen = Screen::new(Document::default());
        screen.canvas.editor.set_tool(Tool::Draw(Kind::Land));
        screen.drag(PointerButton::Primary, &LOOP);
        let object = screen.canvas.editor.selected().expect("land was drawn");
        let start = object.map_points()[0];
        assert!(
            (start[0] - 600.0).abs() < 3.0 && (start[1] - 400.0).abs() < 3.0,
            "{start:?}"
        );
        assert_eq!(screen.center(), [1000.0, 700.0]);
    }

    #[test]
    fn panning_never_edits() {
        let mut screen = Screen::new(Document::demo());
        let objects = screen.canvas.editor.document().objects().to_vec();
        let land = objects[0].id;
        let path = [pos2(400.0, 350.0), pos2(450.0, 330.0)];
        for tool in [Tool::Select, Tool::Draw(Kind::Lake)] {
            screen.canvas.editor.set_tool(tool);
            // Even on the selected object.
            screen.canvas.editor.select(Some(land));
            let before = screen.center();
            screen.drag(PointerButton::Middle, &path);
            let middle = screen.center();
            assert!(middle[0] < before[0] - 50.0, "the middle button pans");
            screen.space(true);
            screen.drag(PointerButton::Primary, &path);
            screen.space(false);
            assert!(screen.center()[0] < middle[0] - 50.0, "Space pans");
        }
        screen.canvas.editor.set_tool(Tool::Select);
        screen.canvas.editor.select(None);
        let before = screen.center();
        screen.drag(PointerButton::Primary, &path);
        assert!(screen.center()[0] < before[0] - 50.0, "Select pans");
        screen.canvas.editor.select(Some(land));
        screen.canvas.editor.set_locked(true);
        let before = screen.center();
        screen.drag(PointerButton::Primary, &path);
        assert!(screen.center()[0] < before[0] - 50.0, "locked land pans");
        screen.canvas.editor.undo();
        assert_eq!(screen.canvas.editor.document().objects(), objects);
        assert!(!screen.canvas.editor.document().is_unsaved());
    }

    #[test]
    fn the_mouse_selects_and_moves() {
        let mut screen = Screen::new(Document::demo());
        screen.click(pos2(680.0, 440.0), PointerButton::Primary);
        let object = screen
            .canvas
            .editor
            .selected()
            .expect("something was clicked")
            .clone();
        assert_eq!(object.kind(), Kind::Forest);
        screen.drag(
            PointerButton::Primary,
            &[pos2(680.0, 440.0), pos2(720.0, 440.0)],
        );
        let moved = screen.canvas.editor.selected().unwrap();
        assert!((moved.anchor[0] - object.anchor[0] - 80.0).abs() < 2.0);
        assert_eq!(screen.center(), [1000.0, 700.0]);

        // Right-clicking a point removes it.
        let p = moved.map_points()[2];
        let count = moved.points.len();
        screen.click(pos2(p[0] / 2.0, p[1] / 2.0), PointerButton::Secondary);
        assert_eq!(
            screen.canvas.editor.selected().unwrap().points.len(),
            count - 1
        );

        // Clicking the sea deselects.
        screen.click(pos2(60.0, 300.0), PointerButton::Primary);
        assert!(screen.canvas.editor.selected().is_none());
    }

    fn anchors(screen: &Screen) -> Vec<Point> {
        let objects = screen.canvas.editor.document().objects();
        objects.iter().map(|o| o.anchor).collect()
    }

    #[test]
    fn the_mouse_places() {
        let mut screen = Screen::new(Document::default());
        screen
            .canvas
            .editor
            .set_tool(Tool::Place(map_core::document::Style::City));
        screen.click(pos2(300.0, 200.0), PointerButton::Primary);
        assert_eq!(anchors(&screen), [[600.0, 400.0]]);
        assert!(screen.canvas.editor.is_naming());

        // With movement, where the button is released.
        let path = [pos2(400.0, 300.0), pos2(500.0, 350.0)];
        screen.drag(PointerButton::Primary, &path);
        assert_eq!(anchors(&screen)[1..], [[1000.0, 700.0]]);
        assert_eq!(screen.center(), [1000.0, 700.0]);

        // Held down for a while.
        screen.button(pos2(100.0, 100.0), PointerButton::Primary, true);
        for _ in 0..120 {
            screen.frame(vec![]);
        }
        screen.button(pos2(100.0, 100.0), PointerButton::Primary, false);
        assert_eq!(anchors(&screen)[2..], [[200.0, 200.0]]);
        screen.time += 1.0;

        // Within one frame.
        let pos = pos2(150.0, 150.0);
        let event = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        screen.frame(vec![Event::PointerMoved(pos)]);
        screen.frame(vec![event(true), event(false)]);
        assert_eq!(anchors(&screen)[3..], [[300.0, 300.0]]);
        screen.time += 1.0;

        // A double click adds one place.
        for _ in 0..2 {
            screen.button(pos2(700.0, 600.0), PointerButton::Primary, true);
            screen.button(pos2(700.0, 600.0), PointerButton::Primary, false);
        }
        assert_eq!(anchors(&screen)[4..], [[1400.0, 1200.0]]);
        screen.time += 1.0;

        // Escape, without any movement.
        screen.button(pos2(800.0, 100.0), PointerButton::Primary, true);
        screen.canvas.editor.cancel();
        screen.button(pos2(800.0, 100.0), PointerButton::Primary, false);
        screen.time += 1.0;
        // Panning.
        screen.drag(PointerButton::Middle, &path);
        screen.space(true);
        screen.click(pos2(300.0, 300.0), PointerButton::Primary);
        screen.drag(PointerButton::Primary, &path);
        screen.space(false);
        assert_eq!(anchors(&screen).len(), 5);
        assert!(!screen.canvas.editor.is_busy());
    }

    #[test]
    fn the_mouse_draws_labels() {
        let mut screen = Screen::new(Document::default());
        screen.canvas.editor.set_tool(Tool::Draw(Kind::Label));
        let path = [pos2(300.0, 200.0), pos2(600.0, 200.0)];
        screen.drag(PointerButton::Primary, &path);
        let label = screen.canvas.editor.selected().expect("a label was drawn");
        assert_eq!(label.kind(), Kind::Label);
        assert!(!label.lettering().is_empty() && screen.canvas.editor.is_naming());
    }

    #[test]
    fn a_double_click_adds_a_point() {
        let mut screen = Screen::new(Document::demo());
        let lake = screen.canvas.editor.document().objects()[2].clone();
        screen.canvas.editor.select(Some(lake.id));
        let line = lake.line();
        let p = line[line.len() / 12];
        let pos = pos2(p[0] / 2.0, p[1] / 2.0);
        for _ in 0..2 {
            screen.button(pos, PointerButton::Primary, true);
            screen.button(pos, PointerButton::Primary, false);
        }
        screen.frame(vec![]);
        assert_eq!(
            screen.canvas.editor.selected().unwrap().points.len(),
            lake.points.len() + 1
        );
    }

    #[test]
    fn shift_selects_several() {
        let mut screen = Screen::new(Document::demo());
        let selected = |screen: &Screen| screen.canvas.editor.selection().count();
        screen.click(pos2(680.0, 440.0), PointerButton::Primary);
        assert_eq!(selected(&screen), 1);
        let forest = screen.canvas.editor.selected().unwrap().id;
        screen.modifiers = Modifiers::SHIFT;
        // Clicking quickly counts as several clicks.
        screen.click(pos2(680.0, 440.0), PointerButton::Primary);
        assert_eq!(selected(&screen), 0);
        for _ in 0..2 {
            screen.button(pos2(680.0, 440.0), PointerButton::Primary, true);
            screen.button(pos2(680.0, 440.0), PointerButton::Primary, false);
        }
        assert_eq!(selected(&screen), 0);
        screen.time += 1.0;
        screen.click(pos2(60.0, 300.0), PointerButton::Primary);

        // A box, even from a selected object.
        screen.canvas.editor.select(Some(forest));
        let before = anchors(&screen);
        let path = [pos2(680.0, 440.0), pos2(1.0, 1.0)];
        screen.drag(PointerButton::Primary, &path);
        let path = [pos2(1.0, 1.0), pos2(999.0, 699.0)];
        screen.drag(PointerButton::Primary, &path);
        let count = selected(&screen);
        assert!(count > 5, "{count}");
        assert_eq!(screen.center(), [1000.0, 700.0]);
        // Space still pans.
        screen.space(true);
        let path = [pos2(400.0, 350.0), pos2(450.0, 350.0)];
        screen.drag(PointerButton::Primary, &path);
        screen.space(false);
        assert!(screen.center()[0] < 990.0);
        screen.drag(PointerButton::Middle, &[path[1], path[0]]);
        assert_eq!((selected(&screen), anchors(&screen)), (count, before));

        // Without Shift, they move.
        screen.modifiers = Modifiers::NONE;
        let before = anchors(&screen);
        screen.drag(PointerButton::Primary, &path);
        let after = anchors(&screen);
        let moved = before.iter().zip(&after).filter(|(a, b)| a != b).count();
        assert_eq!(moved, count);
        // Other tools draw with Shift too.
        screen.modifiers = Modifiers::SHIFT;
        screen.canvas.editor.set_tool(Tool::Draw(Kind::Land));
        screen.drag(PointerButton::Primary, &LOOP);
        assert_eq!(anchors(&screen).len(), after.len() + 1);
    }

    #[test]
    fn objects_are_pasted_at_the_mouse() {
        let mut map = Document::default();
        let shape = map_core::document::Shape::Compass { size: 200.0 };
        let id = map.add(shape, &[[500.0, 500.0]], 1.0);
        let mut screen = Screen::new(map);
        screen.canvas.editor.select(Some(id));
        let text = screen.canvas.editor.copied().unwrap();
        screen.canvas.paste(&text);
        screen.frame(vec![Event::PointerMoved(pos2(300.0, 200.0))]);
        screen.canvas.paste(&text);
        screen.frame(vec![Event::PointerGone]);
        screen.canvas.duplicate(1.0);
        let expected = [
            [500.0, 500.0],
            [1000.0, 700.0],
            [600.0, 400.0],
            [640.0, 440.0],
        ];
        assert_eq!(anchors(&screen), expected);
    }

    #[test]
    fn the_whole_border_can_be_seen() {
        use map_core::document::{BorderStyle, Document, Shape};
        let canvas = |corners: &[Point]| {
            let mut map = Document::default();
            if !corners.is_empty() {
                let style = BorderStyle::Lines;
                map.add(Shape::Border { style }, corners, 1.0);
            }
            let mut canvas = Canvas::new(Editor::default());
            canvas.pixels = [1000, 700];
            canvas.open(Editor::new(map));
            canvas
        };
        let usual = canvas(&[]);
        let [least, most] = usual.scales();
        assert_eq!((usual.fit().scale, least, most), (0.5, 0.125, 4.0));
        // Wider than usual, with the border's width on both sides.
        let wide = canvas(&[[-1000.0, 0.0], [2900.0, 1400.0]]);
        assert_eq!(wide.fit().center, [950.0, 700.0]);
        assert!((wide.fit().scale - 0.25).abs() < 1e-4);
        assert_eq!(wide.scales(), [wide.fit().scale * View::MIN_ZOOM, most]);
        // A small one does not limit zooming out.
        let small = canvas(&[[100.0, 100.0], [500.0, 400.0]]);
        assert!(small.fit().scale > 1.0 && small.fit().scale < most);
        assert_eq!(small.scales(), [least, most]);
        assert!(small.view.is_none(), "it starts with the view that fits");
    }
}
