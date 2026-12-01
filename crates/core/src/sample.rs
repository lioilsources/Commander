//! Deterministic practice tree for `MemFs` (plan F1 item 2). Names are made up.

use crate::format::Clock;
use crate::fs::{MemFs, NodeId, RootKind, Spec};

pub struct Sample {
    pub fs: MemFs,
    pub home: NodeId,
    pub downloads: NodeId,
    pub photos: NodeId,
    pub projects: NodeId,
    pub documents: NodeId,
    pub usb: NodeId,
    pub share: NodeId,
    pub share_2026: NodeId,
}

/// Clock the sample data is built against: 1 December 2026, 14:32.
pub fn clock() -> Clock {
    Clock::fixed(2026, 12, 1, 14, 32)
}

fn at(y: i64, m: u32, d: u32, h: i64) -> i64 {
    Clock::fixed(y, m, d, h, 7).now
}

/// Small deterministic pseudo random generator (no dependency, same on every platform).
struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }
    fn range(&mut self, lo: u64, hi: u64) -> u64 {
        lo + self.next() % (hi - lo + 1)
    }
}

fn file(fs: &mut MemFs, dir: NodeId, name: &str, size: u64, mtime: i64) -> NodeId {
    fs.create_file(dir, name, size, mtime, None).expect("sample file")
}

fn dir(fs: &mut MemFs, parent: NodeId, name: &str, mtime: i64) -> NodeId {
    fs.create_dir(parent, name, mtime).expect("sample dir")
}

#[allow(clippy::too_many_arguments)]
fn photos(fs: &mut MemFs, d: NodeId, rng: &mut Lcg, from: u32, count: u32, y: i64, m: u32, day: u32) {
    for i in 0..count {
        let n = format!("IMG_{:04}.jpg", from + i);
        let dd = (day + i / 40).min(28);
        file(fs, d, &n, rng.range(2_300_000, 3_700_000), at(y, m, dd, 9 + (i % 10) as i64));
    }
}

pub fn build() -> Sample {
    let mut fs = MemFs::new();
    let mut rng = Lcg(2026);
    let home = fs.add_root("Domů", RootKind::Home, at(2024, 1, 2, 8));

    // ---------------- Stažené
    let downloads = dir(&mut fs, home, "Stažené", at(2026, 11, 30, 10));
    let invoices = dir(&mut fs, downloads, "Faktury", at(2026, 11, 3, 9));
    for (n, s, t) in [
        ("faktura-2026-09.pdf", 96_000, at(2026, 10, 2, 9)),
        ("faktura-2026-10.pdf", 98_000, at(2026, 11, 3, 9)),
        ("faktura-2026-11.pdf", 101_000, at(2026, 12, 1, 9)),
        ("elektrina-2026.pdf", 240_000, at(2026, 1, 15, 9)),
        ("plyn-2026.pdf", 232_000, at(2026, 1, 15, 9)),
        ("voda-2026.pdf", 88_000, at(2026, 2, 20, 9)),
        ("pojisteni-auta.pdf", 410_000, at(2026, 3, 9, 9)),
    ] {
        file(&mut fs, invoices, n, s, t);
    }
    let manuals = dir(&mut fs, downloads, "Návody", at(2026, 9, 18, 9));
    for (n, s) in [("pracka.pdf", 2_400_000), ("trouba.pdf", 1_800_000), ("router.pdf", 950_000)] {
        file(&mut fs, manuals, n, s, at(2025, 6, 4, 11));
    }
    file(&mut fs, downloads, "dovolena.mp4", 1_400_000_000, at(2026, 8, 28, 18));
    let trip: Vec<Spec> = (0..24)
        .map(|i| Spec::File {
            name: format!("vylet-{:02}.jpg", i + 1),
            size: 2_000_000 + i * 50_000,
            mtime: at(2026, 10, 31, 12),
            archive: None,
        })
        .collect();
    fs.create_file(
        downloads,
        "fotky-z-vyletu.zip",
        48_000_000,
        at(2026, 11, 2, 20),
        Some(vec![Spec::Dir { name: "fotky-z-vyletu".into(), mtime: at(2026, 10, 31, 12), children: trip }]),
    )
    .expect("zip");
    let sizes = [
        2_800_000, 3_100_000, 2_600_000, 3_300_000, 2_400_000, 3_600_000, 2_900_000, 3_000_000, 2_500_000, 3_400_000, 2_700_000, 3_200_000,
    ];
    for (i, s) in sizes.iter().enumerate() {
        file(&mut fs, downloads, &format!("IMG_{}.jpg", 2041 + i), *s, at(2026, 11, 12 + i as u32, 10));
    }
    file(&mut fs, downloads, "jizdenka.pdf", 180_000, at(2026, 11, 20, 7));
    file(&mut fs, downloads, "pisnicka.mp3", 4_200_000, at(2026, 10, 15, 21));
    file(&mut fs, downloads, "smlouva.pdf", 220_000, at(2026, 11, 27, 16));
    file(&mut fs, downloads, "tabulka.xlsx", 36_000, at(2026, 11, 30, 13));
    file(&mut fs, downloads, ".DS_Store", 6_148, at(2026, 11, 30, 13));

    // ---------------- Fotky (thousands of files for Naplocho)
    let photos_dir = dir(&mut fs, home, "Fotky", at(2026, 11, 21, 9));
    let y24 = dir(&mut fs, photos_dir, "2024", at(2024, 12, 31, 9));
    let cro = dir(&mut fs, y24, "Chorvatsko", at(2024, 7, 10, 9));
    photos(&mut fs, cro, &mut rng, 412, 60, 2024, 7, 4);
    let split = dir(&mut fs, cro, "Split", at(2024, 7, 6, 9));
    photos(&mut fs, split, &mut rng, 502, 20, 2024, 7, 6);
    let xmas = dir(&mut fs, y24, "Vánoce", at(2024, 12, 24, 9));
    photos(&mut fs, xmas, &mut rng, 960, 30, 2024, 12, 24);
    let y25 = dir(&mut fs, photos_dir, "2025", at(2025, 12, 30, 9));
    let bday = dir(&mut fs, y25, "Narozeniny", at(2025, 3, 15, 9));
    photos(&mut fs, bday, &mut rng, 1100, 40, 2025, 3, 15);
    let sumava = dir(&mut fs, y25, "Šumava", at(2025, 8, 2, 9));
    photos(&mut fs, sumava, &mut rng, 1300, 80, 2025, 8, 2);
    let phone = dir(&mut fs, y25, "Telefon", at(2025, 12, 1, 9));
    photos(&mut fs, phone, &mut rng, 3000, 2500, 2025, 1, 1);
    let y26 = dir(&mut fs, photos_dir, "2026", at(2026, 11, 21, 9));
    let spring = dir(&mut fs, y26, "Jaro", at(2026, 5, 18, 9));
    photos(&mut fs, spring, &mut rng, 1700, 50, 2026, 5, 18);
    file(&mut fs, y26, "narozeniny.mov", 820_000_000, at(2026, 3, 15, 17));
    file(&mut fs, y26, "IMG_1988.jpg", 2_900_000, at(2026, 1, 5, 12));
    file(&mut fs, y26, "IMG_1989.jpg", 3_100_000, at(2026, 1, 5, 12));

    // ---------------- Dokumenty, Projekty, Hudba, Videa
    let documents = dir(&mut fs, home, "Dokumenty", at(2026, 10, 1, 9));
    let contracts = dir(&mut fs, documents, "Smlouvy", at(2026, 9, 1, 9));
    for n in ["najemni-smlouva.pdf", "smlouva-internet.pdf", "pojistka-domacnost.pdf"] {
        file(&mut fs, contracts, n, rng.range(150_000, 600_000), at(2025, 9, 1, 9));
    }
    let school = dir(&mut fs, documents, "Škola", at(2026, 6, 20, 9));
    for n in ["referat.docx", "prihlaska.pdf", "rozvrh.pdf", "slohovka.docx", "vysvedceni.pdf"] {
        file(&mut fs, school, n, rng.range(40_000, 900_000), at(2026, 6, 20, 9));
    }
    file(&mut fs, documents, "rozpocet-2026.xlsx", 64_000, at(2026, 11, 28, 20));
    file(&mut fs, documents, "poznamky.txt", 4_000, at(2026, 12, 1, 8));
    file(&mut fs, documents, "recepty.pdf", 1_200_000, at(2025, 2, 11, 19));
    let projects = dir(&mut fs, home, "Projekty", at(2026, 10, 12, 9));
    let garden = dir(&mut fs, projects, "Zahrada", at(2026, 4, 12, 9));
    for (n, s) in [("plan-zahrady.pdf", 2_200_000), ("zahon-1.jpg", 3_100_000), ("zahon-2.jpg", 2_900_000), ("rostliny.xlsx", 48_000)] {
        file(&mut fs, garden, n, s, at(2026, 4, 12, 9));
    }
    let kitchen = dir(&mut fs, projects, "Kuchyně", at(2026, 10, 12, 9));
    for (n, s) in [("nabidka-kuchyne.pdf", 1_100_000), ("rozmery.txt", 2_000), ("inspirace.png", 4_800_000)] {
        file(&mut fs, kitchen, n, s, at(2026, 10, 12, 9));
    }
    let music = dir(&mut fs, home, "Hudba", at(2025, 5, 1, 9));
    for n in ["ukolebavka.mp3", "svatba-prvni-tanec.mp3", "koncert-zive.flac", "pisnicka-pro-babicku.m4a"] {
        file(&mut fs, music, n, rng.range(3_000_000, 40_000_000), at(2025, 5, 1, 9));
    }
    let videos = dir(&mut fs, home, "Videa", at(2026, 7, 1, 9));
    for (n, s) in [("koncert.mkv", 2_300_000_000u64), ("prvni-krucky.mp4", 310_000_000), ("vanocni-besidka.mov", 640_000_000)] {
        file(&mut fs, videos, n, s, at(2026, 7, 1, 9));
    }

    // ---------------- USB disk
    let usb = fs.add_root("USB disk", RootKind::Disk, at(2026, 11, 29, 9));
    let usb_docs = dir(&mut fs, usb, "Dokumenty", at(2026, 11, 29, 9));
    file(&mut fs, usb_docs, "prezentace.pptx", 13_100_000, at(2026, 11, 29, 9));
    file(&mut fs, usb_docs, "rozpocet.xlsx", 52_000, at(2026, 11, 29, 9));
    let backup = dir(&mut fs, usb, "Záloha telefonu", at(2026, 6, 1, 9));
    photos(&mut fs, backup, &mut rng, 5000, 200, 2026, 6, 1);
    file(&mut fs, usb, "stare-fotky.rar", 120_000_000, at(2023, 4, 4, 9));

    // ---------------- Síťový disk (share)
    let share = fs.add_root("Síťový disk", RootKind::Share, at(2026, 1, 1, 9));
    let sp = dir(&mut fs, share, "Fotky", at(2026, 12, 1, 9));
    let s24 = dir(&mut fs, sp, "2024", at(2024, 12, 31, 9));
    photos(&mut fs, s24, &mut rng, 412, 40, 2024, 7, 4);
    let s25 = dir(&mut fs, sp, "2025", at(2025, 12, 30, 9));
    photos(&mut fs, s25, &mut rng, 1100, 30, 2025, 3, 15);
    let s26 = dir(&mut fs, sp, "2026", at(2026, 12, 1, 9));
    let leto = dir(&mut fs, s26, "Léto", at(2026, 8, 30, 9));
    photos(&mut fs, leto, &mut rng, 1800, 45, 2026, 7, 10);
    let podzim = dir(&mut fs, s26, "Podzim", at(2026, 11, 21, 9));
    photos(&mut fs, podzim, &mut rng, 1900, 25, 2026, 10, 3);
    dir(&mut fs, s26, "Vánoce", at(2026, 12, 1, 9));
    file(&mut fs, s26, "IMG_1988.jpg", 2_900_000, at(2026, 1, 5, 12));
    file(&mut fs, s26, "IMG_1989.jpg", 3_100_000, at(2026, 1, 5, 12));
    let scans = dir(&mut fs, sp, "Skenované", at(2026, 6, 4, 9));
    for i in 1..=12 {
        file(&mut fs, scans, &format!("sken-{i:02}.png"), rng.range(4_000_000, 9_000_000), at(2026, 6, 4, 9));
    }
    file(&mut fs, sp, "album-babicka.pdf", 84_200_000, at(2026, 4, 12, 9));
    file(&mut fs, sp, "rodokmen.png", 6_400_000, at(2026, 2, 8, 9));
    let archive = dir(&mut fs, share, "Rodinný archiv", at(2020, 1, 1, 9));
    for n in ["svatba-1987.jpg", "dum-1992.jpg", "dopis-dedecek.pdf"] {
        let id = file(&mut fs, archive, n, rng.range(1_000_000, 5_000_000), at(2020, 1, 1, 9));
        fs.node_mut(id).mode = 0o444;
    }
    fs.node_mut(archive).mode = 0o555;
    for n in [share, sp, s24, s25, s26, leto, podzim, scans, archive] {
        fs.node_mut(n).owner = "rodina".into();
        fs.node_mut(n).group = "rodina".into();
    }

    Sample { fs, home, downloads, photos: photos_dir, projects, documents, usb, share, share_2026: s26 }
}
