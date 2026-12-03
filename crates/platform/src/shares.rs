//! Shares mounted by the system (plan 10.3, decision S6): macOS NetFS through AppleScript's
//! `mount volume`, Linux `gio mount`, Windows `\\server\share` paths as they are. The system
//! asks for the password and keeps it in its keychain.

use crate::disk::drives;
use commander_core::fs::Drive;
use std::path::PathBuf;

fn parts(url: &str) -> Option<(String, String)> {
    let t = url.strip_prefix("smb://")?;
    let (server, share) = t.split_once('/')?;
    Some((server.to_string(), share.trim_end_matches('/').to_string()))
}

/// Mounts `smb://server/share` and says where it is. Blocks while the system asks.
pub fn mount(url: &str) -> Result<Drive, String> {
    let (server, share) = parts(url).ok_or_else(|| "address".to_string())?;
    let name = format!("{share} ({server})");
    #[cfg(target_os = "macos")]
    {
        // `quoted form of` is not needed: the URL goes in as one argument after `--` into the
        // script's own argv, never into the script text.
        let out = std::process::Command::new("/usr/bin/osascript")
            .args(["-e", "on run argv", "-e", "mount volume (item 1 of argv)", "-e", "end run", "--", url])
            .output()
            .map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
        }
        drives()
            .into_iter()
            .find(|d| d.network && d.name == name)
            .or_else(|| {
                let p = PathBuf::from("/Volumes").join(&share);
                p.is_dir().then_some(Drive { name: name.clone(), path: p, network: true })
            })
            .ok_or_else(|| "mounted, but not found".to_string())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let out = std::process::Command::new("gio")
            .args(["mount", url])
            .stdin(std::process::Stdio::null())
            .output()
            .map_err(|e| e.to_string())?;
        // Already mounted is fine too.
        let err = String::from_utf8_lossy(&out.stderr).to_string();
        if !out.status.success() && !err.contains("already mounted") {
            return Err(err.trim().to_string());
        }
        // SAFETY: getuid has no preconditions.
        let uid = unsafe { libc_getuid() };
        let p = PathBuf::from(format!("/run/user/{uid}/gvfs/smb-share:server={},share={}", server.to_lowercase(), share.to_lowercase()));
        if p.is_dir() {
            return Ok(Drive { name, path: p, network: true });
        }
        drives().into_iter().find(|d| d.network && d.name == name).ok_or_else(|| "mounted, but not found".to_string())
    }
    #[cfg(windows)]
    {
        let p = PathBuf::from(format!("\\\\{server}\\{share}"));
        std::fs::read_dir(&p).map_err(|e| e.to_string())?;
        let _ = drives;
        Ok(Drive { name, path: p, network: true })
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
unsafe extern "C" {
    #[link_name = "getuid"]
    fn libc_getuid() -> u32;
}

#[cfg(test)]
mod tests {
    #[test]
    fn address_parts() {
        assert_eq!(super::parts("smb://joda/pool/"), Some(("joda".into(), "pool".into())));
        assert_eq!(super::parts("joda/pool"), None);
    }
}
