//! An automatic check of speed and appearance, started with `--check`.

use crate::app::App;
use crate::canvas::Canvas;
use eframe::egui;
use map_core::Point;
use map_core::document::Kind;
use map_core::view::View;
use std::error::Error;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

const WARM_UP: f32 = 1.0;
const DURATION: f32 = 10.0;

type Screenshot = Arc<Mutex<Option<Arc<egui::ColorImage>>>>;

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Navigate,
    EditLand,
    EditRoad,
    MoveAll,
    Finish,
}

/// Pans and zooms for ten seconds, drags a point of a landmass, one of a
/// road and then everything for ten seconds each, then saves frame times and images to a folder and closes the window.
pub struct Check {
    folder: PathBuf,
    phase: Phase,
    phase_start: Option<Instant>,
    last_frame: Option<Instant>,
    frames: Vec<f32>,
    report: String,
    /// The point being dragged.
    grabbed: Option<Point>,
    screenshot: Option<Screenshot>,
    done: bool,
}

impl Check {
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            phase: Phase::Navigate,
            phase_start: None,
            last_frame: None,
            frames: Vec::new(),
            report: String::new(),
            grabbed: None,
            screenshot: None,
            done: false,
        }
    }

    fn elapsed(&self) -> f32 {
        self.phase_start.map_or(0.0, |s| s.elapsed().as_secs_f32())
    }

    /// Does what a user would do with the mouse.
    pub fn steer(&mut self, canvas: &mut Canvas) {
        let t = self.elapsed();
        let mut view = canvas.fit();
        // Between phases, leave the map as it was.
        if self.phase_start.is_none() && self.grabbed.take().is_some() {
            canvas.editor.cancel();
        }
        match self.phase {
            Phase::Navigate => {
                view.scale *= 1.0 + 3.5 * (1.0 - (t * 0.9).cos());
                view.pan([350.0 * (t * 1.7).sin(), 250.0 * (t * 1.3).cos()]);
            }
            Phase::EditLand | Phase::EditRoad => {
                let kind = match self.phase {
                    Phase::EditLand => Kind::Land,
                    _ => Kind::Road,
                };
                let editor = &mut canvas.editor;
                if self.grabbed.is_none() {
                    let objects = editor.document().objects();
                    if let Some(object) = objects.iter().find(|o| o.kind() == kind).cloned() {
                        let points = object.map_points();
                        let p = match kind {
                            Kind::Road => points[points.len() / 2],
                            _ => points[0],
                        };
                        editor.select(Some(object.id));
                        editor.press(p, view.scale);
                        self.grabbed = Some(p);
                    }
                }
                if let Some(p) = self.grabbed {
                    let to = [p[0] + 60.0 * (t * 4.0).sin(), p[1] + 60.0 * (t * 3.0).cos()];
                    editor.drag(to, view.scale);
                }
            }
            Phase::MoveAll => {
                let editor = &mut canvas.editor;
                let object = editor.document().objects().first().cloned();
                if let (None, Some(object)) = (self.grabbed, object) {
                    let p = object.map_points()[0];
                    editor.select_all();
                    if !editor.press(p, view.scale) {
                        eprintln!("The check could not move everything");
                    }
                    self.grabbed = Some(p);
                }
                if let Some(p) = self.grabbed {
                    let to = [p[0] + 60.0 * (t * 4.0).sin(), p[1] + 60.0 * (t * 3.0).cos()];
                    editor.drag(to, view.scale);
                }
            }
            Phase::Finish => {}
        }
        canvas.view = Some(view);
    }

    pub fn after_frame(&mut self, app: &mut App, ctx: &egui::Context) {
        if self.done {
            return;
        }
        ctx.request_repaint();
        let now = Instant::now();
        if self.phase_start.is_none() {
            self.phase_start = Some(now);
            if self.phase == Phase::Navigate {
                // A failed export must leave a message and a working window.
                let path = self.folder.join("no such folder").join("map.png");
                let result = app.export(&path);
                app.report_export(&path, result);
            }
        }
        if let Some(last) = self.last_frame.replace(now)
            && self.elapsed() > WARM_UP
        {
            self.frames.push((now - last).as_secs_f32() * 1000.0);
        }
        let over = self.elapsed() > WARM_UP + DURATION;
        match self.phase {
            Phase::Navigate if over => self.next(Phase::EditLand, "navigating", 16.7),
            Phase::EditLand if over => self.next(Phase::EditRoad, "editing land", 33.0),
            Phase::EditRoad if over => self.next(Phase::MoveAll, "editing a road", 33.0),
            Phase::MoveAll if over => self.next(Phase::Finish, "moving everything", 33.0),
            Phase::Finish => self.take_screenshot(app, ctx),
            _ => {}
        }
    }

    fn next(&mut self, phase: Phase, activity: &str, limit: f32) {
        let mut frames = std::mem::take(&mut self.frames);
        frames.sort_by(f32::total_cmp);
        let count = frames.len().max(1);
        let fast = frames.iter().filter(|&&ms| ms <= limit).count();
        let at = |part: f32| {
            let index = (count as f32 * part) as usize;
            frames.get(index.min(count - 1)).copied().unwrap_or(0.0)
        };
        self.report += &format!(
            "{activity}: {} frames, {:.1}% within {limit} ms, \
             median {:.2} ms, 95th percentile {:.2} ms, slowest {:.2} ms\n",
            frames.len(),
            100.0 * fast as f32 / count as f32,
            at(0.5),
            at(0.95),
            at(1.0),
        );
        self.phase = phase;
        self.phase_start = None;
        self.last_frame = None;
    }

    fn take_screenshot(&mut self, app: &mut App, ctx: &egui::Context) {
        let Some(screenshot) = &self.screenshot else {
            let slot = Screenshot::default();
            self.screenshot = Some(slot.clone());
            let repaint = ctx.clone();
            ctx.request_screenshot(move |image| {
                *slot.lock().unwrap() = Some(image);
                repaint.request_repaint();
            });
            return;
        };
        let Some(image) = screenshot.lock().unwrap().take() else {
            return;
        };
        self.done = true;
        if let Err(error) = self.finish(app, &image) {
            eprintln!("The check failed: {error}");
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    fn finish(&self, app: &App, screenshot: &egui::ColorImage) -> Result<(), Box<dyn Error>> {
        std::fs::create_dir_all(&self.folder)?;
        let [width, height] = screenshot.resolution();
        let report = format!("window {width}x{height} pixels\n{}", self.report);
        print!("{report}");
        std::fs::write(self.folder.join("report.txt"), report)?;
        let image = crate::export::Image {
            size: [width as u32, height as u32],
            rgb: screenshot
                .pixels()
                .iter()
                .flat_map(|c| [c.r(), c.g(), c.b()])
                .collect(),
        };
        crate::export::save(&image, &self.folder.join("screen.png"))?;
        app.export(&self.folder.join("export.png"))?;
        let mut zoomed = app.canvas.view.ok_or("the map is not visible")?;
        zoomed.center = [1075.0, 660.0];
        zoomed.scale *= View::MAX_ZOOM;
        app.export_view(&self.folder.join("zoomed.png"), zoomed, 1)
    }
}
