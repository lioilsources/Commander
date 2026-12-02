//! Watching the folders on screen so the lists refresh by themselves (plan 10.2).

use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

pub struct Watch {
    watcher: Option<RecommendedWatcher>,
    rx: Receiver<PathBuf>,
    watched: BTreeSet<PathBuf>,
}

impl Watch {
    pub fn new(wake: Arc<dyn Fn() + Send + Sync>) -> Watch {
        let (tx, rx) = channel();
        let watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
            if let Ok(ev) = res {
                for p in ev.paths {
                    // The folder that changed is the parent of the changed entry.
                    if let Some(parent) = p.parent() {
                        let _ = tx.send(parent.to_path_buf());
                    }
                    let _ = tx.send(p);
                }
                wake();
            }
        })
        .ok();
        Watch { watcher, rx, watched: BTreeSet::new() }
    }

    /// Watches exactly these folders (non-recursive).
    pub fn set(&mut self, dirs: BTreeSet<PathBuf>) {
        let Some(w) = &mut self.watcher else { return };
        for old in self.watched.difference(&dirs).cloned().collect::<Vec<_>>() {
            let _ = w.unwatch(&old);
        }
        for new in dirs.difference(&self.watched).cloned().collect::<Vec<_>>() {
            let _ = w.watch(&new, RecursiveMode::NonRecursive);
        }
        self.watched = dirs;
    }

    /// Folders that changed since the last call, without duplicates.
    pub fn changed(&self) -> BTreeSet<PathBuf> {
        let mut out = BTreeSet::new();
        while let Ok(p) = self.rx.try_recv() {
            if self.watched.contains(&p) {
                out.insert(p);
            }
        }
        out
    }
}
