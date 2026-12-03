//! Commander native app.
//!
//!   commander                         real disk; writes only inside ~/CommanderTest (plan 13)
//!   commander --no-sandbox            real disk, full access
//!   commander --sandbox <dir>         real disk, writes only inside <dir>
//!   commander --practice              practice files in memory (F1)
//!   commander --lang en               language override
//!   commander --data <dir>            keep the database somewhere else
//!   commander --shot <scene> <png>    render one fixed scene and exit (cargo xtask shots)
//!   commander --shot local <png> --sandbox <dir> --open <file>   the real disk, Otevři on a file

mod images;
mod media;
mod store;

use commander_core::grammar::Intent;
use commander_core::job::Action;
use commander_core::model::{Model, PanelId};
use commander_core::settings::SyncSettings;
use commander_core::sync::SyncPlan;
use commander_core::text::{Lang, Msg};
use commander_platform::attrs::{accounts, sync_entries};
use commander_platform::disk::{drives, home_dir, list_dir, list_err_msg};
use commander_platform::exec::{ExecEvent, Executor};
use commander_platform::trash::{RoutedTrash, SystemTrash};
use commander_platform::watch::Watch;
use commander_ui::{CommanderUi, Prefs, scenes};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// The real disk side: the worker, folder watching and drives (plan 12.2 executor).
struct Disk {
    exec: Executor,
    watch: Watch,
    last_drives: Instant,
    /// Srovnat previews computed on their own threads (two tree walks; plan 6.15).
    plans: Vec<std::sync::mpsc::Receiver<Result<SyncPlan, Msg>>>,
    /// Flat views loading on their own threads: batches of folders and the files so far.
    trees: Vec<std::sync::mpsc::Receiver<(Vec<commander_platform::disk::Listed>, usize, bool)>>,
    /// Shares being mounted by the system (plan 10.3).
    mounts: Vec<std::sync::mpsc::Receiver<Result<commander_core::fs::Drive, Msg>>>,
    /// Shares trash into `.commander-kos` (plan 10.3); kept in step with the places column.
    trash: Arc<RoutedTrash>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

fn plan_sync(src: &std::path::Path, dst: &std::path::Path, items: &[String], settings: &SyncSettings) -> Result<SyncPlan, Msg> {
    let a = sync_entries(src).map_err(|e| list_err_msg(&e))?;
    let b = sync_entries(dst).map_err(|e| list_err_msg(&e))?;
    Ok(commander_core::sync::plan(&a, &b, items, settings))
}

struct App {
    ui: CommanderUi,
    /// Gallery thumbnails on disk (plan 8.4).
    thumbs: Option<PathBuf>,
    store: Option<store::Store>,
    last_save: Instant,
    shot: Option<Shot>,
    disk: Option<Disk>,
}

struct Shot {
    out: PathBuf,
    frames: u32,
    done: Arc<AtomicBool>,
    requested: bool,
    /// `--open <file>` (scene "local"): Otevři on that file first, to see a real viewer.
    open: Option<PathBuf>,
    started: Instant,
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

    /// Runs what the model asked for and feeds back what happened, before the frame is drawn.
    fn host(&mut self) {
        let Some(disk) = &mut self.disk else { return };
        for _ in 0..8 {
            let acts = self.ui.model.take_actions();
            if acts.is_empty() {
                break;
            }
            for a in acts {
                match a {
                    Action::List { path, recursive: false } => {
                        let r = list_dir(&path).map_err(|e| list_err_msg(&e));
                        self.ui.model.apply(Intent::Listed { path, entries: r });
                    }
                    Action::List { path, recursive: true } => {
                        // Progressive (plan F2, F0 S4): the walk runs on its own thread.
                        let (tx, rx) = std::sync::mpsc::channel();
                        let wake = disk.wake.clone();
                        std::thread::spawn(move || {
                            commander_platform::disk::walk_tree(&path, commander_core::model::FLAT_CAP, |b, n| {
                                let ok = tx.send((b, n, false)).is_ok();
                                wake();
                                ok
                            });
                            let _ = tx.send((vec![], 0, true));
                            wake();
                        });
                        disk.trees.push(rx);
                    }
                    Action::PlanSync { src, dst, items, settings } => {
                        let (tx, rx) = std::sync::mpsc::channel();
                        let wake = disk.wake.clone();
                        std::thread::spawn(move || {
                            let _ = tx.send(plan_sync(&src, &dst, &items, &settings));
                            wake();
                        });
                        disk.plans.push(rx);
                    }
                    Action::MountShare(url) => {
                        let (tx, rx) = std::sync::mpsc::channel();
                        let wake = disk.wake.clone();
                        std::thread::spawn(move || {
                            let r = commander_platform::shares::mount(&url).map_err(|e| Msg::new("notice.share_failed").a("detail", e));
                            let _ = tx.send(r);
                            wake();
                        });
                        disk.mounts.push(rx);
                    }
                    Action::OpenSystem(p) => {
                        if let Err(e) = commander_platform::images::open_in_system(&p) {
                            self.ui.model.apply(Intent::Notice(commander_platform::disk::err_msg(&e)));
                        }
                    }
                    Action::Run(job) => disk.exec.submit(job),
                    Action::Pause => disk.exec.pause(),
                    Action::Resume => disk.exec.resume(),
                    Action::Cancel => disk.exec.cancel(),
                }
            }
        }
        let mut planned = vec![];
        disk.plans.retain(|rx| match rx.try_recv() {
            Ok(r) => {
                planned.push(r);
                false
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => true,
            Err(_) => false,
        });
        for r in planned {
            self.ui.model.apply(Intent::SyncPlanned(r));
        }
        // At most a few hundred folders per frame, so the window stays responsive.
        let mut budget = 400usize;
        let mut done_trees = vec![];
        for (i, rx) in disk.trees.iter().enumerate() {
            while budget > 0 {
                match rx.try_recv() {
                    Ok((batch, files, finished)) => {
                        budget = budget.saturating_sub(batch.len().max(1));
                        for (p, r) in batch {
                            self.ui.model.apply(Intent::Listed { path: p, entries: r.map_err(|e| list_err_msg(&e)) });
                        }
                        if finished {
                            done_trees.push(i);
                            self.ui.model.apply(Intent::Notice(Msg::new("ui.ready")));
                            break;
                        }
                        let n = commander_core::format::count(self.ui.model.lang, files as u64);
                        self.ui.model.apply(Intent::Notice(Msg::new("notice.flat_loading").a("n", n)));
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(_) => {
                        done_trees.push(i);
                        break;
                    }
                }
            }
        }
        for i in done_trees.into_iter().rev() {
            disk.trees.remove(i);
        }
        if !disk.trees.is_empty() && budget == 0 {
            (disk.wake)();
        }
        let mut mounted = vec![];
        disk.mounts.retain(|rx| match rx.try_recv() {
            Ok(r) => {
                mounted.push(r);
                false
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => true,
            Err(_) => false,
        });
        for r in mounted {
            self.ui.apply(Intent::ShareResult(r));
            disk.trash.set_shares(self.ui.model.share_roots());
        }
        while let Ok(ev) = disk.exec.events.try_recv() {
            match ev {
                ExecEvent::Progress(st) => self.ui.model.apply(Intent::JobProgress(st)),
                ExecEvent::Done(o) => {
                    self.ui.apply(Intent::JobDone(o));
                }
            }
        }
        for p in disk.watch.changed() {
            self.ui.model.apply(Intent::Refresh { path: p });
        }
        if disk.last_drives.elapsed() > Duration::from_secs(3) {
            disk.last_drives = Instant::now();
            self.ui.model.apply(Intent::SetDisks(drives()));
            disk.trash.set_shares(self.ui.model.share_roots());
        }
        // Watch the folders on screen (plan 10.2; a flat view refreshes on demand).
        let mut dirs = BTreeSet::new();
        for p in [PanelId::Left, PanelId::Right] {
            if let Some(pl) = self.ui.model.folder(p)
                && !pl.flat
                && let Some(path) = self.ui.model.fs.path_of(pl.dir)
            {
                dirs.insert(path);
            }
        }
        disk.watch.set(dirs);
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if self.disk.is_none() && self.ui.model.fs.is_local() {
            let c = ctx.clone();
            let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(move || c.request_repaint());
            let trash = Arc::new(RoutedTrash::new(Box::new(SystemTrash)));
            self.disk = Some(Disk {
                exec: Executor::spawn(trash.clone(), wake.clone()),
                trash,
                watch: Watch::new(wake.clone()),
                last_drives: Instant::now(),
                plans: vec![],
                mounts: vec![],
                trees: vec![],
                wake,
            });
            if let Some(d) = &self.disk {
                d.trash.set_shares(self.ui.model.share_roots());
            }
            self.ui.model.apply(Intent::SetAccounts(accounts()));
            let cache = self.thumbs.clone().unwrap_or_else(|| std::env::temp_dir().join("commander-thumbs"));
            let c2 = ctx.clone();
            self.ui.images = Some(Box::new(images::Loader::new(cache, Arc::new(move || c2.request_repaint()))));
            // Video and sound inside only with libmpv; otherwise the system plays them (plan 8.2).
            self.ui.model.media_off = !commander_platform::media::available();
            let c3 = ctx.clone();
            self.ui.media = Some(Box::new(media::Players::new(Arc::new(move || c3.request_repaint()))));
        }
        self.host();
        if self.shot.is_some() {
            // A screenshot captures one window: viewers render inside it.
            ctx.set_embed_viewports(true);
        }
        self.ui.show(ui);
        self.host();
        if self.ui.model.running.is_some() || !self.ui.model.jobs.is_empty() || self.ui.model.pending_sync.is_some() {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
        if let Some(shot) = &mut self.shot {
            shot.frames += 1;
            if shot.frames == 5
                && let Some(f) = shot.open.take()
                && let Some(n) = self.ui.model.fs.intern_path(&f)
            {
                self.ui.model.apply(Intent::Open { panel: PanelId::Left, items: vec![n] });
            }
            // A video needs a moment to show its first frames.
            let settled = self.ui.model.windows.is_empty() || shot.started.elapsed() > Duration::from_secs(3);
            if shot.done.load(Ordering::SeqCst) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else if shot.frames >= 40 && settled && !shot.requested {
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

/// The window and taskbar icon (plan F8), from the same PNG as the packages.
fn app_icon() -> Option<egui::IconData> {
    let dec = png::Decoder::new(std::io::Cursor::new(include_bytes!("../../../assets/icon.png").as_slice()));
    let mut r = dec.read_info().ok()?;
    let mut buf = vec![0; r.output_buffer_size()?];
    let info = r.next_frame(&mut buf).ok()?;
    (info.color_type == png::ColorType::Rgba).then(|| egui::IconData {
        rgba: buf[..info.buffer_size()].to_vec(),
        width: info.width,
        height: info.height,
    })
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

/// Wall clock for the real disk: dates "today" and new folder names follow the computer.
fn real_clock() -> commander_core::format::Clock {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    commander_core::format::Clock { now, offset: local_offset() }
}

fn local_offset() -> i64 {
    #[cfg(unix)]
    {
        if let Ok(o) = std::process::Command::new("date").arg("+%z").output() {
            let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if s.len() == 5 {
                let sign = if s.starts_with('-') { -1 } else { 1 };
                let h: i64 = s[1..3].parse().unwrap_or(0);
                let m: i64 = s[3..5].parse().unwrap_or(0);
                return sign * (h * 3600 + m * 60);
            }
        }
    }
    0
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    // Packages check that their bundled libmpv loads (plan F8): prints its version and exits.
    if args.iter().any(|a| a == "--media-check") {
        match commander_platform::media::version() {
            Some(v) => {
                println!("libmpv: {v}");
                return Ok(());
            }
            None => {
                println!("libmpv: not found");
                std::process::exit(1);
            }
        }
    }
    let arg = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let flag = |name: &str| args.iter().any(|a| a == name);
    let lang = arg("--lang").map(|l| Lang::from_code(&l)).unwrap_or_else(system_lang);
    let mut size = [1400.0, 860.0];

    let app = if let Some(scene) = arg("--shot") {
        let out = args.iter().position(|a| a == "--shot").and_then(|i| args.get(i + 2)).cloned().unwrap_or_else(|| format!("{scene}.png"));
        let shot_lang = arg("--lang").map(|l| Lang::from_code(&l)).unwrap_or(Lang::Cs);
        // "local": the real disk under --sandbox <dir> (its parent plays home).
        let local_scene = (scene == "local").then(|| arg("--sandbox").map(PathBuf::from)).flatten().map(|sb| {
            let home = sb.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| sb.clone());
            let mut ui = CommanderUi::new(
                Model::new_local(&home, &drives(), Some(&sb), real_clock(), shot_lang),
                Prefs { tour_done: true, ..Default::default() },
            );
            ui.frozen = false;
            ui
        });
        let Some(ui) = local_scene.or_else(|| scenes::build(&scene, shot_lang)) else {
            eprintln!("unknown scene {scene}; known: {}", scenes::NAMES.join(", "));
            std::process::exit(2);
        };
        size = [1600.0, 1000.0];
        App {
            ui,
            thumbs: None,
            store: None,
            last_save: Instant::now(),
            shot: Some(Shot {
                out: out.into(),
                frames: 0,
                done: Arc::new(AtomicBool::new(false)),
                requested: false,
                open: arg("--open").map(PathBuf::from),
                started: Instant::now(),
            }),
            disk: None,
        }
    } else {
        let data = arg("--data")
            .map(PathBuf::from)
            .or_else(|| directories::ProjectDirs::from("com", "ol1n", "Commander").map(|d| d.config_dir().to_path_buf()));
        let practice = flag("--practice");
        let file = if practice { "practice.sqlite" } else { "commander.sqlite" };
        let store = data.as_ref().and_then(|d| store::Store::open(&d.join(file)).ok());
        let thumbs = data.as_ref().map(|d| d.join("thumbs"));
        let (fresh, local) = if practice {
            (commander_core::practice_model(lang), false)
        } else {
            let Some(home) = home_dir() else {
                eprintln!("commander: no home folder");
                std::process::exit(1);
            };
            // Until F2 dogfood the app writes only inside ~/CommanderTest (plan 13).
            let sandbox = if flag("--no-sandbox") {
                None
            } else {
                Some(arg("--sandbox").map(PathBuf::from).unwrap_or_else(|| home.join("CommanderTest")))
            };
            if let Some(sb) = &sandbox {
                let _ = std::fs::create_dir_all(sb);
            }
            (Model::new_local(&home, &drives(), sandbox.as_deref(), real_clock(), lang), true)
        };
        let (mut model, prefs) = match &store {
            Some(s) => s.load(fresh),
            None => (fresh, Prefs::default()),
        };
        if local {
            model.clock = real_clock();
            // Disks and shares at once, not after the first three seconds.
            model.apply(Intent::SetDisks(drives()));
        }
        if arg("--lang").is_some() {
            model.lang = lang;
        }
        App { ui: CommanderUi::new(model, prefs), thumbs, store, last_save: Instant::now(), shot: None, disk: None }
    };
    let mut viewport = egui::ViewportBuilder::default().with_inner_size(size).with_min_inner_size([1180.0, 680.0]).with_title("Commander");
    if let Some(icon) = app_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native("Commander", options, Box::new(|_cc| Ok(Box::new(app))))
}
