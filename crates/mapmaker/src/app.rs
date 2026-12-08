//! The application window.

use crate::canvas::Canvas;
use crate::check::Check;
use crate::export;
use crate::files::{Answer, Files, Leave, Next};
use crate::gpu::{GpuMap, GpuMeshes, MapPainter};
use crate::mesh::{self, MapMesh};
use eframe::egui::{Key, KeyboardShortcut, Modifiers};
use eframe::{egui, egui_wgpu, wgpu};
use map_core::document::{
    BorderStyle, COMPASS_SIZES, CountryColor, Document, Kind, LABEL_SIZES, RoadStyle, Shape, Style,
};
use map_core::editor::{Editor, Tool};
use map_core::file;
use map_core::view::View;
use std::error::Error;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Taking longer than this to prepare the map makes dragging jerky.
const SLOW_UPDATE: Duration = Duration::from_millis(16);

const TOOLS: [(Tool, &str, Key); 16] = [
    (Tool::Select, "Select", Key::V),
    (Tool::Draw(Kind::Land), "Land", Key::A),
    (Tool::Draw(Kind::Lake), "Lake", Key::L),
    (Tool::Draw(Kind::River), "River", Key::R),
    (Tool::Draw(Kind::Forest), "Forest", Key::F),
    (Tool::Draw(Kind::Mountains), "Mountains", Key::M),
    (Tool::Draw(Kind::Hills), "Hills", Key::H),
    (Tool::Draw(Kind::Road), "Road", Key::D),
    (Tool::Draw(Kind::Country), "Country", Key::B),
    (Tool::Place(Style::City), "City", Key::C),
    (Tool::Place(Style::Town), "Town", Key::T),
    (Tool::Place(Style::Castle), "Point of Interest", Key::P),
    (Tool::Draw(Kind::Label), "Label", Key::N),
    (Tool::Title, "Title", Key::I),
    (Tool::Compass, "Compass Rose", Key::W),
    (Tool::Draw(Kind::Border), "Border", Key::E),
];

#[derive(Clone)]
enum Command {
    New,
    Open,
    Save,
    SaveAs,
    Export,
    ExportView,
    Undo,
    Redo,
    Delete,
    SelectAll,
    Copy,
    Paste(String),
    Duplicate,
    Cancel,
    Tool(Tool),
}

/// Takes the commands given with the keyboard out of the input.
fn keyboard_commands(ctx: &egui::Context) -> Vec<Command> {
    const CTRL_SHIFT: Modifiers = Modifiers::COMMAND.plus(Modifiers::SHIFT);
    // Longer shortcuts come first, as shorter ones also match them.
    let mut shortcuts = vec![
        (CTRL_SHIFT, Key::S, Command::SaveAs),
        (Modifiers::COMMAND, Key::S, Command::Save),
        (Modifiers::COMMAND, Key::O, Command::Open),
        (Modifiers::COMMAND, Key::N, Command::New),
    ];
    if !ctx.egui_wants_keyboard_input() {
        shortcuts.extend([
            (CTRL_SHIFT, Key::Z, Command::Redo),
            (Modifiers::COMMAND, Key::Z, Command::Undo),
            (Modifiers::COMMAND, Key::Y, Command::Redo),
            (Modifiers::COMMAND, Key::A, Command::SelectAll),
            (Modifiers::COMMAND, Key::D, Command::Duplicate),
            (Modifiers::NONE, Key::Delete, Command::Delete),
            (Modifiers::NONE, Key::Escape, Command::Cancel),
        ]);
        shortcuts.extend(TOOLS.map(|(tool, _, key)| (Modifiers::NONE, key, Command::Tool(tool))));
    }
    ctx.input_mut(|input| {
        shortcuts.retain(|(modifiers, key, _)| {
            input.consume_shortcut(&KeyboardShortcut::new(*modifiers, *key))
        });
    });
    let mut commands: Vec<_> = shortcuts.into_iter().map(|(.., command)| command).collect();
    if !ctx.egui_wants_keyboard_input() {
        // Ctrl+C and Ctrl+V do not arrive as keys.
        ctx.input_mut(|input| {
            input.events.retain(|event| {
                match event {
                    egui::Event::Copy => commands.push(Command::Copy),
                    egui::Event::Paste(text) => commands.push(Command::Paste(text.clone())),
                    _ => return true,
                }
                false
            });
        });
    }
    commands
}

pub struct App {
    pub canvas: Canvas,
    mesh: MapMesh,
    meshes: GpuMeshes,
    map: Arc<GpuMap>,
    painter: Arc<MapPainter>,
    render_state: egui_wgpu::RenderState,
    files: Files,
    title: String,
    may_close: bool,
    /// Whether the map is drawn as it was, because the objects being moved are
    /// too many to keep up with the mouse. Their outlines do.
    is_behind: bool,
    frame_ms: f32,
    message: Option<String>,
    check: Option<Check>,
}

impl App {
    pub fn new(
        render_state: egui_wgpu::RenderState,
        document: Document,
        check: Option<Check>,
    ) -> Self {
        let device = &render_state.device;
        let mesh = MapMesh::default();
        let mut meshes = GpuMeshes::new(device);
        let map = meshes.update(device, &mesh);
        let painter = Arc::new(MapPainter::new(device, render_state.target_format));
        let mut app = Self {
            canvas: Canvas::new(Editor::new(document)),
            mesh,
            meshes,
            map,
            painter,
            render_state,
            files: Files::default(),
            title: String::new(),
            may_close: false,
            is_behind: false,
            frame_ms: 0.0,
            message: None,
            check,
        };
        app.update_map();
        app
    }

    /// Prepares the map's current state for drawing.
    fn update_map(&mut self) {
        let moving = self.canvas.editor.is_moving_several();
        if self.is_behind && moving {
            return;
        }
        let start = Instant::now();
        let objects = self.canvas.editor.document().objects();
        if self.mesh.refresh(objects) {
            self.map = self.meshes.update(&self.render_state.device, &self.mesh);
        }
        self.is_behind = moving && start.elapsed() > SLOW_UPDATE;
    }

    /// Exports the whole map if it has a border, or else its visible part.
    pub fn export(&self, path: &Path) -> Result<(), Box<dyn Error>> {
        let border = self.canvas.editor.document().border();
        let Some(area) = border.and_then(|b| b.border_outside()) else {
            return self.export_visible(path);
        };
        let state = &self.render_state;
        let (view, pixels) = export::whole(area);
        let image = export::render(&state.device, &state.queue, &self.map, view, pixels, 1)?;
        export::save(&image, path)
    }

    fn export_visible(&self, path: &Path) -> Result<(), Box<dyn Error>> {
        let view = self.canvas.view.ok_or("the map is not visible yet")?;
        self.export_view(path, view, export::SCALE)
    }

    pub fn export_view(&self, path: &Path, view: View, scale: u32) -> Result<(), Box<dyn Error>> {
        let state = &self.render_state;
        let pixels = self.canvas.pixels;
        let image = export::render(&state.device, &state.queue, &self.map, view, pixels, scale)?;
        export::save(&image, path)
    }

    /// Tells the user how an export went.
    pub fn report_export(&mut self, path: &Path, result: Result<(), Box<dyn Error>>) {
        self.message = Some(match result {
            Ok(()) => format!("Saved {}", path.display()),
            Err(error) => format!("Could not export to {}: {error}", path.display()),
        });
    }

    fn file_dialog() -> rfd::FileDialog {
        rfd::FileDialog::new().add_filter("Mapmaker map", &[file::EXTENSION])
    }

    fn run(&mut self, command: Command, ctx: &egui::Context) {
        // Files are left alone in the middle of a drag.
        let busy = self.canvas.editor.is_busy();
        let editor = &mut self.canvas.editor;
        match command {
            Command::Undo => editor.undo(),
            Command::Redo => editor.redo(),
            Command::Delete => editor.delete_selected(),
            Command::SelectAll => editor.select_all(),
            Command::Copy => {
                if let Some(text) = editor.copied() {
                    ctx.copy_text(text);
                }
            }
            Command::Paste(text) => self.canvas.paste(&text),
            Command::Duplicate => self.canvas.duplicate(ctx.pixels_per_point()),
            Command::Cancel => editor.cancel(),
            Command::Tool(tool) => editor.set_tool(tool),
            _ if busy => {}
            Command::New => self.start_leaving(Leave::New, ctx),
            Command::Open => self.start_leaving(Leave::Open, ctx),
            Command::Save => {
                self.save(false);
            }
            Command::SaveAs => {
                self.save(true);
            }
            Command::Export | Command::ExportView => {
                let dialog = rfd::FileDialog::new().add_filter("PNG image", &["png"]);
                if let Some(path) = dialog.set_file_name("map.png").save_file() {
                    let result = match command {
                        Command::Export => self.export(&path),
                        _ => self.export_visible(&path),
                    };
                    self.report_export(&path, result);
                }
            }
        }
    }

    /// Returns whether the map was saved.
    fn save(&mut self, ask_where: bool) -> bool {
        let path = match &self.files.path {
            Some(path) if !ask_where => path.clone(),
            _ => {
                let name = format!("Untitled.{}", file::EXTENSION);
                match Self::file_dialog().set_file_name(name).save_file() {
                    Some(path) => path,
                    None => return false,
                }
            }
        };
        match file::save(self.canvas.editor.document(), &path) {
            Ok(()) => {
                self.canvas.editor.mark_saved();
                self.message = Some(format!("Saved {}", path.display()));
                self.files.path = Some(path);
                true
            }
            Err(error) => {
                self.message = Some(format!("Could not save {}: {error}", path.display()));
                false
            }
        }
    }

    fn start_leaving(&mut self, leave: Leave, ctx: &egui::Context) {
        let unsaved = self.canvas.editor.document().is_unsaved();
        if self.files.leave(leave, unsaved) {
            self.leave(leave, ctx);
        }
    }

    fn leave(&mut self, leave: Leave, ctx: &egui::Context) {
        match leave {
            Leave::New => {
                self.canvas.open(Editor::default());
                self.files.path = None;
                self.message = None;
            }
            Leave::Open => {
                if let Some(path) = Self::file_dialog().pick_file() {
                    self.open(&path);
                }
            }
            Leave::Close => {
                self.may_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    fn open(&mut self, path: &Path) {
        match file::load(path) {
            Ok(document) => {
                self.canvas.open(Editor::new(document));
                self.files.path = Some(path.to_owned());
                self.message = None;
            }
            Err(error) => {
                self.message = Some(format!("Could not open {}: {error}", path.display()));
            }
        }
    }

    /// Asks about unsaved changes, if needed.
    fn ask(&mut self, ctx: &egui::Context) {
        if self.files.asking().is_none() {
            return;
        }
        let dialog = egui::Modal::new(egui::Id::unique("unsaved changes")).show(ctx, |ui| {
            ui.heading("Save your changes?");
            ui.label("This map has changes that are not saved.");
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let button =
                    |ui: &mut egui::Ui, text, answer| ui.button(text).clicked().then_some(answer);
                let save = button(ui, "Save", Answer::Save);
                let discard = button(ui, "Discard", Answer::Discard);
                let cancel = button(ui, "Cancel", Answer::Cancel);
                save.or(discard).or(cancel)
            })
            .inner
        });
        let escape = ctx.input(|i| i.key_pressed(Key::Escape));
        let Some(answer) = dialog.inner.or(escape.then_some(Answer::Cancel)) else {
            return;
        };
        let mut files = std::mem::take(&mut self.files);
        let next = files.answer(answer, |files| {
            self.files.path = files.path.take();
            let saved = self.save(false);
            files.path = self.files.path.take();
            saved
        });
        self.files = files;
        if let Next::Go(leave) = next {
            self.leave(leave, ctx);
        }
    }

    fn toolbar(&self, ui: &mut egui::Ui) -> Option<Command> {
        let editor = &self.canvas.editor;
        let mut command = None;
        ui.horizontal_wrapped(|ui| {
            let bordered = editor.document().border().is_some();
            for (name, hint, chosen) in [
                ("New", "Ctrl+N", Command::New),
                ("Open…", "Ctrl+O", Command::Open),
                ("Save", "Ctrl+S", Command::Save),
                ("Save As…", "Ctrl+Shift+S", Command::SaveAs),
                (
                    "Export PNG…",
                    if bordered {
                        "Save the whole map as an image"
                    } else {
                        "Save the visible map as an image"
                    },
                    Command::Export,
                ),
                (
                    "Export View…",
                    "Save only the visible part of the map as an image",
                    Command::ExportView,
                ),
            ] {
                if matches!(chosen, Command::ExportView) && !bordered {
                    continue;
                }
                if ui.button(name).on_hover_text(hint).clicked() {
                    command = Some(chosen);
                }
            }
            ui.separator();
            for (tool, name, key) in TOOLS {
                let label = ui.selectable_label(editor.tool() == tool, name);
                if label.on_hover_text(key.name()).clicked() {
                    command = Some(Command::Tool(tool));
                }
            }
            ui.separator();
            for (name, hint, enabled, chosen) in [
                (
                    "Undo",
                    "Ctrl+Z",
                    editor.document().can_undo(),
                    Command::Undo,
                ),
                (
                    "Redo",
                    "Ctrl+Y",
                    editor.document().can_redo(),
                    Command::Redo,
                ),
            ] {
                let button = ui.add_enabled(enabled, egui::Button::new(name));
                if button.on_hover_text(hint).clicked() {
                    command = Some(chosen);
                }
            }
            ui.separator();
            ui.weak(format!("{:.1} ms per frame", self.frame_ms));
        });
        command
    }
}

/// A line of text. Selects all of it and starts typing if `start` is set.
fn text_field(ui: &mut egui::Ui, text: &mut String, id: egui::Id, start: bool) -> egui::Response {
    if start {
        let mut state = egui::text_edit::TextEditState::load(ui.ctx(), id).unwrap_or_default();
        let all = egui::text::CCursorRange::two(
            egui::text::CCursor::new(0),
            egui::text::CCursor::new(text.chars().count()),
        );
        state.cursor.set_char_range(Some(all));
        state.store(ui.ctx(), id);
        ui.memory_mut(|m| m.request_focus(id));
    }
    let field = egui::TextEdit::singleline(text).id(id);
    ui.add(field.desired_width(f32::INFINITY))
}

/// A slider for a size. Returns whether it is finished with.
fn size_field(
    ui: &mut egui::Ui,
    name: &str,
    size: &mut f32,
    sizes: std::ops::RangeInclusive<f32>,
) -> bool {
    ui.add_space(6.0);
    ui.label(name);
    let slider = egui::Slider::new(size, sizes)
        .clamping(egui::SliderClamping::Edits)
        .max_decimals(0);
    let response = ui.add(slider);
    response.drag_stopped() || response.lost_focus()
}

/// A button that shows a country's color.
fn swatch(ui: &mut egui::Ui, color: CountryColor, chosen: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::click());
    // As it looks on the map, mixed with parchment.
    let [r, g, b, _] = mesh::wash(color);
    let [r, g, b] =
        [(r, 240), (g, 222), (b, 180)].map(|(c, p): (u8, u16)| (u16::from(c) * p / 255) as u8);
    let visuals = ui.visuals();
    let stroke = if chosen {
        egui::Stroke::new(3.0, visuals.strong_text_color())
    } else if response.hovered() || response.has_focus() {
        egui::Stroke::new(1.5, visuals.strong_text_color())
    } else {
        egui::Stroke::new(1.0, visuals.weak_text_color())
    };
    let fill = egui::Color32::from_rgb(r, g, b);
    ui.painter().rect(
        rect.shrink(1.0),
        3.0,
        fill,
        stroke,
        egui::StrokeKind::Inside,
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::RadioButton, true, chosen, color.name())
    });
    response.on_hover_text(color.name()).clicked()
}

/// Fields for what only some kinds of objects have.
fn shape_fields(ui: &mut egui::Ui, editor: &mut Editor, start: bool) {
    let Some(object) = editor.selected().cloned() else {
        return;
    };
    let id = egui::Id::unique(("text", object.id.0));
    let mut shape = object.shape.clone();
    let mut finished = false;
    match &mut shape {
        Shape::Place { style, name, .. } => {
            ui.add_space(6.0);
            ui.label("Name");
            finished |= text_field(ui, name, id, start).lost_focus();
            ui.add_space(6.0);
            ui.label("Symbol");
            let mut chosen = *style;
            egui::ComboBox::from_id_salt("symbol")
                .selected_text(chosen.name())
                .show_ui(ui, |ui| {
                    for style in Style::ALL {
                        ui.selectable_value(&mut chosen, style, style.name());
                    }
                });
            if chosen != *style {
                editor.set_style(chosen);
                return;
            }
        }
        Shape::Label {
            text,
            size,
            tracking,
        } => {
            ui.add_space(6.0);
            ui.label("Text");
            finished |= text_field(ui, text, id, start).lost_focus();
            for (name, value, range) in [
                ("Size", size, LABEL_SIZES),
                ("Letter spacing", tracking, 0.0..=80.0),
            ] {
                finished |= size_field(ui, name, value, range);
            }
        }
        Shape::Country {
            name, size, color, ..
        } => {
            ui.add_space(6.0);
            ui.label("Name");
            finished |= text_field(ui, name, id, start).lost_focus();
            finished |= size_field(ui, "Name size", size, LABEL_SIZES);
            ui.add_space(6.0);
            ui.label("Color");
            let mut chosen = *color;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                for color in CountryColor::ALL {
                    if swatch(ui, color, color == chosen) {
                        chosen = color;
                    }
                }
            });
            ui.add_space(6.0);
            let button = ui.add_enabled(
                editor.can_bring_to_front(),
                egui::Button::new("Bring to Front"),
            );
            let hint = "Take the land shared with other countries";
            let to_front = button.on_hover_text(hint).clicked();
            if chosen != *color {
                editor.set_color(chosen);
                return;
            }
            if to_front {
                editor.bring_to_front();
                return;
            }
        }
        Shape::Title { text, size } => {
            ui.add_space(6.0);
            ui.label("Text");
            finished |= text_field(ui, text, id, start).lost_focus();
            finished |= size_field(ui, "Size", size, LABEL_SIZES);
        }
        Shape::Compass { size } => finished |= size_field(ui, "Size", size, COMPASS_SIZES),
        Shape::Border { style } => {
            ui.add_space(6.0);
            let mut chosen = *style;
            ui.horizontal(|ui| {
                for style in BorderStyle::ALL {
                    ui.radio_value(&mut chosen, style, style.name());
                }
            });
            if chosen != *style {
                editor.set_border_style(chosen);
            }
            return;
        }
        Shape::Road { style } => {
            ui.add_space(6.0);
            let mut chosen = *style;
            ui.horizontal(|ui| {
                for style in RoadStyle::ALL {
                    ui.radio_value(&mut chosen, style, style.name());
                }
            });
            if chosen != *style {
                editor.set_road_style(chosen);
            }
            return;
        }
        _ => return,
    }
    if shape != object.shape {
        editor.set_shape(shape);
    }
    if finished {
        editor.finish_change();
    }
}

/// Locks or unlocks the selected objects. Returns whether all are locked.
fn lock_field(ui: &mut egui::Ui, editor: &mut Editor, hint: &str) -> bool {
    let mut all = editor.selection().all(|o| o.locked);
    let some = editor.selection().any(|o| o.locked) && !all;
    let field = egui::Checkbox::new(&mut all, "Locked").indeterminate(some);
    if ui.add(field).on_hover_text(hint).changed() {
        editor.set_locked(all);
    }
    all
}

/// Shows the selected object's details.
fn object_panel(ui: &mut egui::Ui, editor: &mut Editor) {
    ui.add_space(6.0);
    let start = editor.take_naming();
    let count = editor.selection().count();
    if count > 1 {
        ui.heading(format!("{count} objects"));
        lock_field(ui, editor, "Keep them from being moved or deleted");
        return;
    }
    let Some(object) = editor.selected().cloned() else {
        ui.weak("Nothing is selected.");
        return;
    };
    ui.heading(object.kind().name());
    ui.weak(format!("ID {}", object.id.0));
    let hint = "Keep it from being moved, reshaped or deleted";
    let locked = lock_field(ui, editor, hint);
    if editor.can_select_on_it() {
        let hint = "Also select what is mostly on it, except locked objects";
        if ui
            .button("Select Everything On It")
            .on_hover_text(hint)
            .clicked()
        {
            editor.select_on_it();
            return;
        }
    }
    let reverse = match object.kind() {
        _ if locked => None,
        Kind::River => Some("Swap source and mouth"),
        Kind::Label => Some("Write in the other direction"),
        _ => None,
    };
    if let Some(hint) = reverse
        && ui.button("Reverse").on_hover_text(hint).clicked()
    {
        editor.reverse_selected();
    }
    shape_fields(ui, editor, start);
    ui.add_space(6.0);
    ui.label("Notes");
    let mut notes = object.notes.clone();
    let field = egui::TextEdit::multiline(&mut notes)
        .id(egui::Id::unique(("notes", object.id.0)))
        .desired_rows(8)
        .desired_width(f32::INFINITY);
    let response = ui.add(field);
    if response.changed() {
        editor.set_notes(notes);
    }
    if response.lost_focus() {
        editor.finish_change();
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let dt = ui.input(|i| i.unstable_dt) * 1000.0;
        self.frame_ms += (dt - self.frame_ms) * 0.1;
        let ctx = ui.ctx().clone();

        if ctx.input(|i| i.viewport().close_requested()) && !self.may_close && self.check.is_none()
        {
            let unsaved = self.canvas.editor.document().is_unsaved();
            if !self.files.leave(Leave::Close, unsaved) {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            }
        }
        let mut commands = Vec::new();
        if self.files.asking().is_none() {
            commands = keyboard_commands(&ctx);
        }
        egui::Panel::top("toolbar").show(ui, |ui| commands.extend(self.toolbar(ui)));
        if let Some(message) = &self.message {
            // Over the map, so that the map does not move.
            let mut open = true;
            egui::Area::new(egui::Id::unique("message"))
                .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -12.0])
                .show(&ctx, |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(message);
                            open = !ui.button("Close").clicked();
                        });
                    });
                });
            if !open {
                self.message = None;
            }
        }
        egui::Panel::right("object")
            .exact_size(230.0)
            .show(ui, |ui| {
                object_panel(ui, &mut self.canvas.editor);
            });
        for command in commands {
            self.run(command, &ctx);
        }
        if let Some(check) = &mut self.check {
            check.steer(&mut self.canvas);
        }
        self.update_map();
        egui::CentralPanel::no_frame().show(ui, |ui| {
            let (painter, map) = (self.painter.clone(), self.map.clone());
            self.canvas.show(ui, |area, rect, canvas| {
                if let Some(view) = canvas.view {
                    let pixels = canvas.pixels;
                    let draw = DrawMap {
                        painter,
                        map,
                        view,
                        pixels,
                    };
                    area.add(egui_wgpu::Callback::new_paint_callback(rect, draw));
                }
            });
        });
        if self.is_behind {
            // The move may have ended.
            ctx.request_repaint();
        }
        self.ask(&ctx);

        let title = self.files.title(self.canvas.editor.document().is_unsaved());
        if title != self.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
            // The map may have changed after it was drawn.
            ctx.request_repaint();
        }
        if let Some(mut check) = self.check.take() {
            check.after_frame(self, &ctx);
            self.check = Some(check);
        }
    }
}

struct DrawMap {
    painter: Arc<MapPainter>,
    map: Arc<GpuMap>,
    view: View,
    pixels: [u32; 2],
}

impl egui_wgpu::CallbackTrait for DrawMap {
    fn prepare(
        &self,
        _device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen: &egui_wgpu::ScreenDescriptor,
        _encoder: &mut wgpu::CommandEncoder,
        _resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        self.painter.set_view(queue, self.view, self.pixels);
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        _resources: &egui_wgpu::CallbackResources,
    ) {
        self.painter.draw(&self.map, pass);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use map_core::document::Object;

    const LAND: [[f32; 2]; 3] = [[0.0, 0.0], [100.0, 0.0], [0.0, 100.0]];

    fn press(key: Key, modifiers: Modifiers) -> egui::RawInput {
        egui::RawInput {
            events: vec![egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            }],
            ..Default::default()
        }
    }

    fn commands(ctx: &egui::Context, key: Key, modifiers: Modifiers) -> Vec<Command> {
        let mut commands = Vec::new();
        let mut output = ctx.run_ui(press(key, modifiers), |ui| {
            commands.extend(keyboard_commands(ui.ctx()));
        });
        output.textures_delta.clear();
        commands
    }

    #[test]
    fn shortcuts_give_one_command() {
        let ctx = egui::Context::default();
        let ctrl = Modifiers::COMMAND | Modifiers::CTRL;
        let both = ctrl | Modifiers::SHIFT;
        assert!(matches!(
            commands(&ctx, Key::S, both)[..],
            [Command::SaveAs]
        ));
        assert!(matches!(commands(&ctx, Key::S, ctrl)[..], [Command::Save]));
        assert!(matches!(commands(&ctx, Key::Z, both)[..], [Command::Redo]));
        assert!(matches!(commands(&ctx, Key::Z, ctrl)[..], [Command::Undo]));
        assert!(matches!(
            commands(&ctx, Key::F, Modifiers::NONE)[..],
            [Command::Tool(Tool::Draw(Kind::Forest))]
        ));
        assert!(matches!(
            commands(&ctx, Key::A, ctrl)[..],
            [Command::SelectAll]
        ));
        assert!(matches!(
            commands(&ctx, Key::D, ctrl)[..],
            [Command::Duplicate]
        ));
        for (tool, _, key) in TOOLS {
            let given = commands(&ctx, key, Modifiers::NONE);
            assert!(
                matches!(given[..], [Command::Tool(t)] if t == tool),
                "{key:?}"
            );
        }
    }

    /// Runs a frame as the window would, and returns the commands given.
    fn panel_frame(ctx: &egui::Context, editor: &mut Editor, input: egui::RawInput) -> usize {
        let mut count = 0;
        let mut output = ctx.run_ui(input, |ui| {
            count += keyboard_commands(ui.ctx()).len();
            object_panel(ui, editor);
        });
        output.textures_delta.clear();
        count
    }

    #[test]
    fn new_objects_are_named_at_once() {
        for tool in [
            Tool::Place(Style::Town),
            Tool::Draw(Kind::Label),
            Tool::Draw(Kind::Country),
            Tool::Title,
        ] {
            let ctx = egui::Context::default();
            let mut editor = Editor::default();
            editor.set_tool(tool);
            editor.press([100.0, 100.0], 1.0);
            editor.drag([500.0, 100.0], 1.0);
            if tool == Tool::Draw(Kind::Country) {
                editor.drag([300.0, 400.0], 1.0);
            }
            editor.release(1.0);
            let new = editor.selected().unwrap().clone();
            panel_frame(&ctx, &mut editor, Default::default());
            for (key, letter) in [(Key::B, "C"), (Key::F, "f"), (Key::Delete, "")] {
                let mut input = press(key, Modifiers::NONE);
                if !letter.is_empty() {
                    input.events.push(egui::Event::Text(letter.to_owned()));
                }
                assert_eq!(panel_frame(&ctx, &mut editor, input), 0);
            }
            let text = |editor: &Editor| match &editor.selected().unwrap().shape {
                Shape::Place { name, .. } => name.clone(),
                Shape::Label { text, .. } => text.clone(),
                Shape::Country { name, .. } => name.clone(),
                Shape::Title { text, .. } => text.clone(),
                _ => panic!("not something with a name"),
            };
            assert_eq!(text(&editor), "Cf");
            // Enter ends typing, and undo takes back all of it.
            panel_frame(&ctx, &mut editor, press(Key::Enter, Modifiers::NONE));
            assert_eq!(
                panel_frame(&ctx, &mut editor, press(Key::C, Modifiers::NONE)),
                1
            );
            editor.undo();
            assert_eq!(editor.selected(), Some(&new));
        }
    }

    #[test]
    fn roads_can_be_changed_in_the_panel() {
        let mut document = Document::default();
        let style = RoadStyle::Road;
        let id = document.add(Shape::Road { style }, &LAND[..2], 1.0);
        document.commit();
        let mut editor = Editor::new(document);
        editor.select(Some(id));
        let ctx = egui::Context::default();
        // Find the Trail button by clicking down and across the panel.
        let is_trail = |editor: &Editor| {
            editor.selected().unwrap().shape
                == Shape::Road {
                    style: RoadStyle::Trail,
                }
        };
        'search: for y in (20..120).step_by(6) {
            for x in (10..200).step_by(10) {
                let pos = egui::pos2(x as f32, y as f32);
                panel_frame(&ctx, &mut editor, pointer(pos, None));
                panel_frame(&ctx, &mut editor, pointer(pos, Some(true)));
                panel_frame(&ctx, &mut editor, pointer(pos, Some(false)));
                if is_trail(&editor) {
                    break 'search;
                }
            }
        }
        assert!(is_trail(&editor));
        editor.undo();
        assert_eq!(editor.selected().unwrap().shape, Shape::Road { style });
    }

    #[test]
    fn countries_can_be_changed_in_the_panel() {
        let mut document = Document::default();
        let id = document.add_country(&LAND, 1.0);
        document.add_country(&LAND, 1.0);
        document.commit();
        let before = document.objects().to_vec();
        let mut editor = Editor::new(document);
        editor.select(Some(id));
        let ctx = egui::Context::default();
        let (mut colors, mut to_front) = (Vec::new(), 0);
        // Click all over the panel above the notes.
        for y in (20..260).step_by(8) {
            for x in (6..220).step_by(8) {
                editor.select(Some(id));
                let pos = egui::pos2(x as f32, y as f32);
                for pressed in [None, Some(true), Some(false), None] {
                    panel_frame(&ctx, &mut editor, pointer(pos, pressed));
                }
                let objects = editor.document().objects().to_vec();
                if objects == before {
                    continue;
                }
                if objects[0].id != id {
                    to_front += 1;
                } else if let Shape::Country { color, .. } = objects[0].shape
                    && !colors.contains(&color)
                {
                    colors.push(color);
                }
                editor.undo();
                assert_eq!(editor.document().objects(), before, "one step");
                editor.select(Some(id));
            }
        }
        // All but the one it has.
        colors.retain(|&color| color != CountryColor::Red);
        assert_eq!(colors.len(), 7, "{colors:?}");
        assert!(to_front > 0);
    }

    #[test]
    fn borders_can_be_changed_in_the_panel() {
        let mut document = Document::default();
        let style = BorderStyle::Lines;
        let corners = [[0.0, 0.0], [500.0, 400.0]];
        let id = document.add(Shape::Border { style }, &corners, 1.0);
        document.commit();
        let before = document.objects().to_vec();
        let mut editor = Editor::new(document);
        editor.select(Some(id));
        let ctx = egui::Context::default();
        let mut styles = Vec::new();
        for y in (20..100).step_by(6) {
            for x in (6..220).step_by(8) {
                let pos = egui::pos2(x as f32, y as f32);
                for pressed in [None, Some(true), Some(false)] {
                    panel_frame(&ctx, &mut editor, pointer(pos, pressed));
                }
                if let Shape::Border { style } = editor.selected().unwrap().shape
                    && style != BorderStyle::Lines
                {
                    if !styles.contains(&style) {
                        styles.push(style);
                    }
                    editor.undo();
                    assert_eq!(editor.document().objects(), before);
                }
            }
        }
        assert_eq!(styles, [BorderStyle::Scale, BorderStyle::Ornate]);
    }

    #[test]
    fn objects_can_be_locked_in_the_panel() {
        let mut document = Document::default();
        let id = document.add(Shape::River, &LAND, 1.0);
        document.commit();
        let before = document.objects().to_vec();
        let mut editor = Editor::new(document);
        editor.select(Some(id));
        let ctx = egui::Context::default();
        let mut click = |editor: &mut Editor, pos| {
            for pressed in [None, Some(true), Some(false)] {
                panel_frame(&ctx, editor, pointer(pos, pressed));
            }
        };
        // Find the checkbox by clicking down the panel, where Reverse is too.
        let find = |found: fn(&Object) -> bool,
                    editor: &mut Editor,
                    click: &mut dyn FnMut(&mut Editor, egui::Pos2)| {
            (10..130)
                .step_by(4)
                .map(|y| egui::pos2(20.0, y as f32))
                .find(|&pos| {
                    click(editor, pos);
                    let is_found = found(editor.selected().unwrap());
                    if !is_found && editor.document().objects() != before {
                        editor.undo();
                    }
                    is_found
                })
        };
        let pos = find(|o| o.locked, &mut editor, &mut click).expect("there is a checkbox");
        click(&mut editor, pos);
        assert!(!editor.selected().unwrap().locked);
        click(&mut editor, pos);
        let locked = editor.document().objects().to_vec();
        // Reverse is not offered.
        for y in (pos.y as i32 + 28..130).step_by(4) {
            click(&mut editor, egui::pos2(20.0, y as f32));
        }
        assert_eq!(editor.document().objects(), locked);
        for _ in 0..3 {
            editor.undo();
        }
        assert_eq!(editor.document().objects(), before);
    }

    /// Clicks down the panel until `found`.
    fn click_until(
        ctx: &egui::Context,
        editor: &mut Editor,
        found: impl Fn(&Editor) -> bool,
    ) -> Option<egui::Pos2> {
        let mut places = (10..130).step_by(4).map(|y| egui::pos2(20.0, y as f32));
        places.find(|&pos| {
            for pressed in [None, Some(true), Some(false)] {
                panel_frame(ctx, editor, pointer(pos, pressed));
            }
            found(editor)
        })
    }

    #[test]
    fn several_objects_can_be_changed_in_the_panel() {
        let mut document = Document::default();
        let land = document.add(Shape::Land, &LAND, 1.0);
        let river = [[10.0, 10.0], [30.0, 15.0], [40.0, 30.0]];
        let river = document.add(Shape::River, &river, 1.0);
        let mut editor = Editor::new(document);
        let ctx = egui::Context::default();
        editor.select(Some(river));
        assert!(!editor.can_select_on_it());
        editor.select(Some(land));
        // The checkbox comes first, so the land gets locked on the way.
        let both = |e: &Editor| e.selection().count() == 2;
        let found = click_until(&ctx, &mut editor, |e| {
            e.is_selected(river) || e.selection().any(|o| o.locked)
        });
        assert!(found.is_some() && editor.selected().unwrap().locked);
        editor.set_locked(false);
        let y = found.unwrap().y as usize;
        let button = (y + 28..130).step_by(4).find(|&y| {
            for pressed in [None, Some(true), Some(false)] {
                let pos = egui::pos2(20.0, y as f32);
                panel_frame(&ctx, &mut editor, pointer(pos, pressed));
            }
            both(&editor)
        });
        assert!(button.is_some(), "there is a button");

        // With only some locked, all are locked.
        editor.select(Some(river));
        editor.set_locked(true);
        editor.select(Some(land));
        editor.select_all();
        editor.click_to_add([10.0, 10.0], 1.0);
        assert!(both(&editor));
        let all = |e: &Editor| e.selection().all(|o| o.locked);
        assert!(!all(&editor));
        let pos = click_until(&ctx, &mut editor, all).expect("there is a checkbox");
        for pressed in [None, Some(true), Some(false)] {
            panel_frame(&ctx, &mut editor, pointer(pos, pressed));
        }
        assert!(both(&editor) && !editor.selection().any(|o| o.locked));
    }

    #[test]
    fn copying_waits_for_typing_to_end() {
        let mut document = Document::default();
        let id = document.add(Shape::Land, &LAND, 1.0);
        let mut editor = Editor::new(document);
        editor.select(Some(id));
        let ctx = egui::Context::default();
        let ctrl = Modifiers::COMMAND | Modifiers::CTRL;
        let inputs = || {
            let mut all = vec![press(Key::A, ctrl), press(Key::D, ctrl)];
            for event in [egui::Event::Copy, egui::Event::Paste("Oz".to_owned())] {
                all.push(egui::RawInput {
                    events: vec![event],
                    ..Default::default()
                });
            }
            all
        };
        panel_frame(&ctx, &mut editor, Default::default());
        for input in inputs() {
            assert_eq!(panel_frame(&ctx, &mut editor, input), 1);
        }
        ctx.memory_mut(|m| m.request_focus(egui::Id::unique(("notes", id.0))));
        for input in inputs() {
            assert_eq!(panel_frame(&ctx, &mut editor, input), 0);
        }
        assert_eq!(editor.selected().unwrap().notes, "Oz");
    }

    /// Moves the pointer, and presses or releases its button if given.
    fn pointer(pos: egui::Pos2, pressed: Option<bool>) -> egui::RawInput {
        let mut events = vec![egui::Event::PointerMoved(pos)];
        events.extend(pressed.map(|pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }));
        egui::RawInput {
            events,
            ..Default::default()
        }
    }

    #[test]
    fn clicking_the_map_only_ends_typing() {
        let ctx = egui::Context::default();
        let mut canvas = Canvas::new(Editor::default());
        canvas.editor.set_tool(Tool::Place(Style::Town));
        let mut time = 0.0;
        let mut frame = |canvas: &mut Canvas, events| {
            time += 0.5;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::pos2(0.0, 0.0),
                    egui::vec2(1000.0, 700.0),
                )),
                time: Some(time),
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                keyboard_commands(ui.ctx());
                egui::Panel::right("object")
                    .exact_size(230.0)
                    .show(ui, |ui| object_panel(ui, &mut canvas.editor));
                egui::CentralPanel::no_frame().show(ui, |ui| canvas.show(ui, |_, _, _| ()));
            });
            output.textures_delta.clear();
        };
        let mut click = |canvas: &mut Canvas, x: f32| {
            let pos = egui::pos2(x, 300.0);
            frame(canvas, vec![egui::Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                let event = egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                };
                frame(canvas, vec![event]);
            }
            frame(canvas, vec![egui::Event::Text("x".to_owned())]);
            frame(canvas, vec![]);
        };
        let name = |canvas: &Canvas| match &canvas.editor.selected().unwrap().shape {
            Shape::Place { name, .. } => name.clone(),
            _ => panic!("not a place"),
        };
        // Places and types a name, stops typing, then places another.
        for (x, count, expected) in [(200.0, 1, "x"), (400.0, 1, "x"), (600.0, 2, "x")] {
            click(&mut canvas, x);
            assert_eq!(canvas.editor.document().objects().len(), count, "{x}");
            assert_eq!(name(&canvas), expected, "{x}");
        }
    }

    #[test]
    fn writing_notes_triggers_no_shortcuts() {
        let mut document = Document::default();
        let id = document.add(map_core::document::Shape::Land, &LAND, 1.0);
        document.mark_saved();
        let mut editor = Editor::new(document);
        editor.select(Some(id));
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(Default::default(), |ui| object_panel(ui, &mut editor));
        output.textures_delta.clear();
        ctx.memory_mut(|m| m.request_focus(egui::Id::unique(("notes", id.0))));
        for key in [Key::F, Key::Delete] {
            let mut input = press(key, Modifiers::NONE);
            input.events.push(egui::Event::Text("f".to_owned()));
            let mut commands = Vec::new();
            let mut output = ctx.run_ui(input, |ui| {
                commands.extend(keyboard_commands(ui.ctx()));
                object_panel(ui, &mut editor);
            });
            output.textures_delta.clear();
            assert!(commands.is_empty());
        }
        assert_eq!(editor.selected().unwrap().notes, "ff");
        ctx.memory_mut(|m| m.stop_text_input());
        let mut output = ctx.run_ui(Default::default(), |ui| object_panel(ui, &mut editor));
        output.textures_delta.clear();
        editor.undo();
        assert_eq!(editor.selected().unwrap().notes, "");
        assert!(!editor.document().is_unsaved());
    }
}
