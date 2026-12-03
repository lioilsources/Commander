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

/// The system trash, except on shares: there items go to `.commander-kos` in the share's root
/// (plan 6.13, 10.3), because a network volume has no system trash to put back from.
pub struct RoutedTrash {
    pub system: Box<dyn TrashBin>,
    pub shares: std::sync::RwLock<Vec<PathBuf>>,
}

impl RoutedTrash {
    pub fn new(system: Box<dyn TrashBin>) -> RoutedTrash {
        RoutedTrash { system, shares: std::sync::RwLock::new(vec![]) }
    }

    pub fn set_shares(&self, roots: Vec<PathBuf>) {
        if let Ok(mut s) = self.shares.write() {
            *s = roots;
        }
    }

    /// The share root `p` lies in, if any.
    pub fn share_of(&self, p: &Path) -> Option<PathBuf> {
        self.shares.read().ok()?.iter().filter(|r| p.starts_with(r)).max_by_key(|r| r.components().count()).cloned()
    }
}

/// Name of the trash folder on shares.
pub const SHARE_TRASH: &str = ".commander-kos";

impl TrashBin for RoutedTrash {
    fn trash(&self, p: &Path) -> io::Result<TrashTicket> {
        match self.share_of(p) {
            Some(root) => FolderTrash { dir: root.join(SHARE_TRASH) }.trash(p),
            None => self.system.trash(p),
        }
    }

    fn restore(&self, t: &TrashTicket) -> io::Result<()> {
        let in_share = t.trashed.as_ref().is_some_and(|x| x.components().any(|c| c.as_os_str() == SHARE_TRASH));
        if in_share { FolderTrash { dir: PathBuf::new() }.restore(t) } else { self.system.restore(t) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shares_get_their_own_trash_and_undo_works() {
        let tmp = tempfile::tempdir().unwrap();
        let share = tmp.path().join("share");
        let local = tmp.path().join("local");
        std::fs::create_dir_all(&share).unwrap();
        std::fs::create_dir_all(&local).unwrap();
        std::fs::write(share.join("a.txt"), "a").unwrap();
        std::fs::write(local.join("b.txt"), "b").unwrap();
        let t = RoutedTrash::new(Box::new(FolderTrash { dir: tmp.path().join("system-trash") }));
        t.set_shares(vec![share.clone()]);
        let ta = t.trash(&share.join("a.txt")).unwrap();
        let tb = t.trash(&local.join("b.txt")).unwrap();
        assert!(ta.trashed.as_ref().unwrap().starts_with(share.join(SHARE_TRASH)));
        assert!(tb.trashed.as_ref().unwrap().starts_with(tmp.path().join("system-trash")));
        t.restore(&ta).unwrap();
        t.restore(&tb).unwrap();
        assert!(share.join("a.txt").exists() && local.join("b.txt").exists());
    }
}
