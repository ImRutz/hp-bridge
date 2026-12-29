//! HPBridge Desktop — native HP Android <-> PC companion (Rust + egui/eframe).
//!
//! Usage:
//!   hp-bridge [--demo] [--page <home|notifications|screen|files|photos|clipboard|notes|device|settings>]
//!             [--data-dir <folder>] [--size 1280x820] [--pos 40,40] [--maximized]

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod adb;
mod app;
mod core;
mod demo;
mod device;
mod notify;
mod real;
mod store;
mod stream;
mod theme;
mod util;
mod widgets;
mod worker;

use app::{App, Page};
use std::path::PathBuf;

struct Cli {
    data_dir: Option<PathBuf>,
    demo: bool,
    page: Page,
    width: f32,
    height: f32,
    pos: Option<(f32, f32)>,
    maximized: bool,
}

impl Default for Cli {
    fn default() -> Self {
        Cli {
            data_dir: None,
            demo: false,
            page: Page::Home,
            width: 1320.0,
            height: 850.0,
            pos: None,
            maximized: false,
        }
    }
}

fn parse_cli() -> Cli {
    let mut cli = Cli::default();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        match a {
            "--demo" => cli.demo = true,
            "--maximized" => cli.maximized = true,
            "--data-dir" => {
                if let Some(v) = args.get(i + 1) {
                    cli.data_dir = Some(PathBuf::from(v));
                    i += 1;
                }
            }
            "--page" => {
                if let Some(v) = args.get(i + 1) {
                    if let Some(p) = Page::from_slug(v) {
                        cli.page = p;
                    } else {
                        eprintln!("Halaman tidak dikenal: {} (pakai: home, notifications, screen, files, photos, clipboard, notes, device, settings)", v);
                    }
                    i += 1;
                }
            }
            "--size" => {
                if let Some(v) = args.get(i + 1) {
                    let parts: Vec<&str> = v.split(['x', 'X', ',']).collect();
                    if parts.len() == 2 {
                        if let (Ok(w), Ok(h)) = (parts[0].parse::<f32>(), parts[1].parse::<f32>()) {
                            cli.width = w.clamp(1040.0, 5000.0);
                            cli.height = h.clamp(700.0, 4000.0);
                        }
                    }
                    i += 1;
                }
            }
            "--pos" => {
                if let Some(v) = args.get(i + 1) {
                    let parts: Vec<&str> = v.split(',').collect();
                    if parts.len() == 2 {
                        if let (Ok(x), Ok(y)) = (parts[0].trim().parse::<f32>(), parts[1].trim().parse::<f32>()) {
                            cli.pos = Some((x, y));
                        }
                    }
                    i += 1;
                }
            }
            "--help" | "-h" => {
                let text = "HPBridge Desktop v1.0.0\n\
                     \n\
                     Opsi:\n\
                       --demo            paksa mode demo (perangkat simulasi)\n\
                       --page <slug>     halaman awal: home|notifications|screen|files|photos|clipboard|notes|device|settings\n\
                       --data-dir <dir>  folder data (default: %APPDATA%\\HPBridge\\data)\n\
                       --size WxH        ukuran jendela awal (default 1320x850)\n\
                       --pos X,Y         posisi jendela awal\n\
                       --maximized       buka dalam keadaan maximized\n";
                println!("{}", text);
                // Release builds use the Windows GUI subsystem (no console), so
                // also show the usage in a native dialog there.
                #[cfg(all(windows, not(debug_assertions)))]
                {
                    let _ = rfd::MessageDialog::new()
                        .set_title("HPBridge Desktop")
                        .set_description(text)
                        .show();
                }
                std::process::exit(0);
            }
            other => eprintln!("Opsi tidak dikenal: {}", other),
        }
        i += 1;
    }
    cli
}

fn default_data_dir() -> PathBuf {
    if let Ok(d) = std::env::var("HPBRIDGE_DATA_DIR") {
        if !d.trim().is_empty() {
            return PathBuf::from(d);
        }
    }
    if let Ok(appdata) = std::env::var("APPDATA") {
        if !appdata.trim().is_empty() {
            return PathBuf::from(appdata).join("HPBridge").join("data");
        }
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("data")))
        .unwrap_or_else(|| PathBuf::from("data"))
}

fn main() -> eframe::Result {
    let cli = parse_cli();
    let data_dir = cli.data_dir.clone().unwrap_or_else(default_data_dir);
    let core = core::Core::new(data_dir, cli.demo);
    let initial_page = cli.page;

    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("HPBridge — HP ↔ PC")
        .with_inner_size([cli.width, cli.height])
        .with_min_inner_size([1040.0, 700.0])
        .with_app_id("hpbridge");
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")) {
        viewport = viewport.with_icon(icon);
    }
    if let Some((x, y)) = cli.pos {
        viewport = viewport.with_position([x, y]);
    }
    if cli.maximized {
        viewport = viewport.with_maximized(true);
    }

    let options = eframe::NativeOptions { viewport, ..Default::default() };
    let result = eframe::run_native(
        "HPBridge",
        options,
        Box::new(move |cc| {
            let app = App::new(cc, core, initial_page, cli.demo);
            Ok(Box::new(app) as Box<dyn eframe::App>)
        }),
    );
    if let Err(e) = &result {
        eprintln!("Gagal menjalankan HPBridge: {}", e);
    }
    result
}
