//! Fixed scenes over the practice data for `cargo xtask shots` (plan 13). Deterministic:
//! no real files, fixed clock, the pointer is placed on a named drop target.

use crate::{ActionId, CommanderUi, Prefs};
use commander_core::filter::{Chip, FilterSpec};
use commander_core::fs::NodeId;
use commander_core::grammar::{DragSource, DropTarget, Intent, Tool};
use commander_core::model::{Model, PanelId};
use commander_core::text::{Lang, Msg};
use commander_core::{practice_model, sample};

pub const NAMES: [&str; 15] = [
    "okno",
    "oznacovani",
    "naplocho",
    "filtr",
    "kopie",
    "do-slozky",
    "predvolby",
    "odlozit",
    "kosik",
    "nelze",
    "nastaveni",
    "oblibene",
    "srovnat",
    "galerie",
    "nahled",
];

/// Where the fake pointer is in a scene.
#[derive(Clone, Debug)]
pub enum DemoPointer {
    /// Centre of the first registered rect for this target, nudged by an offset.
    Target(DropTarget, f32, f32),
}

const L: PanelId = PanelId::Left;
const R: PanelId = PanelId::Right;

fn child(m: &Model, dir: NodeId, name: &str) -> NodeId {
    m.fs.child_by_name(dir, name).expect(name)
}

fn base(lang: Lang) -> (CommanderUi, sample::Sample) {
    let s = sample::build();
    let mut m = practice_model(lang);
    for f in [s.downloads, s.photos, s.projects] {
        m.apply(Intent::Star { dir: f });
    }
    m.apply(Intent::PlaceTo { panel: L, place: s.downloads });
    m.apply(Intent::PlaceTo { panel: R, place: s.share });
    let fotky = child(&m, s.share, "Fotky");
    m.apply(Intent::EnterDir { panel: R, node: fotky });
    m.apply(Intent::EnterDir { panel: R, node: s.share_2026 });
    let mut ui = CommanderUi::new(m, Prefs { tour_done: true, ..Default::default() });
    ui.frozen = true;
    (ui, s)
}

fn mark(ui: &mut CommanderUi, p: PanelId, names: &[&str]) {
    let dir = ui.model.target_dir(p).unwrap();
    let nodes: Vec<NodeId> = names.iter().map(|n| child(&ui.model, dir, n)).collect();
    ui.model.apply(Intent::SetMarks { panel: p, nodes, value: true });
}

fn imgs(n: usize) -> Vec<String> {
    (2041..2041 + n).map(|i| format!("IMG_{i}.jpg")).collect()
}

pub fn build(name: &str, lang: Lang) -> Option<CommanderUi> {
    let (mut ui, s) = base(lang);
    let names12 = imgs(12);
    let refs12: Vec<&str> = names12.iter().map(|x| x.as_str()).collect();
    match name {
        "okno" => {
            ui.model.notice = Some(Msg::new("notice.copied").m("things", Msg::new("count.files").n(12)));
        }
        "oznacovani" => {
            mark(&mut ui, L, &refs12[..5]);
        }
        "naplocho" => {
            ui.model.apply(Intent::PlaceTo { panel: L, place: s.photos });
            ui.model.apply(Intent::Flat { panel: L, enter: None });
            ui.model.apply(Intent::AddChip { panel: L, chip: Chip::Filter(FilterSpec::Images), enter: None });
        }
        "filtr" => {
            ui.set_demo_drag(ActionId::Filter.source(&ui.model.settings).unwrap());
            ui.demo_pointer = Some(DemoPointer::Target(DropTarget::PanelBackground(L), 0.0, 120.0));
        }
        "kopie" => {
            mark(&mut ui, L, &refs12);
            ui.set_demo_drag(ActionId::Copy.source(&ui.model.settings).unwrap());
            ui.demo_pointer = Some(DemoPointer::Target(DropTarget::PanelBackground(R), 0.0, 120.0));
        }
        "do-slozky" => {
            mark(&mut ui, L, &refs12);
            let podzim = child(&ui.model, s.share_2026, "Podzim");
            ui.set_demo_drag(ActionId::Move.source(&ui.model.settings).unwrap());
            ui.demo_pointer = Some(DemoPointer::Target(DropTarget::Row { panel: R, node: podzim }, -60.0, 0.0));
        }
        "predvolby" => {
            mark(&mut ui, L, &refs12);
            ui.open_form(Some(ActionId::Sync));
        }
        "odlozit" => {
            for n in ["jizdenka.pdf", "pisnicka.mp3"] {
                let f = child(&ui.model, s.downloads, n);
                ui.model.apply(Intent::Shelve { items: vec![f], settings: Default::default() });
            }
            ui.prefs.shelf_rect = Some([960.0, 520.0, 520.0, 300.0]);
            let smlouva = child(&ui.model, s.downloads, "smlouva.pdf");
            ui.set_demo_drag(DragSource::Tool(Tool::Shelve(Default::default())));
            ui.demo_pointer = Some(DemoPointer::Target(DropTarget::Row { panel: L, node: smlouva }, -80.0, 0.0));
        }
        "kosik" => {
            let usb_docs = child(&ui.model, s.usb, "Dokumenty");
            let mut items: Vec<NodeId> =
                ["smlouva.pdf", "IMG_2041.jpg", "jizdenka.pdf"].iter().map(|n| child(&ui.model, s.downloads, n)).collect();
            items.extend(["prezentace.pptx", "rozpocet.xlsx"].iter().map(|n| child(&ui.model, usb_docs, n)));
            items.extend(["IMG_1988.jpg", "IMG_1989.jpg"].iter().map(|n| child(&ui.model, s.share_2026, n)));
            ui.model.apply(Intent::Shelve { items, settings: Default::default() });
            let b = ui.model.open_basket.unwrap();
            ui.model.apply(Intent::BasketToPanel { basket: b, panel: L, index: None });
            let j = child(&ui.model, s.downloads, "jizdenka.pdf");
            ui.model.apply(Intent::ToggleMark { panel: L, node: j });
            ui.model.apply(Intent::HideShelf);
            ui.set_demo_drag(ActionId::Move.source(&ui.model.settings).unwrap());
            ui.demo_pointer = Some(DemoPointer::Target(DropTarget::PanelBackground(R), 0.0, 120.0));
        }
        "nelze" => {
            mark(&mut ui, L, &refs12[..3]);
            ui.demo_hint = Some((Msg::new("hint.files_dont_drag"), DemoPointer::Target(DropTarget::Commands, 0.0, 60.0)));
        }
        "nastaveni" => {
            ui.settings_open = true;
        }
        "oblibene" => {
            let f = child(&ui.model, s.downloads, "Faktury");
            ui.model.apply(Intent::EnterDir { panel: L, node: f });
            ui.model.apply(Intent::OpenFavPath { side: R });
            ui.model.apply(Intent::SetEditText { text: "~/Dokumenty/Smlouvy".into() });
            ui.edit_buf = "~/Dokumenty/Smlouvy".into();
        }
        "srovnat" => {
            // Srovnat preview (plan 6.15): Stažené into the share's 2026 folder, as a mirror.
            let mirror = commander_core::settings::SyncSettings { delete_extra: true, ..Default::default() };
            ui.model.apply(Intent::Sync { src_dir: s.downloads, items: vec![], dst: s.share_2026, settings: mirror });
        }
        "galerie" => {
            // Otevři over the photos: one gallery, two tiles marked through it (plan 8.4).
            ui.model.apply(Intent::PlaceTo { panel: L, place: s.photos });
            ui.model.apply(Intent::Flat { panel: L, enter: None });
            let items: Vec<NodeId> = ui.model.rows(L).iter().map(|r| r.node).filter(|n| !ui.model.fs.node(*n).is_dir()).collect();
            ui.model.apply(Intent::Open { panel: L, items: items.clone() });
            let g = ui.model.windows[0].id;
            for n in items.iter().take(3).skip(1) {
                ui.model.apply(Intent::GalleryToggle { win: g, node: *n });
            }
        }
        "nahled" => {
            let img = child(&ui.model, s.downloads, "IMG_2041.jpg");
            ui.model.apply(Intent::Open { panel: L, items: vec![img] });
        }
        _ => return None,
    }
    Some(ui)
}
