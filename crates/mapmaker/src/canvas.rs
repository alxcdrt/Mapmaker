//! The area showing the map, where the mouse draws and edits.

use eframe::egui::{self, Color32, PointerButton, Pos2, Rect, Stroke};
use map_core::Point;
use map_core::document::MAP_SIZE;
use map_core::editor::{Editor, Tool};
use map_core::view::View;

const HIGHLIGHT: Color32 = Color32::from_rgb(190, 60, 30);

#[derive(Clone, Copy, PartialEq)]
enum Drag {
    None,
    Pan,
    Edit,
}

pub struct Canvas {
    pub editor: Editor,
    pub view: Option<View>,
    /// Size on screen.
    pub pixels: [u32; 2],
    drag: Drag,
}

impl Canvas {
    pub fn new(editor: Editor) -> Self {
        Self {
            editor,
            view: None,
            pixels: [1, 1],
            drag: Drag::None,
        }
    }

    /// Replaces the map being edited.
    pub fn open(&mut self, editor: Editor) {
        *self = Self {
            pixels: self.pixels,
            ..Self::new(editor)
        };
    }

    /// The view of the whole map.
    pub fn fit(&self) -> View {
        View::fit(MAP_SIZE, self.pixels.map(|p| p as f32))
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
                view.zoom_at([offset.x, offset.y], (scroll * 0.004).exp(), fit.scale);
            }
        }

        let to_map = |view: &View, p: Pos2| {
            let offset = (p - rect.center()) * ratio;
            view.map_point([offset.x, offset.y])
        };
        // Distances to aim at are the same size on every monitor.
        let scale = view.scale / ratio;
        let (origin, position, space) = ui.input(|i| {
            let space = i.key_down(egui::Key::Space);
            (i.pointer.press_origin(), i.pointer.interact_pos(), space)
        });
        let space = space && !ui.ctx().egui_wants_keyboard_input();

        if response.drag_started_by(PointerButton::Middle) {
            self.drag = Drag::Pan;
        } else if response.drag_started_by(PointerButton::Primary)
            && let Some(origin) = origin
        {
            let edits = !space && self.editor.press(to_map(&view, origin), scale);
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
        if response.drag_stopped() {
            if self.drag == Drag::Edit {
                self.editor.release(scale);
            }
            self.drag = Drag::None;
        }
        if let Some(position) = response.interact_pointer_pos()
            && !space
        {
            let p = to_map(&view, position);
            if response.double_clicked() {
                self.editor.double_click(p, scale);
            } else if response.clicked() {
                self.editor.click(p, scale);
            } else if response.secondary_clicked() {
                self.editor.right_click(p, scale);
            }
        }
        self.view = Some(view);
        let cursor = match self.editor.tool() {
            _ if space || self.drag == Drag::Pan => egui::CursorIcon::Grab,
            Tool::Draw(_) => egui::CursorIcon::Crosshair,
            Tool::Select => egui::CursorIcon::Default,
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
        if let Some(points) = self.editor.drawing() {
            let line = points.iter().map(|&p| to_screen(p)).collect();
            painter.line(line, Stroke::new(2.0, HIGHLIGHT));
        } else if let Some(object) = self.editor.selected() {
            let line = object
                .line()
                .into_iter()
                .step_by(2)
                .map(to_screen)
                .collect();
            let stroke = Stroke::new(1.5, HIGHLIGHT);
            painter.add(if object.kind().is_area() {
                egui::Shape::closed_line(line, stroke)
            } else {
                egui::Shape::line(line, stroke)
            });
            for (i, p) in object.map_points().into_iter().enumerate() {
                // A river's source stands out.
                let source = i == 0 && !object.kind().is_area();
                let fill = if source { HIGHLIGHT } else { Color32::WHITE };
                painter.circle(to_screen(p), 4.5, fill, stroke);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, pos2, vec2};
    use map_core::document::{Document, Kind};

    /// A canvas of 1000 x 700 points, where the map has a scale of one half.
    struct Screen {
        ctx: egui::Context,
        canvas: Canvas,
        time: f64,
    }

    impl Screen {
        fn new(document: Document) -> Self {
            let mut screen = Self {
                ctx: egui::Context::default(),
                canvas: Canvas::new(Editor::new(document)),
                time: 0.0,
            };
            screen.frame(vec![]);
            screen.frame(vec![]);
            screen
        }

        fn frame(&mut self, events: Vec<Event>) {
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
            let modifiers = Modifiers::NONE;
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
        assert_eq!(screen.canvas.editor.document().objects(), objects);
        assert!(!screen.canvas.editor.document().is_unsaved());
    }

    #[test]
    fn the_mouse_selects_and_moves() {
        let mut screen = Screen::new(Document::demo());
        screen.click(pos2(680.0, 400.0), PointerButton::Primary);
        let object = screen
            .canvas
            .editor
            .selected()
            .expect("something was clicked")
            .clone();
        assert_eq!(object.kind(), Kind::Forest);
        screen.drag(
            PointerButton::Primary,
            &[pos2(680.0, 400.0), pos2(720.0, 400.0)],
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
        screen.click(pos2(20.0, 20.0), PointerButton::Primary);
        assert!(screen.canvas.editor.selected().is_none());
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
}
