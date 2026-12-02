//! Plan 5.4 and 5.5 as tests: every row of the tables has at least one test, and every
//! source/target combination outside the tables returns a hint.

use commander_core::filter::{Chip, FilterSpec};
use commander_core::fs::NodeId;
use commander_core::grammar::*;
use commander_core::model::{Model, PanelId, SortCol, TabHost, TabKind};
use commander_core::settings::*;
use commander_core::text::{Lang, Msg, render};
use commander_core::{practice_model, sample};

const L: PanelId = PanelId::Left;
const R: PanelId = PanelId::Right;

struct W {
    m: Model,
    s: sample::Sample,
}

/// Left panel in Stažené, right panel in Síťový disk › Fotky › 2026.
fn world() -> W {
    let s = sample::build();
    let mut m = practice_model(Lang::Cs);
    m.apply(Intent::PlaceTo { panel: L, place: s.downloads });
    m.apply(Intent::PlaceTo { panel: R, place: s.share });
    let fotky = child(&m, s.share, "Fotky");
    m.apply(Intent::EnterDir { panel: R, node: fotky });
    let y = child(&m, fotky, "2026");
    m.apply(Intent::EnterDir { panel: R, node: y });
    W { m, s }
}

fn child(m: &Model, dir: NodeId, name: &str) -> NodeId {
    m.fs.child_by_name(dir, name).unwrap_or_else(|| panic!("no {name}"))
}

fn dl(w: &W, name: &str) -> NodeId {
    child(&w.m, w.s.downloads, name)
}

fn mark(w: &mut W, p: PanelId, names: &[&str]) {
    let dir = w.m.target_dir(p).unwrap();
    let nodes: Vec<NodeId> = names.iter().map(|n| child(&w.m, dir, n)).collect();
    w.m.apply(Intent::SetMarks { panel: p, nodes, value: true });
}

fn res(w: &W, src: DragSource, dst: DropTarget) -> Resolution {
    resolve(&src, &dst, &w.m)
}

fn hint_key(r: &Resolution) -> &str {
    match r {
        Resolution::Hint(m) => &m.key,
        Resolution::Do(i) => panic!("expected a hint, got {i:?}"),
    }
}

fn intent(r: Resolution) -> Intent {
    match r {
        Resolution::Do(i) => i,
        Resolution::Hint(h) => panic!("expected an intent, got hint {}", h.key),
    }
}

fn tool(t: Tool) -> DragSource {
    DragSource::Tool(t)
}
fn copy() -> DragSource {
    DragSource::Verb(Verb::Copy(TransferSettings::default()))
}
fn mv() -> DragSource {
    DragSource::Verb(Verb::Move(TransferSettings::default()))
}
fn bg(p: PanelId) -> DropTarget {
    DropTarget::PanelBackground(p)
}
fn row(p: PanelId, node: NodeId) -> DropTarget {
    DropTarget::Row { panel: p, node }
}
fn imgs() -> Vec<String> {
    (2041..=2052).map(|i| format!("IMG_{i}.jpg")).collect()
}

fn sentence(w: &W, r: &Resolution) -> String {
    match r {
        Resolution::Do(i) => render(Lang::Cs, &describe(i, &w.m)),
        Resolution::Hint(h) => render(Lang::Cs, h),
    }
}

// ================================================================= 5.4 valid drops

#[test]
fn open_on_panel_opens_marked() {
    let mut w = world();
    assert_eq!(hint_key(&res(&w, tool(Tool::Open), bg(L))), "hint.mark_first");
    mark(&mut w, L, &["smlouva.pdf", "jizdenka.pdf"]);
    match intent(res(&w, tool(Tool::Open), bg(L))) {
        Intent::Open { items, .. } => assert_eq!(items.len(), 2),
        i => panic!("{i:?}"),
    }
}

#[test]
fn open_on_file_row_opens_that_file() {
    let w = world();
    let f = dl(&w, "dovolena.mp4");
    let r = res(&w, tool(Tool::Open), row(L, f));
    assert_eq!(sentence(&w, &r), "Otevřít dovolena.mp4");
    assert_eq!(intent(r), Intent::Open { panel: L, items: vec![f] });
}

#[test]
fn open_on_marked_row_opens_all_marked() {
    let mut w = world();
    mark(&mut w, L, &["smlouva.pdf", "jizdenka.pdf"]);
    let f = dl(&w, "smlouva.pdf");
    match intent(res(&w, tool(Tool::Open), row(L, f))) {
        Intent::Open { items, .. } => assert_eq!(items.len(), 2),
        i => panic!("{i:?}"),
    }
}

#[test]
fn open_on_folder_row_opens_its_files() {
    let mut w = world();
    let f = dl(&w, "Faktury");
    match intent(res(&w, tool(Tool::Open), row(L, f))) {
        Intent::Open { items, .. } => assert_eq!(items.len(), 7),
        i => panic!("{i:?}"),
    }
    // An empty folder
    let s26 = w.s.share_2026;
    let vanoce = child(&w.m, s26, "Vánoce");
    assert_eq!(hint_key(&res(&w, tool(Tool::Open), row(R, vanoce))), "hint.nothing_to_open");
    let _ = &mut w;
}

#[test]
fn filter_on_panel_adds_chip_and_marks() {
    let mut w = world();
    let r = res(&w, tool(Tool::Filter(FilterSpec::Images)), bg(L));
    assert_eq!(sentence(&w, &r), "Označit obrázky v tomto panelu");
    w.m.apply(intent(r));
    assert_eq!(w.m.marked(L).len(), 12);
}

#[test]
fn filter_on_folder_row_enters_and_filters() {
    let mut w = world();
    let f = dl(&w, "Faktury");
    let r = res(&w, tool(Tool::Filter(FilterSpec::Documents)), row(L, f));
    w.m.apply(intent(r));
    assert_eq!(w.m.target_dir(L), Some(f));
    assert_eq!(w.m.marked(L).len(), 7);
}

#[test]
fn same_type_on_file_adds_extension_chip() {
    let mut w = world();
    let f = dl(&w, "smlouva.pdf");
    let r = res(&w, tool(Tool::SameType), row(L, f));
    assert_eq!(intent(r.clone()), Intent::AddChip { panel: L, chip: Chip::Ext("pdf".into()), enter: None });
    w.m.apply(intent(r));
    assert_eq!(w.m.marked(L).len(), 2);
    assert_eq!(hint_key(&res(&w, tool(Tool::SameType), bg(L))), "hint.same_type_on_file");
}

#[test]
fn flat_on_panel_and_folder_row() {
    let mut w = world();
    w.m.apply(Intent::PlaceTo { panel: L, place: w.s.photos });
    w.m.apply(intent(res(&w, tool(Tool::Flat), bg(L))));
    assert!(w.m.rows(L).len() > 2500);
    assert!(w.m.rows(L).iter().all(|r| r.sub.is_some()));
    let mut w = world();
    let f = dl(&w, "Faktury");
    w.m.apply(intent(res(&w, tool(Tool::Flat), row(L, f))));
    assert_eq!(w.m.target_dir(L), Some(f));
    assert_eq!(w.m.rows(L).len(), 7);
}

#[test]
fn star_on_folder_row_tab_and_panel() {
    let mut w = world();
    let f = dl(&w, "Faktury");
    let r = res(&w, tool(Tool::Star), row(L, f));
    assert_eq!(sentence(&w, &r), "Přidat složku Faktury do oblíbených");
    w.m.apply(intent(r));
    assert!(w.m.favourites.contains(&f));
    assert_eq!(hint_key(&res(&w, tool(Tool::Star), row(L, f))), "hint.already_fav");
    let tab = w.m.tab(R).id;
    match intent(res(&w, tool(Tool::Star), DropTarget::TabHeader { panel: R, tab })) {
        Intent::Star { dir } => assert_eq!(dir, w.s.share_2026),
        i => panic!("{i:?}"),
    }
    match intent(res(&w, tool(Tool::Star), bg(L))) {
        Intent::Star { dir } => assert_eq!(dir, w.s.downloads),
        i => panic!("{i:?}"),
    }
}

#[test]
fn shelve_on_panel_row_and_empty_panel() {
    let mut w = world();
    assert_eq!(intent(res(&w, tool(Tool::Shelve(Default::default())), bg(L))), Intent::ShowShelf);
    let f = dl(&w, "smlouva.pdf");
    let r = res(&w, tool(Tool::Shelve(Default::default())), row(L, f));
    assert_eq!(sentence(&w, &r), "Odložit smlouva.pdf do Košíku 1");
    w.m.apply(intent(r));
    assert!(w.m.shelf.visible);
    mark(&mut w, L, &["IMG_2041.jpg", "IMG_2042.jpg", "pisnicka.mp3"]);
    let r = res(&w, tool(Tool::Shelve(Default::default())), bg(L));
    assert_eq!(sentence(&w, &r), "Odložit 3 soubory do Košíku 1");
    w.m.apply(intent(r));
    let b = w.m.open_basket.unwrap();
    assert_eq!(w.m.baskets[&b].items.len(), 4);
    // Already in the basket: not added twice.
    w.m.apply(intent(res(&w, tool(Tool::Shelve(Default::default())), row(L, f))));
    assert_eq!(w.m.baskets[&b].items.len(), 4);
}

#[test]
fn shelve_into_new_basket_is_one_shot() {
    let mut w = world();
    let f = dl(&w, "smlouva.pdf");
    w.m.apply(intent(res(&w, tool(Tool::Shelve(Default::default())), row(L, f))));
    let mut s = w.m.settings.clone();
    s.shelve.into = ShelveInto::New;
    w.m.apply(Intent::SetSettings(Box::new(s)));
    let g = dl(&w, "jizdenka.pdf");
    let r = res(&w, tool(Tool::Shelve(w.m.settings.shelve.clone())), row(L, g));
    assert_eq!(sentence(&w, &r), "Odložit jizdenka.pdf do nového košíku");
    w.m.apply(intent(r));
    w.m.apply(Intent::ClearOneShot);
    assert_eq!(w.m.settings.shelve.into, ShelveInto::Current);
    assert_eq!(w.m.shelf.tabs.len(), 2);
    // The new basket is now the open one.
    let open = w.m.open_basket.unwrap();
    assert_eq!(w.m.baskets[&open].items, vec![g]);
}

#[test]
fn new_folder_on_panel_and_folder_row() {
    let mut w = world();
    let r = res(&w, tool(Tool::NewFolder(FolderName::Ask)), bg(L));
    w.m.apply(intent(r));
    assert!(w.m.fs.child_by_name(w.s.downloads, "Nová složka").is_some());
    assert!(w.m.editing.is_some());
    w.m.apply(Intent::SetEditText { text: "Nákupy".into() });
    w.m.apply(Intent::CommitEdit);
    assert!(w.m.fs.child_by_name(w.s.downloads, "Nákupy").is_some());
    let f = dl(&w, "Faktury");
    w.m.apply(intent(res(&w, tool(Tool::NewFolder(FolderName::Today)), row(L, f))));
    assert!(w.m.fs.child_by_name(f, "2026-12-01").is_some());
}

#[test]
fn rename_on_row() {
    let mut w = world();
    let f = dl(&w, "smlouva.pdf");
    w.m.apply(intent(res(&w, tool(Tool::Rename), row(L, f))));
    w.m.apply(Intent::SetEditText { text: "a/b".into() });
    w.m.apply(Intent::CommitEdit);
    assert!(w.m.editing.is_some(), "forbidden character keeps the field open");
    w.m.apply(Intent::SetEditText { text: "smlouva-najem.pdf".into() });
    w.m.apply(Intent::CommitEdit);
    assert_eq!(w.m.fs.node(f).name, "smlouva-najem.pdf");
    assert_eq!(hint_key(&res(&w, tool(Tool::Rename), bg(L))), "hint.rename_on_row");
}

#[test]
fn pack_on_panel_and_row() {
    let mut w = world();
    let names = imgs();
    let refs: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
    mark(&mut w, L, &refs);
    let r = res(&w, tool(Tool::Pack(Default::default())), bg(L));
    assert_eq!(sentence(&w, &r), "Zabalit 12 souborů do Stažené.zip");
    w.m.apply(intent(r));
    let z = dl(&w, "Stažené.zip");
    assert_eq!(w.m.marked(L), vec![z], "the new archive is the only marked item");
    let f = dl(&w, "Faktury");
    let r = res(&w, tool(Tool::Pack(Default::default())), row(L, f));
    assert_eq!(sentence(&w, &r), "Zabalit Faktury do Faktury.zip");
}

#[test]
fn unpack_on_row_and_panel() {
    let mut w = world();
    let z = dl(&w, "fotky-z-vyletu.zip");
    let r = res(&w, tool(Tool::Unpack(Default::default())), row(L, z));
    assert_eq!(sentence(&w, &r), "Rozbalit do složky fotky-z-vyletu");
    w.m.apply(intent(r));
    let d = dl(&w, "fotky-z-vyletu");
    assert_eq!(w.m.fs.children(d).len(), 24, "single top folder: no double nesting");
    assert_eq!(w.m.marked(L), vec![d]);
    assert_eq!(hint_key(&res(&w, tool(Tool::Unpack(Default::default())), row(L, dl(&w, "smlouva.pdf")))), "hint.not_archive");
    // panel: marked archives only
    mark(&mut w, L, &["fotky-z-vyletu.zip", "smlouva.pdf"]);
    match intent(res(&w, tool(Tool::Unpack(Default::default())), bg(L))) {
        Intent::Unpack { archives, .. } => assert_eq!(archives, vec![z]),
        i => panic!("{i:?}"),
    }
}

#[test]
fn trash_on_panel_and_row() {
    let mut w = world();
    let f = dl(&w, "smlouva.pdf");
    let r = res(&w, tool(Tool::Trash), row(L, f));
    assert_eq!(sentence(&w, &r), "Dát smlouva.pdf do koše");
    w.m.apply(intent(r));
    assert!(!w.m.fs.alive(f));
    mark(&mut w, L, &["IMG_2049.jpg", "IMG_2050.jpg", "IMG_2051.jpg", "IMG_2052.jpg"]);
    let r = res(&w, tool(Tool::Trash), bg(L));
    assert_eq!(sentence(&w, &r), "Dát 4 soubory do koše");
    w.m.apply(intent(r));
    assert_eq!(w.m.marked(L).len(), 0);
    assert!(w.m.sheet.is_none());
}

#[test]
fn trash_with_folder_asks_first() {
    let mut w = world();
    let f = dl(&w, "Faktury");
    w.m.apply(intent(res(&w, tool(Tool::Trash), row(L, f))));
    assert!(w.m.sheet.is_some());
    assert!(w.m.fs.alive(f));
    w.m.apply(Intent::ConfirmSheet);
    assert!(!w.m.fs.alive(f));
}

#[test]
fn trash_in_basket_tab_only_unshelves() {
    let mut w = world();
    let f = dl(&w, "smlouva.pdf");
    w.m.apply(intent(res(&w, tool(Tool::Shelve(Default::default())), row(L, f))));
    let b = w.m.open_basket.unwrap();
    w.m.apply(Intent::BasketToPanel { basket: b, panel: R, index: None });
    let r = res(&w, tool(Tool::Trash), bg(R));
    assert!(matches!(r, Resolution::Do(Intent::Unshelve { .. })));
    w.m.apply(intent(r));
    assert!(w.m.fs.alive(f), "the file stays");
    assert!(w.m.baskets[&b].items.is_empty());
    let r = res(&w, tool(Tool::Trash), row(R, f));
    assert!(matches!(r, Resolution::Do(Intent::Unshelve { .. })));
}

#[test]
fn trash_on_place_chip_removes_favourite() {
    let mut w = world();
    let f = dl(&w, "Faktury");
    w.m.apply(Intent::Star { dir: f });
    let r = res(&w, tool(Tool::Trash), DropTarget::PlaceChip(f));
    w.m.apply(intent(r));
    assert!(!w.m.favourites.contains(&f));
    assert!(w.m.fs.alive(f));
    assert_eq!(hint_key(&res(&w, tool(Tool::Trash), DropTarget::PlaceChip(w.m.home))), "hint.cant_remove_place");
    assert_eq!(hint_key(&res(&w, tool(Tool::Trash), DropTarget::PlaceChip(w.s.usb))), "hint.cant_remove_place");
    assert!(matches!(res(&w, tool(Tool::Trash), DropTarget::PlaceChip(w.s.share)), Resolution::Do(Intent::RemovePlace { .. })));
}

#[test]
fn perms_and_owner_on_panel_and_row() {
    let mut w = world();
    let f = dl(&w, "smlouva.pdf");
    assert!(matches!(res(&w, tool(Tool::Perms(Default::default())), row(L, f)), Resolution::Do(Intent::Perms { .. })));
    assert_eq!(hint_key(&res(&w, tool(Tool::Perms(Default::default())), bg(L))), "hint.mark_first");
    mark(&mut w, L, &["smlouva.pdf"]);
    assert!(matches!(res(&w, tool(Tool::Perms(Default::default())), bg(L)), Resolution::Do(Intent::Perms { .. })));
    let owner = OwnerSettings { group: Some("rodina".into()), ..Default::default() };
    assert!(matches!(res(&w, tool(Tool::Owner(owner.clone())), bg(L)), Resolution::Do(Intent::Owner { .. })));
    assert!(matches!(res(&w, tool(Tool::Owner(owner)), row(L, f)), Resolution::Do(Intent::Owner { .. })));
    // apply perms and undo
    let before = w.m.fs.node(f).mode;
    let s = PermSettings { spec: PermSpec::Preset(PermPreset::OnlyMe), ..Default::default() };
    w.m.apply(intent(res(&w, tool(Tool::Perms(s)), row(L, f))));
    assert_eq!(w.m.fs.node(f).mode, 0o600);
    w.m.apply(Intent::Undo);
    assert_eq!(w.m.fs.node(f).mode, before);
}

#[test]
fn copy_to_other_panel() {
    let mut w = world();
    let names = imgs();
    let refs: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
    mark(&mut w, L, &refs);
    let r = res(&w, copy(), bg(R));
    assert_eq!(sentence(&w, &r), "Zkopírovat 12 souborů ze složky Stažené sem");
    w.m.apply(intent(r));
    assert_eq!(w.m.fs.children(w.s.share_2026).len(), 5 + 12);
    assert_eq!(w.m.tr(w.m.notice.as_ref().unwrap()), "Hotovo: zkopírováno 12 souborů");
}

#[test]
fn move_onto_folder_row_and_tab() {
    let mut w = world();
    let names = imgs();
    let refs: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
    mark(&mut w, L, &refs);
    let podzim = child(&w.m, w.s.share_2026, "Podzim");
    let r = res(&w, mv(), row(R, podzim));
    assert_eq!(sentence(&w, &r), "Přesunout 12 souborů ze složky Stažené do složky Podzim");
    match intent(r) {
        Intent::Transfer { dst, mv, .. } => {
            assert_eq!(dst, podzim);
            assert!(mv);
        }
        i => panic!("{i:?}"),
    }
    let tab = w.m.tab(R).id;
    match intent(res(&w, mv(), DropTarget::TabHeader { panel: R, tab })) {
        Intent::Transfer { dst, .. } => assert_eq!(dst, w.s.share_2026),
        i => panic!("{i:?}"),
    }
}

#[test]
fn sync_on_panel_and_folder_row() {
    let w = world();
    let s = DragSource::Verb(Verb::Sync(Default::default()));
    assert!(matches!(res(&w, s.clone(), bg(R)), Resolution::Do(Intent::Sync { .. })));
    let podzim = child(&w.m, w.s.share_2026, "Podzim");
    match intent(res(&w, s.clone(), row(R, podzim))) {
        Intent::Sync { src_dir, dst, .. } => {
            assert_eq!(src_dir, w.s.downloads);
            assert_eq!(dst, podzim);
        }
        i => panic!("{i:?}"),
    }
    let mirror = SyncSettings { delete_extra: true, ..Default::default() };
    let r = res(&w, DragSource::Verb(Verb::Sync(mirror)), bg(R));
    assert!(sentence(&w, &r).contains("smazat, co tu je navíc"));
}

#[test]
fn place_on_panel_and_plus() {
    let mut w = world();
    let r = res(&w, DragSource::Place(w.s.usb), bg(R));
    w.m.apply(intent(r));
    assert_eq!(w.m.target_dir(R), Some(w.s.usb));
    let n = w.m.panel(L).tabs.len();
    w.m.apply(intent(res(&w, DragSource::Place(w.s.usb), DropTarget::TabPlus(L))));
    assert_eq!(w.m.panel(L).tabs.len(), n + 1);
    assert_eq!(w.m.target_dir(L), Some(w.s.usb));
}

#[test]
fn favourite_reorder() {
    let mut w = world();
    w.m.apply(Intent::Star { dir: w.s.downloads });
    w.m.apply(Intent::Star { dir: w.s.photos });
    w.m.apply(intent(res(&w, DragSource::Place(w.s.photos), DropTarget::PlaceList { index: 0 })));
    assert_eq!(w.m.favourites, vec![w.s.photos, w.s.downloads]);
}

#[test]
fn tabs_reorder_and_move_to_other_panel() {
    let mut w = world();
    w.m.apply(Intent::NewTab { panel: L });
    let t = w.m.panel(L).tabs[1].id;
    w.m.apply(intent(res(&w, DragSource::Tab { panel: L, tab: t }, DropTarget::TabStrip { host: TabHost::Panel(L), index: 0 })));
    assert_eq!(w.m.panel(L).tabs[0].id, t);
    w.m.apply(intent(res(&w, DragSource::Tab { panel: L, tab: t }, bg(R))));
    assert_eq!(w.m.panel(R).tabs.len(), 2);
    assert_eq!(w.m.panel(L).tabs.len(), 1);
}

#[test]
fn basket_tab_into_panel_and_back() {
    let mut w = world();
    let f = dl(&w, "smlouva.pdf");
    w.m.apply(intent(res(&w, tool(Tool::Shelve(Default::default())), row(L, f))));
    let b = w.m.open_basket.unwrap();
    let r = res(&w, DragSource::BasketTab { from: TabHost::Shelf, basket: b }, bg(L));
    assert_eq!(sentence(&w, &r), "Otevřít Košík 1 v tomto panelu");
    w.m.apply(intent(r));
    assert!(w.m.shelf.tabs.is_empty());
    assert_eq!(w.m.active_basket(L), Some(b));
    assert_eq!(w.m.marked(L), vec![f], "everything in a basket starts marked");
    let r = res(&w, DragSource::BasketTab { from: TabHost::Panel(L), basket: b }, DropTarget::ShelfWindow);
    w.m.apply(intent(r));
    assert_eq!(w.m.shelf.tabs, vec![b]);
    assert!(w.m.active_basket(L).is_none());
}

#[test]
fn verb_from_basket_tab_closes_it_into_history() {
    let mut w = world();
    for n in ["smlouva.pdf", "jizdenka.pdf"] {
        let f = dl(&w, n);
        w.m.apply(intent(res(&w, tool(Tool::Shelve(Default::default())), row(L, f))));
    }
    let b = w.m.open_basket.unwrap();
    w.m.apply(Intent::BasketToPanel { basket: b, panel: L, index: None });
    let j = dl(&w, "jizdenka.pdf");
    w.m.apply(Intent::ToggleMark { panel: L, node: j });
    let r = res(&w, mv(), bg(R));
    assert_eq!(sentence(&w, &r), "Přesunout 1 soubor z Košíku 1 sem");
    w.m.apply(intent(r));
    assert!(w.m.active_basket(L).is_none());
    assert_eq!(w.m.basket_history, vec![b]);
    assert!(w.m.fs.child_by_name(w.s.share_2026, "smlouva.pdf").is_some());
    assert!(w.m.fs.alive(j) && w.m.fs.node(j).parent == Some(w.s.downloads));
}

#[test]
fn filter_chip_dropped_elsewhere_is_removed() {
    let mut w = world();
    w.m.apply(Intent::AddChip { panel: L, chip: Chip::Filter(FilterSpec::Images), enter: None });
    assert_eq!(hint_key(&res(&w, DragSource::FilterChip { panel: L, chip: 0 }, DropTarget::ChipRow(L))), "hint.cant_drop");
    w.m.apply(intent(res(&w, DragSource::FilterChip { panel: L, chip: 0 }, DropTarget::Nowhere)));
    assert!(w.m.marked(L).is_empty());
}

// ================================================================= 5.4 hints

#[test]
fn hints_from_the_table() {
    let mut w = world();
    // verb, nothing marked in the other panel
    assert_eq!(hint_key(&res(&w, copy(), bg(R))), "hint.mark_other_first");
    // verb on a basket tab
    let f = dl(&w, "smlouva.pdf");
    w.m.apply(intent(res(&w, tool(Tool::Shelve(Default::default())), row(L, f))));
    let b = w.m.open_basket.unwrap();
    w.m.apply(Intent::BasketToPanel { basket: b, panel: R, index: None });
    mark(&mut w, L, &["jizdenka.pdf"]);
    assert_eq!(hint_key(&res(&w, copy(), bg(R))), "hint.basket_not_folder");
    // sync from a basket tab
    assert_eq!(hint_key(&res(&w, DragSource::Verb(Verb::Sync(Default::default())), bg(L))), "hint.sync_folders_only");
    // tools that need a folder, in a basket tab
    for t in [Tool::Flat, Tool::NewFolder(FolderName::Ask), Tool::Rename, Tool::Pack(Default::default()), Tool::Unpack(Default::default())]
    {
        assert_eq!(hint_key(&res(&w, tool(t), bg(R))), "hint.folder_only");
    }
    assert_eq!(hint_key(&res(&w, tool(Tool::Perms(Default::default())), bg(R))), "hint.folder_only");
    assert_eq!(hint_key(&res(&w, tool(Tool::Shelve(Default::default())), bg(R))), "hint.already_shelved");
    // a command or place on the shelf window
    assert_eq!(hint_key(&res(&w, copy(), DropTarget::ShelfWindow)), "hint.basket_first");
    assert_eq!(hint_key(&res(&w, tool(Tool::Open), DropTarget::ShelfWindow)), "hint.basket_first");
    assert_eq!(hint_key(&res(&w, DragSource::Place(w.s.usb), DropTarget::ShelfWindow)), "hint.basket_first");
    // a basket tab dropped outside the app windows
    assert_eq!(
        hint_key(&res(&w, DragSource::BasketTab { from: TabHost::Panel(R), basket: b }, DropTarget::Nowhere)),
        "hint.basket_to_panel"
    );
}

#[test]
fn hint_same_folder_and_into_itself() {
    let mut w = world();
    mark(&mut w, L, &["Faktury"]);
    w.m.apply(Intent::PlaceTo { panel: R, place: w.s.downloads });
    assert_eq!(hint_key(&res(&w, copy(), bg(R))), "hint.already_here");
    let f = dl(&w, "Faktury");
    assert_eq!(hint_key(&res(&w, mv(), row(R, f))), "hint.into_self");
}

#[test]
fn hint_read_only_target() {
    let mut w = world();
    mark(&mut w, L, &["smlouva.pdf"]);
    let a = child(&w.m, w.s.share, "Rodinný archiv");
    w.m.apply(Intent::PlaceTo { panel: R, place: w.s.share });
    assert_eq!(hint_key(&res(&w, copy(), row(R, a))), "hint.readonly");
}

#[test]
fn hint_bulk_tool_without_marks() {
    let w = world();
    for t in [Tool::Open, Tool::Pack(Default::default()), Tool::Trash, Tool::Perms(Default::default())] {
        assert_eq!(hint_key(&res(&w, tool(t), bg(L))), "hint.mark_first");
    }
    assert_eq!(hint_key(&res(&w, tool(Tool::Unpack(Default::default())), bg(L))), "hint.mark_archive");
}

#[test]
fn hint_rar_and_other_panel_readonly() {
    let mut w = world();
    w.m.apply(Intent::PlaceTo { panel: L, place: w.s.usb });
    let rar = child(&w.m, w.s.usb, "stare-fotky.rar");
    assert_eq!(hint_key(&res(&w, tool(Tool::Unpack(Default::default())), row(L, rar))), "hint.rar");
    let a = child(&w.m, w.s.share, "Rodinný archiv");
    w.m.apply(Intent::PlaceTo { panel: R, place: a });
    let s = PackSettings { output: PackOutput::OtherPanel, ..Default::default() };
    let docs = child(&w.m, w.s.usb, "Dokumenty");
    assert_eq!(hint_key(&res(&w, tool(Tool::Pack(s)), row(L, docs))), "hint.other_readonly");
}

#[test]
fn hint_owner_without_choice() {
    let w = world();
    let f = dl(&w, "smlouva.pdf");
    assert_eq!(hint_key(&res(&w, tool(Tool::Owner(Default::default())), row(L, f))), "hint.owner_none");
}

#[test]
fn hint_place_on_command_and_tabs() {
    let mut w = world();
    assert_eq!(hint_key(&res(&w, DragSource::Place(w.s.usb), DropTarget::Commands)), "hint.drop_in_panel");
    let t = w.m.tab(L).id;
    assert_eq!(hint_key(&res(&w, DragSource::Tab { panel: L, tab: t }, DropTarget::ShelfWindow)), "hint.shelf_baskets_only");
    assert_eq!(hint_key(&res(&w, DragSource::Tab { panel: L, tab: t }, bg(R))), "hint.last_folder_tab");
    w.m.apply(Intent::NewTab { panel: L });
    assert!(matches!(res(&w, DragSource::Tab { panel: L, tab: t }, bg(R)), Resolution::Do(_)));
}

#[test]
fn every_other_combination_is_a_hint_and_never_panics() {
    let mut w = world();
    mark(&mut w, L, &["smlouva.pdf", "Faktury"]);
    let f = dl(&w, "smlouva.pdf");
    let sources = vec![
        tool(Tool::Open),
        tool(Tool::Filter(FilterSpec::Images)),
        tool(Tool::SameType),
        tool(Tool::Flat),
        tool(Tool::Star),
        tool(Tool::Shelve(Default::default())),
        tool(Tool::NewFolder(FolderName::Ask)),
        tool(Tool::Rename),
        tool(Tool::Pack(Default::default())),
        tool(Tool::Unpack(Default::default())),
        tool(Tool::Trash),
        tool(Tool::Perms(Default::default())),
        tool(Tool::Owner(OwnerSettings { user: Some("ja".into()), ..Default::default() })),
        copy(),
        mv(),
        DragSource::Verb(Verb::Sync(Default::default())),
        DragSource::Place(w.s.usb),
        DragSource::Tab { panel: L, tab: w.m.tab(L).id },
        DragSource::FilterChip { panel: L, chip: 0 },
    ];
    let tab_r = w.m.tab(R).id;
    let targets = vec![
        bg(L),
        bg(R),
        row(L, f),
        row(R, w.m.fs.children(w.s.share_2026)[0]),
        DropTarget::TabHeader { panel: R, tab: tab_r },
        DropTarget::TabStrip { host: TabHost::Panel(R), index: 0 },
        DropTarget::TabStrip { host: TabHost::Shelf, index: 0 },
        DropTarget::TabPlus(R),
        DropTarget::PlaceChip(w.s.share),
        DropTarget::PlaceList { index: 0 },
        DropTarget::ShelfWindow,
        DropTarget::Commands,
        DropTarget::ChipRow(R),
        DropTarget::Nowhere,
    ];
    for s in &sources {
        for t in &targets {
            let r = resolve(s, t, &w.m);
            let allowed = match (s, t, &r) {
                (_, _, Resolution::Hint(h)) => {
                    assert!(commander_core::text::has(Lang::Cs, &h.key), "missing text {}", h.key);
                    true
                }
                (DragSource::Tool(_) | DragSource::Verb(_), DropTarget::PanelBackground(_) | DropTarget::Row { .. }, _) => true,
                (DragSource::Verb(_) | DragSource::Tool(Tool::Star), DropTarget::TabHeader { .. }, _) => true,
                (DragSource::Tool(Tool::Trash), DropTarget::PlaceChip(_), _) => true,
                (
                    DragSource::Place(_),
                    DropTarget::PanelBackground(_)
                    | DropTarget::Row { .. }
                    | DropTarget::TabHeader { .. }
                    | DropTarget::TabStrip { .. }
                    | DropTarget::TabPlus(_)
                    | DropTarget::ChipRow(_),
                    _,
                ) => true,
                (DragSource::Tab { .. }, _, _) => true,
                (DragSource::FilterChip { .. }, _, _) => true,
                _ => false,
            };
            assert!(allowed, "{s:?} on {t:?} gave {r:?}");
            if let Resolution::Do(i) = &r {
                let text = render(Lang::Cs, &describe(i, &w.m));
                assert!(!text.contains('‹'), "missing text in {text}");
                let text = render(Lang::En, &describe(i, &w.m));
                assert!(!text.contains('‹'), "missing text in {text}");
            }
        }
    }
}

// ================================================================= sentences name options

#[test]
fn sentence_names_non_default_and_dangerous_options() {
    let mut w = world();
    mark(&mut w, L, &["smlouva.pdf"]);
    let skip = DragSource::Verb(Verb::Copy(TransferSettings { on_conflict: OnConflict::Skip }));
    assert!(sentence(&w, &res(&w, skip, bg(R))).contains("stejné názvy přeskočit"));
    let rep = DragSource::Verb(Verb::Copy(TransferSettings { on_conflict: OnConflict::Replace }));
    assert!(sentence(&w, &res(&w, rep, bg(R))).contains("nahradit stejné názvy"));
    let p = PackSettings { trash_originals: true, output: PackOutput::OtherPanel, ..Default::default() };
    let s = sentence(&w, &res(&w, tool(Tool::Pack(p)), bg(L)));
    assert!(s.contains("v druhém panelu") && s.contains("originály dát do koše"), "{s}");
    let u = UnpackSettings { trash_archive: true, on_conflict: OnConflict::Skip, into: UnpackInto::DirectlyHere };
    let z = dl(&w, "fotky-z-vyletu.zip");
    let s = sentence(&w, &res(&w, tool(Tool::Unpack(u)), row(L, z)));
    assert!(s.contains("přímo sem") && s.contains("přeskočit") && s.contains("archiv dát do koše"), "{s}");
    let nf = sentence(&w, &res(&w, tool(Tool::NewFolder(FolderName::Today)), bg(L)));
    assert!(nf.contains("2026-12-01"), "{nf}");
    let perms = PermSettings { recursive: true, ..Default::default() };
    assert!(sentence(&w, &res(&w, tool(Tool::Perms(perms)), bg(L))).contains("včetně obsahu"));
}

#[test]
fn dangerous_option_resets_after_use() {
    let mut w = world();
    let mut s = w.m.settings.clone();
    s.copy.on_conflict = OnConflict::Replace;
    w.m.apply(Intent::SetSettings(Box::new(s)));
    mark(&mut w, L, &["smlouva.pdf"]);
    let r = res(&w, DragSource::Verb(Verb::Copy(w.m.settings.copy.clone())), bg(R));
    w.m.apply(intent(r));
    w.m.apply(Intent::ClearOneShot);
    assert_eq!(w.m.settings.copy.on_conflict, OnConflict::KeepBoth);
}

// ================================================================= 5.5 clicks

#[test]
fn clicks_mark_enter_back() {
    let mut w = world();
    let f = dl(&w, "smlouva.pdf");
    w.m.apply(Intent::ToggleMark { panel: L, node: f });
    assert_eq!(w.m.marked(L), vec![f]);
    w.m.apply(Intent::ToggleMark { panel: L, node: f });
    assert!(w.m.marked(L).is_empty());
    // folder checkbox
    let d = dl(&w, "Faktury");
    w.m.apply(Intent::ToggleMark { panel: L, node: d });
    assert_eq!(w.m.marked(L), vec![d]);
    // enter, back restores the marks of that time
    w.m.apply(Intent::EnterDir { panel: L, node: d });
    assert_eq!(w.m.path_label(L), "Stažené › Faktury");
    assert!(w.m.marked(L).is_empty());
    w.m.apply(Intent::Back { panel: L });
    assert_eq!(w.m.marked(L), vec![d]);
}

#[test]
fn no_way_up_above_the_root() {
    let mut w = world();
    // root of the left tab is Stažené; the back history only holds where the user was
    w.m.apply(Intent::Back { panel: L });
    w.m.apply(Intent::Back { panel: L });
    w.m.apply(Intent::Back { panel: L });
    let p = w.m.folder(L).unwrap();
    assert!(w.m.fs.is_ancestor_or_self(p.root, p.dir));
    // rows never contain the parent
    let parent = w.m.fs.node(p.dir).parent;
    assert!(w.m.rows(L).iter().all(|r| Some(r.node) != parent));
}

#[test]
fn star_toggle_and_path_field() {
    let mut w = world();
    w.m.apply(Intent::ToggleStar { panel: L });
    assert!(w.m.favourites.contains(&w.s.downloads));
    w.m.apply(Intent::ToggleStar { panel: L });
    assert!(!w.m.favourites.contains(&w.s.downloads));
    w.m.apply(Intent::OpenFavPath { side: R });
    w.m.apply(Intent::SetEditText { text: "~/Dokumenty/Neni".into() });
    w.m.apply(Intent::CommitEdit);
    assert!(w.m.editing.is_some(), "stays open with a sentence");
    w.m.apply(Intent::SetEditText { text: "~/Dokumenty/Smlouvy".into() });
    w.m.apply(Intent::CommitEdit);
    assert!(w.m.editing.is_none());
    assert_eq!(w.m.favourites.len(), 1);
    w.m.apply(Intent::OpenFavPath { side: R });
    w.m.apply(Intent::CancelEdit);
    assert!(w.m.editing.is_none());
}

#[test]
fn place_click_opens_in_its_panel() {
    let mut w = world();
    w.m.apply(Intent::ClickPlace { side: R, place: w.s.usb });
    assert_eq!(w.m.target_dir(R), Some(w.s.usb));
    assert_eq!(w.m.folder(R).unwrap().root, w.s.usb);
}

#[test]
fn tabs_new_close_sort() {
    let mut w = world();
    w.m.apply(Intent::CloseTab { panel: L, index: 0 });
    assert_eq!(w.m.panel(L).tabs.len(), 1, "the last folder tab stays");
    w.m.apply(Intent::NewTab { panel: L });
    assert_eq!(w.m.target_dir(L), Some(w.s.downloads));
    assert_eq!(w.m.panel(L).active, 1);
    w.m.apply(Intent::SelectTab { panel: L, index: 0 });
    w.m.apply(Intent::CloseTab { panel: L, index: 1 });
    assert_eq!(w.m.panel(L).tabs.len(), 1);
    w.m.apply(Intent::SortBy { panel: L, col: SortCol::Size });
    let rows = w.m.rows(L);
    let files: Vec<_> = rows.iter().filter(|r| !w.m.fs.node(r.node).is_dir()).collect();
    assert!(w.m.fs.node(files[0].node).size() <= w.m.fs.node(files[files.len() - 1].node).size());
    w.m.apply(Intent::SortBy { panel: L, col: SortCol::Size });
    assert!(w.m.tab(L).sort.desc);
}

#[test]
fn counter_clear_and_only_marked() {
    let mut w = world();
    mark(&mut w, L, &["smlouva.pdf", "jizdenka.pdf"]);
    w.m.apply(Intent::ToggleOnlyMarked { panel: L });
    assert_eq!(w.m.rows(L).len(), 2);
    w.m.apply(Intent::ClearMarks { panel: L });
    assert!(w.m.marked(L).is_empty());
}

#[test]
fn shelf_window_clicks() {
    let mut w = world();
    w.m.apply(Intent::NewBasket);
    let b1 = w.m.open_basket.unwrap();
    let f = dl(&w, "smlouva.pdf");
    w.m.apply(intent(res(&w, tool(Tool::Shelve(Default::default())), row(L, f))));
    assert_eq!(w.m.baskets[&b1].items, vec![f]);
    w.m.apply(Intent::RemoveFromBasket { basket: b1, node: f });
    assert!(w.m.baskets[&b1].items.is_empty());
    w.m.apply(Intent::CloseShelfTab { basket: b1 });
    assert_eq!(w.m.basket_history, vec![b1]);
    w.m.apply(Intent::RestoreBasket { basket: b1 });
    assert_eq!(w.m.shelf.tabs, vec![b1]);
    w.m.apply(Intent::HideShelf);
    assert!(!w.m.shelf.visible);
    assert_eq!(w.m.shelf.tabs, vec![b1], "baskets stay");
}

#[test]
fn closing_a_basket_tab_saves_it() {
    let mut w = world();
    let f = dl(&w, "smlouva.pdf");
    w.m.apply(intent(res(&w, tool(Tool::Shelve(Default::default())), row(L, f))));
    let b = w.m.open_basket.unwrap();
    w.m.apply(Intent::BasketToPanel { basket: b, panel: R, index: None });
    let i = w.m.panel(R).active;
    w.m.apply(Intent::CloseTab { panel: R, index: i });
    assert_eq!(w.m.basket_history, vec![b]);
    assert!(matches!(w.m.tab(R).kind, TabKind::Folder { .. }));
}

#[test]
fn undo_five_operations() {
    let mut w = world();
    let before = w.m.fs.fingerprint();
    mark(&mut w, L, &["smlouva.pdf"]);
    w.m.apply(intent(res(&w, copy(), bg(R))));
    w.m.apply(intent(res(&w, tool(Tool::Trash), row(L, dl(&w, "jizdenka.pdf")))));
    w.m.apply(intent(res(&w, tool(Tool::NewFolder(FolderName::Today)), bg(L))));
    w.m.apply(intent(res(&w, tool(Tool::Pack(Default::default())), row(L, dl(&w, "Návody")))));
    w.m.apply(intent(res(&w, tool(Tool::Unpack(Default::default())), row(L, dl(&w, "fotky-z-vyletu.zip")))));
    for _ in 0..5 {
        w.m.apply(Intent::Undo);
    }
    assert_eq!(before, w.m.fs.fingerprint());
}

#[test]
fn undo_is_grey_when_files_changed() {
    let mut w = world();
    mark(&mut w, L, &["smlouva.pdf"]);
    w.m.apply(intent(res(&w, copy(), bg(R))));
    let c = child(&w.m, w.s.share_2026, "smlouva.pdf");
    // somebody else removes the copy
    w.m.fs.trash(c);
    assert!(w.m.can_undo().is_none());
}

#[test]
fn conflicts_follow_settings() {
    let mut w = world();
    // IMG_1988.jpg exists on both sides
    w.m.apply(Intent::PlaceTo { panel: L, place: w.s.photos });
    let y = child(&w.m, w.s.photos, "2026");
    w.m.apply(Intent::EnterDir { panel: L, node: y });
    mark(&mut w, L, &["IMG_1988.jpg"]);
    w.m.apply(intent(res(&w, copy(), bg(R))));
    assert!(w.m.fs.child_by_name(w.s.share_2026, "IMG_1988 (2).jpg").is_some());
    let s = DragSource::Verb(Verb::Copy(TransferSettings { on_conflict: OnConflict::Skip }));
    let n = w.m.fs.children(w.s.share_2026).len();
    w.m.apply(intent(res(&w, s, bg(R))));
    assert_eq!(w.m.fs.children(w.s.share_2026).len(), n);
    let s = DragSource::Verb(Verb::Copy(TransferSettings { on_conflict: OnConflict::Replace }));
    let old = child(&w.m, w.s.share_2026, "IMG_1988.jpg");
    w.m.apply(intent(res(&w, s, bg(R))));
    let new = child(&w.m, w.s.share_2026, "IMG_1988.jpg");
    assert_ne!(old, new);
    assert!(!w.m.fs.alive(old), "the replaced file went to the trash");
    w.m.apply(Intent::Undo);
    assert_eq!(child(&w.m, w.s.share_2026, "IMG_1988.jpg"), old);
}

#[test]
fn all_messages_render_in_both_languages() {
    let w = world();
    for lang in [Lang::Cs, Lang::En] {
        for k in ["hint.files_dont_drag", "hint.later", "notice.open_later"] {
            assert!(!render(lang, &Msg::new(k)).contains('‹'));
        }
    }
    let _ = w;
}
