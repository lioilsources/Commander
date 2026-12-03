//! commander-platform: everything that touches the system (plan 12.6). F2: folder listings,
//! home and drives, the trash with a receipt for Undo, folder watching and the job worker.

#[cfg(not(target_arch = "wasm32"))]
pub mod archive;
#[cfg(not(target_arch = "wasm32"))]
pub mod attrs;
#[cfg(not(target_arch = "wasm32"))]
pub mod disk;
#[cfg(not(target_arch = "wasm32"))]
pub mod exec;
#[cfg(not(target_arch = "wasm32"))]
pub mod images;
#[cfg(not(target_arch = "wasm32"))]
pub mod media;
#[cfg(not(target_arch = "wasm32"))]
pub mod shares;
#[cfg(not(target_arch = "wasm32"))]
pub mod trash;
#[cfg(not(target_arch = "wasm32"))]
pub mod watch;

use std::path::Path;

/// Per-system services that later phases fill (F5: attached windows, always on top, cursor).
pub trait Platform {
    fn global_cursor_pos(&self) -> Option<(f32, f32)>;
    fn open_with_default_app(&self, path: &Path) -> Result<(), String>;
}

/// Nothing from the system yet.
pub struct NoPlatform;

impl Platform for NoPlatform {
    fn global_cursor_pos(&self) -> Option<(f32, f32)> {
        None
    }
    fn open_with_default_app(&self, _path: &Path) -> Result<(), String> {
        Err("F5".into())
    }
}
