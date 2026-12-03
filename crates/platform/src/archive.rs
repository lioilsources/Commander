//! Zabal and Rozbal on the disk (plan 6.11, 6.12, 12.8). Archives are foreign data: every entry
//! goes through `Extractor`, which keeps it inside a private staging folder, refuses links that
//! point out, caps sizes, drops setuid/setgid/sticky and never runs anything.

use crate::exec::sanitize;
use commander_core::settings::{ArchiveFormat, Compression};
use commander_core::text::Msg;
use std::collections::HashSet;
use std::fs::File;
use std::io::{self, BufReader, Read, Write};
use std::path::{Component, Path, PathBuf};

/// More entries than this and the archive is refused (plan 6.12, 6).
pub const MAX_ENTRIES: u64 = 200_000;
/// Leftovers of other systems that are never packed (plan 6.11).
pub const JUNK: [&str; 3] = [".DS_Store", "Thumbs.db", "desktop.ini"];
/// Free space that must stay when a stream has no declared size.
const KEEP_FREE: u64 = 64 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Zip,
    SevenZ,
    Tar,
    TarGz,
    TarBz2,
    TarXz,
    /// A single compressed file (`.gz`, `.bz2`, `.xz`).
    Gz,
    Bz2,
    Xz,
    Rar,
    MultiPart,
    Unknown,
}

/// What went wrong with one archive as a whole.
#[derive(Debug)]
pub enum Stop {
    Cancelled,
    Refused(Msg),
    Io(io::Error),
}

impl From<io::Error> for Stop {
    fn from(e: io::Error) -> Self {
        if e.kind() == io::ErrorKind::Interrupted { Stop::Cancelled } else { Stop::Io(e) }
    }
}

/// Progress and cancel: called with written bytes; false means stop.
pub type Tick<'a> = &'a mut dyn FnMut(u64) -> bool;

/// Recognises an archive by its content, not only by its name (plan 6.12).
pub fn detect(p: &Path) -> io::Result<Kind> {
    let name = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    if name.ends_with(".001") || name.ends_with(".z01") || name.contains(".part1.") || name.contains(".part01.") {
        return Ok(Kind::MultiPart);
    }
    let mut head = [0u8; 512];
    let n = read_up_to(&mut File::open(p)?, &mut head)?;
    let h = &head[..n];
    let is_tar = |b: &[u8]| tar_header_ok(b);
    Ok(if h.starts_with(b"PK\x03\x04") || h.starts_with(b"PK\x05\x06") {
        Kind::Zip
    } else if h.starts_with(b"7z\xBC\xAF\x27\x1C") {
        Kind::SevenZ
    } else if h.starts_with(b"Rar!\x1A\x07") {
        Kind::Rar
    } else if h.starts_with(&[0x1F, 0x8B]) {
        let mut d = [0u8; 512];
        let k = read_up_to(&mut flate2::read::MultiGzDecoder::new(File::open(p)?), &mut d).unwrap_or(0);
        if is_tar(&d[..k]) { Kind::TarGz } else { Kind::Gz }
    } else if h.starts_with(b"BZh") {
        let mut d = [0u8; 512];
        let k = read_up_to(&mut bzip2::read::MultiBzDecoder::new(File::open(p)?), &mut d).unwrap_or(0);
        if is_tar(&d[..k]) { Kind::TarBz2 } else { Kind::Bz2 }
    } else if h.starts_with(&[0xFD, b'7', b'z', b'X', b'Z', 0]) {
        let mut d = [0u8; 512];
        let k = read_up_to(&mut lzma_rust2::XzReader::new(File::open(p)?, true), &mut d).unwrap_or(0);
        if is_tar(&d[..k]) { Kind::TarXz } else { Kind::Xz }
    } else if is_tar(h) {
        Kind::Tar
    } else {
        Kind::Unknown
    })
}

/// A tar header: "ustar" magic, or (old V7 archives) a checksum that adds up.
fn tar_header_ok(b: &[u8]) -> bool {
    if b.len() < 512 {
        return false;
    }
    if &b[257..262] == b"ustar" {
        return true;
    }
    let field = String::from_utf8_lossy(&b[148..156]);
    let Ok(want) = u32::from_str_radix(field.trim_matches(|c: char| c == '\0' || c == ' '), 8) else { return false };
    let sum: u32 = b[..512].iter().enumerate().map(|(i, x)| if (148..156).contains(&i) { b' ' as u32 } else { *x as u32 }).sum();
    b[0] != 0 && sum == want
}

fn read_up_to(r: &mut dyn Read, buf: &mut [u8]) -> io::Result<usize> {
    let mut n = 0;
    while n < buf.len() {
        match r.read(&mut buf[n..]) {
            Ok(0) => break,
            Ok(k) => n += k,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(n)
}

// ---------------------------------------------------------------- dates

/// Days since 1970-01-01 for a civil date (Howard Hinnant's algorithm).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// ZIP keeps local wall time with 2 s steps; `offset` is the computer's offset from UTC.
fn dos_time(unix: i64, offset: i64) -> zip::DateTime {
    let t = (unix + offset).max(315_532_800); // 1980-01-01, the first DOS date
    let (y, m, d) = civil_from_days(t.div_euclid(86400));
    let s = t.rem_euclid(86400);
    zip::DateTime::from_date_and_time(y.min(2107) as u16, m as u8, d as u8, (s / 3600) as u8, (s / 60 % 60) as u8, (s % 60) as u8)
        .unwrap_or_default()
}

fn from_dos(t: zip::DateTime, offset: i64) -> i64 {
    days_from_civil(t.year() as i64, t.month() as i64, t.day() as i64) * 86400
        + t.hour() as i64 * 3600
        + t.minute() as i64 * 60
        + t.second() as i64
        - offset
}

fn mtime_of(m: &std::fs::Metadata) -> i64 {
    crate::disk::mtime(m)
}

fn set_mtime(p: &Path, t: i64) {
    if let Ok(f) = File::options().write(true).open(p) {
        let st = std::time::UNIX_EPOCH + std::time::Duration::from_secs(t.max(0) as u64);
        let _ = f.set_modified(st);
    }
}

fn set_dir_mtime(p: &Path, t: i64) {
    let st = std::time::UNIX_EPOCH + std::time::Duration::from_secs(t.max(0) as u64);
    let _ = std::fs::File::open(p).and_then(|f| f.set_times(std::fs::FileTimes::new().set_modified(st)));
}

// ---------------------------------------------------------------- pack

/// What a pack writes: each item with the name it gets inside the archive.
pub struct PackItem {
    pub path: PathBuf,
    pub name: String,
}

#[derive(Default, Debug)]
pub struct PackReport {
    /// Links a ZIP cannot hold (plan 6.11).
    pub skipped_links: Vec<PathBuf>,
}

fn level(c: Compression) -> Option<i64> {
    match c {
        Compression::None => None,
        Compression::Fast => Some(1),
        Compression::Normal => Some(6),
        Compression::Smallest => Some(9),
    }
}

/// Every file and folder below the items, archive names with `/`, junk left out.
fn walk_items(items: &[PackItem]) -> Vec<(PathBuf, String, std::fs::Metadata)> {
    let mut out = vec![];
    for it in items {
        let mut stack = vec![(it.path.clone(), it.name.clone())];
        while let Some((p, name)) = stack.pop() {
            let Ok(m) = std::fs::symlink_metadata(&p) else { continue };
            let base = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if JUNK.contains(&base.as_str()) {
                continue;
            }
            if m.is_dir()
                && let Ok(rd) = std::fs::read_dir(&p)
            {
                let mut kids: Vec<_> = rd.flatten().map(|e| e.path()).collect();
                kids.sort();
                for k in kids.into_iter().rev() {
                    let kn = k.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    stack.push((k, format!("{name}/{kn}")));
                }
            }
            out.push((p, name, m));
        }
    }
    out
}

/// Reads a file into a writer, reporting bytes and stopping on cancel.
fn pump(r: &mut dyn Read, w: &mut dyn Write, tick: Tick) -> Result<u64, Stop> {
    let mut buf = vec![0u8; 256 * 1024];
    let mut total = 0;
    loop {
        let n = r.read(&mut buf)?;
        if n == 0 {
            return Ok(total);
        }
        w.write_all(&buf[..n])?;
        total += n as u64;
        if !tick(n as u64) {
            return Err(Stop::Cancelled);
        }
    }
}

/// Packs `items` into `out` (normally a `.part` file the caller renames afterwards).
pub fn pack(items: &[PackItem], out: &Path, format: ArchiveFormat, comp: Compression, offset: i64, tick: Tick) -> Result<PackReport, Stop> {
    let mut rep = PackReport::default();
    let all = walk_items(items);
    let f = std::io::BufWriter::new(File::create(out)?);
    match format {
        ArchiveFormat::Zip => {
            let mut z = zip::ZipWriter::new(f);
            for (p, name, m) in &all {
                if m.file_type().is_symlink() {
                    rep.skipped_links.push(p.clone());
                    continue;
                }
                let mut o = zip::write::FullFileOptions::default()
                    .last_modified_time(dos_time(mtime_of(m), offset))
                    .large_file(m.len() >= 0xFFFF_FFFF);
                o = match level(comp) {
                    None => o.compression_method(zip::CompressionMethod::Stored),
                    Some(l) => o.compression_method(zip::CompressionMethod::Deflated).compression_level(Some(l)),
                };
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    o = o.unix_permissions(m.permissions().mode() & 0o777);
                }
                let ts = Some(mtime_of(m).clamp(0, u32::MAX as i64) as u32);
                o = o.clone().with_extended_timestamp(ts, None, None).unwrap_or(o);
                if m.is_dir() {
                    z.add_directory(format!("{name}/"), o).map_err(zip_err)?;
                } else {
                    z.start_file(name.as_str(), o).map_err(zip_err)?;
                    pump(&mut File::open(p)?, &mut z, tick)?;
                }
            }
            z.finish().map_err(zip_err)?.flush()?;
        }
        ArchiveFormat::TarGz => {
            let gz = flate2::write::GzEncoder::new(f, flate2::Compression::new(level(comp).unwrap_or(0) as u32));
            let mut t = tar::Builder::new(gz);
            t.follow_symlinks(false);
            for (p, name, m) in &all {
                let mut h = tar::Header::new_gnu();
                h.set_metadata_in_mode(m, tar::HeaderMode::Complete);
                if m.file_type().is_symlink() {
                    let target = std::fs::read_link(p)?;
                    h.set_size(0);
                    t.append_link(&mut h, name, target)?;
                } else if m.is_dir() {
                    h.set_size(0);
                    t.append_data(&mut h, format!("{name}/"), io::empty())?;
                } else {
                    let mut r = Counted { inner: File::open(p)?, tick: &mut *tick, cancelled: false };
                    let res = t.append_data(&mut h, name, &mut r);
                    if r.cancelled {
                        return Err(Stop::Cancelled);
                    }
                    res?;
                }
            }
            t.into_inner()?.finish()?.flush()?;
        }
    }
    Ok(rep)
}

struct Counted<'a, R> {
    inner: R,
    tick: Tick<'a>,
    cancelled: bool,
}

impl<R: Read> Read for Counted<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buf)?;
        if n > 0 && !(self.tick)(n as u64) {
            self.cancelled = true;
            return Err(io::Error::other("cancelled"));
        }
        Ok(n)
    }
}

fn zip_err(e: zip::result::ZipError) -> Stop {
    match e {
        zip::result::ZipError::Io(e) => Stop::from(e),
        zip::result::ZipError::UnsupportedArchive(m) if m.contains("assword") || m.contains("ncrypt") => {
            Stop::Refused(Msg::new("hint.encrypted"))
        }
        zip::result::ZipError::InvalidPassword => Stop::Refused(Msg::new("hint.encrypted")),
        other => Stop::Refused(Msg::new("hint.broken_archive").a("detail", other.to_string())),
    }
}

// ---------------------------------------------------------------- unpack

/// One skipped entry with the reason.
#[derive(Debug, Clone)]
pub struct Skipped {
    pub name: String,
    pub msg: Msg,
}

/// Writes entries below `root` and nowhere else (plan 6.12 safety rules).
pub struct Extractor<'a> {
    root: PathBuf,
    canon: PathBuf,
    pub skipped: Vec<Skipped>,
    pub renamed: u64,
    entries: u64,
    /// `MAX_ENTRIES`; lower in tests.
    pub max_entries: u64,
    made: HashSet<PathBuf>,
    tick: Tick<'a>,
    /// Folder times are set at the end, after their contents are written.
    dir_times: Vec<(PathBuf, i64)>,
}

/// A relative path that cannot leave the folder: no absolute paths, no `..`, no drive letters;
/// characters the system does not allow become `_`.
pub fn safe_rel(name: &str) -> Option<PathBuf> {
    let n = name.replace('\\', "/");
    if n.starts_with('/') {
        return None;
    }
    let mut out = PathBuf::new();
    for (i, c) in n.split('/').enumerate() {
        match c {
            "" | "." => continue,
            ".." => return None,
            _ if i == 0 && c.len() >= 2 && c.as_bytes()[1] == b':' && c.as_bytes()[0].is_ascii_alphabetic() => return None,
            _ => out.push(sanitize(c)),
        }
    }
    // Belt and braces: the platform parser agrees there is nothing but plain names.
    if out.as_os_str().is_empty() || !out.components().all(|c| matches!(c, Component::Normal(_))) {
        return None;
    }
    Some(out)
}

/// Resolves `..` and `.` in a link target without touching the disk.
fn lexical(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

impl<'a> Extractor<'a> {
    pub fn new(root: &Path, tick: Tick<'a>) -> io::Result<Self> {
        std::fs::create_dir_all(root)?;
        Ok(Extractor {
            root: root.to_path_buf(),
            canon: root.canonicalize()?,
            skipped: vec![],
            renamed: 0,
            entries: 0,
            max_entries: MAX_ENTRIES,
            made: HashSet::new(),
            tick,
            dir_times: vec![],
        })
    }

    fn skip(&mut self, name: &str, key: &str) {
        self.skipped.push(Skipped { name: name.to_string(), msg: Msg::new(key) });
    }

    fn count(&mut self) -> Result<(), Stop> {
        self.entries += 1;
        if self.entries > self.max_entries { Err(Stop::Refused(Msg::new("hint.archive_too_many"))) } else { Ok(()) }
    }

    /// The real place for an entry, its parent folders created, or None (skipped and noted).
    fn place(&mut self, name: &str) -> Option<PathBuf> {
        let Some(rel) = safe_rel(name) else {
            self.skip(name, "skip.outside");
            return None;
        };
        let full = self.root.join(&rel);
        let parent = full.parent()?.to_path_buf();
        if std::fs::create_dir_all(&parent).is_err() {
            self.skip(name, "skip.failed");
            return None;
        }
        // A link inside the archive could have turned a folder into a way out.
        match parent.canonicalize() {
            Ok(c) if c.starts_with(&self.canon) => Some(full),
            _ => {
                self.skip(name, "skip.outside");
                None
            }
        }
    }

    pub fn dir(&mut self, name: &str, mtime: Option<i64>) -> Result<(), Stop> {
        self.count()?;
        // The archive's own root ("", "./"): nothing to make.
        if name.split(['/', '\\']).all(|c| c.is_empty() || c == ".") {
            return Ok(());
        }
        let Some(p) = self.place(name) else { return Ok(()) };
        if std::fs::symlink_metadata(&p).is_ok_and(|m| !m.is_dir()) {
            self.skip(name, "skip.failed");
            return Ok(());
        }
        std::fs::create_dir_all(&p)?;
        if let Some(t) = mtime {
            self.dir_times.push((p, t));
        }
        Ok(())
    }

    /// Writes a file. `declared` is the size the archive claims: writing more is a bomb and
    /// stops the entry; without one, free space is watched instead.
    pub fn file(&mut self, name: &str, r: &mut dyn Read, declared: Option<u64>, mtime: Option<i64>, mode: Option<u32>) -> Result<(), Stop> {
        self.count()?;
        let Some(mut p) = self.place(name) else { return Ok(()) };
        // Two names that differ only in case on a system that does not tell them apart.
        if std::fs::symlink_metadata(&p).is_ok() || self.made.contains(&p) {
            p = crate::exec::unique(&p);
            self.renamed += 1;
        }
        let mut out = match File::options().write(true).create_new(true).open(&p) {
            Ok(f) => f,
            Err(_) => {
                self.skip(name, "skip.failed");
                return Ok(());
            }
        };
        let cap = declared.map(|d| d + 1).unwrap_or(u64::MAX);
        let mut buf = vec![0u8; 256 * 1024];
        let mut written = 0u64;
        let mut since_check = 0u64;
        let res: Result<(), Stop> = loop {
            let n = match r.read(&mut buf) {
                Ok(n) => n,
                Err(e) => break Err(Stop::Io(e)),
            };
            if n == 0 {
                break Ok(());
            }
            written += n as u64;
            since_check += n as u64;
            if written >= cap {
                break Err(Stop::Refused(Msg::new("skip.bomb")));
            }
            if declared.is_none() && since_check > (16 << 20) {
                since_check = 0;
                if crate::disk::free_space(&self.root).is_some_and(|f| f < KEEP_FREE) {
                    break Err(Stop::Refused(Msg::new("skip.no_space")));
                }
            }
            if let Err(e) = out.write_all(&buf[..n]) {
                break Err(Stop::Io(e));
            }
            if !(self.tick)(n as u64) {
                break Err(Stop::Cancelled);
            }
        };
        drop(out);
        match res {
            Ok(()) => {}
            Err(Stop::Refused(m)) => {
                let _ = std::fs::remove_file(&p);
                self.skipped.push(Skipped { name: name.to_string(), msg: m });
                return Ok(());
            }
            Err(e) => {
                let _ = std::fs::remove_file(&p);
                return Err(e);
            }
        }
        #[cfg(unix)]
        if let Some(m) = mode {
            use std::os::unix::fs::PermissionsExt;
            // Never setuid, setgid or sticky (plan 6.12, 5); the owner keeps read and write.
            let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode((m & 0o777) | 0o600));
        }
        #[cfg(not(unix))]
        let _ = mode;
        if let Some(t) = mtime {
            set_mtime(&p, t);
        }
        self.made.insert(p);
        Ok(())
    }

    /// A symbolic link, created only when its target stays inside (plan 6.12, 2).
    pub fn symlink(&mut self, name: &str, target: &str) -> Result<(), Stop> {
        self.count()?;
        let t = target.replace('\\', "/");
        let Some(p) = self.place(name) else { return Ok(()) };
        let inside = !t.starts_with('/')
            && !(t.len() >= 2 && t.as_bytes()[1] == b':')
            && p.parent().map(|d| lexical(&d.join(&t))).is_some_and(|r| r.starts_with(&self.root));
        if !inside {
            self.skip(name, "skip.link_outside");
            return Ok(());
        }
        #[cfg(unix)]
        {
            if std::os::unix::fs::symlink(&t, &p).is_err() {
                self.skip(name, "skip.failed");
            }
        }
        #[cfg(not(unix))]
        self.skip(name, "skip.link_outside");
        Ok(())
    }

    /// A hard link to an entry written before; anything else is skipped.
    pub fn hardlink(&mut self, name: &str, target: &str) -> Result<(), Stop> {
        self.count()?;
        let Some(rel) = safe_rel(target) else {
            self.skip(name, "skip.link_outside");
            return Ok(());
        };
        let src = self.root.join(rel);
        if !self.made.contains(&src) {
            self.skip(name, "skip.link_outside");
            return Ok(());
        }
        let Some(p) = self.place(name) else { return Ok(()) };
        if std::fs::hard_link(&src, &p).is_err() {
            self.skip(name, "skip.failed");
        }
        Ok(())
    }

    pub fn finish(&mut self) {
        for (p, t) in self.dir_times.drain(..).rev() {
            set_dir_mtime(&p, t);
        }
    }
}

/// Unpacks one archive into `staging` (an empty private folder). The caller moves the result
/// into place, which keeps a cancelled or refused archive from leaving anything behind.
pub fn unpack(archive: &Path, kind: Kind, staging: &Path, offset: i64, free: Option<u64>, tick: Tick) -> Result<(Vec<Skipped>, u64), Stop> {
    unpack_with(archive, kind, staging, offset, free, None, tick)
}

/// `unpack` with the password the person typed for an encrypted ZIP or 7Z (plan 6.12).
pub fn unpack_with(
    archive: &Path,
    kind: Kind,
    staging: &Path,
    offset: i64,
    free: Option<u64>,
    password: Option<&str>,
    tick: Tick,
) -> Result<(Vec<Skipped>, u64), Stop> {
    let mut x = Extractor::new(staging, tick)?;
    let stem = |suffixes: &[&str]| {
        let n = archive.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let low = n.to_lowercase();
        suffixes.iter().find(|s| low.ends_with(*s)).map(|s| n[..n.len() - s.len()].to_string()).unwrap_or(format!("{n}.out"))
    };
    match kind {
        Kind::Zip => unzip(archive, &mut x, offset, free, password)?,
        Kind::SevenZ => un7z(archive, &mut x, free, password)?,
        Kind::Tar => untar(BufReader::new(File::open(archive)?), &mut x)?,
        Kind::TarGz => untar(flate2::read::MultiGzDecoder::new(BufReader::new(File::open(archive)?)), &mut x)?,
        Kind::TarBz2 => untar(bzip2::read::MultiBzDecoder::new(BufReader::new(File::open(archive)?)), &mut x)?,
        Kind::TarXz => untar(lzma_rust2::XzReader::new(BufReader::new(File::open(archive)?), true), &mut x)?,
        Kind::Gz => {
            let mut r = flate2::read::MultiGzDecoder::new(BufReader::new(File::open(archive)?));
            x.file(&stem(&[".gz"]), &mut r, None, None, None)?
        }
        Kind::Bz2 => {
            let mut r = bzip2::read::MultiBzDecoder::new(BufReader::new(File::open(archive)?));
            x.file(&stem(&[".bz2"]), &mut r, None, None, None)?
        }
        Kind::Xz => {
            let mut r = lzma_rust2::XzReader::new(BufReader::new(File::open(archive)?), true);
            x.file(&stem(&[".xz"]), &mut r, None, None, None)?
        }
        Kind::Rar => return Err(Stop::Refused(Msg::new("hint.rar"))),
        Kind::MultiPart => return Err(Stop::Refused(Msg::new("hint.multipart"))),
        Kind::Unknown => return Err(Stop::Refused(Msg::new("hint.not_archive"))),
    }
    x.finish();
    Ok((x.skipped, x.renamed))
}

fn too_big(declared: u64, free: Option<u64>) -> Result<(), Stop> {
    if free.is_some_and(|f| declared > f) { Err(Stop::Refused(Msg::new("hint.archive_no_space"))) } else { Ok(()) }
}

fn unzip(archive: &Path, x: &mut Extractor, offset: i64, free: Option<u64>, password: Option<&str>) -> Result<(), Stop> {
    let mut z = zip::ZipArchive::new(BufReader::new(File::open(archive)?)).map_err(zip_err)?;
    if z.len() as u64 > MAX_ENTRIES {
        return Err(Stop::Refused(Msg::new("hint.archive_too_many")));
    }
    // Declared sizes first: a bomb that does not fit is refused before anything is written.
    let mut declared = 0u64;
    for i in 0..z.len() {
        let f = z.by_index_raw(i).map_err(zip_err)?;
        declared = declared.saturating_add(f.size());
    }
    too_big(declared, free)?;
    for i in 0..z.len() {
        let encrypted = z.by_index_raw(i).map(|f| f.encrypted()).unwrap_or(false);
        let mut f = match (encrypted, password) {
            (false, _) => z.by_index(i).map_err(zip_err)?,
            (true, None) => return Err(Stop::Refused(Msg::new("hint.encrypted"))),
            (true, Some(pw)) => z.by_index_decrypt(i, pw.as_bytes()).map_err(|e| match e {
                zip::result::ZipError::InvalidPassword => Stop::Refused(Msg::new("hint.wrong_password")),
                other => zip_err(other),
            })?,
        };
        let name = f.name().map(|n| n.into_owned()).unwrap_or_default();
        let ext = f.extra_data_fields().find_map(|e| match e {
            zip::extra_fields::ExtraField::ExtendedTimestamp(t) => t.mod_time().map(|t| t as i64),
            _ => None,
        });
        let mtime = ext.or_else(|| f.last_modified().map(|t| from_dos(t, offset)));
        if f.is_dir() {
            x.dir(&name, mtime)?;
        } else if f.is_symlink() {
            let mut t = String::new();
            f.by_ref().take(4096).read_to_string(&mut t)?;
            x.symlink(&name, &t)?;
        } else {
            let size = f.size();
            let mode = f.unix_mode();
            x.file(&name, &mut f, Some(size), mtime, mode)?;
        }
    }
    Ok(())
}

fn untar<R: Read>(r: R, x: &mut Extractor) -> Result<(), Stop> {
    let mut a = tar::Archive::new(r);
    for e in a.entries()? {
        let mut e = e?;
        let name = String::from_utf8_lossy(&e.path_bytes()).into_owned();
        let h = e.header();
        let mtime = h.mtime().ok().map(|t| t as i64);
        let mode = h.mode().ok();
        let size = h.size().ok();
        match h.entry_type() {
            tar::EntryType::Directory => x.dir(&name, mtime)?,
            tar::EntryType::Regular | tar::EntryType::Continuous => x.file(&name, &mut e, size, mtime, mode)?,
            tar::EntryType::Symlink => {
                let t = e.link_name_bytes().map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
                x.symlink(&name, &t)?
            }
            tar::EntryType::Link => {
                let t = e.link_name_bytes().map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
                x.hardlink(&name, &t)?
            }
            // Devices, fifos and the rest are never created.
            _ => {
                x.count()?;
                x.skip(&name, "skip.special");
            }
        }
    }
    Ok(())
}

fn un7z(archive: &Path, x: &mut Extractor, free: Option<u64>, password: Option<&str>) -> Result<(), Stop> {
    let pw = password.map(sevenz_rust2::Password::from).unwrap_or_else(sevenz_rust2::Password::empty);
    let tried = password.is_some();
    let sz = |e| sz_err(e, tried);
    let mut r = sevenz_rust2::ArchiveReader::open(archive, pw).map_err(sz)?;
    let entries = r.archive().files.len() as u64;
    if entries > MAX_ENTRIES {
        return Err(Stop::Refused(Msg::new("hint.archive_too_many")));
    }
    too_big(r.archive().files.iter().map(|f| f.size).fold(0u64, |a, b| a.saturating_add(b)), free)?;
    let mut stop: Option<Stop> = None;
    r.for_each_entries(|e, rd| {
        let mtime = e.has_last_modified_date.then(|| {
            let st: std::time::SystemTime = e.last_modified_date.into();
            st.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
        });
        let res = if e.is_directory { x.dir(&e.name, mtime) } else { x.file(&e.name, rd, Some(e.size), mtime, None) };
        match res {
            Ok(()) => Ok(true),
            Err(s) => {
                stop = Some(s);
                Ok(false)
            }
        }
    })
    .map_err(sz)?;
    match stop {
        Some(s) => Err(s),
        None => Ok(()),
    }
}

fn sz_err(e: sevenz_rust2::Error, tried: bool) -> Stop {
    let s = e.to_string();
    let pw = matches!(e, sevenz_rust2::Error::PasswordRequired | sevenz_rust2::Error::MaybeBadPassword(_))
        || s.to_lowercase().contains("password");
    if pw && tried {
        Stop::Refused(Msg::new("hint.wrong_password"))
    } else if pw {
        Stop::Refused(Msg::new("hint.encrypted"))
    } else {
        Stop::Refused(Msg::new("hint.broken_archive").a("detail", s))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_round_trip() {
        for t in [315_532_800i64, 1_000_000_000, 1_764_590_000] {
            let d = dos_time(t, 3600);
            assert_eq!(from_dos(d, 3600), t - t % 2);
        }
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(civil_from_days(days_from_civil(2025, 12, 1)), (2025, 12, 1));
        assert_eq!(civil_from_days(days_from_civil(2024, 2, 29)), (2024, 2, 29));
    }

    #[test]
    fn safe_names() {
        assert_eq!(safe_rel("a/b.txt"), Some(PathBuf::from("a").join("b.txt")));
        assert_eq!(safe_rel("./a"), Some(PathBuf::from("a")));
        for bad in ["/etc/passwd", "../x", "a/../../x", "C:/Windows/x", "c:\\x", "\\\\server\\share", "..", ""] {
            assert_eq!(safe_rel(bad), None, "{bad}");
        }
        assert_eq!(safe_rel("a:b/c"), None, "looks like a drive letter");
        // Only characters this system does not allow are replaced (":" on Windows).
        assert_eq!(safe_rel("ab:c/d"), Some(PathBuf::from(sanitize("ab:c")).join("d")));
    }
}
