//! The system trash with a receipt, so Undo can put items back (plan 6.13, 10.2).

use commander_core::job::TrashTicket;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub trait TrashBin: Send + Sync {
    fn trash(&self, p: &Path) -> io::Result<TrashTicket>;
    fn restore(&self, t: &TrashTicket) -> io::Result<()>;
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// The real trash of this system.
pub struct SystemTrash;

#[cfg(target_os = "macos")]
impl TrashBin for SystemTrash {
    fn trash(&self, p: &Path) -> io::Result<TrashTicket> {
        use objc2_foundation::{NSFileManager, NSString, NSURL};
        let fm = NSFileManager::defaultManager();
        let url = NSURL::fileURLWithPath(&NSString::from_str(&p.to_string_lossy()));
        let mut out = None;
        fm.trashItemAtURL_resultingItemURL_error(&url, Some(&mut out))
            .map_err(|e| io::Error::other(e.localizedDescription().to_string()))?;
        let trashed = out.and_then(|u| u.path()).map(|s| PathBuf::from(s.to_string()));
        Ok(TrashTicket { original: p.to_path_buf(), trashed, deleted_at: now() })
    }

    fn restore(&self, t: &TrashTicket) -> io::Result<()> {
        let from = t.trashed.as_ref().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no trash path"))?;
        if t.original.exists() {
            return Err(io::Error::new(io::ErrorKind::AlreadyExists, "original exists"));
        }
        std::fs::rename(from, &t.original)
    }
}

#[cfg(any(target_os = "linux", target_os = "windows", target_os = "freebsd"))]
impl TrashBin for SystemTrash {
    fn trash(&self, p: &Path) -> io::Result<TrashTicket> {
        let deleted_at = now();
        trash::delete(p).map_err(|e| io::Error::other(e.to_string()))?;
        Ok(TrashTicket { original: p.to_path_buf(), trashed: None, deleted_at })
    }

    fn restore(&self, t: &TrashTicket) -> io::Result<()> {
        let items = trash::os_limited::list().map_err(|e| io::Error::other(e.to_string()))?;
        let item = items
            .into_iter()
            .filter(|i| i.original_parent.join(&i.name) == t.original && i.time_deleted >= t.deleted_at - 5)
            .max_by_key(|i| i.time_deleted)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "not in the trash any more"))?;
        trash::os_limited::restore_all([item]).map_err(|e| io::Error::other(e.to_string()))
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows", target_os = "freebsd")))]
impl TrashBin for SystemTrash {
    fn trash(&self, _p: &Path) -> io::Result<TrashTicket> {
        Err(io::Error::new(io::ErrorKind::Unsupported, "no trash on this system"))
    }
    fn restore(&self, _t: &TrashTicket) -> io::Result<()> {
        Err(io::Error::new(io::ErrorKind::Unsupported, "no trash on this system"))
    }
}

/// A trash in a plain folder: tests (never the user's real trash) and, later, shared folders
/// without a system trash (plan 6.13 `.commander-kos`).
pub struct FolderTrash {
    pub dir: PathBuf,
}

impl TrashBin for FolderTrash {
    fn trash(&self, p: &Path) -> io::Result<TrashTicket> {
        std::fs::create_dir_all(&self.dir)?;
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let mut i = 0u32;
        let target = loop {
            let t = self.dir.join(format!("{i}-{name}"));
            if std::fs::symlink_metadata(&t).is_err() {
                break t;
            }
            i += 1;
        };
        std::fs::rename(p, &target)?;
        Ok(TrashTicket { original: p.to_path_buf(), trashed: Some(target), deleted_at: now() })
    }

    fn restore(&self, t: &TrashTicket) -> io::Result<()> {
        let from = t.trashed.as_ref().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no trash path"))?;
        if std::fs::symlink_metadata(&t.original).is_ok() {
            return Err(io::Error::new(io::ErrorKind::AlreadyExists, "original exists"));
        }
        std::fs::rename(from, &t.original)
    }
}
