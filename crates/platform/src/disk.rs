//! Folder listings, home, drives, free space and human error sentences (plan 9.5, 10.2).

use commander_core::fs::EntryInfo;
use commander_core::text::Msg;
use std::fs::Metadata;
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

pub fn home_dir() -> Option<PathBuf> {
    directories::UserDirs::new().map(|u| u.home_dir().to_path_buf())
}

pub fn mtime(m: &Metadata) -> i64 {
    m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0)
}

#[cfg(unix)]
fn mode_of(m: &Metadata) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    m.permissions().mode() & 0o7777
}

#[cfg(not(unix))]
fn mode_of(m: &Metadata) -> u32 {
    match (m.is_dir(), m.permissions().readonly()) {
        (true, _) => 0o755,
        (false, true) => 0o444,
        (false, false) => 0o644,
    }
}

#[cfg(target_os = "macos")]
fn hidden_attr(m: &Metadata) -> bool {
    use std::os::macos::fs::MetadataExt;
    const UF_HIDDEN: u32 = 0x8000;
    m.st_flags() & UF_HIDDEN != 0
}

#[cfg(windows)]
fn hidden_attr(m: &Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    m.file_attributes() & (0x2 | 0x4) != 0
}

#[cfg(not(any(target_os = "macos", windows)))]
fn hidden_attr(_m: &Metadata) -> bool {
    false
}

pub fn entry(name: String, m: &Metadata) -> EntryInfo {
    let link = m.file_type().is_symlink();
    EntryInfo {
        name,
        is_dir: m.is_dir() && !link,
        size: if m.is_dir() { 0 } else { m.len() },
        mtime: mtime(m),
        mode: mode_of(m),
        link,
        hidden: hidden_attr(m),
    }
}

/// Reads one folder. Links are listed, never followed.
pub fn list_dir(path: &Path) -> io::Result<Vec<EntryInfo>> {
    let mut out = vec![];
    for e in std::fs::read_dir(path)? {
        let e = e?;
        let name = e.file_name().to_string_lossy().into_owned();
        if let Ok(m) = std::fs::symlink_metadata(e.path()) {
            out.push(entry(name, &m));
        }
    }
    Ok(out)
}

/// Reads a folder and everything below it for the flat view (plan 6.7): hidden folders and
/// links are skipped, at most `cap` files.
pub fn list_tree(path: &Path, cap: usize) -> Vec<(PathBuf, io::Result<Vec<EntryInfo>>)> {
    let mut out = vec![];
    let mut stack = vec![path.to_path_buf()];
    let mut files = 0;
    while let Some(dir) = stack.pop() {
        let r = list_dir(&dir);
        if let Ok(entries) = &r {
            for e in entries {
                if e.is_dir && !e.hidden && !e.name.starts_with('.') {
                    stack.push(dir.join(&e.name));
                } else if !e.is_dir {
                    files += 1;
                }
            }
        }
        out.push((dir, r));
        if files >= cap {
            break;
        }
    }
    out
}

/// Mounted drives the user plugged in (plan 10.2); the system disk is not one of them.
pub fn drives() -> Vec<(String, PathBuf)> {
    let Ok(disks) = sysinfo::Disks::new_with_refreshed_list() else { return vec![] };
    let mut out: Vec<(String, PathBuf)> = disks
        .iter()
        .filter_map(|d| {
            let mp = d.mount_point().to_path_buf();
            let s = mp.to_string_lossy().to_string();
            let user = if cfg!(target_os = "macos") {
                s.starts_with("/Volumes/") && !s.starts_with("/Volumes/Recovery")
            } else if cfg!(windows) {
                !std::env::var("SystemDrive").map(|sd| s.to_uppercase().starts_with(&sd.to_uppercase())).unwrap_or(false)
            } else {
                s.starts_with("/media/") || s.starts_with("/run/media/") || s.starts_with("/mnt/")
            };
            if !user {
                return None;
            }
            let name = d.name().to_string_lossy().to_string();
            let name = if name.is_empty() || name.starts_with("/dev") {
                mp.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or(s.clone())
            } else {
                name
            };
            Some((name, mp))
        })
        .collect();
    out.sort();
    out.dedup_by(|a, b| a.1 == b.1);
    out
}

pub fn free_space(path: &Path) -> Option<u64> {
    fs4::available_space(path).ok()
}

/// Human sentence for an I/O error (plan 9.5).
pub fn err_msg(e: &io::Error) -> Msg {
    use io::ErrorKind::*;
    #[cfg(windows)]
    if matches!(e.raw_os_error(), Some(32) | Some(33)) {
        return Msg::new("err.in_use");
    }
    #[cfg(unix)]
    if e.raw_os_error() == Some(16) {
        return Msg::new("err.in_use");
    }
    match e.kind() {
        PermissionDenied => Msg::new("err.permission"),
        StorageFull | QuotaExceeded => Msg::new("err.space_short"),
        ResourceBusy | ExecutableFileBusy => Msg::new("err.in_use"),
        NotFound => Msg::new("err.gone"),
        ReadOnlyFilesystem => Msg::new("err.readonly"),
        NetworkUnreachable | NetworkDown | ConnectionReset | ConnectionAborted | TimedOut | HostUnreachable | StaleNetworkFileHandle => {
            Msg::new("err.network")
        }
        InvalidFilename => Msg::new("err.too_long"),
        AlreadyExists => Msg::new("hint.name_exists"),
        _ => Msg::new("err.other"),
    }
}

/// Listing error for the panel; on macOS a missing permission gets the way to allow it.
pub fn list_err_msg(e: &io::Error) -> Msg {
    if e.kind() == io::ErrorKind::PermissionDenied && cfg!(target_os = "macos") {
        return Msg::new("err.mac_access");
    }
    err_msg(e)
}
