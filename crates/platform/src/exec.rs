//! The job worker (plan 9): plan first, then copy into `.<name>.part` files, keep times and
//! permissions, never stop on one failed item, pause and cancel, and record how to undo.

use crate::archive;
use crate::attrs;
use crate::disk::{err_msg, free_space};
use crate::trash::TrashBin;
use commander_core::format;
use commander_core::job::{DiskUndo, ItemError, Job, JobKind, JobOutcome, JobStatus};
use commander_core::settings::{ArchiveFormat, Compression, OnConflict, PermSpec, UnpackInto};
use commander_core::sync::{SyncPlan, SyncStep};
use commander_core::text::{Lang, Msg, render};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Control {
    pub paused: AtomicBool,
    pub cancel: AtomicBool,
}

pub enum ExecEvent {
    Progress(JobStatus),
    Done(JobOutcome),
}

/// The worker thread: jobs run one after another in the order they came (plan 9.3).
pub struct Executor {
    tx: Sender<Job>,
    pub events: Receiver<ExecEvent>,
    ctl: Arc<Control>,
}

impl Executor {
    pub fn spawn(trash: Arc<dyn TrashBin>, wake: Arc<dyn Fn() + Send + Sync>) -> Executor {
        let (tx, rx) = channel::<Job>();
        let (etx, erx) = channel();
        let ctl = Arc::new(Control::default());
        let c2 = ctl.clone();
        std::thread::Builder::new()
            .name("commander-jobs".into())
            .spawn(move || {
                while let Ok(job) = rx.recv() {
                    c2.cancel.store(false, Ordering::SeqCst);
                    let etx2 = etx.clone();
                    let w2 = wake.clone();
                    let mut progress = |s: &JobStatus| {
                        let _ = etx2.send(ExecEvent::Progress(s.clone()));
                        w2();
                    };
                    let out = run_job(&job, trash.as_ref(), &c2, &mut progress);
                    let _ = etx.send(ExecEvent::Done(out));
                    c2.paused.store(false, Ordering::SeqCst);
                    wake();
                }
            })
            .expect("worker thread");
        Executor { tx, events: erx, ctl }
    }

    pub fn submit(&self, job: Job) {
        let _ = self.tx.send(job);
    }
    pub fn pause(&self) {
        self.ctl.paused.store(true, Ordering::SeqCst);
    }
    pub fn resume(&self) {
        self.ctl.paused.store(false, Ordering::SeqCst);
    }
    pub fn cancel(&self) {
        self.ctl.cancel.store(true, Ordering::SeqCst);
        self.ctl.paused.store(false, Ordering::SeqCst);
    }
}

struct Run<'a> {
    trash: &'a dyn TrashBin,
    ctl: &'a Control,
    progress: &'a mut dyn FnMut(&JobStatus),
    st: JobStatus,
    out: JobOutcome,
    last: Instant,
    started: Instant,
}

const CHUNK: usize = 1 << 20;

/// Characters the target system does not allow in names (plan 9.3); replaced by `_`.
pub fn sanitize(name: &str) -> String {
    if cfg!(windows) {
        let s: String = name.chars().map(|c| if "<>:\"/\\|?*".contains(c) || (c as u32) < 32 { '_' } else { c }).collect();
        let t = s.trim_end_matches([' ', '.']);
        if t.len() == s.len() { s } else { format!("{t}_") }
    } else {
        name.replace('/', "_")
    }
}

fn exists(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok()
}

/// "name (2).ext" next to `p` (plan 9.2).
pub fn unique(p: &Path) -> PathBuf {
    let dir = p.parent().unwrap_or(Path::new(""));
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let is_dir = p.is_dir();
    let (stem, ext) = commander_core::fs::split_ext(&name, is_dir);
    (2..).map(|i| dir.join(format!("{stem} ({i}){ext}"))).find(|c| !exists(c)).expect("free name")
}

#[cfg(unix)]
fn same_device(a: &Path, b: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (std::fs::symlink_metadata(a), std::fs::metadata(b)) {
        (Ok(x), Ok(y)) => x.dev() == y.dev(),
        _ => false,
    }
}

#[cfg(not(unix))]
fn same_device(a: &Path, b: &Path) -> bool {
    a.components().next() == b.components().next()
}

/// Files and bytes below a path (links count as one item, never followed).
fn measure(p: &Path) -> (u64, u64) {
    let Ok(m) = std::fs::symlink_metadata(p) else { return (0, 0) };
    if m.is_dir() {
        let mut items = 1;
        let mut bytes = 0;
        if let Ok(rd) = std::fs::read_dir(p) {
            for e in rd.flatten() {
                let (i, b) = measure(&e.path());
                items += i;
                bytes += b;
            }
        }
        (items, bytes)
    } else {
        (1, m.len())
    }
}

pub fn run_job(job: &Job, trash: &dyn TrashBin, ctl: &Control, progress: &mut dyn FnMut(&JobStatus)) -> JobOutcome {
    let verb = match &job.kind {
        JobKind::Transfer { mv: true, .. } => "run.move",
        JobKind::Transfer { mv: false, .. } => "run.copy",
        JobKind::Trash { .. } => "run.trash",
        JobKind::Undo { .. } => "run.undo",
        JobKind::Sync { .. } => "run.sync",
        JobKind::Perms { .. } => "run.perms",
        JobKind::Owner { .. } => "run.owner",
        JobKind::Pack { .. } => "run.pack",
        JobKind::Unpack { .. } => "run.unpack",
        _ => "run.other",
    };
    let mut r = Run {
        trash,
        ctl,
        progress,
        st: JobStatus { id: job.id, verb: Msg::new(verb), ..Default::default() },
        out: JobOutcome { id: job.id, ..Default::default() },
        last: Instant::now() - Duration::from_secs(1),
        started: Instant::now(),
    };
    match &job.kind {
        JobKind::Transfer { mv, policy, items, dst } => r.transfer(*mv, *policy, items, dst),
        JobKind::Trash { items } => {
            r.st.total_items = items.len() as u64;
            for p in items {
                if r.stopped() {
                    break;
                }
                match r.trash.trash(p) {
                    Ok(t) => {
                        r.out.undo.push(DiskUndo::RestoreTrash(t));
                        r.out.done += 1;
                    }
                    Err(e) => r.fail(p, &e),
                }
                r.st.done_items += 1;
                r.tick(true);
            }
        }
        JobKind::NewFolder { path } => match std::fs::create_dir(path) {
            Ok(()) => {
                r.out.undo.push(DiskUndo::RemoveCreated(path.clone()));
                r.out.done = 1;
            }
            Err(e) => r.out.refused = Some(err_msg(&e)),
        },
        JobKind::Rename { from, to } => {
            if exists(to) && !same_name_ignoring_case(from, to) {
                r.out.refused = Some(Msg::new("hint.name_exists"));
            } else {
                match std::fs::rename(from, to) {
                    Ok(()) => {
                        r.out.undo.push(DiskUndo::RenameBack { now: to.clone(), back: from.clone() });
                        r.out.done = 1;
                    }
                    Err(e) => r.out.refused = Some(err_msg(&e)),
                }
            }
        }
        JobKind::Undo { steps, .. } => r.undo(steps),
        JobKind::Sync { src, dst, plan } => r.sync(src, dst, plan),
        JobKind::Perms { items, spec, recursive } => r.perms(items, *spec, *recursive),
        JobKind::Owner { items, user, group, recursive } => r.owner(items, user.as_deref(), group.as_deref(), *recursive),
        JobKind::Pack { items, base, out, format, compression, trash_originals, offset } => {
            r.pack(items, base, out, *format, *compression, *trash_originals, *offset)
        }
        JobKind::Unpack { archives, out_dir, into, policy, trash_archive, offset, password } => {
            r.unpack(archives, out_dir, *into, *policy, *trash_archive, *offset, password.as_deref())
        }
    }
    r.out
}

/// The items and, with `recursive`, everything below them; parents before children, links
/// not followed.
fn with_contents(items: &[PathBuf], recursive: bool) -> Vec<PathBuf> {
    let mut out = vec![];
    for p in items {
        let mut stack = vec![p.clone()];
        while let Some(x) = stack.pop() {
            let is_dir = std::fs::symlink_metadata(&x).is_ok_and(|m| m.is_dir());
            out.push(x.clone());
            if recursive
                && is_dir
                && let Ok(rd) = std::fs::read_dir(&x)
            {
                stack.extend(rd.flatten().map(|e| e.path()));
            }
        }
    }
    out
}

/// The archive's name without its archive suffix ("Fotky.tar.gz" -> "Fotky").
pub fn archive_stem(p: &Path) -> String {
    let n = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let low = n.to_lowercase();
    for s in [".tar.gz", ".tar.bz2", ".tar.xz", ".tgz", ".tbz2", ".txz", ".zip", ".7z", ".tar", ".gz", ".bz2", ".xz"] {
        if low.ends_with(s) && low.len() > s.len() {
            return n[..n.len() - s.len()].to_string();
        }
    }
    commander_core::fs::split_ext(&n, false).0
}

fn unique_or_same(p: &Path) -> PathBuf {
    if exists(p) { unique(p) } else { p.to_path_buf() }
}

fn parent_made(rel: &str, made: &std::collections::HashSet<String>) -> bool {
    rel.rfind('/').is_some_and(|i| made.contains(&rel[..i]))
}

/// Errors that mean the share went away, not that this file is bad.
fn lost_connection(e: &io::Error) -> bool {
    use io::ErrorKind as K;
    matches!(
        e.kind(),
        K::NotConnected
            | K::TimedOut
            | K::HostUnreachable
            | K::NetworkUnreachable
            | K::NetworkDown
            | K::ConnectionReset
            | K::ConnectionAborted
            | K::BrokenPipe
            | K::StaleNetworkFileHandle
    ) || matches!(e.raw_os_error(), Some(57) | Some(64) | Some(65) | Some(70))
}

/// Files from this size on are flushed to disk before the rename (plan 9.3).
const SYNC_FROM: u64 = 8 << 20;

fn same_name_ignoring_case(a: &Path, b: &Path) -> bool {
    a.parent() == b.parent()
        && a.file_name().map(|x| x.to_string_lossy().to_lowercase()) == b.file_name().map(|x| x.to_string_lossy().to_lowercase())
}

impl Run<'_> {
    fn stopped(&mut self) -> bool {
        while self.ctl.paused.load(Ordering::SeqCst) && !self.ctl.cancel.load(Ordering::SeqCst) {
            if !self.st.paused {
                self.st.paused = true;
                self.tick(true);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        if self.st.paused {
            self.st.paused = false;
            self.tick(true);
        }
        if self.ctl.cancel.load(Ordering::SeqCst) {
            self.out.cancelled = true;
            return true;
        }
        false
    }

    fn tick(&mut self, force: bool) {
        if !force && self.last.elapsed() < Duration::from_millis(100) {
            return;
        }
        self.last = Instant::now();
        let secs = self.started.elapsed().as_secs_f64();
        if self.st.done_bytes > 0 && secs > 1.0 && self.st.total_bytes > self.st.done_bytes {
            let rate = self.st.done_bytes as f64 / secs;
            self.st.secs_left = Some(((self.st.total_bytes - self.st.done_bytes) as f64 / rate) as u64);
        }
        (self.progress)(&self.st);
    }

    fn fail(&mut self, p: &Path, e: &io::Error) {
        self.out.errors.push(ItemError {
            path: p.to_string_lossy().into_owned(),
            msg: err_msg(e),
            detail: format!("{e} ({})", p.display()),
        });
    }

    fn transfer(&mut self, mv: bool, policy: OnConflict, items: &[PathBuf], dst: &Path) {
        // Preflight (plan 9.1): sizes, free space, whether the target can be written.
        for p in items {
            let (i, b) = measure(p);
            self.st.total_items += i;
            self.st.total_bytes += b;
        }
        let all_same = mv && items.iter().all(|p| same_device(p, dst));
        if !all_same
            && let Some(free) = free_space(dst)
            && free < self.st.total_bytes
        {
            let disk = dst.ancestors().last().map(|_| volume_name(dst)).unwrap_or_default();
            self.out.refused = Some(Msg::new("err.space").a("disk", disk).a("missing", format::size(Lang::Cs, self.st.total_bytes - free)));
            return;
        }
        if !dst.is_dir() {
            self.out.refused = Some(Msg::new("err.gone"));
            return;
        }
        self.tick(true);
        for p in items {
            if self.stopped() {
                break;
            }
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let clean = sanitize(&name);
            if clean != name {
                self.out.renamed += 1;
            }
            self.put(p, &dst.join(clean), mv, policy, true);
        }
        self.tick(true);
    }

    /// One item into `dst`, resolving a clash by the policy; folders with the same name merge.
    fn put(&mut self, src: &Path, dst: &Path, mv: bool, policy: OnConflict, record: bool) {
        if self.stopped() {
            return;
        }
        let meta = match std::fs::symlink_metadata(src) {
            Ok(m) => m,
            Err(e) => return self.fail(src, &e),
        };
        let mut dst = dst.to_path_buf();
        if let Ok(dm) = std::fs::symlink_metadata(&dst) {
            if meta.is_dir() && dm.is_dir() {
                let kids: Vec<PathBuf> = match std::fs::read_dir(src) {
                    Ok(rd) => rd.flatten().map(|e| e.path()).collect(),
                    Err(e) => return self.fail(src, &e),
                };
                for k in kids {
                    let n = k.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    let clean = sanitize(&n);
                    if clean != n {
                        self.out.renamed += 1;
                    }
                    self.put(&k, &dst.join(clean), mv, policy, true);
                }
                if mv && std::fs::read_dir(src).map(|mut r| r.next().is_none()).unwrap_or(false) && std::fs::remove_dir(src).is_ok() {
                    self.out.undo.push(DiskUndo::RemovedEmptyDir(src.to_path_buf()));
                }
                return;
            }
            self.out.conflicts += 1;
            match policy {
                OnConflict::Skip => {
                    let (i, b) = measure(src);
                    self.st.done_items += i;
                    self.st.done_bytes += b;
                    self.tick(false);
                    return;
                }
                OnConflict::KeepBoth => dst = unique(&dst),
                OnConflict::Replace => match self.trash.trash(&dst) {
                    Ok(t) => self.out.undo.push(DiskUndo::RestoreTrash(t)),
                    Err(e) => return self.fail(&dst, &e),
                },
            }
        }
        if mv && dst.parent().is_some_and(|p| same_device(src, p)) {
            // Same disk: an instant rename (plan 6.14).
            match std::fs::rename(src, &dst) {
                Ok(()) => {
                    let (i, b) = measure(&dst);
                    self.st.done_items += i;
                    self.st.done_bytes += b;
                    self.out.done += 1;
                    if record {
                        self.out.undo.push(DiskUndo::MoveBack { now: dst.clone(), back: src.to_path_buf() });
                    }
                    self.tick(false);
                    return;
                }
                Err(e) if e.kind() != io::ErrorKind::CrossesDevices => return self.fail(src, &e),
                Err(_) => {}
            }
        }
        let ok = self.copy_tree(src, &dst, &meta);
        if !ok {
            // Nothing half-made stays behind; the source stays where it was.
            if exists(&dst) {
                let _ = if dst.is_dir() { std::fs::remove_dir_all(&dst) } else { std::fs::remove_file(&dst) };
            }
            return;
        }
        if mv {
            // Across disks: copy, check the size, only then remove the source (plan 9.3).
            let (_, a) = measure(src);
            let (_, b) = measure(&dst);
            if a != b {
                self.fail(src, &io::Error::other("size differs after copy"));
                return;
            }
            let rm = if meta.is_dir() { std::fs::remove_dir_all(src) } else { std::fs::remove_file(src) };
            if let Err(e) = rm {
                self.fail(src, &e);
            }
            if record {
                self.out.undo.push(DiskUndo::MoveBack { now: dst.clone(), back: src.to_path_buf() });
            }
        } else if record {
            self.out.undo.push(DiskUndo::RemoveCreated(dst.clone()));
        }
        self.out.done += 1;
    }

    /// Copies a file, folder or link to a free `dst`. Returns false when it did not finish.
    fn copy_tree(&mut self, src: &Path, dst: &Path, meta: &std::fs::Metadata) -> bool {
        if self.stopped() {
            return false;
        }
        if meta.file_type().is_symlink() {
            let r = copy_link(src, dst);
            self.st.done_items += 1;
            if let Err(e) = r {
                self.fail(src, &e);
                return false;
            }
            return true;
        }
        if meta.is_dir() {
            if let Err(e) = std::fs::create_dir(dst) {
                self.fail(dst, &e);
                return false;
            }
            self.st.done_items += 1;
            let kids: Vec<PathBuf> = match std::fs::read_dir(src) {
                Ok(rd) => rd.flatten().map(|e| e.path()).collect(),
                Err(e) => {
                    self.fail(src, &e);
                    return false;
                }
            };
            let mut ok = true;
            for k in kids {
                let Ok(km) = std::fs::symlink_metadata(&k) else { continue };
                let n = k.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let clean = sanitize(&n);
                if clean != n {
                    self.out.renamed += 1;
                }
                // One failed item does not stop the rest (plan 9.3).
                ok &= self.copy_tree(&k, &dst.join(clean), &km);
                if self.out.cancelled {
                    return false;
                }
            }
            let _ = std::fs::set_permissions(dst, meta.permissions());
            let _ = set_mtime(dst, meta);
            return ok;
        }
        self.copy_file(src, dst, meta)
    }

    /// Copies one file; a dropped connection to a share pauses with a sentence and goes on when
    /// it is back (plan 10.3) instead of failing every remaining item.
    fn copy_file(&mut self, src: &Path, dst: &Path, meta: &std::fs::Metadata) -> bool {
        let start_bytes = self.st.done_bytes;
        loop {
            match self.copy_file_once(src, dst, meta) {
                Err(e) if lost_connection(&e) => {
                    self.st.done_bytes = start_bytes;
                    if !self.wait_for_connection(src, dst) {
                        self.st.done_items += 1;
                        self.fail(src, &e);
                        return false;
                    }
                }
                Err(e) => {
                    self.st.done_items += 1;
                    self.tick(false);
                    self.fail(src, &e);
                    return false;
                }
                Ok(done) => {
                    self.st.done_items += 1;
                    self.tick(false);
                    return done;
                }
            }
        }
    }

    /// Waits until source and target folders answer again, or the person cancels.
    fn wait_for_connection(&mut self, src: &Path, dst: &Path) -> bool {
        let verb = std::mem::replace(&mut self.st.verb, Msg::new("run.waiting_connection"));
        self.st.paused = true;
        self.tick(true);
        let back = loop {
            if self.ctl.cancel.load(Ordering::SeqCst) {
                self.out.cancelled = true;
                break false;
            }
            let reachable = |p: &Path| p.parent().is_some_and(|d| std::fs::read_dir(d).is_ok());
            if reachable(src) && reachable(dst) {
                break true;
            }
            std::thread::sleep(Duration::from_secs(2));
        };
        self.st.verb = verb;
        self.st.paused = false;
        self.tick(true);
        back
    }

    fn copy_file_once(&mut self, src: &Path, dst: &Path, meta: &std::fs::Metadata) -> io::Result<bool> {
        let name = dst.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let part = dst.with_file_name(format!(".{name}.part"));
        let r = (|| -> io::Result<bool> {
            // Instant copy where the file system can do it (plan 9.3, `reflink-copy`).
            if reflink_copy::reflink(src, &part).is_ok() {
                self.st.done_bytes += meta.len();
            } else {
                let mut i = std::fs::File::open(src)?;
                let mut o = std::fs::File::create(&part)?;
                let mut buf = vec![0u8; CHUNK];
                loop {
                    if self.stopped() {
                        return Ok(false);
                    }
                    let n = i.read(&mut buf)?;
                    if n == 0 {
                        break;
                    }
                    o.write_all(&buf[..n])?;
                    self.st.done_bytes += n as u64;
                    self.tick(false);
                }
                // Flushing every small file to the platter made 10 000 small files take minutes on a
                // spinning disk; large files are flushed so a crash never leaves a short one.
                if meta.len() >= SYNC_FROM {
                    o.sync_all()?;
                }
            }
            let _ = std::fs::set_permissions(&part, meta.permissions());
            set_mtime(&part, meta)?;
            std::fs::rename(&part, dst)?;
            Ok(true)
        })();
        if !matches!(r, Ok(true)) {
            let _ = std::fs::remove_file(&part);
        }
        r
    }

    fn undo(&mut self, steps: &[DiskUndo]) {
        self.st.total_items = steps.len() as u64;
        for s in steps.iter().rev() {
            let r = match s {
                // What the operation made goes to the trash, never away for good.
                DiskUndo::RemoveCreated(p) => self.trash.trash(p).map(|_| ()),
                DiskUndo::RestoreTrash(t) => self.trash.restore(t),
                DiskUndo::MoveBack { now, back } => self.move_back(now, back),
                DiskUndo::RenameBack { now, back } => std::fs::rename(now, back),
                DiskUndo::RemovedEmptyDir(p) => std::fs::create_dir(p),
                DiskUndo::ModeBack { path, mode } => attrs::set_mode(path, *mode),
                #[cfg(unix)]
                DiskUndo::OwnerBack { path, uid, gid } => attrs::chown(path, Some(*uid), Some(*gid)),
                #[cfg(not(unix))]
                DiskUndo::OwnerBack { .. } => Err(io::Error::from(io::ErrorKind::Unsupported)),
            };
            match r {
                Ok(()) => self.out.done += 1,
                Err(e) => {
                    let p = match s {
                        DiskUndo::RemoveCreated(p) | DiskUndo::RemovedEmptyDir(p) => p.clone(),
                        DiskUndo::RestoreTrash(t) => t.original.clone(),
                        DiskUndo::MoveBack { now, .. } | DiskUndo::RenameBack { now, .. } => now.clone(),
                        DiskUndo::ModeBack { path, .. } | DiskUndo::OwnerBack { path, .. } => path.clone(),
                    };
                    self.fail(&p, &e);
                }
            }
            self.st.done_items += 1;
            self.tick(false);
        }
    }

    /// Srovnat (plan 6.15): runs the plan shown in the preview. Whatever changed in the meantime
    /// is skipped and reported, never overwritten.
    fn sync(&mut self, src: &Path, dst: &Path, plan: &SyncPlan) {
        self.st.total_items = plan.steps.len() as u64;
        self.st.total_bytes = plan.total_bytes();
        let mut made = std::collections::HashSet::new();
        for step in &plan.steps {
            if self.stopped() {
                break;
            }
            match step {
                SyncStep::MakeDir { rel } => {
                    let to = dst.join(rel);
                    match std::fs::create_dir(&to) {
                        Ok(()) => {
                            if !parent_made(rel, &made) {
                                self.out.undo.push(DiskUndo::RemoveCreated(to));
                            }
                            made.insert(rel.clone());
                            self.out.done += 1;
                        }
                        Err(e) => self.fail(&to, &e),
                    }
                    self.st.done_items += 1;
                }
                SyncStep::Copy { rel, .. } => {
                    let (from, to) = (src.join(rel), dst.join(rel));
                    if exists(&to) {
                        self.fail(&to, &io::Error::new(io::ErrorKind::AlreadyExists, "appeared after the preview"));
                        self.st.done_items += 1;
                        continue;
                    }
                    let meta = match std::fs::symlink_metadata(&from) {
                        Ok(m) => m,
                        Err(e) => {
                            self.fail(&from, &e);
                            self.st.done_items += 1;
                            continue;
                        }
                    };
                    if self.copy_file(&from, &to, &meta) {
                        if !parent_made(rel, &made) {
                            self.out.undo.push(DiskUndo::RemoveCreated(to));
                        }
                        self.out.done += 1;
                    }
                }
                SyncStep::Update { rel, .. } => {
                    let (from, to) = (src.join(rel), dst.join(rel));
                    let meta = match std::fs::symlink_metadata(&from) {
                        Ok(m) => m,
                        Err(e) => {
                            self.fail(&from, &e);
                            self.st.done_items += 1;
                            continue;
                        }
                    };
                    // The older version goes to the trash before it is replaced.
                    let ticket = match self.trash.trash(&to) {
                        Ok(t) => t,
                        Err(e) => {
                            self.fail(&to, &e);
                            self.st.done_items += 1;
                            continue;
                        }
                    };
                    if self.copy_file(&from, &to, &meta) {
                        self.out.undo.push(DiskUndo::RestoreTrash(ticket));
                        self.out.undo.push(DiskUndo::RemoveCreated(to));
                        self.out.done += 1;
                    } else if self.trash.restore(&ticket).is_err() {
                        self.out.undo.push(DiskUndo::RestoreTrash(ticket));
                    }
                }
                SyncStep::Delete { rel, .. } => {
                    let to = dst.join(rel);
                    match self.trash.trash(&to) {
                        Ok(t) => {
                            self.out.undo.push(DiskUndo::RestoreTrash(t));
                            self.out.done += 1;
                        }
                        Err(e) => self.fail(&to, &e),
                    }
                    self.st.done_items += 1;
                }
            }
            self.tick(false);
        }
    }

    fn perms(&mut self, items: &[PathBuf], spec: PermSpec, recursive: bool) {
        let todo = with_contents(items, recursive);
        self.st.total_items = todo.len() as u64;
        // Children first: a folder that loses its x bit would lock them away.
        for p in todo.iter().rev() {
            if self.stopped() {
                break;
            }
            let is_dir = std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir());
            match attrs::mode(p) {
                Ok(old) => {
                    let new = spec.apply(old, is_dir);
                    if new != old {
                        match attrs::set_mode(p, new) {
                            Ok(()) => {
                                self.out.undo.push(DiskUndo::ModeBack { path: p.clone(), mode: old });
                                self.out.done += 1;
                            }
                            Err(e) => self.fail(p, &e),
                        }
                    }
                }
                Err(e) => self.fail(p, &e),
            }
            self.st.done_items += 1;
            self.tick(false);
        }
    }

    #[cfg(unix)]
    fn owner(&mut self, items: &[PathBuf], user: Option<&str>, group: Option<&str>, recursive: bool) {
        let uid = match user.map(attrs::user_id) {
            Some(None) => return self.out.refused = Some(Msg::new("hint.owner_unknown")),
            x => x.flatten(),
        };
        let gid = match group.map(attrs::group_id) {
            Some(None) => return self.out.refused = Some(Msg::new("hint.owner_unknown")),
            x => x.flatten(),
        };
        let todo = with_contents(items, recursive);
        self.st.total_items = todo.len() as u64;
        for p in &todo {
            if self.stopped() {
                break;
            }
            match attrs::owner_ids(p) {
                Ok((ou, og)) => {
                    let u = uid.filter(|u| *u != ou);
                    let g = gid.filter(|g| *g != og);
                    if u.is_some() || g.is_some() {
                        match attrs::chown(p, u, g) {
                            Ok(()) => {
                                self.out.undo.push(DiskUndo::OwnerBack { path: p.clone(), uid: ou, gid: og });
                                self.out.done += 1;
                            }
                            Err(e) if e.kind() == io::ErrorKind::PermissionDenied => self.out.errors.push(ItemError {
                                path: p.to_string_lossy().into_owned(),
                                msg: Msg::new("hint.owner_admin"),
                                detail: format!("{e} ({})", p.display()),
                            }),
                            Err(e) => self.fail(p, &e),
                        }
                    }
                }
                Err(e) => self.fail(p, &e),
            }
            self.st.done_items += 1;
            self.tick(false);
        }
    }

    #[cfg(not(unix))]
    fn owner(&mut self, _items: &[PathBuf], _user: Option<&str>, _group: Option<&str>, _recursive: bool) {
        self.out.refused = Some(Msg::new("hint.later"));
    }

    fn stop_to_outcome(&mut self, stop: archive::Stop, what: &Path) {
        match stop {
            archive::Stop::Cancelled => self.out.cancelled = true,
            archive::Stop::Refused(m) => {
                self.out.errors.push(ItemError { path: what.to_string_lossy().into_owned(), msg: m, detail: what.display().to_string() })
            }
            archive::Stop::Io(e) => self.fail(what, &e),
        }
    }

    /// Zabal (plan 6.11): into `.<name>.part`, renamed when complete; cancel leaves nothing.
    #[allow(clippy::too_many_arguments)]
    fn pack(
        &mut self,
        items: &[PathBuf],
        base: &Path,
        out: &Path,
        format: ArchiveFormat,
        comp: Compression,
        trash_originals: bool,
        offset: i64,
    ) {
        for p in items {
            let (i, b) = measure(p);
            self.st.total_items += i;
            self.st.total_bytes += b;
        }
        let dir = out.parent().unwrap_or(Path::new("")).to_path_buf();
        if let Some(free) = free_space(&dir)
            && free < self.st.total_bytes / 2
        {
            let missing = format::size(Lang::Cs, self.st.total_bytes / 2 - free);
            self.out.refused = Some(Msg::new("err.space").a("disk", volume_name(&dir)).a("missing", missing));
            return;
        }
        let target = if exists(out) { unique(out) } else { out.to_path_buf() };
        let name = target.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let part = target.with_file_name(format!(".{name}.part"));
        let list: Vec<archive::PackItem> = items
            .iter()
            .map(|p| {
                let rel = p.strip_prefix(base).ok().filter(|r| !r.as_os_str().is_empty()).map(|r| r.to_path_buf());
                let rel = rel.unwrap_or_else(|| PathBuf::from(p.file_name().unwrap_or_default()));
                let name = rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/");
                archive::PackItem { path: p.clone(), name }
            })
            .collect();
        let res = {
            let mut tick = |n: u64| {
                self.st.done_bytes += n;
                self.tick(false);
                !self.stopped()
            };
            archive::pack(&list, &part, format, comp, offset, &mut tick)
        };
        let rep = match res {
            Ok(rep) => rep,
            Err(e) => {
                let _ = std::fs::remove_file(&part);
                return self.stop_to_outcome(e, out);
            }
        };
        if let Err(e) = std::fs::rename(&part, &target) {
            let _ = std::fs::remove_file(&part);
            self.out.refused = Some(err_msg(&e));
            return;
        }
        for l in rep.skipped_links {
            self.out.errors.push(ItemError {
                path: l.to_string_lossy().into_owned(),
                msg: Msg::new("skip.link_zip"),
                detail: l.display().to_string(),
            });
        }
        self.out.undo.push(DiskUndo::RemoveCreated(target.clone()));
        self.out.created.push(target);
        self.out.done = items.len() as u64;
        if trash_originals {
            for p in items {
                match self.trash.trash(p) {
                    Ok(t) => self.out.undo.push(DiskUndo::RestoreTrash(t)),
                    Err(e) => self.fail(p, &e),
                }
            }
        }
        self.st.done_items = self.st.total_items;
        self.tick(true);
    }

    /// Rozbal (plan 6.12): each archive into a private staging folder first, then into place.
    #[allow(clippy::too_many_arguments)]
    fn unpack(
        &mut self,
        archives: &[PathBuf],
        out_dir: &Path,
        into: UnpackInto,
        policy: OnConflict,
        trash_archive: bool,
        offset: i64,
        password: Option<&str>,
    ) {
        self.st.total_items = archives.len() as u64;
        for a in archives {
            if self.stopped() {
                break;
            }
            let kind = match archive::detect(a) {
                Ok(k) => k,
                Err(e) => {
                    self.fail(a, &e);
                    continue;
                }
            };
            let stem = archive_stem(a);
            let staging = unique_or_same(&out_dir.join(format!(".{stem}.unpack.part")));
            let free = free_space(out_dir);
            let res = {
                let mut tick = |n: u64| {
                    self.st.done_bytes += n;
                    self.tick(false);
                    !self.stopped()
                };
                archive::unpack_with(a, kind, &staging, offset, free, password, &mut tick)
            };
            let (skipped, renamed) = match res {
                Ok(x) => x,
                Err(e) => {
                    let _ = std::fs::remove_dir_all(&staging);
                    self.stop_to_outcome(e, a);
                    if self.out.cancelled {
                        break;
                    }
                    continue;
                }
            };
            for s in skipped {
                self.out.errors.push(ItemError { path: s.name.clone(), msg: s.msg, detail: format!("{} ({})", s.name, a.display()) });
            }
            self.out.renamed += renamed;
            let kids: Vec<PathBuf> = std::fs::read_dir(&staging).map(|rd| rd.flatten().map(|e| e.path()).collect()).unwrap_or_default();
            match into {
                UnpackInto::OwnFolderHere | UnpackInto::OwnFolderOtherPanel => {
                    let target = unique_or_same(&out_dir.join(sanitize(&stem)));
                    // A single top-level folder becomes the own folder: no double nesting.
                    let r = match kids.as_slice() {
                        [one] if one.is_dir() => std::fs::rename(one, &target).and_then(|_| std::fs::remove_dir(&staging)),
                        _ => std::fs::rename(&staging, &target),
                    };
                    match r {
                        Ok(()) => {
                            self.out.undo.push(DiskUndo::RemoveCreated(target.clone()));
                            self.out.created.push(target);
                        }
                        Err(e) => self.fail(&target, &e),
                    }
                }
                UnpackInto::DirectlyHere => {
                    for k in kids {
                        let name = k.file_name().unwrap_or_default().to_os_string();
                        let mut dest = out_dir.join(&name);
                        if exists(&dest) {
                            self.out.conflicts += 1;
                            match policy {
                                OnConflict::KeepBoth => dest = unique(&dest),
                                OnConflict::Skip => continue,
                                OnConflict::Replace => match self.trash.trash(&dest) {
                                    Ok(t) => self.out.undo.push(DiskUndo::RestoreTrash(t)),
                                    Err(e) => {
                                        self.fail(&dest, &e);
                                        continue;
                                    }
                                },
                            }
                        }
                        match std::fs::rename(&k, &dest) {
                            Ok(()) => {
                                self.out.undo.push(DiskUndo::RemoveCreated(dest.clone()));
                                self.out.created.push(dest);
                            }
                            Err(e) => self.fail(&k, &e),
                        }
                    }
                }
            }
            // Only what was skipped is left in the staging folder: it never was the user's.
            let _ = std::fs::remove_dir_all(&staging);
            if trash_archive {
                match self.trash.trash(a) {
                    Ok(t) => self.out.undo.push(DiskUndo::RestoreTrash(t)),
                    Err(e) => self.fail(a, &e),
                }
            }
            self.out.done += 1;
            self.st.done_items += 1;
            self.tick(true);
        }
    }

    fn move_back(&mut self, now: &Path, back: &Path) -> io::Result<()> {
        match std::fs::rename(now, back) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::CrossesDevices => {
                let meta = std::fs::symlink_metadata(now)?;
                if !self.copy_tree(now, back, &meta) {
                    return Err(io::Error::other("copy back failed"));
                }
                if meta.is_dir() { std::fs::remove_dir_all(now) } else { std::fs::remove_file(now) }
            }
            Err(e) => Err(e),
        }
    }
}

#[cfg(unix)]
fn copy_link(src: &Path, dst: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(std::fs::read_link(src)?, dst)
}

#[cfg(not(unix))]
fn copy_link(_src: &Path, _dst: &Path) -> io::Result<()> {
    // Links are skipped where the target cannot make them (plan 9.3).
    Err(io::Error::new(io::ErrorKind::Unsupported, "links are not copied here"))
}

fn volume_name(p: &Path) -> String {
    crate::disk::drives()
        .into_iter()
        .filter(|d| p.starts_with(&d.path))
        .max_by_key(|d| d.path.components().count())
        .map(|d| d.name)
        .unwrap_or_else(|| render(Lang::Cs, &Msg::new("place.home")))
}

/// Keeps the time of change (plan 9.3).
fn set_mtime(p: &Path, meta: &std::fs::Metadata) -> io::Result<()> {
    let t = meta.modified()?;
    std::fs::set_times(p, std::fs::FileTimes::new().set_modified(t))
}

#[cfg(test)]
mod outage_tests {
    use super::lost_connection;
    use std::io;

    #[test]
    fn a_dropped_share_is_told_apart_from_a_bad_file() {
        assert!(lost_connection(&io::Error::from(io::ErrorKind::TimedOut)));
        assert!(lost_connection(&io::Error::from(io::ErrorKind::NotConnected)));
        assert!(!lost_connection(&io::Error::from(io::ErrorKind::PermissionDenied)));
        assert!(!lost_connection(&io::Error::from(io::ErrorKind::NotFound)));
    }
}
