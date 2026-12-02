//! Malicious archive samples (plan 6.12, F4), generated at test time so every byte is visible
//! in the source. Each one tries to write outside the target, link out, lie about sizes or
//! smuggle special bits.

use std::io::Write;
use std::path::Path;

/// A tar header with a raw name the `tar` crate would refuse to set.
fn raw_header(name: &str, size: u64, kind: tar::EntryType, mode: u32, link: Option<&str>) -> tar::Header {
    let mut h = tar::Header::new_old();
    {
        let old = h.as_old_mut();
        old.name[..name.len()].copy_from_slice(name.as_bytes());
        if let Some(l) = link {
            old.linkname[..l.len()].copy_from_slice(l.as_bytes());
        }
    }
    h.set_size(size);
    h.set_entry_type(kind);
    h.set_mode(mode);
    h.set_mtime(1_700_000_000);
    h.set_cksum();
    h
}

/// name, type, mode, link target, data
pub type TarEntry<'a> = (&'a str, tar::EntryType, u32, Option<&'a str>, &'a [u8]);

pub fn tar_with(path: &Path, entries: &[TarEntry]) {
    let mut b = tar::Builder::new(std::fs::File::create(path).unwrap());
    for (name, kind, mode, link, data) in entries {
        let h = raw_header(name, data.len() as u64, *kind, *mode, *link);
        b.append(&h, *data).unwrap();
    }
    b.finish().unwrap();
}

/// Names that climb out: `..`, absolute, drive letters, backslashes.
pub fn zip_traversal(path: &Path) {
    let mut z = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    let o = zip::write::SimpleFileOptions::default();
    for name in ["../evil.txt", "/abs-evil.txt", "C:/drive-evil.txt", "ok/../../up-evil.txt", "..\\back-evil.txt", "fine.txt"] {
        z.start_file(name, o).unwrap();
        z.write_all(b"pwned").unwrap();
    }
    z.finish().unwrap();
}

/// A symlink out of the folder, then a file written "through" it.
pub fn zip_symlink_escape(path: &Path) {
    let mut z = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    let o = zip::write::SimpleFileOptions::default();
    z.add_symlink("out", "../../..", o).unwrap();
    z.start_file("out/evil.txt", o).unwrap();
    z.write_all(b"pwned").unwrap();
    z.add_symlink("inside", "fine.txt", o).unwrap();
    z.start_file("fine.txt", o).unwrap();
    z.write_all(b"ok").unwrap();
    z.finish().unwrap();
}

/// Links that point out, a hard link to a system file, a device node, setuid bits.
pub fn tar_links_and_bits(path: &Path) {
    use tar::EntryType as E;
    tar_with(
        path,
        &[
            ("abs-link", E::Symlink, 0o777, Some("/etc"), b""),
            ("abs-link/passwd", E::Regular, 0o644, None, b"pwned"),
            ("rel-link", E::Symlink, 0o777, Some("sub/../../.."), b""),
            ("hard", E::Link, 0o644, Some("/etc/passwd"), b""),
            ("dev", E::Char, 0o644, None, b""),
            ("suid", E::Regular, 0o4755, None, b"#!/bin/sh\n"),
            ("../tar-evil.txt", E::Regular, 0o644, None, b"pwned"),
            ("good/inside.txt", E::Regular, 0o644, None, b"ok"),
            ("good-link", E::Symlink, 0o777, Some("good/inside.txt"), b""),
        ],
    );
}

/// Two names that differ only in case.
pub fn zip_case_twins(path: &Path) {
    let mut z = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    let o = zip::write::SimpleFileOptions::default();
    z.start_file("Readme.txt", o).unwrap();
    z.write_all(b"one").unwrap();
    z.start_file("README.txt", o).unwrap();
    z.write_all(b"two").unwrap();
    z.finish().unwrap();
}
