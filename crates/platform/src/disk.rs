//! Folder listings, home, drives, free space and human error sentences (plan 9.5, 10.2).

use commander_core::fs::{Drive, EntryInfo};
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
/// One folder of a tree walk: its path and its listing.
pub type Listed = (PathBuf, io::Result<Vec<EntryInfo>>);

/// Walks the tree below `path` and hands over folders in batches as it goes (plan F2: the flat
/// view loads progressively, "Načteno 48 210…"). `send` gets each batch and the files so far;
/// returning false stops the walk.
pub fn walk_tree(path: &Path, cap: usize, mut send: impl FnMut(Vec<Listed>, usize) -> bool) {
    let mut batch = vec![];
    let mut stack = vec![path.to_path_buf()];
    let mut files = 0;
    let mut last = std::time::Instant::now();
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
        batch.push((dir, r));
        if files >= cap {
            break;
        }
        if last.elapsed() > std::time::Duration::from_millis(150) {
            last = std::time::Instant::now();
            if !send(std::mem::take(&mut batch), files) {
                return;
            }
        }
    }
    send(batch, files);
}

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
/// File systems of shares the system mounted (plan 10.3, S6: mounted by the system).
const NETWORK_FS: [&str; 9] = ["smbfs", "cifs", "smb3", "nfs", "nfs4", "afpfs", "webdav", "fuse.gvfsd-fuse", "9p"];

/// "//anna@nas/data" -> "data (nas)"; anything else stays as it is.
fn share_name(source: &str, mount: &Path) -> String {
    let t = source.trim_start_matches('/').trim_start_matches('\\');
    let t = t.rsplit_once('@').map(|(_, r)| r).unwrap_or(t);
    match t.split_once(['/', '\\']) {
        Some((server, share)) if !share.is_empty() => format!("{} ({})", share.trim_end_matches(['/', '\\']), server.trim_end_matches(':')),
        _ => mount.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| source.to_string()),
    }
}

pub fn drives() -> Vec<Drive> {
    let Ok(disks) = sysinfo::Disks::new_with_refreshed_list() else { return vec![] };
    let mut out: Vec<Drive> = disks
        .iter()
        .filter_map(|d| {
            let mp = d.mount_point().to_path_buf();
            let s = mp.to_string_lossy().to_string();
            let fs = d.file_system().to_string_lossy().to_lowercase();
            let network = NETWORK_FS.contains(&fs.as_str()) || s.starts_with("\\\\");
            let user = network
                || if cfg!(target_os = "macos") {
                    s.starts_with("/Volumes/") && !s.starts_with("/Volumes/Recovery")
                } else if cfg!(windows) {
                    !std::env::var("SystemDrive").map(|sd| s.to_uppercase().starts_with(&sd.to_uppercase())).unwrap_or(false)
                } else {
                    s.starts_with("/media/") || s.starts_with("/run/media/") || s.starts_with("/mnt/")
                };
            if !user {
                return None;
            }
            let raw = d.name().to_string_lossy().to_string();
            let name = if network {
                share_name(&raw, &mp)
            } else if raw.is_empty() || raw.starts_with("/dev") {
                mp.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or(s.clone())
            } else {
                raw
            };
            Some(Drive { name, path: mp, network })
        })
        .collect();
    // sysinfo leaves network mounts out on macOS; the mount table has them.
    for (source, mount, fs) in mount_table() {
        if NETWORK_FS.contains(&fs.as_str()) && !out.iter().any(|d| d.path == mount) {
            out.push(Drive { name: share_name(&source, &mount), path: mount, network: true });
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out.dedup_by(|a, b| a.path == b.path);
    out
}

/// (source, mount point, file system) of every mount, where the system says so.
fn mount_table() -> Vec<(String, PathBuf, String)> {
    #[cfg(target_os = "linux")]
    {
        let t = std::fs::read_to_string("/proc/self/mounts").unwrap_or_default();
        t.lines()
            .filter_map(|l| {
                let mut f = l.split(' ');
                let (src, mp, fs) = (f.next()?, f.next()?, f.next()?);
                Some((src.replace("\\040", " "), PathBuf::from(mp.replace("\\040", " ")), fs.to_string()))
            })
            .collect()
    }
    #[cfg(target_os = "macos")]
    {
        // "//anna@nas/data on /Volumes/data (smbfs, nodev, nosuid, mounted by anna)"
        let out =
            std::process::Command::new("/sbin/mount").output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
        out.lines().filter_map(parse_mount_line).collect()
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        vec![]
    }
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn parse_mount_line(l: &str) -> Option<(String, PathBuf, String)> {
    let (src, rest) = l.split_once(" on ")?;
    let (mp, opts) = rest.rsplit_once(" (")?;
    let fs = opts.split([',', ')']).next()?.trim().to_string();
    Some((src.to_string(), PathBuf::from(mp), fs))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walk_hands_over_every_folder_and_stops_at_the_cap() {
        let tmp = tempfile::tempdir().unwrap();
        for i in 0..30 {
            let d = tmp.path().join(format!("d{i}"));
            std::fs::create_dir_all(&d).unwrap();
            for j in 0..10 {
                std::fs::write(d.join(format!("f{j}")), "x").unwrap();
            }
        }
        let mut dirs = 0;
        let mut last = 0;
        walk_tree(tmp.path(), 1_000_000, |b, n| {
            dirs += b.len();
            last = n;
            true
        });
        assert_eq!((dirs, last), (31, 300));
        let mut seen = 0;
        walk_tree(tmp.path(), 50, |_, n| {
            seen = n;
            true
        });
        assert!((50..60).contains(&seen), "{seen}");
    }

    #[test]
    fn share_names() {
        assert_eq!(share_name("//anna@nas/data", Path::new("/Volumes/data")), "data (nas)");
        assert_eq!(share_name("\\\\server\\Fotky", Path::new("Z:")), "Fotky (server)");
        assert_eq!(share_name("nas:/export", Path::new("/mnt/export")), "export (nas)");
        let l = "//anna@nas/data on /Volumes/data (smbfs, nodev, nosuid, mounted by anna)";
        assert_eq!(parse_mount_line(l), Some(("//anna@nas/data".into(), PathBuf::from("/Volumes/data"), "smbfs".into())));
    }
}
