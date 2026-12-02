//! F2 on a real disk, only inside temporary folders (plan 13): the model plans, the worker runs,
//! and any sequence of operations followed by Undo restores the tree.

use commander_core::fs::NodeId;
use commander_core::grammar::Intent;
use commander_core::job::Action;
use commander_core::model::{Model, PanelId, Sheet};
use commander_core::settings::{FolderName, OnConflict, TransferSettings};
use commander_core::text::Lang;
use commander_platform::disk::{list_dir, list_err_msg, list_tree};
use commander_platform::exec::{Control, run_job};
use commander_platform::trash::FolderTrash;
use proptest::prelude::*;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const L: PanelId = PanelId::Left;
const R: PanelId = PanelId::Right;

struct W {
    _tmp: tempfile::TempDir,
    home: PathBuf,
    trash: FolderTrash,
    m: Model,
}

fn write(p: &Path, s: &str) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, s).unwrap();
}

fn world() -> W {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let trash = FolderTrash { dir: tmp.path().join("trash") };
    write(&home.join("A/f1.txt"), "jedna");
    write(&home.join("A/f2.txt"), "dva");
    write(&home.join("A/Sub/x.txt"), "x");
    write(&home.join("A/.skryty"), "s");
    write(&home.join("B/f1.txt"), "jina jedna");
    write(&home.join("B/Sub/y.txt"), "y");
    let m = Model::new_local(&home, &[], None, commander_core::sample::clock(), Lang::Cs);
    let mut w = W { _tmp: tmp, home, trash, m };
    pump(&mut w);
    let a = w.m.fs.intern_path(&w.home.join("A")).unwrap();
    let b = w.m.fs.intern_path(&w.home.join("B")).unwrap();
    w.m.apply(Intent::EnterDir { panel: L, node: a });
    w.m.apply(Intent::EnterDir { panel: R, node: b });
    pump(&mut w);
    w
}

/// Does what the app does every frame: listings, jobs, results.
fn pump(w: &mut W) {
    let ctl = Control::default();
    for _ in 0..50 {
        let acts = w.m.take_actions();
        if acts.is_empty() {
            return;
        }
        for a in acts {
            match a {
                Action::List { path, recursive: false } => {
                    let r = list_dir(&path).map_err(|e| list_err_msg(&e));
                    w.m.apply(Intent::Listed { path, entries: r });
                }
                Action::List { path, recursive: true } => {
                    for (p, r) in list_tree(&path, 200_000) {
                        w.m.apply(Intent::Listed { path: p, entries: r.map_err(|e| list_err_msg(&e)) });
                    }
                }
                Action::Run(job) => {
                    let out = run_job(&job, &w.trash, &ctl, &mut |_| {});
                    w.m.apply(Intent::JobDone(out));
                }
                _ => {}
            }
        }
    }
    panic!("actions never settle");
}

/// Names, kinds, sizes, contents and times below `root` (the trash folder is outside).
fn snapshot(root: &Path) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    fn walk(base: &Path, p: &Path, out: &mut BTreeMap<String, String>) {
        for e in std::fs::read_dir(p).unwrap().flatten() {
            let path = e.path();
            let rel = path.strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/");
            let m = std::fs::symlink_metadata(&path).unwrap();
            if m.is_dir() {
                out.insert(rel, "dir".into());
                walk(base, &path, out);
            } else {
                let t = m.modified().unwrap().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
                out.insert(rel, format!("{}|{}", std::fs::read_to_string(&path).unwrap_or_default(), t));
            }
        }
    }
    walk(root, root, &mut out);
    out
}

fn node(w: &mut W, rel: &str) -> NodeId {
    w.m.fs.intern_path(&w.home.join(rel)).unwrap()
}

fn mark(w: &mut W, p: PanelId, rels: &[&str]) {
    let nodes: Vec<NodeId> = rels.iter().map(|r| node(w, r)).collect();
    w.m.apply(Intent::SetMarks { panel: p, nodes, value: true });
}

#[test]
fn listing_mirrors_the_folder_and_hides_dotfiles() {
    let w = world();
    let names: Vec<String> = w.m.rows(L).iter().map(|r| w.m.fs.node(r.node).name.clone()).collect();
    assert_eq!(names, vec!["Sub", "f1.txt", "f2.txt"]);
}

#[test]
fn copy_with_conflict_keeps_both_and_undo_removes_copies() {
    let mut w = world();
    let before = snapshot(&w.home);
    mark(&mut w, L, &["A/f1.txt", "A/Sub"]);
    let dst = node(&mut w, "B");
    w.m.apply(Intent::Transfer { mv: false, settings: TransferSettings::default(), src: L, items: w.m.marked(L), dst, from_basket: None });
    pump(&mut w);
    assert_eq!(std::fs::read_to_string(w.home.join("B/f1 (2).txt")).unwrap(), "jedna");
    assert_eq!(std::fs::read_to_string(w.home.join("B/f1.txt")).unwrap(), "jina jedna");
    assert!(w.home.join("B/Sub/x.txt").exists() && w.home.join("B/Sub/y.txt").exists(), "folders merge");
    assert!(w.m.rows(R).iter().any(|r| w.m.fs.node(r.node).name == "f1 (2).txt"), "the panel refreshed");
    assert!(w.m.can_undo().is_some());
    w.m.apply(Intent::Undo);
    pump(&mut w);
    assert_eq!(before, snapshot(&w.home));
}

#[test]
fn copy_keeps_modification_time_and_leaves_no_part_files() {
    let mut w = world();
    let t = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_600_000_000);
    std::fs::File::options().write(true).open(w.home.join("A/f2.txt")).unwrap().set_modified(t).unwrap();
    mark(&mut w, L, &["A/f2.txt"]);
    let dst = node(&mut w, "B");
    w.m.apply(Intent::Transfer { mv: false, settings: TransferSettings::default(), src: L, items: w.m.marked(L), dst, from_basket: None });
    pump(&mut w);
    let m = std::fs::metadata(w.home.join("B/f2.txt")).unwrap();
    assert_eq!(m.modified().unwrap(), t);
    assert!(!std::fs::read_dir(w.home.join("B")).unwrap().flatten().any(|e| e.file_name().to_string_lossy().ends_with(".part")));
}

#[test]
fn replace_puts_the_old_file_in_the_trash_and_undo_restores_it() {
    let mut w = world();
    let before = snapshot(&w.home);
    mark(&mut w, L, &["A/f1.txt"]);
    let dst = node(&mut w, "B");
    w.m.apply(Intent::Transfer {
        mv: true,
        settings: TransferSettings { on_conflict: OnConflict::Replace },
        src: L,
        items: w.m.marked(L),
        dst,
        from_basket: None,
    });
    pump(&mut w);
    assert_eq!(std::fs::read_to_string(w.home.join("B/f1.txt")).unwrap(), "jedna");
    assert!(!w.home.join("A/f1.txt").exists());
    w.m.apply(Intent::Undo);
    pump(&mut w);
    assert_eq!(before, snapshot(&w.home));
}

#[test]
fn trash_and_undo() {
    let mut w = world();
    let before = snapshot(&w.home);
    mark(&mut w, L, &["A/f1.txt", "A/f2.txt"]);
    w.m.apply(Intent::Trash { panel: L, items: w.m.marked(L) });
    pump(&mut w);
    assert!(!w.home.join("A/f1.txt").exists());
    assert_eq!(w.m.tr(w.m.notice.as_ref().unwrap()), "Do koše: 2 soubory");
    w.m.apply(Intent::Undo);
    pump(&mut w);
    assert_eq!(before, snapshot(&w.home));
}

#[test]
fn trash_with_a_folder_asks_first() {
    let mut w = world();
    mark(&mut w, L, &["A/Sub"]);
    w.m.apply(Intent::Trash { panel: L, items: w.m.marked(L) });
    assert!(matches!(w.m.sheet, Some(Sheet::TrashConfirm { .. })));
    pump(&mut w);
    assert!(w.home.join("A/Sub").exists());
    w.m.apply(Intent::ConfirmSheet);
    pump(&mut w);
    assert!(!w.home.join("A/Sub").exists());
}

#[test]
fn new_folder_asks_for_a_name_and_one_undo_removes_it() {
    let mut w = world();
    let before = snapshot(&w.home);
    let a = node(&mut w, "A");
    w.m.apply(Intent::NewFolder { panel: L, dir: a, name: FolderName::Ask });
    pump(&mut w);
    assert!(w.home.join("A/Nová složka").is_dir());
    assert!(w.m.editing.is_some(), "typing the name starts on the new row");
    w.m.apply(Intent::SetEditText { text: "Nákupy".into() });
    w.m.apply(Intent::CommitEdit);
    pump(&mut w);
    assert!(w.home.join("A/Nákupy").is_dir());
    assert_eq!(w.m.journal.len(), 1);
    w.m.apply(Intent::Undo);
    pump(&mut w);
    assert_eq!(before, snapshot(&w.home));
}

#[test]
fn rename_and_undo() {
    let mut w = world();
    let before = snapshot(&w.home);
    let f = node(&mut w, "A/f2.txt");
    w.m.apply(Intent::Rename { panel: L, node: f });
    w.m.apply(Intent::SetEditText { text: "dve.txt".into() });
    w.m.apply(Intent::CommitEdit);
    pump(&mut w);
    assert!(w.home.join("A/dve.txt").exists());
    w.m.apply(Intent::Undo);
    pump(&mut w);
    assert_eq!(before, snapshot(&w.home));
}

#[test]
fn undo_is_grey_when_someone_changed_the_files() {
    let mut w = world();
    mark(&mut w, L, &["A/f2.txt"]);
    let dst = node(&mut w, "B");
    w.m.apply(Intent::Transfer { mv: false, settings: TransferSettings::default(), src: L, items: w.m.marked(L), dst, from_basket: None });
    pump(&mut w);
    std::fs::remove_file(w.home.join("B/f2.txt")).unwrap();
    assert!(w.m.can_undo().is_none());
}

#[test]
fn sandbox_refuses_writing_outside() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    write(&home.join("Venku/a.txt"), "a");
    std::fs::create_dir_all(home.join("CommanderTest")).unwrap();
    let mut m = Model::new_local(&home, &[], Some(&home.join("CommanderTest")), commander_core::sample::clock(), Lang::Cs);
    let out = m.fs.intern_path(&home.join("Venku")).unwrap();
    let inside = m.fs.intern_path(&home.join("CommanderTest")).unwrap();
    assert!(!m.fs.writable(out));
    assert!(m.fs.writable(inside));
    assert_eq!(m.folder(L).unwrap().dir, inside, "panels start in the sandbox");
    let _ = m.take_actions();
}

#[test]
fn cancel_leaves_no_part_file() {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("big.bin");
    std::fs::write(&src, vec![7u8; 8 << 20]).unwrap();
    let dst = tmp.path().join("out");
    std::fs::create_dir(&dst).unwrap();
    let ctl = Control::default();
    ctl.cancel.store(true, std::sync::atomic::Ordering::SeqCst);
    let job = commander_core::job::Job {
        id: 1,
        kind: commander_core::job::JobKind::Transfer { mv: false, policy: OnConflict::KeepBoth, items: vec![src], dst: dst.clone() },
        label: commander_core::text::Msg::new("notice.copied"),
        refresh: vec![],
    };
    let out = run_job(&job, &FolderTrash { dir: tmp.path().join("t") }, &ctl, &mut |_| {});
    assert!(out.cancelled);
    assert_eq!(std::fs::read_dir(&dst).unwrap().count(), 0);
}

#[derive(Clone, Debug)]
enum Op {
    Copy(u8, OnConflict),
    Move(u8, OnConflict),
    Trash(u8),
    NewFolder,
    Rename(u8),
    Swap,
}

fn op() -> impl Strategy<Value = Op> {
    let c = prop_oneof![Just(OnConflict::KeepBoth), Just(OnConflict::Skip), Just(OnConflict::Replace)];
    prop_oneof![
        (any::<u8>(), c.clone()).prop_map(|(a, c)| Op::Copy(a, c)),
        (any::<u8>(), c).prop_map(|(a, c)| Op::Move(a, c)),
        any::<u8>().prop_map(Op::Trash),
        Just(Op::NewFolder),
        any::<u8>().prop_map(Op::Rename),
        Just(Op::Swap),
    ]
}

fn pick(m: &Model, p: PanelId, mask: u8) -> Vec<NodeId> {
    m.rows(p).iter().enumerate().filter(|(i, _)| mask & (1 << (i % 8)) != 0).map(|(_, r)| r.node).collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]
    /// Plan F2 "hotovo když": operations and Undo over a temporary folder.
    #[test]
    fn operations_then_undo_restore_the_disk(ops in proptest::collection::vec(op(), 1..8)) {
        let mut w = world();
        let start = snapshot(&w.home);
        let mut side = L;
        for o in &ops {
            let before = w.m.journal.iter().filter(|j| !j.undone).count();
            let p = side;
            match o {
                Op::Copy(mask, c) | Op::Move(mask, c) => {
                    let items = pick(&w.m, p, *mask);
                    let dst = w.m.target_dir(p.other()).unwrap();
                    if items.is_empty() {
                        continue;
                    }
                    w.m.apply(Intent::Transfer { mv: matches!(o, Op::Move(..)), settings: TransferSettings { on_conflict: *c }, src: p, items, dst, from_basket: None });
                }
                Op::Trash(mask) => {
                    let items = pick(&w.m, p, *mask);
                    if items.is_empty() {
                        continue;
                    }
                    w.m.apply(Intent::Trash { panel: p, items });
                    if w.m.sheet.is_some() {
                        w.m.apply(Intent::ConfirmSheet);
                    }
                }
                Op::NewFolder => {
                    let dir = w.m.target_dir(p).unwrap();
                    w.m.apply(Intent::NewFolder { panel: p, dir, name: FolderName::Today });
                }
                Op::Rename(i) => {
                    let rows = w.m.rows(p);
                    if rows.is_empty() {
                        continue;
                    }
                    let n = rows[*i as usize % rows.len()].node;
                    w.m.apply(Intent::Rename { panel: p, node: n });
                    w.m.apply(Intent::SetEditText { text: format!("r{i}") });
                    w.m.apply(Intent::CommitEdit);
                    w.m.apply(Intent::CancelEdit);
                }
                Op::Swap => {
                    side = p.other();
                    continue;
                }
            }
            pump(&mut w);
            let _ = before;
        }
        let entries = w.m.journal.iter().filter(|j| !j.undone).count();
        for _ in 0..entries {
            prop_assert!(w.m.can_undo().is_some(), "undo must be possible");
            w.m.apply(Intent::Undo);
            pump(&mut w);
        }
        prop_assert_eq!(start, snapshot(&w.home));
    }
}
