// Without this, Windows opens a console along with the window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod canvas;
mod check;
mod export;
mod files;
mod gpu;
mod icons;
mod mesh;
mod ornaments;
mod palette;
mod relief;
mod symbols;

use eframe::{egui, wgpu};
use map_core::document::Document;
use std::error::Error;
use std::path::PathBuf;

const USAGE: &str = "Usage: mapmaker [--demo] [--objects <count>] [--check <folder>]";

#[derive(Default)]
struct Options {
    demo: bool,
    objects: Option<usize>,
    check: Option<PathBuf>,
}

fn options(mut args: impl Iterator<Item = String>) -> Result<Options, Box<dyn Error>> {
    let mut options = Options::default();
    while let Some(name) = args.next() {
        if name == "--demo" {
            options.demo = true;
            continue;
        }
        let value = args.next().ok_or(USAGE)?;
        match name.as_str() {
            "--objects" => options.objects = Some(value.parse().map_err(|_| USAGE)?),
            "--check" => options.check = Some(value.into()),
            _ => return Err(USAGE.into()),
        }
    }
    Ok(options)
}

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        // There may be no console to show it.
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("Mapmaker")
            .set_description(error.to_string())
            .show();
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let options = options(std::env::args().skip(1))?;
    let document = match options.objects {
        Some(count) => Document::stress(count),
        None if options.demo || options.check.is_some() => Document::demo(),
        None => Document::default(),
    };

    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))?;
    let mut native = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        multisampling: gpu::SAMPLES as u16,
        // Matches `gpu::STENCIL_FORMAT`.
        stencil_buffer: 8,
        viewport: egui::ViewportBuilder::default()
            .with_title("Mapmaker")
            .with_icon(icon)
            .with_inner_size([1400.0, 900.0]),
        ..Default::default()
    };
    if options.check.is_some() {
        // Measure how long frames take, not how often the monitor refreshes.
        native.wgpu_options.surface.present_mode = wgpu::PresentMode::AutoNoVsync;
        native.viewport = native
            .viewport
            .with_inner_size([1920.0, 1080.0])
            .with_decorations(false)
            .with_position([0.0, 0.0]);
    }
    eframe::run_native(
        "Mapmaker",
        native,
        Box::new(move |context| {
            let state = context
                .wgpu_render_state
                .clone()
                .ok_or("No GPU is available")?;
            let check = options.check.map(check::Check::new);
            Ok(Box::new(app::App::new(state, document, check)))
        }),
    )?;
    Ok(())
}
