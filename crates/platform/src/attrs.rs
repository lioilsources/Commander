//! Práva and Vlastník on the disk (plan 6.16), and the sync listing (plan 6.15).

use crate::disk::mtime;
use commander_core::model::Accounts;
use commander_core::sync::SyncEntry;
use std::io;
use std::path::Path;

/// Everything below `root` for Srovnat. Links are not followed and not synced (plan 6.15).
pub fn sync_entries(root: &Path) -> io::Result<Vec<SyncEntry>> {
    let mut out = vec![];
    let mut stack = vec![(root.to_path_buf(), String::new())];
    let mut first = true;
    while let Some((dir, rel)) = stack.pop() {
        let rd = match std::fs::read_dir(&dir) {
            Ok(rd) => rd,
            // The roots must be readable; an unreadable folder below is left as it is.
            Err(e) if first => return Err(e),
            Err(_) => continue,
        };
        first = false;
        for e in rd.flatten() {
            let Ok(m) = std::fs::symlink_metadata(e.path()) else { continue };
            if m.file_type().is_symlink() {
                continue;
            }
            let name = e.file_name().to_string_lossy().into_owned();
            let r = if rel.is_empty() { name } else { format!("{rel}/{name}") };
            out.push(SyncEntry { rel: r.clone(), is_dir: m.is_dir(), size: if m.is_dir() { 0 } else { m.len() }, mtime: mtime(&m) });
            if m.is_dir() {
                stack.push((e.path(), r));
            }
        }
    }
    Ok(out)
}

/// Current permission bits (on Windows 0o444 or 0o644 after the read-only flag).
pub fn mode(p: &Path) -> io::Result<u32> {
    let m = std::fs::symlink_metadata(p)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        Ok(m.permissions().mode() & 0o7777)
    }
    #[cfg(not(unix))]
    {
        Ok(if m.permissions().readonly() { 0o444 } else { 0o644 })
    }
}

pub fn set_mode(p: &Path, mode: u32) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode))
    }
    #[cfg(not(unix))]
    {
        // Windows: the form has only "Jen pro čtení", which follows the owner's write bit.
        let mut perm = std::fs::symlink_metadata(p)?.permissions();
        perm.set_readonly(mode & 0o200 == 0);
        std::fs::set_permissions(p, perm)
    }
}

/// Owner and group ids of an item.
#[cfg(unix)]
pub fn owner_ids(p: &Path) -> io::Result<(u32, u32)> {
    use std::os::unix::fs::MetadataExt;
    let m = std::fs::symlink_metadata(p)?;
    Ok((m.uid(), m.gid()))
}

#[cfg(unix)]
pub fn user_id(name: &str) -> Option<u32> {
    uzers::get_user_by_name(name).map(|u| u.uid())
}

#[cfg(unix)]
pub fn group_id(name: &str) -> Option<u32> {
    uzers::get_group_by_name(name).map(|g| g.gid())
}

/// chown without following links. Changing the owner needs an administrator; the system says
/// "not permitted" and the job reports the sentence from plan 6.16.
#[cfg(unix)]
pub fn chown(p: &Path, uid: Option<u32>, gid: Option<u32>) -> io::Result<()> {
    std::os::unix::fs::lchown(p, uid, gid)
}

/// Users and groups for the Vlastník form: people with a login, and the user's own groups.
#[cfg(unix)]
pub fn accounts() -> Accounts {
    use uzers::os::unix::UserExt;
    let me = uzers::get_current_username().map(|u| u.to_string_lossy().into_owned()).unwrap_or_default();
    // SAFETY: getpwent iteration is not thread safe; this runs once on the UI thread at start.
    let mut users: Vec<String> = unsafe { uzers::all_users() }
        .filter(|u| u.uid() >= 500 && u.uid() < 60000)
        .filter(|u| !u.shell().ends_with("false") && !u.shell().ends_with("nologin"))
        .map(|u| u.name().to_string_lossy().into_owned())
        .filter(|n| !n.starts_with('_'))
        .collect();
    if !me.is_empty() && !users.contains(&me) {
        users.push(me.clone());
    }
    users.sort();
    let gid = uzers::get_current_gid();
    let mut my_groups: Vec<String> = uzers::get_user_groups(&me, gid)
        .unwrap_or_default()
        .into_iter()
        .map(|g| g.name().to_string_lossy().into_owned())
        .filter(|n| !n.starts_with('_') && !n.starts_with("com.apple"))
        .collect();
    my_groups.sort();
    my_groups.dedup();
    Accounts { users, groups: my_groups.clone(), my_groups }
}

#[cfg(not(unix))]
pub fn accounts() -> Accounts {
    Accounts { users: vec![], groups: vec![], my_groups: vec![] }
}
