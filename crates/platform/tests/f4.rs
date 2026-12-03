//! F4 on a real disk, only inside temporary folders: Zabal and Rozbal round trips, every
//! format, the malicious samples, cancel, marking and Undo (plan 6.11, 6.12).

#[path = "archives/samples.rs"]
mod samples;

use commander_core::grammar::Intent;
use commander_core::job::Action;
use commander_core::model::{Model, PanelId};
use commander_core::settings::{ArchiveFormat, Compression, OnConflict, PackSettings, UnpackInto, UnpackSettings};
use commander_core::text::{Lang, Msg};
use commander_platform::archive::{self, Extractor, Kind, PackItem, Stop, detect};
use commander_platform::disk::{list_dir, list_err_msg, list_tree};
use commander_platform::exec::{Control, run_job};
use commander_platform::trash::FolderTrash;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

const L: PanelId = PanelId::Left;
const R: PanelId = PanelId::Right;

fn write(p: &Path, s: &[u8], mtime: u64) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, s).unwrap();
    std::fs::File::options().write(true).open(p).unwrap().set_modified(UNIX_EPOCH + Duration::from_secs(mtime)).unwrap();
}

/// Names, kinds, contents and change times below `root`.
fn snapshot(root: &Path) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for e in commander_platform::attrs::sync_entries(root).unwrap() {
        let p = root.join(&e.rel);
        let v = if e.is_dir { "dir".to_string() } else { format!("{}|{}", String::from_utf8_lossy(&std::fs::read(&p).unwrap()), e.mtime) };
        out.insert(e.rel, v);
    }
    out
}

/// A small tree with Czech names, hidden files, empty folders and junk that must stay out.
fn sample_tree(root: &Path) {
    write(&root.join("Fotky/léto/moře.jpg"), &[0xFF, 0xD8, 1, 2, 3], 1_700_000_000);
    write(&root.join("Fotky/léto/.skryte"), b"s", 1_700_000_100);
    write(&root.join("Fotky/zima.txt"), "Žluťoučký kůň".as_bytes(), 1_690_000_001);
    write(&root.join("Fotky/.DS_Store"), b"junk", 1_700_000_000);
    std::fs::create_dir_all(root.join("Fotky/prázdná")).unwrap();
}

fn no_tick() -> impl FnMut(u64) -> bool {
    |_| true
}

fn pack_and_unpack(format: ArchiveFormat, comp: Compression, name: &str) {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("src");
    sample_tree(&src);
    let arc = tmp.path().join(name);
    let items = [PackItem { path: src.join("Fotky"), name: "Fotky".into() }];
    archive::pack(&items, &arc, format, comp, 3600, &mut no_tick()).unwrap();
    let kind = detect(&arc).unwrap();
    let out = tmp.path().join("out");
    let (skipped, _) = archive::unpack(&arc, kind, &out, 3600, None, &mut no_tick()).unwrap();
    assert!(skipped.is_empty(), "{skipped:?}");
    let mut want = snapshot(&src);
    want.remove("Fotky/.DS_Store");
    let got = snapshot(&out);
    // Folder times are not compared; file names, contents and times must match.
    let files =
        |m: &BTreeMap<String, String>| m.iter().filter(|(_, v)| *v != "dir").map(|(k, v)| (k.clone(), v.clone())).collect::<Vec<_>>();
    assert_eq!(files(&got), files(&want), "{name}");
    assert_eq!(got.keys().collect::<Vec<_>>(), want.keys().collect::<Vec<_>>(), "{name}");
}

#[test]
fn zip_round_trip_keeps_names_contents_and_times() {
    pack_and_unpack(ArchiveFormat::Zip, Compression::Normal, "a.zip");
    pack_and_unpack(ArchiveFormat::Zip, Compression::None, "b.zip");
}

#[test]
fn tar_gz_round_trip() {
    pack_and_unpack(ArchiveFormat::TarGz, Compression::Smallest, "a.tar.gz");
}

#[test]
fn other_formats_are_recognised_by_content_and_unpacked() {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("src");
    sample_tree(&src);
    // tar.bz2, tar.xz and a plain tar written by the libraries themselves.
    let tarball = |w: &mut dyn Write| {
        let mut b = tar::Builder::new(w);
        b.append_dir_all("Fotky", src.join("Fotky")).unwrap();
        b.finish().unwrap();
    };
    let bz = tmp.path().join("x.tar.bz2");
    let mut e = bzip2::write::BzEncoder::new(std::fs::File::create(&bz).unwrap(), bzip2::Compression::default());
    tarball(&mut e);
    e.finish().unwrap();
    let xz = tmp.path().join("x.txz");
    let mut e = lzma_rust2::XzWriter::new(std::fs::File::create(&xz).unwrap(), lzma_rust2::XzOptions::with_preset(3)).unwrap();
    tarball(&mut e);
    e.finish().unwrap();
    let plain = tmp.path().join("named-wrong.zip");
    tarball(&mut std::fs::File::create(&plain).unwrap());
    let sz = tmp.path().join("x.7z");
    sevenz_rust2::compress_to_path(src.join("Fotky"), &sz).unwrap();
    let gz = tmp.path().join("poznamky.txt.gz");
    let mut e = flate2::write::GzEncoder::new(std::fs::File::create(&gz).unwrap(), flate2::Compression::default());
    e.write_all(b"jen jeden soubor").unwrap();
    e.finish().unwrap();
    for (arc, kind) in [(&bz, Kind::TarBz2), (&xz, Kind::TarXz), (&plain, Kind::Tar), (&sz, Kind::SevenZ), (&gz, Kind::Gz)] {
        assert_eq!(detect(arc).unwrap(), kind, "{}", arc.display());
        let out = tmp.path().join(format!("out-{}", arc.file_name().unwrap().to_string_lossy()));
        let (skipped, _) = archive::unpack(arc, kind, &out, 0, None, &mut no_tick()).unwrap();
        assert!(skipped.is_empty(), "{skipped:?}");
        let got = snapshot(&out);
        if kind == Kind::Gz {
            assert_eq!(got.keys().collect::<Vec<_>>(), vec!["poznamky.txt"]);
        } else {
            let base = if kind == Kind::SevenZ { "" } else { "Fotky/" };
            assert!(got.contains_key(&format!("{base}léto/moře.jpg")), "{}: {got:?}", arc.display());
        }
    }
    std::fs::write(tmp.path().join("x.rar"), b"Rar!\x1A\x07\x01\x00rest").unwrap();
    assert_eq!(detect(&tmp.path().join("x.rar")).unwrap(), Kind::Rar);
    std::fs::write(tmp.path().join("big.zip.001"), b"PK\x03\x04").unwrap();
    assert_eq!(detect(&tmp.path().join("big.zip.001")).unwrap(), Kind::MultiPart);
}

/// Unpacks a sample into `<tmp>/t/out` and checks that nothing else under `<tmp>` changed.
fn unpack_sample(make: impl Fn(&Path), file: &str) -> (tempfile::TempDir, PathBuf, Vec<archive::Skipped>) {
    let tmp = tempfile::tempdir().unwrap();
    let arc = tmp.path().join(file);
    make(&arc);
    let t = tmp.path().join("t");
    std::fs::create_dir_all(t.join("sub")).unwrap();
    let before: Vec<_> = snapshot(tmp.path()).into_keys().collect();
    let out = t.join("out");
    let kind = detect(&arc).unwrap();
    let (skipped, _) = archive::unpack(&arc, kind, &out, 0, None, &mut no_tick()).unwrap();
    let after: Vec<_> = snapshot(tmp.path()).into_keys().filter(|k| !k.starts_with("t/out")).collect();
    assert_eq!(after, before, "something appeared outside the target");
    (tmp, out, skipped)
}

#[test]
fn traversal_names_are_skipped() {
    let (_t, out, skipped) = unpack_sample(samples::zip_traversal, "trav.zip");
    assert_eq!(snapshot(&out).into_keys().collect::<Vec<_>>(), vec!["fine.txt".to_string()]);
    assert_eq!(skipped.len(), 5, "{skipped:?}");
    assert!(skipped.iter().all(|s| s.msg == Msg::new("skip.outside")));
}

#[test]
fn links_out_are_skipped_and_files_never_go_through_them() {
    let (_t, out, skipped) = unpack_sample(samples::zip_symlink_escape, "link.zip");
    let names = snapshot(&out);
    assert!(names.contains_key("fine.txt"));
    assert!(skipped.iter().any(|s| s.name == "out" && s.msg == Msg::new("skip.link_outside")), "{skipped:?}");
    #[cfg(unix)]
    assert!(std::fs::symlink_metadata(out.join("inside")).unwrap().file_type().is_symlink());
}

#[test]
fn tar_links_devices_and_setuid_are_defused() {
    let (_t, out, skipped) = unpack_sample(samples::tar_links_and_bits, "bits.tar");
    let why = |n: &str| skipped.iter().find(|s| s.name == n).map(|s| s.msg.key.clone());
    assert_eq!(why("abs-link").as_deref(), Some("skip.link_outside"));
    assert_eq!(why("rel-link").as_deref(), Some("skip.link_outside"));
    assert_eq!(why("hard").as_deref(), Some("skip.link_outside"));
    assert_eq!(why("dev").as_deref(), Some("skip.special"));
    assert_eq!(why("../tar-evil.txt").as_deref(), Some("skip.outside"));
    // "abs-link/passwd" lands in a real folder inside, never in /etc.
    assert_eq!(std::fs::read_to_string(out.join("abs-link/passwd")).unwrap(), "pwned");
    assert!(!std::fs::symlink_metadata(out.join("abs-link")).unwrap().file_type().is_symlink());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(out.join("suid")).unwrap().permissions().mode() & 0o7000, 0);
        assert!(std::fs::symlink_metadata(out.join("good-link")).unwrap().file_type().is_symlink());
    }
}

#[test]
fn case_twins_both_survive() {
    let (_t, out, _) = unpack_sample(samples::zip_case_twins, "case.zip");
    let texts: Vec<String> = snapshot(&out).into_values().map(|v| v.split('|').next().unwrap().to_string()).collect();
    assert!(texts.contains(&"one".to_string()) && texts.contains(&"two".to_string()), "{texts:?}");
}

#[test]
fn bombs_and_huge_archives_are_refused() {
    let tmp = tempfile::tempdir().unwrap();
    // More written than declared: the entry stops and disappears.
    let mut go = no_tick();
    let mut x = Extractor::new(&tmp.path().join("o"), &mut go).unwrap();
    let data = vec![7u8; 100_000];
    x.file("bomb.bin", &mut data.as_slice(), Some(10), None, None).unwrap();
    assert!(!tmp.path().join("o/bomb.bin").exists());
    assert_eq!(x.skipped[0].msg, Msg::new("skip.bomb"));
    // Declared contents that do not fit on the disk.
    let arc = tmp.path().join("a.zip");
    let src = tmp.path().join("s");
    write(&src.join("f.bin"), &vec![0u8; 50_000], 1_700_000_000);
    archive::pack(
        &[PackItem { path: src.join("f.bin"), name: "f.bin".into() }],
        &arc,
        ArchiveFormat::Zip,
        Compression::Normal,
        0,
        &mut no_tick(),
    )
    .unwrap();
    let r = archive::unpack(&arc, Kind::Zip, &tmp.path().join("o2"), 0, Some(1000), &mut no_tick());
    assert!(matches!(r, Err(Stop::Refused(ref m)) if m.key == "hint.archive_no_space"), "{r:?}");
    // Too many entries.
    let mut go3 = no_tick();
    let mut x = Extractor::new(&tmp.path().join("o3"), &mut go3).unwrap();
    x.max_entries = 3;
    for i in 0..3 {
        x.dir(&format!("d{i}"), None).unwrap();
    }
    assert!(matches!(x.dir("d3", None), Err(Stop::Refused(ref m)) if m.key == "hint.archive_too_many"));
}

// ---------------------------------------------------------------- through the model

struct W {
    _tmp: tempfile::TempDir,
    home: PathBuf,
    trash: FolderTrash,
    m: Model,
    cancel: bool,
}

fn pump(w: &mut W) {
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
                    let ctl = Control::default();
                    ctl.cancel.store(w.cancel, std::sync::atomic::Ordering::SeqCst);
                    let out = run_job(&job, &w.trash, &ctl, &mut |_| {});
                    w.m.apply(Intent::JobDone(out));
                }
                _ => {}
            }
        }
    }
    panic!("actions never settle");
}

fn world() -> W {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    sample_tree(&home.join("A"));
    write(&home.join("A/pisen.txt"), b"la la", 1_700_000_000);
    std::fs::create_dir_all(home.join("B")).unwrap();
    let trash = FolderTrash { dir: tmp.path().join("trash") };
    let m = Model::new_local(&home, &[], None, commander_core::sample::clock(), Lang::Cs);
    let mut w = W { _tmp: tmp, home, trash, m, cancel: false };
    pump(&mut w);
    let a = w.m.fs.intern_path(&w.home.join("A")).unwrap();
    let b = w.m.fs.intern_path(&w.home.join("B")).unwrap();
    w.m.apply(Intent::EnterDir { panel: L, node: a });
    w.m.apply(Intent::EnterDir { panel: R, node: b });
    pump(&mut w);
    w
}

fn marked_names(w: &W, p: PanelId) -> Vec<String> {
    w.m.marked(p).iter().map(|n| w.m.fs.node(*n).name.clone()).collect()
}

#[test]
fn pack_marks_the_archive_and_undo_removes_it() {
    let mut w = world();
    let before = snapshot(&w.home);
    let fotky = w.m.fs.intern_path(&w.home.join("A/Fotky")).unwrap();
    w.m.apply(Intent::Pack { panel: L, items: vec![fotky], settings: PackSettings::default() });
    pump(&mut w);
    assert!(w.home.join("A/Fotky.zip").is_file());
    assert_eq!(marked_names(&w, L), vec!["Fotky.zip".to_string()]);
    // Unpack into the other panel's own folder; the single top folder is not nested twice.
    let arc = w.m.fs.intern_path(&w.home.join("A/Fotky.zip")).unwrap();
    let s = UnpackSettings { into: UnpackInto::OwnFolderOtherPanel, ..Default::default() };
    w.m.apply(Intent::Unpack { panel: L, archives: vec![arc], settings: s });
    pump(&mut w);
    assert!(w.home.join("B/Fotky/léto/moře.jpg").is_file());
    assert_eq!(marked_names(&w, R), vec!["Fotky".to_string()]);
    w.m.apply(Intent::Undo);
    pump(&mut w);
    w.m.apply(Intent::Undo);
    pump(&mut w);
    assert_eq!(snapshot(&w.home), before);
}

#[test]
fn trash_options_undo_too() {
    let mut w = world();
    let before = snapshot(&w.home);
    let pisen = w.m.fs.intern_path(&w.home.join("A/pisen.txt")).unwrap();
    let s = PackSettings { format: ArchiveFormat::TarGz, trash_originals: true, ..Default::default() };
    w.m.apply(Intent::Pack { panel: L, items: vec![pisen], settings: s });
    pump(&mut w);
    assert!(!w.home.join("A/pisen.txt").exists());
    let arc = w.m.fs.intern_path(&w.home.join("A/pisen.tar.gz")).unwrap();
    let s = UnpackSettings { into: UnpackInto::DirectlyHere, on_conflict: OnConflict::KeepBoth, trash_archive: true };
    w.m.apply(Intent::Unpack { panel: L, archives: vec![arc], settings: s });
    pump(&mut w);
    assert!(w.home.join("A/pisen.txt").is_file());
    assert!(!w.home.join("A/pisen.tar.gz").exists());
    w.m.apply(Intent::Undo);
    pump(&mut w);
    w.m.apply(Intent::Undo);
    pump(&mut w);
    assert_eq!(snapshot(&w.home), before);
}

#[test]
fn cancel_leaves_no_part_file() {
    let mut w = world();
    let before = snapshot(&w.home);
    w.cancel = true;
    let fotky = w.m.fs.intern_path(&w.home.join("A/Fotky")).unwrap();
    w.m.apply(Intent::Pack { panel: L, items: vec![fotky], settings: PackSettings::default() });
    pump(&mut w);
    assert_eq!(snapshot(&w.home), before);
    let leftovers: Vec<_> =
        std::fs::read_dir(w.home.join("A")).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".part")).collect();
    assert!(leftovers.is_empty());
    // And a cancelled unpack leaves no staging folder.
    w.cancel = false;
    w.m.apply(Intent::Pack { panel: L, items: vec![fotky], settings: PackSettings::default() });
    pump(&mut w);
    let with_zip = snapshot(&w.home);
    w.cancel = true;
    let arc = w.m.fs.intern_path(&w.home.join("A/Fotky.zip")).unwrap();
    w.m.apply(Intent::Unpack { panel: L, archives: vec![arc], settings: UnpackSettings::default() });
    pump(&mut w);
    assert_eq!(snapshot(&w.home), with_zip);
}

/// Plan F4 "hotovo když": 50 000 files packed and unpacked give the same tree.
/// `cargo test -p commander-platform --release --test f4 -- --ignored --nocapture`
#[test]
#[ignore]
fn round_trip_50000_files() {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("src/Strom");
    for i in 0..50_000u64 {
        write(&src.join(format!("d{}/e{}/f{i}.txt", i % 50, i % 9)), format!("soubor {i}").as_bytes(), 1_600_000_000 + i);
    }
    for (fmt, name) in [(ArchiveFormat::Zip, "s.zip"), (ArchiveFormat::TarGz, "s.tar.gz")] {
        let t = std::time::Instant::now();
        let arc = tmp.path().join(name);
        archive::pack(&[PackItem { path: src.clone(), name: "Strom".into() }], &arc, fmt, Compression::Fast, 0, &mut no_tick()).unwrap();
        let packed = t.elapsed();
        let out = tmp.path().join(format!("out-{name}"));
        archive::unpack(&arc, detect(&arc).unwrap(), &out, 0, None, &mut no_tick()).unwrap();
        eprintln!("{name}: pack {packed:?}, total {:?}", t.elapsed());
        let a = snapshot(&tmp.path().join("src"));
        let b = snapshot(&out);
        let files =
            |m: &BTreeMap<String, String>| m.iter().filter(|(_, v)| *v != "dir").map(|(k, v)| (k.clone(), v.clone())).collect::<Vec<_>>();
        assert_eq!(files(&a), files(&b), "{name}");
    }
}

#[test]
fn encrypted_zip_asks_for_the_password() {
    use commander_core::model::Sheet;
    let mut w = world();
    let arc = w.home.join("A/tajne.zip");
    {
        let mut z = zip::ZipWriter::new(std::fs::File::create(&arc).unwrap());
        let o = zip::write::SimpleFileOptions::default().with_aes_encryption(zip::AesMode::Aes256, "heslo123");
        z.start_file("tajne.txt", o).unwrap();
        z.write_all(b"psst").unwrap();
        z.finish().unwrap();
    }
    w.m.apply(Intent::Refresh { path: w.home.join("A") });
    pump(&mut w);
    let n = w.m.fs.intern_path(&arc).unwrap();
    w.m.apply(Intent::Unpack { panel: L, archives: vec![n], settings: UnpackSettings::default() });
    pump(&mut w);
    assert!(matches!(w.m.sheet, Some(Sheet::Password { wrong: false, .. })), "{:?}", w.m.sheet);
    assert!(w.m.last_errors.is_empty());
    w.m.apply(Intent::UnpackPassword { password: "spatne".into() });
    pump(&mut w);
    assert!(matches!(w.m.sheet, Some(Sheet::Password { wrong: true, .. })), "{:?}", w.m.sheet);
    w.m.apply(Intent::UnpackPassword { password: "heslo123".into() });
    pump(&mut w);
    assert!(w.m.sheet.is_none());
    assert_eq!(std::fs::read_to_string(w.home.join("A/tajne/tajne.txt")).unwrap(), "psst");
}
