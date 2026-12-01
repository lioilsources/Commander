//! commander-platform: everything system specific (plan 12.6). Filled from F2 (trash, folders)
//! and F5 (attached windows, always on top, global cursor). F1 runs on practice files only and
//! needs nothing from the system yet.

use std::path::Path;

/// Per-system services; one implementation per OS lands with the phase that needs it.
pub trait Platform {
    fn global_cursor_pos(&self) -> Option<(f32, f32)>;
    fn open_with_default_app(&self, path: &Path) -> Result<(), String>;
}

/// The F1 implementation: no system access at all.
pub struct NoPlatform;

impl Platform for NoPlatform {
    fn global_cursor_pos(&self) -> Option<(f32, f32)> {
        None
    }
    fn open_with_default_app(&self, _path: &Path) -> Result<(), String> {
        Err("not in F1".into())
    }
}
