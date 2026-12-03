//! Decodes images for viewers and the gallery on worker threads and keeps recent textures
//! (plan 8.3, 8.4). The UI asks every frame; an answer arrives a few frames later.

use commander_platform::images::{Rgba, decode, thumbnail, video_thumbnail};
use commander_ui::windows::{ImageSource, Img, THUMB_SIDE};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

type Key = (PathBuf, u32);

enum Slot {
    Loading,
    Ready(egui::TextureHandle),
    Failed,
}

pub struct Loader {
    tx: Sender<Key>,
    rx: Receiver<(Key, Result<Rgba, String>)>,
    slots: HashMap<Key, (Slot, u64)>,
    tick: u64,
}

/// Videos get their first frame as a thumbnail (plan 8.4).
const VIDEO: [&str; 12] = ["mp4", "mov", "mkv", "avi", "webm", "m4v", "wmv", "flv", "mpg", "mpeg", "3gp", "ts"];

/// Textures kept before the least recently used ones go (two gallery pages and a few viewers).
const KEEP: usize = 120;

impl Loader {
    pub fn new(cache: PathBuf, wake: Arc<dyn Fn() + Send + Sync>) -> Loader {
        let (tx, jobs) = channel::<Key>();
        let (done, rx) = channel();
        let jobs = Arc::new(Mutex::new(jobs));
        for _ in 0..3 {
            let jobs = jobs.clone();
            let done = done.clone();
            let cache = cache.clone();
            let wake = wake.clone();
            std::thread::spawn(move || {
                loop {
                    let Ok(key) = jobs.lock().map_err(|_| ()).and_then(|j| j.recv().map_err(|_| ())) else { return };
                    let (path, side) = &key;
                    let video = path.extension().is_some_and(|e| VIDEO.contains(&e.to_string_lossy().to_lowercase().as_str()));
                    let r = if video {
                        video_thumbnail(&cache, path, *side)
                    } else if *side <= THUMB_SIDE {
                        thumbnail(&cache, path, *side)
                    } else {
                        decode(path, *side)
                    };
                    if done.send((key, r.map_err(|e| e.to_string()))).is_err() {
                        return;
                    }
                    wake();
                }
            });
        }
        Loader { tx, rx, slots: HashMap::new(), tick: 0 }
    }

    fn collect(&mut self, ctx: &egui::Context) {
        while let Ok((key, r)) = self.rx.try_recv() {
            let slot = match r {
                Ok(img) => {
                    let ci = egui::ColorImage::from_rgba_unmultiplied([img.width as usize, img.height as usize], &img.pixels);
                    let name = format!("cm-img-{}-{}", key.0.display(), key.1);
                    Slot::Ready(ctx.load_texture(name, ci, egui::TextureOptions::LINEAR))
                }
                Err(_) => Slot::Failed,
            };
            self.slots.insert(key, (slot, self.tick));
        }
        if self.slots.len() > KEEP {
            let mut ages: Vec<(Key, u64)> = self.slots.iter().map(|(k, (_, t))| (k.clone(), *t)).collect();
            ages.sort_by_key(|(_, t)| *t);
            for (k, _) in ages.into_iter().take(self.slots.len() - KEEP) {
                self.slots.remove(&k);
            }
        }
    }
}

impl ImageSource for Loader {
    fn get(&mut self, ctx: &egui::Context, path: &Path, max_side: u32) -> Img {
        self.tick += 1;
        self.collect(ctx);
        let key = (path.to_path_buf(), max_side);
        if let Some((slot, used)) = self.slots.get_mut(&key) {
            *used = self.tick;
            return match slot {
                Slot::Loading => Img::Loading,
                Slot::Ready(t) => Img::Ready(t.clone()),
                Slot::Failed => Img::Failed,
            };
        }
        self.slots.insert(key.clone(), (Slot::Loading, self.tick));
        let _ = self.tx.send(key);
        Img::Loading
    }
}
