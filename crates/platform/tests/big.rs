//! Large measurements from plan F2 and F4 ("hotovo když"), run by hand on a disk with room:
//!
//!   COMMANDER_BIG_DIR=/path/with/50GB cargo test -p commander-platform --release --test big -- --ignored --nocapture
//!
//! Everything happens inside a fresh folder below COMMANDER_BIG_DIR, which is removed at the end.

use commander_core::job::{Job, JobKind};
use commander_core::settings::{ArchiveFormat, Compression, OnConflict, UnpackInto};
use commander_core::text::Msg;
use commander_platform::exec::{Control, run_job};
use commander_platform::trash::FolderTrash;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::Instant;

fn base() -> Option<tempfile::TempDir> {
    let dir = std::env::var("COMMANDER_BIG_DIR").ok()?;
    Some(tempfile::Builder::new().prefix("commander-big-").tempdir_in(dir).unwrap())
}

fn job(kind: JobKind) -> Job {
    Job { id: 1, kind, label: Msg::new("run.other"), refresh: vec![] }
}

fn big_file(p: &Path, gib: u64) {
    let mut f = std::io::BufWriter::new(std::fs::File::create(p).unwrap());
    // Not all zeros, so reflink tricks and compression do not cheat.
    let mut block = vec![0u8; 8 << 20];
    for (i, b) in block.iter_mut().enumerate() {
        *b = (i.wrapping_mul(2654435761) >> 13) as u8;
    }
    for _ in 0..(gib * 128) {
        f.write_all(&block).unwrap();
    }
    f.flush().unwrap();
}

fn part_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = vec![];
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        if n.ends_with(".part") {
            out.push(e.path());
        }
    }
    out
}

#[test]
#[ignore]
fn copy_10000_small_files() {
    let Some(tmp) = base() else { return eprintln!("COMMANDER_BIG_DIR not set") };
    let trash = FolderTrash { dir: tmp.path().join("trash") };
    let (src, dst) = (tmp.path().join("src"), tmp.path().join("dst"));
    std::fs::create_dir_all(src.join("many")).unwrap();
    std::fs::create_dir_all(&dst).unwrap();
    for i in 0..10_000 {
        std::fs::write(src.join(format!("many/f{i:05}.txt")), format!("soubor {i}")).unwrap();
    }
    let t = Instant::now();
    let job = job(JobKind::Transfer { mv: false, policy: OnConflict::KeepBoth, items: vec![src.join("many")], dst: dst.clone() });
    let out = run_job(&job, &trash, &Control::default(), &mut |_| {});
    eprintln!("copy 10 000 small files: {:?}, errors {}", t.elapsed(), out.errors.len());
    assert_eq!(std::fs::read_dir(dst.join("many")).unwrap().count(), 10_000);
}

#[test]
#[ignore]
fn copy_10000_files_and_20_gb_then_cancel_and_undo() {
    let Some(tmp) = base() else { return eprintln!("COMMANDER_BIG_DIR not set") };
    let trash = FolderTrash { dir: tmp.path().join("trash") };
    let src = tmp.path().join("src");
    let dst = tmp.path().join("dst");
    std::fs::create_dir_all(src.join("many")).unwrap();
    std::fs::create_dir_all(&dst).unwrap();
    for i in 0..10_000 {
        std::fs::write(src.join(format!("many/f{i:05}.txt")), format!("soubor {i}")).unwrap();
    }
    let t = Instant::now();
    let out = run_job(
        &job(JobKind::Transfer { mv: false, policy: OnConflict::KeepBoth, items: vec![src.join("many")], dst: dst.clone() }),
        &trash,
        &Control::default(),
        &mut |_| {},
    );
    eprintln!("copy 10 000 files: {:?}, errors {}", t.elapsed(), out.errors.len());
    assert_eq!(std::fs::read_dir(dst.join("many")).unwrap().count(), 10_000);

    drop(out);
    let t = Instant::now();
    big_file(&src.join("velky.bin"), 20);
    eprintln!("write 20 GiB source: {:?}", t.elapsed());
    let t = Instant::now();
    let out = run_job(
        &job(JobKind::Transfer { mv: false, policy: OnConflict::KeepBoth, items: vec![src.join("velky.bin")], dst: dst.clone() }),
        &trash,
        &Control::default(),
        &mut |_| {},
    );
    let secs = t.elapsed().as_secs_f64();
    eprintln!("copy 20 GiB: {secs:.1} s ({:.0} MiB/s), errors {}", 20.0 * 1024.0 / secs, out.errors.len());
    // Undo puts the copy into the (test) trash.
    let undo = run_job(&job(JobKind::Undo { entry: 0, steps: out.undo.clone() }), &trash, &Control::default(), &mut |_| {});
    assert!(undo.errors.is_empty() && !dst.join("velky.bin").exists());

    // Cancel halfway: no .part left behind.
    let ctl = Control::default();
    let t = Instant::now();
    let out = run_job(
        &job(JobKind::Transfer { mv: false, policy: OnConflict::KeepBoth, items: vec![src.join("velky.bin")], dst: dst.clone() }),
        &trash,
        &ctl,
        &mut |st| {
            if st.done_bytes > st.total_bytes / 2 {
                ctl.cancel.store(true, Ordering::SeqCst);
            }
        },
    );
    eprintln!("cancel at half: after {:?}, cancelled {}", t.elapsed(), out.cancelled);
    assert!(out.cancelled);
    assert!(part_files(&dst).is_empty() && !dst.join("velky.bin").exists());
}

#[test]
#[ignore]
fn archive_of_10_gb_pack_unpack_and_cancel() {
    let Some(tmp) = base() else { return eprintln!("COMMANDER_BIG_DIR not set") };
    let trash = FolderTrash { dir: tmp.path().join("trash") };
    let src = tmp.path().join("Data");
    std::fs::create_dir_all(&src).unwrap();
    big_file(&src.join("a.bin"), 6);
    big_file(&src.join("b.bin"), 4);
    let out_zip = tmp.path().join("Data.zip");
    for fmt in [ArchiveFormat::Zip, ArchiveFormat::TarGz] {
        let target = if fmt == ArchiveFormat::Zip { out_zip.clone() } else { tmp.path().join("Data.tar.gz") };
        let t = Instant::now();
        let o = run_job(
            &job(JobKind::Pack {
                items: vec![src.clone()],
                base: tmp.path().to_path_buf(),
                out: target.clone(),
                format: fmt,
                compression: Compression::Fast,
                trash_originals: false,
                offset: 0,
            }),
            &trash,
            &Control::default(),
            &mut |_| {},
        );
        eprintln!(
            "pack 10 GiB as {fmt:?}: {:?}, size {} MiB, errors {}",
            t.elapsed(),
            std::fs::metadata(&target).unwrap().len() >> 20,
            o.errors.len()
        );
        let unpack_to = tmp.path().join(format!("out-{fmt:?}"));
        std::fs::create_dir_all(&unpack_to).unwrap();
        let t = Instant::now();
        let o = run_job(
            &job(JobKind::Unpack {
                archives: vec![target.clone()],
                out_dir: unpack_to.clone(),
                into: UnpackInto::OwnFolderHere,
                policy: OnConflict::KeepBoth,
                trash_archive: false,
                offset: 0,
                password: None,
            }),
            &trash,
            &Control::default(),
            &mut |_| {},
        );
        eprintln!("unpack: {:?}, errors {}", t.elapsed(), o.errors.len());
        assert_eq!(std::fs::metadata(unpack_to.join("Data/a.bin")).unwrap().len(), 6 << 30);
        std::fs::remove_dir_all(&unpack_to).unwrap();
    }
    // Cancel a pack halfway and an unpack halfway: nothing left behind.
    let ctl = Control::default();
    let o = run_job(
        &job(JobKind::Pack {
            items: vec![src.clone()],
            base: tmp.path().to_path_buf(),
            out: tmp.path().join("Zruseno.zip"),
            format: ArchiveFormat::Zip,
            compression: Compression::None,
            trash_originals: false,
            offset: 0,
        }),
        &trash,
        &ctl,
        &mut |st| {
            if st.done_bytes > st.total_bytes / 2 {
                ctl.cancel.store(true, Ordering::SeqCst);
            }
        },
    );
    assert!(o.cancelled && part_files(tmp.path()).is_empty() && !tmp.path().join("Zruseno.zip").exists());
    let out_dir = tmp.path().join("cancel-unpack");
    std::fs::create_dir_all(&out_dir).unwrap();
    let ctl = Control::default();
    let o = run_job(
        &job(JobKind::Unpack {
            archives: vec![out_zip.clone()],
            out_dir: out_dir.clone(),
            into: UnpackInto::OwnFolderHere,
            policy: OnConflict::KeepBoth,
            trash_archive: false,
            offset: 0,
            password: None,
        }),
        &trash,
        &ctl,
        &mut |st| {
            if st.done_bytes > 5 << 30 {
                ctl.cancel.store(true, Ordering::SeqCst);
            }
        },
    );
    assert!(o.cancelled);
    assert_eq!(std::fs::read_dir(&out_dir).unwrap().count(), 0, "a cancelled unpack leaves nothing");
    eprintln!("cancel pack and unpack halfway: nothing left");
}
