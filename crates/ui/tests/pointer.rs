//! The drag controller end to end (plan 12.4): real pointer events through egui, no renderer.

use commander_core::fs::NodeId;
use commander_core::grammar::{DropTarget, Intent};
use commander_core::model::PanelId;
use commander_core::sample;
use commander_core::text::Lang;
use commander_ui::{ActionId, CommanderUi, Prefs};
use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2, vec2};

struct H {
    ctx: egui::Context,
    ui: CommanderUi,
    t: f64,
    s: sample::Sample,
}

impl H {
    fn new() -> H {
        let s = sample::build();
        let mut m = commander_core::practice_model(Lang::Cs);
        m.apply(Intent::PlaceTo { panel: PanelId::Left, place: s.downloads });
        m.apply(Intent::PlaceTo { panel: PanelId::Right, place: s.share_2026 });
        let ui = CommanderUi::new(m, Prefs { tour_done: true, ..Default::default() });
        let mut h = H { ctx: egui::Context::default(), ui, t: 0.0, s };
        h.frame(vec![]);
        h.frame(vec![]);
        h
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.t += 1.0 / 60.0;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 860.0))),
            time: Some(self.t),
            events,
            ..Default::default()
        };
        let ui = &mut self.ui;
        let mut out = self.ctx.run_ui(input, |eui| ui.show(eui));
        out.textures_delta.clear();
    }

    fn down(&mut self, p: Pos2) {
        self.frame(vec![Event::PointerMoved(p)]);
        self.frame(vec![Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }]);
    }
    fn up(&mut self, p: Pos2) {
        self.frame(vec![Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE }]);
        self.frame(vec![]);
    }
    fn drag(&mut self, from: Pos2, to: Pos2) {
        self.down(from);
        for i in 1..=12 {
            let p = from + (to - from) * (i as f32 / 12.0);
            self.frame(vec![Event::PointerMoved(p)]);
        }
        self.up(to);
    }
    fn click(&mut self, p: Pos2) {
        self.down(p);
        self.up(p);
    }
    fn node(&self, name: &str) -> NodeId {
        self.ui.model.fs.child_by_name(self.s.downloads, name).unwrap()
    }
    fn row(&self, p: PanelId, n: NodeId) -> Rect {
        self.ui.target_rect(&DropTarget::Row { panel: p, node: n }).expect("row visible")
    }
}

#[test]
fn click_marks_a_file_and_enters_a_folder() {
    let mut h = H::new();
    let f = h.node("smlouva.pdf");
    h.click(h.row(PanelId::Left, f).center());
    assert_eq!(h.ui.model.marked(PanelId::Left), vec![f]);
    let d = h.node("Faktury");
    // the checkbox of a folder marks it
    let r = h.row(PanelId::Left, d);
    h.click(pos2(r.left() + 16.0, r.center().y));
    assert!(h.ui.model.marked(PanelId::Left).contains(&d));
    // elsewhere on a folder row: go in
    h.click(r.center());
    assert_eq!(h.ui.model.target_dir(PanelId::Left), Some(d));
}

#[test]
fn painting_marks_a_run_of_rows() {
    let mut h = H::new();
    let a = h.node("IMG_2041.jpg");
    let b = h.node("IMG_2045.jpg");
    let (ra, rb) = (h.row(PanelId::Left, a), h.row(PanelId::Left, b));
    h.drag(ra.center(), rb.center());
    assert_eq!(h.ui.model.marked(PanelId::Left).len(), 5);
}

#[test]
fn dragging_a_file_moves_nothing_and_says_why() {
    let mut h = H::new();
    let before = h.ui.model.fs.fingerprint();
    let f = h.node("smlouva.pdf");
    let r = h.row(PanelId::Left, f);
    let to = h.ui.target_rect(&DropTarget::PanelBackground(PanelId::Right)).unwrap().center();
    h.down(r.center());
    for i in 1..=12 {
        let p = r.center() + (pos2(to.x, r.center().y) - r.center()) * (i as f32 / 12.0);
        h.frame(vec![Event::PointerMoved(p)]);
    }
    assert_eq!(h.ui.transient_hint().map(|m| m.key.as_str()), Some("hint.files_dont_drag"));
    h.up(to);
    assert_eq!(before, h.ui.model.fs.fingerprint());
    assert!(h.ui.model.marked(PanelId::Left).is_empty(), "a sideways drag marks nothing");
}

#[test]
fn copy_chip_dropped_on_the_other_panel_copies() {
    let mut h = H::new();
    let f = h.node("smlouva.pdf");
    h.click(h.row(PanelId::Left, f).center());
    let chip = h.ui.chip_rect(ActionId::Copy).unwrap().center();
    let to = h.ui.target_rect(&DropTarget::PanelBackground(PanelId::Right)).unwrap().center() + vec2(0.0, 150.0);
    h.drag(chip, to);
    assert!(h.ui.model.fs.child_by_name(h.s.share_2026, "smlouva.pdf").is_some());
    assert!(h.ui.model.can_undo().is_some());
}

#[test]
fn chip_click_opens_form_and_click_outside_closes_it() {
    let mut h = H::new();
    let chip = h.ui.chip_rect(ActionId::Copy).unwrap().center();
    h.click(chip);
    assert_eq!(h.ui.form_is_open(), Some(ActionId::Copy));
    h.click(pos2(700.0, 800.0));
    assert_eq!(h.ui.form_is_open(), None);
    assert!(h.ui.model.marked(PanelId::Left).is_empty(), "the closing click does nothing else");
}

#[test]
fn a_command_on_the_commands_column_only_gives_a_hint() {
    let mut h = H::new();
    let before = h.ui.model.clone();
    let from = h.ui.chip_rect(ActionId::Trash).unwrap().center();
    let to = h.ui.chip_rect(ActionId::Open).unwrap().center() + vec2(0.0, 300.0);
    h.drag(from, to);
    assert_eq!(h.ui.transient_hint().map(|m| m.key.as_str()), Some("hint.cant_drop"));
    assert_eq!(before.fs, h.ui.model.fs);
}

#[test]
fn replace_resets_to_keep_both_after_one_use() {
    let mut h = H::new();
    let mut s = h.ui.model.settings.clone();
    s.copy.on_conflict = commander_core::settings::OnConflict::Replace;
    h.ui.apply(Intent::SetSettings(Box::new(s)));
    let f = h.node("smlouva.pdf");
    h.click(h.row(PanelId::Left, f).center());
    let chip = h.ui.chip_rect(ActionId::Copy).unwrap().center();
    let to = h.ui.target_rect(&DropTarget::PanelBackground(PanelId::Right)).unwrap().center() + vec2(0.0, 150.0);
    h.drag(chip, to);
    assert_eq!(h.ui.model.settings.copy.on_conflict, commander_core::settings::OnConflict::KeepBoth);
}
