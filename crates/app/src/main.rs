//! Commander native app. F1: everything runs on practice files in memory (plan 14, F1).
//!
//!   commander                         the app
//!   commander --lang en               language override
//!   commander --data <dir>            keep the database somewhere else
//!   commander --shot <scene> <png>    render one fixed scene and exit (cargo xtask shots)

mod store;

use commander_core::text::Lang;
use commander_ui::{CommanderUi, Prefs, scenes};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

struct App {
    ui: CommanderUi,
    store: Option<store::Store>,
    last_save: Instant,
    shot: Option<Shot>,
}

struct Shot {
    out: PathBuf,
    frames: u32,
    done: Arc<AtomicBool>,
    requested: bool,
}

impl App {
    fn save(&mut self) {
        if let Some(st) = &mut self.store {
            if let Err(e) = st.save(&self.ui.model, &self.ui.prefs) {
                eprintln!("commander: saving failed: {e}");
            }
            self.ui.dirty = false;
            self.last_save = Instant::now();
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.ui.show(ui);
        let ctx = ui.ctx().clone();
        if let Some(shot) = &mut self.shot {
            shot.frames += 1;
            if shot.done.load(Ordering::SeqCst) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else if shot.frames >= 4 && !shot.requested {
                shot.requested = true;
                let out = shot.out.clone();
                let done = shot.done.clone();
                let c2 = ctx.clone();
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img| {
                    if let Err(e) = write_png(&out, &img) {
                        eprintln!("commander: {e}");
                    }
                    done.store(true, Ordering::SeqCst);
                    c2.request_repaint();
                })));
            }
            ctx.request_repaint();
            return;
        }
        if self.ui.dirty && self.last_save.elapsed() > Duration::from_millis(800) {
            self.save();
        } else if self.ui.dirty {
            ctx.request_repaint_after(Duration::from_millis(900));
        }
        if ctx.input(|i| i.viewport().close_requested()) {
            self.save();
        }
    }
}

fn write_png(path: &PathBuf, img: &egui::ColorImage) -> Result<(), String> {
    let f = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(f), img.width() as u32, img.height() as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header().map_err(|e| e.to_string())?;
    let bytes: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_array()).collect();
    w.write_image_data(&bytes).map_err(|e| e.to_string())
}

fn system_lang() -> Lang {
    for k in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(v) = std::env::var(k)
            && !v.is_empty()
        {
            return Lang::from_code(&v);
        }
    }
    #[cfg(target_os = "macos")]
    if let Ok(o) = std::process::Command::new("/usr/bin/defaults").args(["read", "-g", "AppleLocale"]).output() {
        return Lang::from_code(&String::from_utf8_lossy(&o.stdout));
    }
    Lang::En
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    let arg = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let lang = arg("--lang").map(|l| Lang::from_code(&l)).unwrap_or_else(system_lang);
    let mut size = [1400.0, 860.0];

    let app = if let Some(scene) = arg("--shot") {
        let out = args.iter().position(|a| a == "--shot").and_then(|i| args.get(i + 2)).cloned().unwrap_or_else(|| format!("{scene}.png"));
        let Some(ui) = scenes::build(&scene, arg("--lang").map(|l| Lang::from_code(&l)).unwrap_or(Lang::Cs)) else {
            eprintln!("unknown scene {scene}; known: {}", scenes::NAMES.join(", "));
            std::process::exit(2);
        };
        size = [1600.0, 1000.0];
        App {
            ui,
            store: None,
            last_save: Instant::now(),
            shot: Some(Shot { out: out.into(), frames: 0, done: Arc::new(AtomicBool::new(false)), requested: false }),
        }
    } else {
        let data = arg("--data")
            .map(PathBuf::from)
            .or_else(|| directories::ProjectDirs::from("com", "ol1n", "Commander").map(|d| d.config_dir().to_path_buf()));
        let store = data.and_then(|d| store::Store::open(&d.join("commander.sqlite")).ok());
        let fresh = commander_core::practice_model(lang);
        let (mut model, prefs) = match &store {
            Some(s) => s.load(fresh),
            None => (fresh, Prefs::default()),
        };
        if arg("--lang").is_some() {
            model.lang = lang;
        }
        App { ui: CommanderUi::new(model, prefs), store, last_save: Instant::now(), shot: None }
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size(size).with_min_inner_size([1180.0, 680.0]).with_title("Commander"),
        ..Default::default()
    };
    eframe::run_native("Commander", options, Box::new(|_cc| Ok(Box::new(app))))
}
