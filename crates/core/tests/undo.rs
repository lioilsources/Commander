//! Plan 13: any sequence of operations followed by Undo in reverse order restores the tree.

use commander_core::fs::{MemFs, NodeId, RootKind, Spec};
use commander_core::grammar::Intent;
use commander_core::model::{Model, PanelId};
use commander_core::settings::*;
use commander_core::text::Lang;
use proptest::prelude::*;

/// A small tree keeps the property test fast.
fn small() -> (Model, NodeId, NodeId) {
    let mut fs = MemFs::new();
    let home = fs.add_root("Domů", RootKind::Home, 0);
    let a = fs.create_dir(home, "A", 10).unwrap();
    let b = fs.create_dir(home, "B", 10).unwrap();
    for i in 0..5 {
        fs.create_file(a, &format!("f{i}.jpg"), 100 + i, 20, None).unwrap();
    }
    fs.create_file(b, "f0.jpg", 999, 30, None).unwrap();
    let sub = fs.create_dir(a, "Sub", 10).unwrap();
    fs.create_file(sub, "x.txt", 5, 40, None).unwrap();
    let inner = Spec::File { name: "in.txt".into(), size: 3, mtime: 1, archive: None };
    fs.create_file(a, "z.zip", 50, 50, Some(vec![inner])).unwrap();
    let mut m = Model::new(fs, home, commander_core::sample::clock(), Lang::Cs);
    m.apply(Intent::PlaceTo { panel: PanelId::Left, place: a });
    m.apply(Intent::PlaceTo { panel: PanelId::Right, place: b });
    (m, a, b)
}

#[derive(Clone, Debug)]
enum Op {
    Copy(u8, OnConflict),
    Move(u8, OnConflict),
    Trash(u8),
    NewFolder,
    Pack(u8, bool),
    Unpack(bool),
    Rename(u8),
    Swap,
}

fn conflict() -> impl Strategy<Value = OnConflict> {
    prop_oneof![Just(OnConflict::KeepBoth), Just(OnConflict::Skip), Just(OnConflict::Replace)]
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        (any::<u8>(), conflict()).prop_map(|(a, c)| Op::Copy(a, c)),
        (any::<u8>(), conflict()).prop_map(|(a, c)| Op::Move(a, c)),
        any::<u8>().prop_map(Op::Trash),
        Just(Op::NewFolder),
        (any::<u8>(), any::<bool>()).prop_map(|(a, b)| Op::Pack(a, b)),
        any::<bool>().prop_map(Op::Unpack),
        any::<u8>().prop_map(Op::Rename),
        Just(Op::Swap),
    ]
}

/// Picks some rows of the panel by a bit mask.
fn pick(m: &Model, p: PanelId, mask: u8) -> Vec<NodeId> {
    m.rows(p).iter().enumerate().filter(|(i, _)| mask & (1 << (i % 8)) != 0).map(|(_, r)| r.node).collect()
}

fn run(m: &mut Model, op: &Op, side: &mut PanelId) -> bool {
    let p = *side;
    let before = m.journal.iter().filter(|j| !j.undone).count();
    let intent = match op {
        Op::Copy(mask, c) | Op::Move(mask, c) => {
            let items = pick(m, p, *mask);
            let dst = m.target_dir(p.other()).unwrap();
            if items.is_empty()
                || items.iter().any(|n| m.fs.is_ancestor_or_self(*n, dst))
                || items.iter().all(|n| m.fs.node(*n).parent == Some(dst))
            {
                return false;
            }
            Intent::Transfer {
                mv: matches!(op, Op::Move(..)),
                settings: TransferSettings { on_conflict: *c },
                src: p,
                items,
                dst,
                from_basket: None,
            }
        }
        Op::Trash(mask) => {
            let items = pick(m, p, *mask);
            if items.is_empty() {
                return false;
            }
            Intent::Trash { panel: p, items }
        }
        Op::NewFolder => Intent::NewFolder { panel: p, dir: m.target_dir(p).unwrap(), name: FolderName::Today },
        Op::Pack(mask, trash) => {
            let items = pick(m, p, *mask);
            if items.is_empty() {
                return false;
            }
            Intent::Pack { panel: p, items, settings: PackSettings { trash_originals: *trash, ..Default::default() } }
        }
        Op::Unpack(here) => {
            let archives: Vec<NodeId> = m
                .rows(p)
                .iter()
                .map(|r| r.node)
                .filter(|n| commander_core::grammar::archive_kind(m, *n) == commander_core::grammar::ArchiveKind::Ok)
                .collect();
            if archives.is_empty() {
                return false;
            }
            let into = if *here { UnpackInto::DirectlyHere } else { UnpackInto::OwnFolderHere };
            Intent::Unpack { panel: p, archives, settings: UnpackSettings { into, ..Default::default() } }
        }
        Op::Rename(i) => {
            let rows = m.rows(p);
            if rows.is_empty() {
                return false;
            }
            let n = rows[*i as usize % rows.len()].node;
            m.apply(Intent::Rename { panel: p, node: n });
            m.apply(Intent::SetEditText { text: format!("r{i}") });
            m.apply(Intent::CommitEdit);
            m.apply(Intent::CancelEdit);
            return m.journal.iter().filter(|j| !j.undone).count() > before;
        }
        Op::Swap => {
            *side = p.other();
            return false;
        }
    };
    m.apply(intent);
    if let Some(commander_core::model::Sheet::TrashConfirm { .. }) = m.sheet {
        m.apply(Intent::ConfirmSheet);
    }
    m.journal.iter().filter(|j| !j.undone).count() > before
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(200))]
    #[test]
    fn operations_then_undo_restore_the_tree(ops in proptest::collection::vec(op(), 1..12)) {
        let (mut m, _, _) = small();
        let start = m.fs.fingerprint();
        let mut side = PanelId::Left;
        let mut done = 0;
        for o in &ops {
            if run(&mut m, o, &mut side) {
                done += 1;
            }
        }
        for _ in 0..done {
            prop_assert!(m.can_undo().is_some(), "undo must be available");
            m.apply(Intent::Undo);
        }
        prop_assert_eq!(start, m.fs.fingerprint());
    }
}
