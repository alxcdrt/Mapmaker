//! The application window.

use crate::canvas::Canvas;
use crate::check::Check;
use crate::export;
use crate::files::{Answer, Files, Leave, Next};
use crate::gpu::{GpuMap, GpuMeshes, MapPainter};
use crate::mesh::MapMesh;
use eframe::egui::{Key, KeyboardShortcut, Modifiers};
use eframe::{egui, egui_wgpu, wgpu};
use map_core::document::{Document, Kind};
use map_core::editor::{Editor, Tool};
use map_core::file;
use map_core::view::View;
use std::borrow::Cow;
use std::error::Error;
use std::path::Path;
use std::sync::Arc;

const TOOLS: [(Tool, &str, Key); 5] = [
    (Tool::Select, "Select", Key::V),
    (Tool::Draw(Kind::Land), "Land", Key::A),
    (Tool::Draw(Kind::Lake), "Lake", Key::L),
    (Tool::Draw(Kind::River), "River", Key::R),
    (Tool::Draw(Kind::Forest), "Forest", Key::F),
];

#[derive(Clone, Copy)]
enum Command {
    New,
    Open,
    Save,
    SaveAs,
    Export,
    Undo,
    Redo,
    Delete,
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
    shortcuts.into_iter().map(|(.., command)| command).collect()
}

pub struct App {
    pub canvas: Canvas,
    font: Cow<'static, [u8]>,
    mesh: MapMesh,
    meshes: GpuMeshes,
    map: Arc<GpuMap>,
    painter: Arc<MapPainter>,
    render_state: egui_wgpu::RenderState,
    files: Files,
    title: String,
    may_close: bool,
    frame_ms: f32,
    message: Option<String>,
    check: Option<Check>,
}

impl App {
    pub fn new(
        render_state: egui_wgpu::RenderState,
        font: Cow<'static, [u8]>,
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
            font,
            mesh,
            meshes,
            map,
            painter,
            render_state,
            files: Files::default(),
            title: String::new(),
            may_close: false,
            frame_ms: 0.0,
            message: None,
            check,
        };
        app.update_map();
        app
    }

    /// Prepares the map's current state for drawing.
    fn update_map(&mut self) {
        let Some(face) = crate::font::face(&self.font) else {
            return;
        };
        let objects = self.canvas.editor.document().objects();
        let count = self.mesh.parts.len();
        let changed = self.mesh.update(objects, &face);
        if !changed.is_empty() || count != self.mesh.parts.len() {
            self.map = self.meshes.update(&self.render_state.device, &self.mesh);
        }
    }

    pub fn export(&self, path: &Path) -> Result<(), Box<dyn Error>> {
        let view = self.canvas.view.ok_or("the map is not visible yet")?;
        self.export_view(path, view, export::SCALE)
    }

    pub fn export_view(&self, path: &Path, view: View, scale: u32) -> Result<(), Box<dyn Error>> {
        let state = &self.render_state;
        let pixels = self.canvas.pixels;
        let image = export::render(&state.device, &state.queue, &self.map, view, pixels, scale)?;
        export::save(&image, path)
    }

    /// Exports and tells the user how it went.
    pub fn export_and_report(&mut self, path: &Path) {
        self.message = Some(match self.export(path) {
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
            Command::Export => {
                let dialog = rfd::FileDialog::new().add_filter("PNG image", &["png"]);
                if let Some(path) = dialog.set_file_name("map.png").save_file() {
                    self.export_and_report(&path);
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
            for (name, hint, chosen) in [
                ("New", "Ctrl+N", Command::New),
                ("Open…", "Ctrl+O", Command::Open),
                ("Save", "Ctrl+S", Command::Save),
                ("Save As…", "Ctrl+Shift+S", Command::SaveAs),
                (
                    "Export PNG…",
                    "Save the visible map as an image",
                    Command::Export,
                ),
            ] {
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

/// Shows the selected object's details.
fn object_panel(ui: &mut egui::Ui, editor: &mut Editor) {
    ui.add_space(6.0);
    let Some(object) = editor.selected().cloned() else {
        ui.weak("Nothing is selected.");
        return;
    };
    ui.heading(object.kind().name());
    ui.weak(format!("ID {}", object.id.0));
    if object.kind() == Kind::River
        && ui
            .button("Reverse")
            .on_hover_text("Swap source and mouth")
            .clicked()
    {
        editor.reverse_selected();
    }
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
        editor.finish_notes();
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
