//! Work on a real disk (plan 9, 12.2): the model describes a job, the host runs it on a worker
//! thread and reports progress and the outcome back as intents. Pure data, builds for wasm.

use crate::settings::{ArchiveFormat, Compression, OnConflict, PermSpec, SyncSettings, UnpackInto};
use crate::sync::SyncPlan;
use crate::text::Msg;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub type JobId = u64;

/// What the model asks the host to do.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Action {
    /// Read a folder; `recursive` reads everything below it too (flat view).
    List {
        path: PathBuf,
        recursive: bool,
    },
    /// Compute the Srovnat preview off the UI thread; the answer comes back as `Intent::SyncPlanned`.
    PlanSync {
        src: PathBuf,
        dst: PathBuf,
        items: Vec<String>,
        settings: SyncSettings,
    },
    /// Hand a file to the system's default application (plan 8.1).
    OpenSystem(PathBuf),
    /// Ask the system to mount a share (`smb://server/share`); it asks for the password itself.
    MountShare(String),
    Run(Job),
    Pause,
    Resume,
    Cancel,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum JobKind {
    /// Copy or move items into `dst` (plan 6.14, 9.1–9.3). Conflicts are resolved by the worker.
    Transfer {
        mv: bool,
        policy: OnConflict,
        items: Vec<PathBuf>,
        dst: PathBuf,
    },
    Trash {
        items: Vec<PathBuf>,
    },
    NewFolder {
        path: PathBuf,
    },
    Rename {
        from: PathBuf,
        to: PathBuf,
    },
    /// Run a Srovnat plan computed before (plan 6.15).
    Sync {
        src: PathBuf,
        dst: PathBuf,
        plan: SyncPlan,
    },
    /// chmod (plan 6.16); on Windows only the read-only flag follows the owner's write bit.
    Perms {
        items: Vec<PathBuf>,
        spec: PermSpec,
        recursive: bool,
    },
    /// chown to a user and/or group by name (plan 6.16).
    Owner {
        items: Vec<PathBuf>,
        user: Option<String>,
        group: Option<String>,
        recursive: bool,
    },
    /// Zabal (plan 6.11): `items` with names relative to `base`, written to `out` (a free name
    /// is found again if it got taken meanwhile). `offset` is the computer's UTC offset for ZIP.
    Pack {
        items: Vec<PathBuf>,
        base: PathBuf,
        out: PathBuf,
        format: ArchiveFormat,
        compression: Compression,
        trash_originals: bool,
        offset: i64,
    },
    /// Rozbal (plan 6.12): each archive on its own into `out_dir`.
    Unpack {
        archives: Vec<PathBuf>,
        out_dir: PathBuf,
        into: UnpackInto,
        policy: OnConflict,
        trash_archive: bool,
        offset: i64,
        /// Typed by the person for an encrypted archive; never stored (plan 6.12).
        #[serde(skip)]
        password: Option<String>,
    },
    /// Undo of a journal entry: the steps run in reverse order.
    Undo {
        entry: usize,
        steps: Vec<DiskUndo>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Job {
    pub id: JobId,
    pub kind: JobKind,
    /// Sentence for the queue and the journal when it is done ("Hotovo: zkopírováno 12 souborů").
    pub label: Msg,
    /// Folders to read again afterwards.
    pub refresh: Vec<PathBuf>,
}

/// Trash receipt: enough to put the item back (plan 10.2: macOS needs the resulting path).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrashTicket {
    pub original: PathBuf,
    /// Where the item ended up, when the system says so (macOS, the test trash).
    pub trashed: Option<PathBuf>,
    /// Unix seconds when it was trashed (finding it again in a freedesktop or Windows trash).
    pub deleted_at: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum DiskUndo {
    /// Undo puts what the operation created into the trash (never deletes for good).
    RemoveCreated(PathBuf),
    RestoreTrash(TrashTicket),
    /// The item is now at `now`; undo moves it back to `back`.
    MoveBack {
        now: PathBuf,
        back: PathBuf,
    },
    RenameBack {
        now: PathBuf,
        back: PathBuf,
    },
    /// A folder emptied by a merging move was removed; undo creates it again.
    RemovedEmptyDir(PathBuf),
    /// Permission bits before a change.
    ModeBack {
        path: PathBuf,
        mode: u32,
    },
    /// Owner and group ids before a change.
    OwnerBack {
        path: PathBuf,
        uid: u32,
        gid: u32,
    },
}

impl DiskUndo {
    /// Folders an undo step touches (to read them again afterwards).
    pub fn dirs(&self) -> Vec<PathBuf> {
        let parent = |p: &PathBuf| p.parent().map(|x| x.to_path_buf());
        match self {
            DiskUndo::RemoveCreated(p) | DiskUndo::RemovedEmptyDir(p) => parent(p).into_iter().collect(),
            DiskUndo::RestoreTrash(t) => parent(&t.original).into_iter().collect(),
            DiskUndo::MoveBack { now, back } | DiskUndo::RenameBack { now, back } => parent(now).into_iter().chain(parent(back)).collect(),
            DiskUndo::ModeBack { path, .. } | DiskUndo::OwnerBack { path, .. } => parent(path).into_iter().collect(),
        }
    }
}

/// Progress of the running job (plan 9.4: count, size, time left).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct JobStatus {
    pub id: JobId,
    /// "Kopíruji", "Přesouvám", "Dávám do koše", "Vracím"
    pub verb: Msg,
    pub done_items: u64,
    pub total_items: u64,
    pub done_bytes: u64,
    pub total_bytes: u64,
    pub secs_left: Option<u64>,
    pub paused: bool,
}

/// A failed item with a human sentence and the technical detail (plan 9.5).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ItemError {
    pub path: String,
    pub msg: Msg,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct JobOutcome {
    pub id: JobId,
    pub undo: Vec<DiskUndo>,
    pub errors: Vec<ItemError>,
    pub done: u64,
    pub conflicts: u64,
    pub cancelled: bool,
    /// The whole job was refused before anything was written (no space, read-only target).
    pub refused: Option<Msg>,
    /// Names the target system does not allow were changed (plan 9.3).
    pub renamed: u64,
    /// New items the panel marks afterwards (a new archive, unpacked items; plan 6.11, 6.12).
    pub created: Vec<PathBuf>,
}

/// Does an undo still make sense? Replays the steps in reverse order against the disk plus a
/// record of what earlier steps would create or remove (plan 9.4: "dokud platí předpoklady").
#[cfg(not(target_arch = "wasm32"))]
pub fn undo_steps_valid(steps: &[DiskUndo]) -> bool {
    use std::collections::HashSet;
    let mut made: HashSet<PathBuf> = HashSet::new();
    let mut gone: HashSet<PathBuf> = HashSet::new();
    let exists = |p: &PathBuf, made: &HashSet<PathBuf>, gone: &HashSet<PathBuf>| {
        made.contains(p) || (!gone.contains(p) && std::fs::symlink_metadata(p).is_ok())
    };
    for s in steps.iter().rev() {
        let parent_ok = |p: &PathBuf, made: &HashSet<PathBuf>, gone: &HashSet<PathBuf>| {
            p.parent().is_some_and(|x| made.contains(x) || (!gone.contains(x) && x.is_dir()))
        };
        match s {
            DiskUndo::RemoveCreated(p) => {
                if !exists(p, &made, &gone) {
                    return false;
                }
                made.remove(p);
                gone.insert(p.clone());
            }
            DiskUndo::RestoreTrash(t) => {
                if exists(&t.original, &made, &gone) || !parent_ok(&t.original, &made, &gone) {
                    return false;
                }
                gone.remove(&t.original);
                made.insert(t.original.clone());
            }
            DiskUndo::MoveBack { now, back } | DiskUndo::RenameBack { now, back } => {
                if !exists(now, &made, &gone) || exists(back, &made, &gone) || !parent_ok(back, &made, &gone) {
                    return false;
                }
                made.remove(now);
                gone.insert(now.clone());
                gone.remove(back);
                made.insert(back.clone());
            }
            DiskUndo::RemovedEmptyDir(p) => {
                if exists(p, &made, &gone) || !parent_ok(p, &made, &gone) {
                    return false;
                }
                gone.remove(p);
                made.insert(p.clone());
            }
            DiskUndo::ModeBack { path, .. } | DiskUndo::OwnerBack { path, .. } => {
                if !exists(path, &made, &gone) {
                    return false;
                }
            }
        }
    }
    true
}

#[cfg(target_arch = "wasm32")]
pub fn undo_steps_valid(_steps: &[DiskUndo]) -> bool {
    false
}
