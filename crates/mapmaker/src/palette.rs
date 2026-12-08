//! The column of tools.

use crate::icons;
use eframe::egui::{self, Color32, Key};
use map_core::document::{Kind, Style};
use map_core::editor::Tool;

type Group = &'static [(Tool, &'static str, Key)];

const GROUPS: [Group; 5] = [
    &[(Tool::Select, "Select", Key::V)],
    &[
        (Tool::Draw(Kind::Land), "Land", Key::A),
        (Tool::Draw(Kind::Lake), "Lake", Key::L),
        (Tool::Draw(Kind::River), "River", Key::R),
    ],
    &[
        (Tool::Draw(Kind::Forest), "Forest", Key::F),
        (Tool::Draw(Kind::Mountains), "Mountains", Key::M),
        (Tool::Draw(Kind::Hills), "Hills", Key::H),
    ],
    &[
        (Tool::Draw(Kind::Country), "Country", Key::B),
        (Tool::Draw(Kind::Road), "Road", Key::D),
        (Tool::Place(Style::City), "City", Key::C),
        (Tool::Place(Style::Town), "Town", Key::T),
        (Tool::Place(Style::Castle), "Point of Interest", Key::P),
    ],
    &[
        (Tool::Draw(Kind::Label), "Label", Key::N),
        (Tool::Title, "Title", Key::I),
        (Tool::Compass, "Compass Rose", Key::W),
        (Tool::Draw(Kind::Border), "Border", Key::E),
    ],
];

const GAP: f32 = 6.0;
const MARGIN: f32 = 8.0;
/// Width of the column.
pub const WIDTH: f32 = 2.0 * icons::SIZE + GAP + 2.0 * MARGIN;

/// Every tool, with its name and key.
pub fn tools() -> impl Iterator<Item = (Tool, &'static str, Key)> {
    GROUPS.into_iter().flatten().copied()
}

pub struct Palette {
    /// In the order of the tools.
    icons: Vec<egui::Mesh>,
}

impl Palette {
    pub fn new() -> Self {
        let icon = |(tool, ..): (Tool, &str, Key)| {
            let drawing = icons::draw(tool);
            let mut mesh = egui::Mesh::default();
            for vertex in drawing.vertices {
                let [r, g, b, _] = vertex.color;
                mesh.colored_vertex(vertex.position.into(), Color32::from_rgb(r, g, b));
            }
            mesh.indices = drawing.indices;
            mesh
        };
        Self {
            icons: tools().map(icon).collect(),
        }
    }

    /// Shows the tools, and returns the one that is clicked.
    pub fn show(&self, ui: &mut egui::Ui, chosen: Tool) -> Option<Tool> {
        let mut clicked = None;
        let mut icons = self.icons.iter();
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.spacing_mut().item_spacing = [GAP; 2].into();
            ui.add_space(2.0);
            for (i, group) in GROUPS.into_iter().enumerate() {
                if i > 0 {
                    ui.separator();
                }
                for pair in group.chunks(2) {
                    ui.horizontal(|ui| {
                        for (&(tool, name, key), icon) in pair.iter().zip(icons.by_ref()) {
                            let name = format!("{name} ({})", key.name());
                            if button(ui, icon, &name, tool == chosen) {
                                clicked = Some(tool);
                            }
                        }
                    });
                }
            }
        });
        clicked
    }
}

/// Shows a tool's icon, and returns whether it was clicked.
fn button(ui: &mut egui::Ui, icon: &egui::Mesh, name: &str, chosen: bool) -> bool {
    let size = egui::Vec2::splat(icons::SIZE);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, chosen, name));
    let mut icon = icon.clone();
    icon.translate(rect.min.to_vec2());
    ui.painter().add(icon);
    let color = ui.visuals().selection.stroke.color;
    let width = match () {
        _ if chosen => 3.0,
        _ if response.hovered() || response.has_focus() => 1.0,
        _ => 0.0,
    };
    let stroke = egui::Stroke::new(width, color);
    ui.painter()
        .rect_stroke(rect, 4.0, stroke, egui::StrokeKind::Outside);
    // Unlike other tooltips, this appears at once.
    let mut tooltip = egui::Tooltip::for_widget(&response);
    tooltip.popup = tooltip
        .popup
        .open(response.hovered())
        .align(egui::RectAlign::RIGHT);
    tooltip.show(|ui| ui.label(name));
    response.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, pos2, vec2};

    struct Screen {
        ctx: egui::Context,
        palette: Palette,
        chosen: Tool,
        height: f32,
        /// What the last frame shows.
        shapes: Vec<egui::Shape>,
    }

    impl Screen {
        fn new(height: f32) -> Self {
            Self {
                ctx: egui::Context::default(),
                palette: Palette::new(),
                chosen: Tool::Select,
                height,
                shapes: Vec::new(),
            }
        }

        fn frame(&mut self, events: Vec<Event>) -> Option<Tool> {
            let size = vec2(600.0, self.height);
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(pos2(0.0, 0.0), size)),
                events,
                ..Default::default()
            };
            let mut clicked = None;
            let mut output = self.ctx.run_ui(input, |ui| {
                egui::Panel::left("tools").exact_size(WIDTH).show(ui, |ui| {
                    clicked = clicked.or(self.palette.show(ui, self.chosen));
                });
            });
            output.textures_delta.clear();
            self.shapes = output.shapes.into_iter().map(|s| s.shape).collect();
            clicked
        }

        fn click(&mut self, pos: egui::Pos2) -> Option<Tool> {
            self.frame(vec![Event::PointerMoved(pos)]);
            let mut clicked = None;
            for pressed in [true, false] {
                let event = Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                };
                clicked = clicked.or(self.frame(vec![event]));
            }
            clicked
        }

        /// Each tool's position, in the order they are found.
        fn find(&mut self) -> Vec<(Tool, egui::Pos2)> {
            let mut found: Vec<(Tool, egui::Pos2)> = Vec::new();
            for y in (4..self.height as i32).step_by(8) {
                for x in [WIDTH * 0.3, WIDTH * 0.7] {
                    let pos = pos2(x, y as f32);
                    if let Some(tool) = self.click(pos)
                        && found.iter().all(|f| f.0 != tool)
                    {
                        found.push((tool, pos));
                    }
                }
            }
            found
        }

        fn texts(&self) -> Vec<String> {
            fn add(shape: &egui::Shape, texts: &mut Vec<String>) {
                match shape {
                    egui::Shape::Text(text) => texts.push(text.galley.text().to_owned()),
                    egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| add(s, texts)),
                    _ => {}
                }
            }
            let mut texts = Vec::new();
            self.shapes.iter().for_each(|s| add(s, &mut texts));
            texts
        }

        /// How many icons are marked as chosen.
        fn marks(&self) -> usize {
            let marked = |s: &&egui::Shape| matches!(s, egui::Shape::Rect(r) if r.stroke.width == 3.0 && r.rect.width() == icons::SIZE);
            self.shapes.iter().filter(marked).count()
        }
    }

    #[test]
    fn every_tool_can_be_clicked() {
        // Less than below the top row in the usual window.
        let mut screen = Screen::new(700.0);
        let found: Vec<Tool> = screen.find().into_iter().map(|f| f.0).collect();
        let all: Vec<Tool> = tools().map(|t| t.0).collect();
        assert_eq!(found, all);
        assert_eq!(all.len(), 16);
    }

    #[test]
    fn the_chosen_tool_is_marked() {
        let mut screen = Screen::new(700.0);
        for (tool, ..) in tools() {
            screen.chosen = tool;
            screen.frame(vec![]);
            assert_eq!(screen.marks(), 1, "{tool:?}");
        }
        screen.chosen = Tool::Place(Style::Ruins);
        screen.frame(vec![]);
        assert_eq!(screen.marks(), 0);
    }

    #[test]
    fn short_windows_scroll() {
        let mut screen = Screen::new(200.0);
        let before = screen.find();
        assert!(before.len() < 10);
        let pos = pos2(40.0, 100.0);
        screen.frame(vec![Event::PointerMoved(pos)]);
        for _ in 0..40 {
            screen.frame(vec![Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0.0, -100.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                modifiers: Modifiers::NONE,
            }]);
        }
        let after = screen.find();
        assert!(after.iter().any(|f| f.0 == Tool::Draw(Kind::Border)));
    }

    #[test]
    fn names_appear_at_once() {
        let mut screen = Screen::new(700.0);
        let places = screen.find();
        screen.frame(vec![Event::PointerGone]);
        screen.frame(vec![]);
        assert!(screen.texts().is_empty());
        // Straight down, so that a name must not be in the way of the next icon.
        for ((tool, name, key), (found, pos)) in tools().zip(places) {
            assert_eq!(tool, found);
            for k in 0..3 {
                let moving = pos + vec2(k as f32, 0.0);
                screen.frame(vec![Event::PointerMoved(moving)]);
            }
            let expected = format!("{name} ({})", key.name());
            assert_eq!(screen.texts(), [expected]);
        }
    }
}
