//! F3 on a real disk, only inside temporary folders: Srovnat with its preview, Práva and
//! Vlastník, each with Undo (plan 6.15, 6.16).

use commander_core::fs::NodeId;
use commander_core::grammar::Intent;
use commander_core::job::Action;
use commander_core::model::{Model, Sheet};
use commander_core::settings::SyncSettings;
use commander_core::text::Lang;
use commander_platform::attrs::sync_entries;
use commander_platform::disk::{list_dir, list_err_msg, list_tree};
use commander_platform::exec::{Control, run_job};
use commander_platform::trash::FolderTrash;
use proptest::prelude::*;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

struct W {
    tmp: tempfile::TempDir,
    home: PathBuf,
    trash: FolderTrash,
    m: Model,
}

fn write(p: &Path, s: &str, mtime: u64) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, s).unwrap();
    let f = std::fs::File::options().write(true).open(p).unwrap();
    f.set_modified(UNIX_EPOCH + Duration::from_secs(mtime)).unwrap();
}

fn world(files: &[(&str, &str, u64)]) -> W {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    std::fs::create_dir_all(home.join("A")).unwrap();
    std::fs::create_dir_all(home.join("B")).unwrap();
    for (rel, text, t) in files {
        write(&home.join(rel), text, *t);
    }
    let trash = FolderTrash { dir: tmp.path().join("trash") };
    let m = Model::new_local(&home, &[], None, commander_core::sample::clock(), Lang::Cs);
    let mut w = W { tmp, home, trash, m };
    pump(&mut w);
    w
}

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
                Action::PlanSync { src, dst, items, settings } => {
                    let a = sync_entries(&src).unwrap();
                    let b = sync_entries(&dst).unwrap();
                    w.m.apply(Intent::SyncPlanned(Ok(commander_core::sync::plan(&a, &b, &items, &settings))));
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

fn snapshot(root: &Path) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    if !root.exists() {
        return out;
    }
    for e in sync_entries(root).unwrap() {
        let p = root.join(&e.rel);
        let v = if e.is_dir { "dir".to_string() } else { format!("{}|{}", std::fs::read_to_string(&p).unwrap_or_default(), e.mtime) };
        out.insert(e.rel, v);
    }
    out
}

fn node(w: &mut W, rel: &str) -> NodeId {
    w.m.fs.intern_path(&w.home.join(rel)).unwrap()
}

fn sync(w: &mut W, settings: SyncSettings) {
    let (a, b) = (node(w, "A"), node(w, "B"));
    w.m.apply(Intent::Sync { src_dir: a, items: vec![], dst: b, settings });
    pump(w);
}

fn trash_texts(w: &W) -> Vec<String> {
    snapshot(&w.trash.dir).into_values().filter(|v| v != "dir").map(|v| v.split('|').next().unwrap().to_string()).collect()
}

#[test]
fn add_copies_new_keeps_newer_then_everything_is_the_same() {
    let mut w = world(&[
        ("A/f1.txt", "jedna", 1000),
        ("A/f2.txt", "dva", 1000),
        ("A/Sub/x.txt", "x", 1000),
        ("A/.skryty", "s", 1000),
        ("B/f1.txt", "upraveno v cili", 5000),
        ("B/Sub/y.txt", "y", 1000),
    ]);
    let before = snapshot(&w.home.join("B"));
    sync(&mut w, SyncSettings::default());
    let Some(Sheet::SyncPreview { plan, .. }) = w.m.sheet.clone() else { panic!("no preview: {:?}", w.m.notice) };
    assert_eq!((plan.new_files, plan.update_files, plan.newer_kept, plan.delete_items), (2, 0, 1, 0));
    // Nothing happens before Spustit.
    assert_eq!(snapshot(&w.home.join("B")), before);
    w.m.apply(Intent::ConfirmSheet);
    pump(&mut w);
    let after = snapshot(&w.home.join("B"));
    assert_eq!(after.get("f1.txt").unwrap(), "upraveno v cili|5000");
    assert_eq!(after.get("f2.txt").unwrap(), "dva|1000");
    assert_eq!(after.get("Sub/x.txt").unwrap(), "x|1000");
    assert!(after.contains_key("Sub/y.txt"));
    assert!(!after.contains_key(".skryty"));
    sync(&mut w, SyncSettings::default());
    assert!(w.m.sheet.is_none());
    assert_eq!(w.m.notice.as_ref().map(|n| n.key.as_str()), Some("notice.sync_same"));
    w.m.apply(Intent::Undo);
    pump(&mut w);
    assert_eq!(snapshot(&w.home.join("B")), before);
}

#[test]
fn update_puts_the_older_version_in_the_trash() {
    let mut w = world(&[("A/f.txt", "nove", 5000), ("B/f.txt", "stare", 1000), ("A/Nova/g.txt", "g", 1000)]);
    let before = snapshot(&w.home.join("B"));
    sync(&mut w, SyncSettings::default());
    w.m.apply(Intent::ConfirmSheet);
    pump(&mut w);
    assert_eq!(std::fs::read_to_string(w.home.join("B/f.txt")).unwrap(), "nove");
    assert_eq!(trash_texts(&w), vec!["stare".to_string()]);
    w.m.apply(Intent::Undo);
    pump(&mut w);
    assert_eq!(snapshot(&w.home.join("B")), before);
}

#[test]
fn mirror_asks_twice_deletes_into_the_trash_and_undo_restores() {
    let mut w = world(&[("A/keep.txt", "k", 1000), ("B/keep.txt", "k", 1000), ("B/Old/a.txt", "a", 1000), ("B/extra.txt", "e", 1000)]);
    let before = snapshot(&w.home.join("B"));
    sync(&mut w, SyncSettings { delete_extra: true, ..Default::default() });
    let Some(Sheet::SyncPreview { plan, .. }) = w.m.sheet.clone() else { panic!() };
    assert_eq!(plan.delete_items, 3);
    w.m.apply(Intent::ConfirmSheet);
    pump(&mut w);
    assert!(matches!(w.m.sheet, Some(Sheet::SyncPreview { second: true, .. })));
    assert_eq!(snapshot(&w.home.join("B")), before);
    w.m.apply(Intent::ConfirmSheet);
    pump(&mut w);
    assert_eq!(snapshot(&w.home.join("B")).keys().cloned().collect::<Vec<_>>(), vec!["keep.txt".to_string()]);
    w.m.apply(Intent::Undo);
    pump(&mut w);
    assert_eq!(snapshot(&w.home.join("B")), before);
}

#[cfg(unix)]
#[test]
fn perms_change_and_undo() {
    use commander_core::settings::{PermPreset, PermSettings, PermSpec};
    use commander_platform::attrs::{mode, set_mode};
    let mut w = world(&[("A/run.sh", "echo", 1000), ("A/Sub/x", "x", 1000)]);
    let f = w.home.join("A/run.sh");
    set_mode(&f, 0o644).unwrap();
    let n = node(&mut w, "A/run.sh");
    let exec = PermSettings { spec: PermSpec::Preset(PermPreset::Executable), ..Default::default() };
    w.m.apply(Intent::Perms { items: vec![n], settings: exec });
    pump(&mut w);
    assert_eq!(mode(&f).unwrap(), 0o755);
    w.m.apply(Intent::Undo);
    pump(&mut w);
    assert_eq!(mode(&f).unwrap(), 0o644);
    // Recursive "Jen já" on a folder, then back.
    let d = w.home.join("A/Sub");
    set_mode(&d, 0o755).unwrap();
    set_mode(&d.join("x"), 0o644).unwrap();
    let sub = node(&mut w, "A/Sub");
    let only_me = PermSettings { spec: PermSpec::Preset(PermPreset::OnlyMe), recursive: true, ..Default::default() };
    w.m.apply(Intent::Perms { items: vec![sub], settings: only_me });
    pump(&mut w);
    assert_eq!((mode(&d).unwrap(), mode(&d.join("x")).unwrap()), (0o700, 0o600));
    w.m.apply(Intent::Undo);
    pump(&mut w);
    assert_eq!((mode(&d).unwrap(), mode(&d.join("x")).unwrap()), (0o755, 0o644));
}

#[cfg(unix)]
#[test]
fn group_change_to_own_group_and_undo() {
    use commander_core::settings::OwnerSettings;
    use std::os::unix::fs::MetadataExt;
    let mut w = world(&[("A/f.txt", "f", 1000)]);
    let acc = commander_platform::attrs::accounts();
    w.m.apply(Intent::SetAccounts(acc.clone()));
    let f = w.home.join("A/f.txt");
    let gid = std::fs::metadata(&f).unwrap().gid();
    let Some(other) = acc.my_groups.iter().find(|g| commander_platform::attrs::group_id(g).is_some_and(|x| x != gid)) else {
        return; // a user with a single group: nothing to switch to
    };
    let n = node(&mut w, "A/f.txt");
    w.m.apply(Intent::Owner { items: vec![n], settings: OwnerSettings { group: Some(other.clone()), ..Default::default() } });
    pump(&mut w);
    assert_eq!(Some(std::fs::metadata(&f).unwrap().gid()), commander_platform::attrs::group_id(other));
    w.m.apply(Intent::Undo);
    pump(&mut w);
    assert_eq!(std::fs::metadata(&f).unwrap().gid(), gid);
}

/// Plan F3 "hotovo když": a preview over two trees of 20 000 files within 10 s.
/// `cargo test -p commander-platform --release --test f3 -- --ignored --nocapture`
#[test]
#[ignore]
fn preview_of_20000_files() {
    let tmp = tempfile::tempdir().unwrap();
    for side in ["A", "B"] {
        for i in 0..20_000 {
            let p = tmp.path().join(side).join(format!("d{}/e{}/f{i}.txt", i % 40, i % 7));
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, if side == "A" && i % 10 == 0 { "changed" } else { "x" }).unwrap();
        }
    }
    let t = std::time::Instant::now();
    let a = sync_entries(&tmp.path().join("A")).unwrap();
    let b = sync_entries(&tmp.path().join("B")).unwrap();
    let p = commander_core::sync::plan(&a, &b, &[], &SyncSettings::default());
    let el = t.elapsed();
    eprintln!("preview of {} + {} entries: {el:?}, {} updates", a.len(), b.len(), p.update_files);
    assert!(el < Duration::from_secs(10));
}

#[derive(Debug, Clone)]
struct F {
    rel: String,
    text: String,
    t: u64,
}

fn tree() -> impl Strategy<Value = Vec<F>> {
    let names = prop::sample::select(vec!["a", "b", "c", "d/a", "d/b", "e/f/g", "d"]);
    prop::collection::vec(
        (names, prop::sample::select(vec!["x", "yy", "zzz"]), prop::sample::select(vec![1000u64, 1001, 5000])).prop_map(|(n, s, t)| F {
            rel: n.to_string(),
            text: s.to_string(),
            t,
        }),
        0..6,
    )
}

fn materialize(root: &Path, fs: &[F]) {
    std::fs::create_dir_all(root).unwrap();
    for f in fs {
        let p = root.join(&f.rel);
        // Skip a name that clashes with a folder or a file already written.
        if p.ancestors().skip(1).any(|a| a.is_file()) || p.is_dir() {
            continue;
        }
        write(&p, &f.text, f.t);
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]
    /// Plan F3: no test finds a way to delete a file in the target with the default settings.
    /// Every file of the target either stays as it was or, when older and different, its old
    /// version is in the trash; files newer in the target never change.
    #[test]
    fn default_sync_never_loses_a_target_file(src in tree(), dst in tree()) {
        let mut w = world(&[]);
        materialize(&w.home.join("A"), &src);
        materialize(&w.home.join("B"), &dst);
        let before = snapshot(&w.home.join("B"));
        let a = w.home.join("A");
        w.m.apply(Intent::Refresh { path: a });
        pump(&mut w);
        sync(&mut w, SyncSettings::default());
        if w.m.sheet.is_some() {
            w.m.apply(Intent::ConfirmSheet);
            pump(&mut w);
        }
        prop_assert!(w.m.sheet.is_none());
        let after = snapshot(&w.home.join("B"));
        let trashed = trash_texts(&w);
        for (rel, v) in &before {
            let now = after.get(rel);
            prop_assert!(now.is_some(), "{rel} vanished");
            if now != Some(v) {
                let (old_text, old_t) = v.split_once('|').unwrap();
                prop_assert!(trashed.iter().any(|t| t == old_text), "{rel}: old version not in the trash");
                let src_t = snapshot(&w.home.join("A")).get(rel).and_then(|s| s.split_once('|').map(|x| x.1.parse::<i64>().unwrap()));
                prop_assert!(src_t.is_some_and(|s| old_t.parse::<i64>().unwrap() <= s + 2), "{rel}: newer file overwritten");
            }
        }
        w.m.apply(Intent::Undo);
        pump(&mut w);
        prop_assert_eq!(snapshot(&w.home.join("B")), before);
        let _ = &w.tmp;
    }
}
