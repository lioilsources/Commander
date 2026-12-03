//! Drawing of the main window, the shelf window, sheets and the drag overlay.
//! Every interactive element registers a `Hit`, every drop target a `DropTarget` rect.

use crate::icons::{Icon, icon};
use crate::theme::*;
use crate::{ActionId, Click, CommanderUi, Drag, Hit, HitKind};
use commander_core::format;
use commander_core::fs::NodeId;
use commander_core::grammar::{DragSource, DropTarget, Intent, Resolution};
use commander_core::model::{Editing, PanelId, Sheet, SortCol, TabHost, TabKind};
use commander_core::ops::ChipView;
use commander_core::settings::{ActionSettings, ShelveInto, filter_key};
use commander_core::text::Msg;
use egui::{Align2, Color32, CornerRadius, FontId, Id, LayerId, Order, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2, pos2, vec2};

// ---------------------------------------------------------------- helpers
pub(crate) fn text_w(p: &Painter, s: &str, f: &FontId) -> f32 {
    p.layout_no_wrap(s.to_string(), f.clone(), Color32::WHITE).size().x
}

pub(crate) fn elide(p: &Painter, s: &str, f: &FontId, max: f32) -> String {
    if text_w(p, s, f) <= max {
        return s.to_string();
    }
    let chars: Vec<char> = s.chars().collect();
    let (mut lo, mut hi) = (0, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let cand: String = chars[..mid].iter().collect::<String>() + "…";
        if text_w(p, &cand, f) <= max { lo = mid } else { hi = mid - 1 }
    }
    chars[..lo].iter().collect::<String>() + "…"
}

pub(crate) fn txt(p: &Painter, pos: Pos2, a: Align2, s: &str, f: FontId, c: Color32) -> Rect {
    p.text(pos, a, s, f, c)
}

pub(crate) fn button(p: &Painter, r: Rect, label: &str, fill: Color32, fg: Color32) {
    p.rect_filled(r, 6.0, fill);
    txt(p, r.center(), Align2::CENTER_CENTER, label, bold(TEXT), fg);
}

fn check_box(p: &Painter, c: Pos2, marked: bool, color: Color32) {
    let r = Rect::from_center_size(c, vec2(15.0, 15.0));
    if marked {
        p.rect_filled(r, 3.0, YELLOW);
        p.line_segment([pos2(r.left() + 3.5, r.center().y), pos2(r.left() + 6.5, r.bottom() - 3.5)], Stroke::new(2.2, BLUE));
        p.line_segment([pos2(r.left() + 6.5, r.bottom() - 3.5), pos2(r.right() - 3.0, r.top() + 3.5)], Stroke::new(2.2, BLUE));
    } else {
        p.rect_stroke(r, 3.0, Stroke::new(1.6, color), StrokeKind::Inside);
    }
}

impl CommanderUi {
    pub(crate) fn hit(&mut self, rect: Rect, kind: HitKind) {
        self.frame.hits.push(Hit { rect, kind });
    }
    fn click(&mut self, rect: Rect, c: Click) {
        self.hit(rect, HitKind::Click(c));
    }
    fn target(&mut self, rect: Rect, t: DropTarget) {
        self.frame.targets.push((rect, t));
    }
    pub(crate) fn dragging(&self) -> Option<DragSource> {
        match &self.drag {
            Drag::Dragging { src } => Some(src.clone()),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------- main window
pub(crate) fn main_window(s: &mut CommanderUi, ui: &mut egui::Ui, p: &Painter, rect: Rect) {
    p.rect_filled(rect, 0.0, TEAL);
    let queue = Rect::from_min_max(pos2(rect.left(), rect.bottom() - QUEUE_H), rect.max);
    let body = Rect::from_min_max(rect.min, pos2(rect.right(), queue.top()));
    let pw = ((body.width() - 2.0 * PLACES_W - ACTIONS_W) / 2.0).max(120.0);
    let pl = Rect::from_min_size(body.min, vec2(PLACES_W, body.height()));
    let lp = Rect::from_min_size(pos2(pl.right(), body.top()), vec2(pw, body.height()));
    let ac = Rect::from_min_size(pos2(lp.right(), body.top()), vec2(ACTIONS_W, body.height()));
    let rp = Rect::from_min_size(pos2(ac.right(), body.top()), vec2(pw, body.height()));
    let pr = Rect::from_min_max(pos2(rp.right(), body.top()), pos2(body.right(), body.bottom()));
    places(s, ui, p, pl, PanelId::Left);
    panel(s, ui, p, lp, PanelId::Left);
    actions(s, p, ac);
    panel(s, ui, p, rp, PanelId::Right);
    places(s, ui, p, pr, PanelId::Right);
    queue_bar(s, p, queue);
}

// ---------------------------------------------------------------- places column
fn places(s: &mut CommanderUi, ui: &mut egui::Ui, p: &Painter, r: Rect, side: PanelId) {
    p.rect_filled(r, 0.0, TEAL);
    let edge = if side == PanelId::Left { r.right() - 1.0 } else { r.left() + 1.0 };
    p.line_segment([pos2(edge, r.top()), pos2(edge, r.bottom())], Stroke::new(2.0, TEAL_DARK));
    let active_root = s.model.folder(side).map(|pl| pl.root);
    let dragged_fav = match s.dragging() {
        Some(DragSource::Place(n)) if s.model.favourites.contains(&n) => Some(n),
        _ => None,
    };
    if dragged_fav.is_some() {
        let n = s.model.favourites.len();
        s.target(r, DropTarget::PlaceList { index: n });
    }
    let x = r.left() + 8.0;
    let w = r.width() - 16.0;
    let mut y = r.top() + 10.0;
    let heading = |p: &Painter, y: &mut f32, key: &str, s: &CommanderUi| {
        txt(p, pos2(x + 4.0, *y), Align2::LEFT_TOP, &s.t(key), bold(SMALL), BLACK);
        *y += 22.0;
    };
    heading(p, &mut y, "ui.favourites", s);
    let mut items: Vec<(NodeId, Icon)> = vec![(s.model.home, Icon::Home)];
    items.extend(s.model.favourites.iter().map(|f| (*f, Icon::Folder)));
    let fav_count = s.model.favourites.len();
    for (i, (node, icon)) in items.into_iter().enumerate() {
        let ir = Rect::from_min_size(pos2(x, y), vec2(w, 28.0));
        place_item(s, p, ir, node, icon, active_root == Some(node), side);
        if let Some(_d) = dragged_fav
            && i > 0
        {
            s.target(ir, DropTarget::PlaceList { index: i - 1 });
        }
        y += 30.0;
    }
    let _ = fav_count;
    // "+ Přidat složku" or the path field
    let editing_here = matches!(&s.model.editing, Some(Editing::FavPath { side: sd, .. }) if *sd == side);
    if editing_here {
        y = path_field(s, ui, p, Rect::from_min_size(pos2(x, y), vec2(w, 0.0)), side);
    } else {
        let ar = Rect::from_min_size(pos2(x, y + 2.0), vec2(w, 26.0));
        dashed(p, ar);
        txt(
            p,
            ar.left_center() + vec2(8.0, 0.0),
            Align2::LEFT_CENTER,
            &s.t("ui.add_folder"),
            font(SMALL),
            Color32::from_rgb(0, 0x3C, 0x3C),
        );
        s.click(ar, Click::I(Intent::OpenFavPath { side }));
        y += 32.0;
    }
    let disks = s.model.disks();
    if !disks.is_empty() {
        y += 6.0;
        heading(p, &mut y, "ui.disks", s);
        for d in disks {
            let ir = Rect::from_min_size(pos2(x, y), vec2(w, 28.0));
            place_item(s, p, ir, d, Icon::Disk, active_root == Some(d), side);
            y += 30.0;
        }
    }
    y += 6.0;
    heading(p, &mut y, "ui.network", s);
    for d in s.model.shares() {
        let ir = Rect::from_min_size(pos2(x, y), vec2(w, 28.0));
        place_item(s, p, ir, d, Icon::Share, active_root == Some(d), side);
        y += 30.0;
    }
    // "+ Sdílená složka" or the address field (plan 10.3).
    if matches!(&s.model.editing, Some(Editing::ShareAddr { side: sd, .. }) if *sd == side) {
        path_field(s, ui, p, Rect::from_min_size(pos2(x, y), vec2(w, 0.0)), side);
        return;
    }
    let ar = Rect::from_min_size(pos2(x, y + 2.0), vec2(w, 26.0));
    dashed(p, ar);
    txt(p, ar.left_center() + vec2(8.0, 0.0), Align2::LEFT_CENTER, &s.t("ui.add_share"), font(SMALL), Color32::from_rgb(0, 0x3C, 0x3C));
    s.click(ar, Click::I(Intent::AddShare { side }));
}

fn dashed(p: &Painter, r: Rect) {
    let c = Color32::from_rgb(0, 0x5F, 0x5F);
    let st = Stroke::new(1.5, c);
    let mut x = r.left();
    while x < r.right() {
        let e = (x + 5.0).min(r.right());
        p.line_segment([pos2(x, r.top()), pos2(e, r.top())], st);
        p.line_segment([pos2(x, r.bottom()), pos2(e, r.bottom())], st);
        x += 9.0;
    }
    let mut y = r.top();
    while y < r.bottom() {
        let e = (y + 5.0).min(r.bottom());
        p.line_segment([pos2(r.left(), y), pos2(r.left(), e)], st);
        p.line_segment([pos2(r.right(), y), pos2(r.right(), e)], st);
        y += 9.0;
    }
}

fn place_item(s: &mut CommanderUi, p: &Painter, r: Rect, node: NodeId, ic: Icon, active: bool, side: PanelId) {
    let alive = s.model.fs.alive(node);
    if active {
        p.rect_filled(r, 6.0, BLUE);
    }
    let fg = if !alive {
        GREY_DARK
    } else if active {
        WHITE
    } else {
        BLACK
    };
    let f = if active { bold(TEXT) } else { font(TEXT) };
    icon(p, ic, r.left_center() + vec2(12.0, 0.0), fg);
    let label = elide(p, &s.model.place_label(node), &f, r.width() - 30.0);
    txt(p, r.left_center() + vec2(24.0, 0.0), Align2::LEFT_CENTER, &label, f, fg);
    s.hit(r, HitKind::Grab { src: DragSource::Place(node), click: Some(Click::I(Intent::ClickPlace { side, place: node })) });
    let dragging_fav = matches!(s.dragging(), Some(DragSource::Place(n)) if s.model.favourites.contains(&n));
    if !dragging_fav {
        s.target(r, DropTarget::PlaceChip(node));
    }
}

fn path_field(s: &mut CommanderUi, ui: &mut egui::Ui, p: &Painter, at: Rect, side: PanelId) -> f32 {
    let (err, label) = match &s.model.editing {
        Some(Editing::FavPath { error, .. }) => (error.clone(), "ui.path_label"),
        Some(Editing::ShareAddr { error, .. }) => (error.clone(), "ui.share_label"),
        _ => (None, "ui.path_label"),
    };
    let h = if err.is_some() { 120.0 } else { 92.0 };
    let r = Rect::from_min_size(at.min, vec2(at.width(), h));
    p.rect_filled(r, 6.0, GREY);
    txt(p, r.left_top() + vec2(6.0, 5.0), Align2::LEFT_TOP, &s.t(label), bold(SMALL), BLACK);
    let fr = Rect::from_min_size(r.left_top() + vec2(6.0, 26.0), vec2(r.width() - 12.0, 24.0));
    text_edit(s, ui, fr, Id::unique(("favpath", side as u8)));
    let by = r.top() + 56.0;
    let ok = Rect::from_min_size(pos2(r.left() + 6.0, by), vec2(40.0, 28.0));
    let no = Rect::from_min_size(pos2(r.left() + 52.0, by), vec2(40.0, 28.0));
    button(p, ok, "✓", TEAL, BLACK);
    button(p, no, "✗", TEAL, BLACK);
    s.click(ok, Click::I(Intent::CommitEdit));
    s.click(no, Click::I(Intent::CancelEdit));
    if let Some(e) = err {
        let t = s.r(&e);
        let g = p.layout(t, font(SMALL), RED, r.width() - 12.0);
        p.galley(pos2(r.left() + 6.0, by + 32.0), g, RED);
    }
    r.bottom() + 6.0
}

/// A one-line text field bound to the model's editing text. Enter and Escape are text editing,
/// not shortcuts (plan 5.8).
pub(crate) fn text_edit(s: &mut CommanderUi, ui: &mut egui::Ui, r: Rect, id: Id) {
    s.hit(r, HitKind::Absorb);
    let mut buf = s.edit_buf.clone();
    let resp = ui.put(
        r,
        egui::TextEdit::singleline(&mut buf).id(id).font(font(TEXT)).text_color(BLACK).background_color(WHITE).desired_width(r.width()),
    );
    if s.focus_edit {
        resp.request_focus();
        s.focus_edit = false;
    }
    if buf != s.edit_buf {
        s.edit_buf = buf.clone();
        s.model.apply(Intent::SetEditText { text: buf });
    }
    let (enter, esc) = ui.ctx().input(|i| (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape)));
    if resp.lost_focus() && enter {
        s.apply(Intent::CommitEdit);
        if s.model.editing.is_some() {
            s.focus_edit = true;
        }
    } else if esc && (resp.has_focus() || resp.lost_focus()) {
        s.apply(Intent::CancelEdit);
    }
}

// ---------------------------------------------------------------- panel
fn panel(s: &mut CommanderUi, ui: &mut egui::Ui, p: &Painter, r: Rect, pid: PanelId) {
    s.frame.panels.push((pid, r));
    p.rect_filled(r, 0.0, BLUE);
    let tabs_r = Rect::from_min_size(r.min, vec2(r.width(), TABS_H));
    let loc_r = Rect::from_min_size(pos2(r.left(), tabs_r.bottom()), vec2(r.width(), LOC_H));
    let chips_r = Rect::from_min_size(pos2(r.left(), loc_r.bottom()), vec2(r.width(), CHIPS_H));
    let head_r = Rect::from_min_size(pos2(r.left(), chips_r.bottom()), vec2(r.width(), HEAD_H));
    let list_r = Rect::from_min_max(pos2(r.left(), head_r.bottom()), r.max);
    // The whole panel is the panel area target; parts register more specific targets on top.
    s.target(r, DropTarget::PanelBackground(pid));
    tab_strip(s, p, tabs_r, pid);
    location(s, p, loc_r, pid);
    chip_row(s, p, chips_r, pid);
    header(s, p, head_r, pid);
    list(s, ui, p, list_r, pid);
}

fn tab_strip(s: &mut CommanderUi, p: &Painter, r: Rect, pid: PanelId) {
    p.rect_filled(r, 0.0, TEAL);
    let dragging_tab = matches!(s.dragging(), Some(DragSource::Tab { .. }) | Some(DragSource::BasketTab { .. }));
    let host = TabHost::Panel(pid);
    let n = s.model.panel(pid).tabs.len();
    if dragging_tab {
        s.target(r, DropTarget::TabStrip { host, index: n });
    }
    let active = s.model.panel(pid).active;
    let folder_count = s.model.folder_count(pid);
    let mut x = r.left() + 6.0;
    let tabs = s.model.panel(pid).tabs.clone();
    for (i, t) in tabs.iter().enumerate() {
        let label = s.model.tab_label(t);
        let f = if i == active { bold(TEXT) } else { font(TEXT) };
        let closable = matches!(t.kind, TabKind::Basket { .. }) || folder_count > 1;
        let lw = text_w(p, &label, &f).min(150.0);
        let w = lw + 24.0 + if closable { 18.0 } else { 0.0 };
        let tr = Rect::from_min_size(pos2(x, r.bottom() - 28.0), vec2(w, 28.0));
        if tr.right() > r.right() - 30.0 {
            break;
        }
        let (bg, fg) = if i == active { (BLUE, WHITE) } else { (TEAL_LIGHT, BLACK) };
        p.rect_filled(tr, CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 }, bg);
        let label = elide(p, &label, &f, 150.0);
        txt(p, tr.left_center() + vec2(12.0, 0.0), Align2::LEFT_CENTER, &label, f, fg);
        let src = match t.kind {
            TabKind::Folder { .. } => DragSource::Tab { panel: pid, tab: t.id },
            TabKind::Basket { basket, .. } => DragSource::BasketTab { from: host, basket },
        };
        s.hit(tr, HitKind::Grab { src, click: Some(Click::I(Intent::SelectTab { panel: pid, index: i })) });
        if closable {
            let xr = Rect::from_center_size(pos2(tr.right() - 13.0, tr.center().y), vec2(20.0, 22.0));
            txt(p, xr.center(), Align2::CENTER_CENTER, "×", font(TEXT), fg);
            s.click(xr, Click::I(Intent::CloseTab { panel: pid, index: i }));
        }
        if dragging_tab {
            let (a, b) = tr.split_left_right_at_fraction(0.5);
            s.target(a, DropTarget::TabStrip { host, index: i });
            s.target(b, DropTarget::TabStrip { host, index: i + 1 });
        } else {
            s.target(tr, DropTarget::TabHeader { panel: pid, tab: t.id });
        }
        x = tr.right() + 4.0;
    }
    let plus = Rect::from_min_size(pos2(x, r.bottom() - 28.0), vec2(28.0, 28.0));
    txt(p, plus.center(), Align2::CENTER_CENTER, "+", bold(TEXT + 2.0), BLACK);
    s.click(plus, Click::I(Intent::NewTab { panel: pid }));
    s.target(plus, DropTarget::TabPlus(pid));
}

fn location(s: &mut CommanderUi, p: &Painter, r: Rect, pid: PanelId) {
    p.line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(1.0, BLUE_LINE));
    let mut x = r.left() + 10.0;
    let folder = s.model.folder(pid).cloned();
    if let Some(pl) = &folder {
        let fav = s.model.favourites.contains(&pl.dir) || pl.dir == s.model.home;
        let sr = Rect::from_center_size(pos2(x + 12.0, r.center().y), vec2(32.0, 32.0));
        txt(p, sr.center(), Align2::CENTER_CENTER, if fav { "★" } else { "☆" }, font(22.0), if fav { YELLOW } else { GREY });
        if pl.dir != s.model.home {
            s.click(sr, Click::I(Intent::ToggleStar { panel: pid }));
        }
        x += 30.0;
    }
    let label = s.model.path_label(pid);
    let label = elide(p, &label, &font(TEXT), r.right() - x - 60.0);
    txt(p, pos2(x + 4.0, r.center().y), Align2::LEFT_CENTER, &label, font(TEXT), WHITE);
    // Back arrow, without a word (plan 4.2)
    let has_back = match &s.model.tab(pid).kind {
        TabKind::Folder { history, .. } => !history.is_empty(),
        _ => false,
    };
    let br = Rect::from_center_size(pos2(r.right() - 26.0, r.center().y), vec2(36.0, 30.0));
    p.rect_filled(br, 6.0, if has_back { TEAL } else { Color32::from_rgb(0x2A, 0x2A, 0xB4) });
    txt(p, br.center(), Align2::CENTER_CENTER, "‹", bold(24.0), if has_back { BLACK } else { Color32::from_rgb(0x6F, 0x6F, 0xD0) });
    if has_back {
        s.click(br, Click::I(Intent::Back { panel: pid }));
    }
}

fn chip_row(s: &mut CommanderUi, p: &Painter, r: Rect, pid: PanelId) {
    s.target(r, DropTarget::ChipRow(pid));
    let mut x = r.left() + 8.0;
    let views = s.model.chip_views(pid);
    // Room for the counter and the toggle on the right comes first.
    let marked_now = s.model.marked(pid);
    let reserve = if marked_now.is_empty() {
        150.0
    } else {
        let size = format::size(s.model.lang, s.model.marked_size(&marked_now));
        let key = if views.is_empty() { "ui.marked" } else { "ui.marked_short" };
        let label = s.r(&Msg::new(key).a("size", size).n(marked_now.len() as u64));
        text_w(p, &label, &font(SMALL)) + 180.0
    };
    for (i, v) in views.iter().enumerate() {
        let label = match v {
            ChipView::Flat => s.t("ui.flat_chip"),
            ChipView::Chip(commander_core::filter::Chip::Filter(f)) => s.t(filter_key(*f)),
            ChipView::Chip(commander_core::filter::Chip::Ext(e)) => format!(".{e}"),
        };
        let w = text_w(p, &label, &bold(SMALL)) + 34.0;
        let cr = Rect::from_min_size(pos2(x, r.center().y - 12.0), vec2(w, 24.0));
        if cr.right() > r.right() - reserve {
            break;
        }
        p.rect_filled(cr, 12.0, TEAL);
        txt(p, cr.left_center() + vec2(10.0, 0.0), Align2::LEFT_CENTER, &label, bold(SMALL), BLACK);
        let xr = Rect::from_min_size(pos2(cr.right() - 22.0, cr.top()), vec2(22.0, 24.0));
        txt(p, xr.center(), Align2::CENTER_CENTER, "×", font(TEXT), BLACK);
        s.hit(cr, HitKind::Grab { src: DragSource::FilterChip { panel: pid, chip: i }, click: None });
        s.click(xr, Click::I(Intent::RemoveChip { panel: pid, chip: i }));
        x = cr.right() + 6.0;
    }
    // counter and "selected only" toggle
    let marked = s.model.marked(pid);
    let only = s.model.tab(pid).only_marked;
    let tr = Rect::from_min_size(pos2(r.right() - 136.0, r.top()), vec2(132.0, r.height()));
    let knob = Rect::from_center_size(pos2(tr.left() + 16.0, tr.center().y), vec2(28.0, 16.0));
    p.rect_filled(knob, 8.0, if only { YELLOW } else { Color32::from_rgb(0x55, 0x55, 0x88) });
    let kx = if only { knob.right() - 8.0 } else { knob.left() + 8.0 };
    p.circle_filled(pos2(kx, knob.center().y), 6.0, if only { BLUE } else { Color32::from_gray(0xCC) });
    txt(p, pos2(tr.left() + 34.0, tr.center().y), Align2::LEFT_CENTER, &s.t("ui.only_marked"), font(SMALL), WHITE);
    s.click(tr, Click::I(Intent::ToggleOnlyMarked { panel: pid }));
    if !marked.is_empty() {
        let size = format::size(s.model.lang, s.model.marked_size(&marked));
        let key = if views.is_empty() { "ui.marked" } else { "ui.marked_short" };
        let label = s.r(&Msg::new(key).a("size", size).n(marked.len() as u64));
        let lw = text_w(p, &label, &font(SMALL));
        let cx = tr.left() - 10.0;
        let xr = Rect::from_min_size(pos2(cx - 20.0, r.top() + 5.0), vec2(22.0, r.height() - 10.0));
        txt(p, xr.center(), Align2::CENTER_CENTER, "×", font(TEXT), WHITE);
        s.click(xr, Click::I(Intent::ClearMarks { panel: pid }));
        txt(p, pos2(xr.left() - 2.0, r.center().y), Align2::RIGHT_CENTER, &label, font(SMALL), YELLOW);
        let _ = lw;
    }
}

fn header(s: &mut CommanderUi, p: &Painter, r: Rect, pid: PanelId) {
    p.rect_filled(r, 0.0, TEAL);
    let wide = r.width() > 420.0;
    let sort = s.model.tab(pid).sort;
    let arrow = |_c: SortCol| "";
    let name_r = Rect::from_min_max(pos2(r.left() + CHECK_W + 8.0, r.top()), pos2(r.right() - 200.0, r.bottom()));
    let nr = txt(p, name_r.left_center(), Align2::LEFT_CENTER, &(s.t("ui.col_name") + arrow(SortCol::Name)), bold(SMALL), BLACK);
    let mark = |p: &Painter, at: Pos2, c: SortCol| {
        if sort.col == c {
            icon(p, if sort.desc { Icon::Down } else { Icon::Up }, at, BLACK);
        }
    };
    mark(p, pos2(nr.right() + 9.0, r.center().y), SortCol::Name);
    mark(p, pos2(if wide { r.right() - 230.0 } else { r.right() - 120.0 }, r.center().y), SortCol::Size);
    if wide {
        mark(p, pos2(r.right() - 118.0, r.center().y), SortCol::Modified);
    }
    s.click(name_r, Click::I(Intent::SortBy { panel: pid, col: SortCol::Name }));
    let (size_x, date_x) = if wide { (r.right() - 118.0, r.right() - 14.0) } else { (r.right() - 14.0, f32::NAN) };
    let size_r = Rect::from_min_max(pos2(size_x - 86.0, r.top()), pos2(size_x + 4.0, r.bottom()));
    txt(p, pos2(size_x, r.center().y), Align2::RIGHT_CENTER, &(s.t("ui.col_size") + arrow(SortCol::Size)), bold(SMALL), BLACK);
    s.click(size_r, Click::I(Intent::SortBy { panel: pid, col: SortCol::Size }));
    if wide {
        let date_r = Rect::from_min_max(pos2(date_x - 96.0, r.top()), pos2(date_x + 4.0, r.bottom()));
        txt(p, pos2(date_x, r.center().y), Align2::RIGHT_CENTER, &(s.t("ui.col_modified") + arrow(SortCol::Modified)), bold(SMALL), BLACK);
        s.click(date_r, Click::I(Intent::SortBy { panel: pid, col: SortCol::Modified }));
    }
}

fn list(s: &mut CommanderUi, ui: &mut egui::Ui, p: &Painter, r: Rect, pid: PanelId) {
    let rows = s.model.rows(pid);
    let tab = s.model.tab(pid).id;
    let in_basket = s.model.active_basket(pid).is_some();
    let two = rows.iter().any(|x| x.sub.is_some());
    let rh = if two { ROW + 12.0 } else { ROW };
    let total = rows.len() as f32 * rh;
    let view = r.height();
    let max = (total - view).max(0.0);
    let off = s.scroll.get(&tab).copied().unwrap_or(0.0).clamp(0.0, max);
    s.scroll.insert(tab, off);
    s.frame.lists.push((pid, tab, r, max));
    let cp = p.with_clip_rect(r);
    let wide = r.width() > 420.0;
    if rows.is_empty() {
        let err = s.model.folder(pid).and_then(|pl| s.model.list_errors.get(&pl.dir)).cloned();
        let text = match err {
            Some(m) => s.r(&m),
            None => s.t(if in_basket { "ui.basket_empty" } else { "ui.empty_folder" }),
        };
        let g = cp.layout(text, font(TEXT), CYAN_TEXT, r.width() - CHECK_W - 24.0);
        cp.galley(r.left_top() + vec2(CHECK_W + 8.0, 12.0), g, CYAN_TEXT);
    }
    let first = (off / rh).floor() as usize;
    let last = (((off + view) / rh).ceil() as usize).min(rows.len());
    let editing = match &s.model.editing {
        Some(Editing::Name { panel, node, error, .. }) if *panel == pid => Some((*node, error.clone())),
        _ => None,
    };
    let lang = s.model.lang;
    for (i, row) in rows.iter().enumerate().take(last).skip(first) {
        let y = r.top() + i as f32 * rh - off;
        let rr = Rect::from_min_size(pos2(r.left(), y), vec2(r.width() - 10.0, rh));
        let Some(node) = s.model.fs.get(row.node).cloned() else { continue };
        let dir = node.is_dir();
        let color = if row.gone {
            BLUE_DIM
        } else if row.marked {
            YELLOW
        } else if dir {
            WHITE
        } else {
            CYAN_TEXT
        };
        let f = if dir { bold(TEXT) } else { font(TEXT) };
        let check = Rect::from_min_size(rr.min, vec2(CHECK_W + 8.0, rh));
        check_box(&cp, check.center(), row.marked, color);
        let right_cols = if wide { 220.0 } else { 110.0 };
        let name_max = rr.width() - CHECK_W - 16.0 - right_cols;
        let name_x = rr.left() + CHECK_W + 12.0;
        let name_cy = if row.sub.is_some() { rr.top() + 14.0 } else { rr.center().y };
        if editing.as_ref().map(|e| e.0) != Some(row.node) {
            let name = elide(&cp, &node.name, &f, name_max);
            txt(&cp, pos2(name_x, name_cy), Align2::LEFT_CENTER, &name, f, color);
        }
        if let Some(sub) = &row.sub {
            let sub = elide(&cp, sub, &font(SMALL), name_max);
            txt(&cp, pos2(name_x, rr.top() + 31.0), Align2::LEFT_CENTER, &sub, font(SMALL), if row.gone { BLUE_DIM } else { CYAN_TEXT });
        }
        let size = if dir { s.t("ui.folder") } else { format::size(lang, node.size()) };
        let sx = if wide { rr.right() - 108.0 } else { rr.right() - 4.0 };
        txt(&cp, pos2(sx, name_cy), Align2::RIGHT_CENTER, &size, if dir { bold(TEXT) } else { font(TEXT) }, color);
        if wide {
            let d = s.model.clock.date(lang, node.mtime);
            txt(&cp, pos2(rr.right() - 4.0, name_cy), Align2::RIGHT_CENTER, &d, if dir { bold(TEXT) } else { font(TEXT) }, color);
        }
        let vis = rr.intersect(r);
        if vis.height() > 2.0 && !row.gone {
            s.frame.rows.push((pid, vis, row.node));
            s.hit(vis, HitKind::Row { panel: pid, node: row.node, dir: dir && !in_basket, check: check.intersect(r) });
            s.target(vis, DropTarget::Row { panel: pid, node: row.node });
        }
    }
    // the row being renamed
    if let Some((node, err)) = editing
        && let Some(i) = rows.iter().position(|x| x.node == node)
    {
        let y = r.top() + i as f32 * rh - off;
        if y >= r.top() - 2.0 && y + rh <= r.bottom() + 2.0 {
            let fr = Rect::from_min_size(pos2(r.left() + CHECK_W + 8.0, y + 3.0), vec2((r.width() * 0.55).min(320.0), rh - 6.0));
            text_edit(s, ui, fr, Id::unique(("rename", pid as u8)));
            let ok = Rect::from_min_size(pos2(fr.right() + 6.0, fr.top()), vec2(36.0, fr.height()));
            let no = Rect::from_min_size(pos2(ok.right() + 4.0, fr.top()), vec2(36.0, fr.height()));
            button(p, ok, "✓", TEAL, BLACK);
            button(p, no, "✗", TEAL, BLACK);
            s.click(ok, Click::I(Intent::CommitEdit));
            s.click(no, Click::I(Intent::CancelEdit));
            if let Some(e) = err {
                let t = s.r(&e);
                let er = Rect::from_min_size(pos2(fr.left(), fr.bottom() + 2.0), vec2(text_w(p, &t, &font(SMALL)) + 16.0, 24.0));
                p.rect_filled(er, 4.0, RED);
                txt(p, er.left_center() + vec2(8.0, 0.0), Align2::LEFT_CENTER, &t, font(SMALL), WHITE);
            }
        }
    }
    // scrollbar
    if total > view {
        let track = Rect::from_min_max(pos2(r.right() - 9.0, r.top() + 2.0), pos2(r.right() - 2.0, r.bottom() - 2.0));
        p.rect_filled(track, 3.0, Color32::from_rgb(0x22, 0x22, 0xB0));
        let th = (view / total * track.height()).max(24.0);
        let ty = track.top() + off / max.max(1.0) * (track.height() - th);
        p.rect_filled(Rect::from_min_size(pos2(track.left(), ty), vec2(track.width(), th)), 3.0, TEAL);
        let grab = track.expand2(vec2(3.0, 0.0));
        s.hit(grab, HitKind::Scroll { tab, track, total, view });
    }
}

// ---------------------------------------------------------------- commands column
fn actions(s: &mut CommanderUi, p: &Painter, r: Rect) {
    p.rect_filled(r, 0.0, TEAL);
    p.line_segment([r.left_top(), r.left_bottom()], Stroke::new(2.0, TEAL_DARK));
    p.line_segment([r.right_top(), r.right_bottom()], Stroke::new(2.0, TEAL_DARK));
    s.target(r, DropTarget::Commands);
    let x0 = r.left() + 8.0;
    let mut y = r.top() + 10.0;
    txt(p, pos2(r.left() + 10.0, y), Align2::LEFT_TOP, &s.t("ui.between"), bold(SMALL), BLACK);
    y += 24.0;
    y = chip_grid(s, p, x0, y, &ActionId::BETWEEN);
    y += 6.0;
    txt(p, pos2(r.left() + 10.0, y), Align2::LEFT_TOP, &s.t("ui.on_file"), bold(SMALL), BLACK);
    y += 24.0;
    y = chip_grid(s, p, x0, y, &ActionId::ON_FILE);
    if s.model.more_open {
        chip_grid(s, p, x0, y, ActionId::more());
    }
}

fn chip_grid(s: &mut CommanderUi, p: &Painter, x0: f32, mut y: f32, ids: &[ActionId]) -> f32 {
    for (i, a) in ids.iter().enumerate() {
        let col = (i % 2) as f32;
        let cr = Rect::from_min_size(pos2(x0 + col * (CHIP_W + 8.0), y), vec2(CHIP_W, CHIP_H));
        action_chip(s, p, cr, *a);
        if i % 2 == 1 || i == ids.len() - 1 {
            y += CHIP_H + 8.0;
        }
    }
    y
}

pub(crate) fn chip_summary(s: &CommanderUi, a: ActionId) -> Option<(String, bool)> {
    let st = &s.model.settings;
    let (m, d) = match a {
        ActionId::Copy => (st.copy.summary(), st.copy.is_dangerous()),
        ActionId::Move => (st.mv.summary(), st.mv.is_dangerous()),
        ActionId::Sync => (st.sync.summary(), st.sync.is_dangerous()),
        ActionId::Filter => (st.filter.summary(), false),
        ActionId::Shelve => {
            // From the model: open basket and its count (plan 7.2).
            let m = if st.shelve.into == ShelveInto::New {
                Msg::new("ui.shelve_new")
            } else {
                match s.model.open_basket.and_then(|b| s.model.baskets.get(&b)).filter(|b| b.saved_at.is_none()) {
                    Some(b) => Msg::new("ui.shelve_summary").a("basket", s.model.basket_name(b.id)).a("n", b.items.len().to_string()),
                    None => Msg::new("ui.shelve_empty"),
                }
            };
            (m, false)
        }
        ActionId::NewFolder => (st.new_folder.summary(), false),
        ActionId::Pack => (st.pack.summary(), st.pack.is_dangerous()),
        ActionId::Unpack => (st.unpack.summary(), st.unpack.is_dangerous()),
        ActionId::Perms => (st.perms.summary(), st.perms.is_dangerous()),
        ActionId::Owner => (st.owner.summary(), st.owner.is_dangerous()),
        ActionId::More => {
            let k = if s.model.more_open { "ui.less" } else { "action.perms" };
            let t = if s.model.more_open {
                s.t(k)
            } else if cfg!(windows) {
                s.t("action.perms")
            } else {
                format!("{}, {}", s.t("action.perms"), s.t("action.owner"))
            };
            return Some((t, false));
        }
        _ => return None,
    };
    Some((s.r(&m), d))
}

fn action_chip(s: &mut CommanderUi, p: &Painter, r: Rect, a: ActionId) {
    s.frame.chip_rects.insert(a, r);
    let gated = a.source(&s.model.settings).is_some_and(|src| commander_core::phase_gate(&src, s.model.fs.is_local()).is_some());
    let grabbed = matches!(s.dragging(), Some(ref src) if Some(src.clone()) == a.source(&s.model.settings));
    let summary = chip_summary(s, a);
    let danger = summary.as_ref().is_some_and(|x| x.1);
    let bg = if grabbed {
        YELLOW
    } else if gated {
        Color32::from_rgb(0x8E, 0x9A, 0x9A)
    } else {
        GREY
    };
    p.rect_filled(r.translate(vec2(0.0, 2.0)), 7.0, GREY_DARK);
    p.rect_filled(r, 7.0, bg);
    if danger {
        p.rect_stroke(r, 7.0, Stroke::new(3.0, RED), StrokeKind::Outside);
    } else if s.form == Some(a) {
        p.rect_stroke(r, 7.0, Stroke::new(3.0, BLACK), StrokeKind::Outside);
    }
    let fg = if gated { Color32::from_gray(0x33) } else { BLACK };
    let name = s.t(a.key());
    let ny = if summary.is_some() { r.top() + 15.0 } else { r.center().y };
    icon(p, a.icon(), pos2(r.left() + 13.0, ny), fg);
    let name = elide(p, &name, &bold(14.0), CHIP_W - 30.0);
    txt(p, pos2(r.left() + 24.0, ny), Align2::LEFT_CENTER, &name, bold(14.0), fg);
    if let Some((sum, _)) = &summary {
        let sum = elide(p, sum, &font(SMALL), CHIP_W - 26.0);
        txt(p, pos2(r.left() + 8.0, r.top() + 34.0), Align2::LEFT_CENTER, &sum, font(SMALL), fg);
        if a.has_form() {
            icon(p, Icon::Down, pos2(r.right() - 9.0, r.top() + 34.0), fg);
        }
    }
    match a.source(&s.model.settings) {
        Some(src) => {
            let click = if a.has_form() { Some(Click::OpenForm(a)) } else { None };
            s.hit(r, HitKind::Grab { src, click });
        }
        None => s.click(r, Click::I(Intent::ToggleMore)),
    }
}

// ---------------------------------------------------------------- queue
fn queue_bar(s: &mut CommanderUi, p: &Painter, r: Rect) {
    p.rect_filled(r, 0.0, BLACK);
    let lr = txt(p, pos2(r.left() + 14.0, r.center().y), Align2::LEFT_CENTER, &s.t("ui.queue"), bold(SMALL), CYAN_TEXT);
    let gear = Rect::from_center_size(pos2(r.right() - 22.0, r.center().y), vec2(32.0, 32.0));
    let undo = Rect::from_min_size(pos2(gear.left() - 84.0, r.top() + 6.0), vec2(76.0, r.height() - 12.0));
    let mut right = undo.left() - 10.0;
    let lang = s.model.lang;
    // Running operation: count, size, time left, Pause and Cancel (plan 9.4).
    let msg = if let Some(st) = s.model.running.clone() {
        let cancel = Rect::from_min_size(pos2(right - 80.0, r.top() + 6.0), vec2(80.0, r.height() - 12.0));
        let pause = Rect::from_min_size(pos2(cancel.left() - 106.0, r.top() + 6.0), vec2(100.0, r.height() - 12.0));
        button(p, cancel, &s.t("ui.cancel_job"), RED, WHITE);
        s.click(cancel, Click::I(Intent::CancelJob));
        let (k, i) = if st.paused { ("ui.resume", Intent::ResumeJob) } else { ("ui.pause", Intent::PauseJob) };
        button(p, pause, &s.t(k), GREY, BLACK);
        s.click(pause, Click::I(i));
        right = pause.left() - 10.0;
        let mut m = Msg::new("ui.progress")
            .m("verb", st.verb.clone())
            .a("done", format::count(lang, st.done_items))
            .a("total", format::count(lang, st.total_items))
            .a("bytes", format::size(lang, st.done_bytes))
            .a("all", format::size(lang, st.total_bytes));
        let mut t = s.r(&m);
        if st.paused {
            t = format!("{t} · {}", s.t("ui.paused"));
        } else if let Some(sec) = st.secs_left {
            let left = if sec < 90 { Msg::new("time.secs").n(sec) } else { Msg::new("time.mins").n(sec.div_ceil(60)) };
            m = Msg::new("ui.left").m("t", left);
            t.push_str(&s.r(&m));
        }
        let frac = if st.total_bytes > 0 {
            st.done_bytes as f32 / st.total_bytes as f32
        } else if st.total_items > 0 {
            st.done_items as f32 / st.total_items as f32
        } else {
            0.0
        };
        let bar = Rect::from_min_max(pos2(lr.right() + 14.0, r.bottom() - 5.0), pos2(right, r.bottom() - 2.0));
        p.rect_filled(bar, 1.5, Color32::from_gray(0x33));
        p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * frac.clamp(0.0, 1.0), bar.height())), 1.5, CYAN_TEXT);
        t
    } else {
        match &s.model.notice {
            Some(m) => s.r(m),
            None => s.t("ui.ready"),
        }
    };
    // Visible while a viewer or a gallery is open (plan 8.6); the shelf does not count.
    if !s.model.windows.is_empty() {
        let t = s.t("ui.close_all_windows");
        let w = text_w(p, &t, &bold(TEXT)) + 24.0;
        let b = Rect::from_min_size(pos2(right - w, r.top() + 6.0), vec2(w, r.height() - 12.0));
        button(p, b, &t, GREY, BLACK);
        s.click(b, Click::I(Intent::CloseAllWindows));
        right = b.left() - 10.0;
    }
    if s.model.running.is_none() && !s.model.last_errors.is_empty() {
        let d = Rect::from_min_size(pos2(right - 120.0, r.top() + 6.0), vec2(116.0, r.height() - 12.0));
        button(p, d, &s.t("ui.details"), GREY, BLACK);
        s.click(d, Click::I(Intent::ShowErrors));
        right = d.left() - 10.0;
    }
    let side = if s.model.fs.is_local() {
        if s.model.fs.sandbox.is_some() { s.t("ui.sandbox") } else { String::new() }
    } else {
        s.t("ui.practice")
    };
    let pw = text_w(p, &side, &font(SMALL));
    let msg = elide(p, &msg, &font(TEXT), (right - pw - 24.0 - lr.right() - 14.0).max(60.0));
    txt(p, pos2(lr.right() + 14.0, r.center().y), Align2::LEFT_CENTER, &msg, font(TEXT), WHITE);
    if !side.is_empty() {
        txt(p, pos2(right - 6.0, r.center().y), Align2::RIGHT_CENTER, &side, font(SMALL), CYAN_TEXT);
    }
    let can = s.model.can_undo().is_some() && s.model.running.is_none();
    button(p, undo, &s.t("ui.undo"), if can { GREY } else { Color32::from_gray(0x44) }, if can { BLACK } else { Color32::from_gray(0x88) });
    if can {
        s.click(undo, Click::I(Intent::Undo));
    }
    icon(p, Icon::Gear, gear.center(), WHITE);
    s.click(gear, Click::Settings(true));
}

// ---------------------------------------------------------------- shelf window (nested, plan 7.5)
pub(crate) fn shelf(s: &mut CommanderUi, ctx: &egui::Context, main: Rect) {
    let size = s.shelf_size();
    let r = match s.prefs.shelf_rect {
        Some([x, y, w, h]) => Rect::from_min_size(main.min + vec2(x, y), vec2(w, h)),
        // Nested (plan 7.5): over the bottom of the main window just above the queue, centred (7.1).
        None => Rect::from_min_size(pos2(main.center().x - size.x / 2.0, main.bottom() - QUEUE_H - size.y - 8.0), size),
    };
    s.frame.shelf = Some(r);
    let p = ctx.layer_painter(LayerId::new(Order::Middle, Id::unique("cm-shelf")));
    p.rect_filled(r.translate(vec2(0.0, 6.0)).expand(2.0), 10.0, Color32::from_black_alpha(90));
    p.rect_filled(r, 10.0, TEAL);
    s.hit(r, HitKind::Absorb);
    s.target(r, DropTarget::ShelfWindow);
    let title = Rect::from_min_size(r.min, vec2(r.width(), 26.0));
    p.rect_filled(title, CornerRadius { nw: 10, ne: 10, sw: 0, se: 0 }, Color32::from_gray(0xD6));
    txt(&p, title.center(), Align2::CENTER_CENTER, &s.t("ui.shelf_title"), bold(SMALL), Color32::from_gray(0x33));
    s.hit(title, HitKind::ShelfTitle);
    let close = Rect::from_center_size(pos2(title.right() - 16.0, title.center().y), vec2(26.0, 24.0));
    txt(&p, close.center(), Align2::CENTER_CENTER, "×", font(TEXT + 3.0), Color32::from_gray(0x33));
    s.click(close, Click::I(Intent::HideShelf));
    // tabs
    let tabs = Rect::from_min_size(pos2(r.left(), title.bottom()), vec2(r.width(), 34.0));
    let dragging_tab = matches!(s.dragging(), Some(DragSource::BasketTab { .. }));
    if dragging_tab {
        let n = s.model.shelf.tabs.len();
        s.target(tabs, DropTarget::TabStrip { host: TabHost::Shelf, index: n });
    }
    let mut x = tabs.left() + 6.0;
    let shelf_tabs = s.model.shelf.tabs.clone();
    let active = s.model.shelf.active.filter(|a| shelf_tabs.contains(a)).or(shelf_tabs.last().copied());
    let hist_r = Rect::from_min_size(pos2(tabs.right() - 128.0, tabs.top() + 4.0), vec2(90.0, 26.0));
    for (i, b) in shelf_tabs.iter().enumerate() {
        let n = s.model.baskets.get(b).map(|x| x.items.len()).unwrap_or(0);
        let label = format!("{} · {n}", s.model.basket_name(*b));
        let is_active = Some(*b) == active && !s.model.shelf.show_history;
        let f = if is_active { bold(TEXT) } else { font(TEXT) };
        let w = text_w(&p, &label, &f) + 44.0;
        let tr = Rect::from_min_size(pos2(x, tabs.bottom() - 28.0), vec2(w, 28.0));
        if tr.right() > hist_r.left() - 34.0 {
            break;
        }
        let (bg, fg) = if is_active { (BLUE, WHITE) } else { (TEAL_LIGHT, BLACK) };
        p.rect_filled(tr, CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 }, bg);
        txt(&p, tr.left_center() + vec2(10.0, 0.0), Align2::LEFT_CENTER, &label, f, fg);
        s.hit(
            tr,
            HitKind::Grab {
                src: DragSource::BasketTab { from: TabHost::Shelf, basket: *b },
                click: Some(Click::I(Intent::SelectShelfTab { basket: *b })),
            },
        );
        let xr = Rect::from_center_size(pos2(tr.right() - 13.0, tr.center().y), vec2(20.0, 22.0));
        txt(&p, xr.center(), Align2::CENTER_CENTER, "×", font(TEXT), fg);
        s.click(xr, Click::I(Intent::CloseShelfTab { basket: *b }));
        if dragging_tab {
            let (a, bb) = tr.split_left_right_at_fraction(0.5);
            s.target(a, DropTarget::TabStrip { host: TabHost::Shelf, index: i });
            s.target(bb, DropTarget::TabStrip { host: TabHost::Shelf, index: i + 1 });
        }
        x = tr.right() + 4.0;
    }
    let plus = Rect::from_min_size(pos2(x, tabs.bottom() - 28.0), vec2(28.0, 28.0));
    txt(&p, plus.center(), Align2::CENTER_CENTER, "+", bold(TEXT + 2.0), BLACK);
    s.click(plus, Click::I(Intent::NewBasket));
    button(&p, hist_r, &s.t("ui.history"), if s.model.shelf.show_history { YELLOW } else { GREY }, BLACK);
    s.click(hist_r, Click::I(Intent::ToggleBasketHistory));
    // list
    let sum_r = Rect::from_min_max(pos2(r.left(), r.bottom() - 30.0), r.max);
    let list = Rect::from_min_max(pos2(r.left(), tabs.bottom()), pos2(r.right(), sum_r.top()));
    p.rect_filled(list, 0.0, BLUE);
    let lp = p.with_clip_rect(list);
    let lang = s.model.lang;
    if s.model.shelf.show_history {
        let hist = s.model.basket_history.clone();
        if hist.is_empty() {
            txt(&lp, list.left_top() + vec2(12.0, 10.0), Align2::LEFT_TOP, &s.t("ui.history_empty"), font(TEXT), CYAN_TEXT);
        }
        for (i, b) in hist.iter().enumerate() {
            let Some(bk) = s.model.baskets.get(b) else { continue };
            let rr = Rect::from_min_size(pos2(list.left(), list.top() + i as f32 * ROW), vec2(list.width(), ROW));
            let date = bk.saved_at.map(|t| s.model.clock.date(lang, t)).unwrap_or_default();
            let line = s.r(&Msg::new("ui.history_row")
                .a("name", s.model.basket_name(*b))
                .m("items", Msg::new("count.items").n(bk.items.len() as u64))
                .a("date", date));
            txt(&lp, rr.left_center() + vec2(12.0, 0.0), Align2::LEFT_CENTER, &line, font(TEXT), CYAN_TEXT);
            if rr.bottom() <= list.bottom() {
                s.click(rr, Click::I(Intent::RestoreBasket { basket: *b }));
            }
        }
    } else if let Some(b) = active {
        let items = s.model.baskets.get(&b).map(|x| x.items.clone()).unwrap_or_default();
        let rh = ROW + 12.0;
        for (i, n) in items.iter().enumerate() {
            let rr = Rect::from_min_size(pos2(list.left(), list.top() + i as f32 * rh), vec2(list.width(), rh));
            if rr.top() > list.bottom() {
                break;
            }
            let alive = s.model.fs.alive(*n);
            let Some(node) = s.model.fs.get(*n) else { continue };
            let c = if alive { CYAN_TEXT } else { BLUE_DIM };
            let name = elide(&lp, &node.name, &font(TEXT), list.width() - 150.0);
            txt(
                &lp,
                pos2(rr.left() + 12.0, rr.top() + 14.0),
                Align2::LEFT_CENTER,
                &name,
                if node.is_dir() { bold(TEXT) } else { font(TEXT) },
                if node.is_dir() && alive { WHITE } else { c },
            );
            txt(&lp, pos2(rr.left() + 12.0, rr.top() + 31.0), Align2::LEFT_CENTER, &s.model.origin_label(*n), font(SMALL), c);
            let size = if node.is_dir() { s.t("ui.folder") } else { format::size(lang, node.size()) };
            txt(&lp, pos2(rr.right() - 44.0, rr.top() + 14.0), Align2::RIGHT_CENTER, &size, font(TEXT), c);
            let xr = Rect::from_center_size(pos2(rr.right() - 20.0, rr.top() + 14.0), vec2(28.0, 26.0));
            txt(&lp, xr.center(), Align2::CENTER_CENTER, "×", font(TEXT + 2.0), WHITE);
            if xr.bottom() <= list.bottom() {
                s.click(xr, Click::I(Intent::RemoveFromBasket { basket: b, node: *n }));
            }
        }
        if items.is_empty() {
            txt(&lp, list.left_top() + vec2(12.0, 10.0), Align2::LEFT_TOP, &s.t("ui.basket_empty"), font(TEXT), CYAN_TEXT);
        }
        let bytes: u64 = items.iter().filter(|n| s.model.fs.alive(**n)).map(|n| s.model.fs.total_size(*n)).sum();
        let sum =
            s.r(&Msg::new("ui.shelf_sum").m("items", Msg::new("count.items").n(items.len() as u64)).a("size", format::size(lang, bytes)));
        txt(&p, sum_r.left_center() + vec2(12.0, 0.0), Align2::LEFT_CENTER, &sum, bold(SMALL), BLACK);
    } else {
        let g = p.layout(s.t("ui.shelf_empty"), font(TEXT), CYAN_TEXT, list.width() - 24.0);
        p.galley(list.left_top() + vec2(12.0, 12.0), g, CYAN_TEXT);
    }
}

// ---------------------------------------------------------------- sheets
fn modal(s: &mut CommanderUi, ctx: &egui::Context, main: Rect, size: Vec2) -> (Painter, Rect) {
    let p = ctx.layer_painter(LayerId::new(Order::Foreground, Id::unique("cm-sheet")));
    p.rect_filled(main, 0.0, Color32::from_rgba_unmultiplied(0, 0, 40, 110));
    s.hit(main, HitKind::Absorb);
    let r = Rect::from_center_size(main.center(), size);
    p.rect_filled(r.translate(vec2(0.0, 8.0)), 12.0, Color32::from_black_alpha(100));
    p.rect_filled(r, 12.0, GREY);
    p.rect_stroke(r, 12.0, Stroke::new(2.0, BLACK), StrokeKind::Inside);
    (p, r)
}

pub(crate) fn sheets(s: &mut CommanderUi, ctx: &egui::Context, main: Rect) {
    if s.settings_open {
        settings_sheet(s, ctx, main);
        return;
    }
    let Some(sheet) = s.model.sheet.clone() else { return };
    match sheet {
        Sheet::TrashConfirm { files, dirs, bytes, share, .. } => {
            let (p, r) = modal(s, ctx, main, vec2(520.0, if share { 200.0 } else { 170.0 }));
            let mut text = s.r(&Msg::new("ui.trash_confirm")
                .m("files", Msg::new("count.files").n(files))
                .m("dirs", Msg::new("count.dirs").n(dirs))
                .a("size", format::size(s.model.lang, bytes)));
            if share {
                text = format!("{text} {}", s.t("ui.trash_share"));
            }
            let g = p.layout(text, font(18.0), BLACK, r.width() - 48.0);
            p.galley(r.left_top() + vec2(24.0, 24.0), g, BLACK);
            let ok = Rect::from_min_size(pos2(r.right() - 150.0, r.bottom() - 58.0), vec2(126.0, 36.0));
            let no = Rect::from_min_size(pos2(ok.left() - 136.0, ok.top()), vec2(126.0, 36.0));
            button(&p, ok, &s.t("ui.to_trash"), BLUE, WHITE);
            button(&p, no, &s.t("ui.cancel"), TEAL, BLACK);
            s.click(ok, Click::I(Intent::ConfirmSheet));
            s.click(no, Click::I(Intent::CancelSheet));
        }
        Sheet::Errors => {
            let errs = s.model.last_errors.clone();
            let h = (120.0 + errs.len().min(10) as f32 * 44.0).min(main.height() - 80.0);
            let (p, r) = modal(s, ctx, main, vec2(640.0, h));
            txt(&p, r.left_top() + vec2(24.0, 22.0), Align2::LEFT_TOP, &s.t("ui.errors_title"), bold(20.0), BLACK);
            for (i, e) in errs.iter().take(10).enumerate() {
                let y = r.top() + 62.0 + i as f32 * 44.0;
                let line = format!("{} — {}", e.path.rsplit(['/', '\\']).next().unwrap_or(&e.path), s.r(&e.msg));
                txt(&p, pos2(r.left() + 24.0, y), Align2::LEFT_TOP, &elide(&p, &line, &bold(TEXT), r.width() - 48.0), bold(TEXT), BLACK);
                txt(
                    &p,
                    pos2(r.left() + 24.0, y + 19.0),
                    Align2::LEFT_TOP,
                    &elide(&p, &e.detail, &font(SMALL), r.width() - 48.0),
                    font(SMALL),
                    Color32::from_gray(0x33),
                );
            }
            let ok = Rect::from_min_size(pos2(r.right() - 130.0, r.bottom() - 54.0), vec2(106.0, 36.0));
            button(&p, ok, &s.t("ui.ok"), BLUE, WHITE);
            s.click(ok, Click::I(Intent::CancelSheet));
        }
        Sheet::SyncPreview { settings, plan, second, .. } => sync_sheet(s, ctx, main, &settings, &plan, second),
        Sheet::Password { name, wrong } => {
            // The password stays in the UI until it is sent; it is never stored (plan 6.12).
            let (p, r) = modal(s, ctx, main, vec2(520.0, 200.0));
            let t = s.r(&Msg::new("ui.password_title").a("name", name));
            let g = p.layout(t, bold(18.0), BLACK, r.width() - 48.0);
            p.galley(r.left_top() + vec2(24.0, 20.0), g, BLACK);
            if wrong {
                txt(&p, r.left_top() + vec2(24.0, 52.0), Align2::LEFT_TOP, &s.t("hint.wrong_password"), bold(TEXT), RED);
            }
            let field = Rect::from_min_size(r.left_top() + vec2(24.0, 82.0), vec2(r.width() - 48.0, 32.0));
            let mut submit = false;
            egui::Area::new(Id::unique("cm-password")).fixed_pos(field.min).order(Order::Tooltip).show(ctx, |ui| {
                let resp = ui.add_sized(field.size(), egui::TextEdit::singleline(&mut s.password_buf).password(true).font(font(TEXT)));
                resp.request_focus();
                submit = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            });
            s.hit(field, HitKind::Absorb);
            let ok = Rect::from_min_size(pos2(r.right() - 150.0, r.bottom() - 54.0), vec2(126.0, 36.0));
            let no = Rect::from_min_size(pos2(ok.left() - 136.0, ok.top()), vec2(126.0, 36.0));
            button(&p, ok, &s.t("ui.unpack"), BLUE, WHITE);
            button(&p, no, &s.t("ui.cancel"), TEAL, BLACK);
            s.click(ok, Click::PasswordOk);
            s.click(no, Click::I(Intent::CancelSheet));
            if submit && !s.password_buf.is_empty() {
                let password = std::mem::take(&mut s.password_buf);
                s.apply(Intent::UnpackPassword { password });
            }
        }
        Sheet::Later => {
            let (p, r) = modal(s, ctx, main, vec2(520.0, 170.0));
            let g = p.layout(s.t("ui.later_share"), font(18.0), BLACK, r.width() - 48.0);
            p.galley(r.left_top() + vec2(24.0, 24.0), g, BLACK);
            let ok = Rect::from_min_size(pos2(r.right() - 130.0, r.bottom() - 58.0), vec2(106.0, 36.0));
            button(&p, ok, &s.t("ui.ok"), BLUE, WHITE);
            s.click(ok, Click::I(Intent::CancelSheet));
        }
    }
}

/// Srovnat preview (plan 6.15): the settings line, the numbers, Spustit and Zrušit. Deleting
/// is red; a big delete asks a second time.
fn sync_sheet(
    s: &mut CommanderUi,
    ctx: &egui::Context,
    main: Rect,
    settings: &commander_core::settings::SyncSettings,
    plan: &commander_core::sync::SyncPlan,
    second: bool,
) {
    use commander_core::settings::ActionSettings;
    let lang = s.model.lang;
    let mut lines: Vec<(String, bool)> = vec![];
    if second {
        let m = Msg::new("ui.sync_second").m("items", Msg::new("count.items").n(plan.delete_items)).a("total", plan.dst_items.to_string());
        lines.push((s.r(&m), true));
    } else {
        let deletes = if settings.delete_extra { "sync.deletes_extra" } else { "sync.nothing_deleted" };
        let head = Msg::new("ui.sync_settings").m("preset", Msg::new(settings.preset_key())).m("deletes", Msg::new(deletes));
        lines.push((s.r(&head), false));
        if plan.new_files > 0 || plan.new_dirs > 0 {
            let m = if plan.new_dirs > 0 {
                Msg::new("ui.sync_new")
                    .m("files", Msg::new("count.files").n(plan.new_files))
                    .m("dirs", Msg::new("count.dirs").n(plan.new_dirs))
            } else {
                Msg::new("ui.sync_new_files").m("files", Msg::new("count.files").n(plan.new_files))
            };
            lines.push((s.r(&m.a("size", format::size(lang, plan.new_bytes))), false));
        }
        if plan.update_files > 0 {
            let m = Msg::new("ui.sync_update")
                .m("files", Msg::new("count.files").n(plan.update_files))
                .a("size", format::size(lang, plan.update_bytes));
            lines.push((s.r(&m), false));
        }
        if plan.newer_kept > 0 {
            lines.push((s.r(&Msg::new("ui.sync_newer").m("files", Msg::new("count.files").n(plan.newer_kept))), false));
        }
        if plan.delete_items > 0 {
            lines.push((s.r(&Msg::new("ui.sync_delete").m("items", Msg::new("count.items").n(plan.delete_items))), true));
        }
        if !plan.clashes.is_empty() {
            lines.push((s.r(&Msg::new("ui.sync_clash").m("items", Msg::new("count.items").n(plan.clashes.len() as u64))), false));
        }
    }
    let h = 110.0 + lines.len() as f32 * 30.0;
    let (p, r) = modal(s, ctx, main, vec2(600.0, h));
    let mut y = r.top() + 24.0;
    for (i, (t, red)) in lines.iter().enumerate() {
        let f = if i == 0 && !second { bold(TEXT) } else { font(17.0) };
        let g = p.layout(t.clone(), f, if *red { RED } else { BLACK }, r.width() - 48.0);
        let gh = g.size().y;
        p.galley(pos2(r.left() + 24.0, y), g, BLACK);
        y += gh.max(22.0) + 8.0;
    }
    let ok = Rect::from_min_size(pos2(r.right() - 160.0, r.bottom() - 58.0), vec2(136.0, 36.0));
    let no = Rect::from_min_size(pos2(ok.left() - 146.0, ok.top()), vec2(136.0, 36.0));
    let (label, bg) = if second { (s.t("ui.yes_trash"), RED) } else { (s.t("ui.run"), BLUE) };
    button(&p, ok, &label, bg, WHITE);
    button(&p, no, &s.t("ui.cancel"), TEAL, BLACK);
    s.click(ok, Click::I(Intent::ConfirmSheet));
    s.click(no, Click::I(Intent::CancelSheet));
}

/// Third-party licences and new versions live on the web: the app never downloads updates.
const LICENSES_URL: &str = "https://github.com/lioilsources/Commander/blob/main/THIRD-PARTY-LICENSES.md";
const RELEASES_URL: &str = "https://github.com/lioilsources/Commander/releases/latest";

fn settings_sheet(s: &mut CommanderUi, ctx: &egui::Context, main: Rect) {
    use crate::FontSize;
    use commander_core::text::Lang;
    let (p, r) = modal(s, ctx, main, vec2(560.0, 520.0));
    let mut y = r.top() + 22.0;
    let x = r.left() + 24.0;
    txt(&p, pos2(x, y), Align2::LEFT_TOP, &s.t("settings.title"), bold(22.0), BLACK);
    y += 44.0;
    let seg = |s: &mut CommanderUi, p: &Painter, y: f32, label: &str, opts: Vec<(String, bool, Click)>| {
        txt(p, pos2(x, y + 15.0), Align2::LEFT_CENTER, label, bold(TEXT), BLACK);
        let mut bx = x + 190.0;
        for (t, on, c) in opts {
            let w = text_w(p, &t, &bold(TEXT)) + 28.0;
            let br = Rect::from_min_size(pos2(bx, y), vec2(w, 30.0));
            button(p, br, &t, if on { BLUE } else { TEAL }, if on { WHITE } else { BLACK });
            s.click(br, c);
            bx += w + 8.0;
        }
    };
    let lang = s.model.lang;
    seg(
        s,
        &p,
        y,
        &s.t("settings.language"),
        vec![("Čeština".into(), lang == Lang::Cs, Click::Lang(Lang::Cs)), ("English".into(), lang == Lang::En, Click::Lang(Lang::En))],
    );
    y += 44.0;
    let f = s.prefs.font;
    seg(
        s,
        &p,
        y,
        &s.t("settings.font"),
        vec![
            (s.t("font.small"), f == FontSize::Small, Click::Font(FontSize::Small)),
            (s.t("font.medium"), f == FontSize::Medium, Click::Font(FontSize::Medium)),
            (s.t("font.large"), f == FontSize::Large, Click::Font(FontSize::Large)),
        ],
    );
    y += 44.0;
    let hidden = s.model.show_hidden;
    let hr = Rect::from_min_size(pos2(x, y), vec2(r.width() - 48.0, 30.0));
    toggle(&p, hr, &s.t("settings.hidden"), hidden, false);
    s.click(hr, Click::ToggleHidden);
    y += 44.0;
    let tr = Rect::from_min_size(pos2(x, y), vec2(text_w(&p, &s.t("settings.tour"), &bold(TEXT)) + 28.0, 30.0));
    button(&p, tr, &s.t("settings.tour"), TEAL, BLACK);
    s.click(tr, Click::TourRestart);
    let cr = Rect::from_min_size(pos2(tr.right() + 10.0, y), vec2(text_w(&p, &s.t("settings.clear_cache"), &bold(TEXT)) + 28.0, 30.0));
    button(&p, cr, &s.t("settings.clear_cache"), TEAL, BLACK);
    s.click(cr, Click::ClearCache);
    y += 50.0;
    let v = s.r(&Msg::new("settings.version").a("v", s.version));
    txt(&p, pos2(x, y), Align2::LEFT_TOP, &v, font(TEXT), BLACK);
    y += 28.0;
    txt(&p, pos2(x, y), Align2::LEFT_TOP, &s.t("settings.licenses"), bold(TEXT), BLACK);
    y += 22.0;
    let g = p.layout(s.t("settings.licenses_text"), font(SMALL), BLACK, r.width() - 48.0);
    let gh = g.size().y;
    p.galley(pos2(x, y), g, BLACK);
    y += gh + 10.0;
    let mut bx = x;
    for (k, url) in [("settings.licenses_list", LICENSES_URL), ("settings.updates", RELEASES_URL)] {
        let t = s.t(k);
        let br = Rect::from_min_size(pos2(bx, y), vec2(text_w(&p, &t, &bold(TEXT)) + 28.0, 30.0));
        button(&p, br, &t, TEAL, BLACK);
        s.click(br, Click::Url(url));
        bx = br.right() + 10.0;
    }
    let ok = Rect::from_min_size(pos2(r.right() - 90.0, r.bottom() - 54.0), vec2(66.0, 34.0));
    button(&p, ok, "✓", BLUE, WHITE);
    s.click(ok, Click::Settings(false));
}

pub(crate) fn toggle(p: &Painter, r: Rect, label: &str, on: bool, warn: bool) {
    let fg = if warn { RED } else { BLACK };
    let lr = Rect::from_min_max(r.min, pos2(r.right() - 48.0, r.bottom()));
    let g = p.layout(label.to_string(), if warn { bold(TEXT) } else { font(TEXT) }, fg, lr.width());
    let gh = g.size().y;
    p.galley(pos2(lr.left(), r.center().y - gh / 2.0), g, fg);
    let k = Rect::from_min_size(pos2(r.right() - 40.0, r.center().y - 11.0), vec2(38.0, 22.0));
    p.rect_filled(k, 11.0, if on { BLUE } else { Color32::from_gray(0x66) });
    let kx = if on { k.right() - 11.0 } else { k.left() + 11.0 };
    p.circle_filled(pos2(kx, k.center().y), 8.0, Color32::from_gray(0xEE));
}

// ---------------------------------------------------------------- tour (plan 5.7)
pub(crate) fn tour(s: &mut CommanderUi, ctx: &egui::Context, main: Rect) {
    let Some(step) = s.tour else { return };
    let p = ctx.layer_painter(LayerId::new(Order::Foreground, Id::unique("cm-tour")));
    let r = Rect::from_center_size(pos2(main.center().x, main.top() + 120.0), vec2(560.0, 120.0));
    p.rect_filled(r.translate(vec2(0.0, 6.0)), 12.0, Color32::from_black_alpha(100));
    p.rect_filled(r, 12.0, YELLOW);
    p.rect_stroke(r, 12.0, Stroke::new(2.0, BLACK), StrokeKind::Inside);
    s.hit(r, HitKind::Absorb);
    txt(&p, r.left_top() + vec2(20.0, 14.0), Align2::LEFT_TOP, &s.t("tour.title"), bold(SMALL), BLACK);
    let g = p.layout(s.t(&format!("tour.{step}")), bold(18.0), BLACK, r.width() - 40.0);
    p.galley(r.left_top() + vec2(20.0, 36.0), g, BLACK);
    let next = Rect::from_min_size(pos2(r.right() - 120.0, r.bottom() - 42.0), vec2(104.0, 30.0));
    let skip = Rect::from_min_size(pos2(next.left() - 114.0, next.top()), vec2(104.0, 30.0));
    button(&p, next, &s.t(if step < 3 { "tour.next" } else { "tour.done" }), BLUE, WHITE);
    button(&p, skip, &s.t("tour.skip"), TEAL, BLACK);
    s.click(next, Click::TourNext);
    s.click(skip, Click::TourSkip);
}

// ---------------------------------------------------------------- overlay: highlight and ghost
pub(crate) fn overlay(s: &mut CommanderUi, ctx: &egui::Context) {
    let p = ctx.layer_painter(CommanderUi::ghost_layer());
    let pos = match &s.demo_pointer {
        Some(d) => s.demo_pos(d),
        None => ctx.input(|i| i.pointer.hover_pos()),
    };
    if s.demo_pointer.is_some()
        && let Some(pp) = pos
    {
        cursor(&p, pp);
    }
    if let Some((m, d)) = s.demo_hint.clone()
        && let Some(pp) = s.demo_pos(&d)
    {
        cursor(&p, pp);
        let t = s.r(&m);
        ghost(&p, pp, &t, false, ctx.content_rect());
    }
    if let Some(src) = s.dragging() {
        // Valid big targets glow, the one under the cursor gets the full frame (plan 5.7).
        for (r, t) in s.frame.targets.clone() {
            if matches!(t, DropTarget::Row { .. }) {
                continue;
            }
            if matches!(s.resolution(&src, &t), Resolution::Do(_)) {
                p.rect_stroke(r, 2.0, Stroke::new(1.0, YELLOW.gamma_multiply(0.6)), StrokeKind::Inside);
            }
        }
        if let Some(pos) = pos {
            let dst = s.target_at(pos);
            let res = s.resolution(&src, &dst);
            let (text, ok) = match &res {
                Resolution::Do(i) => (s.r(&commander_core::describe(i, &s.model)), true),
                Resolution::Hint(h) => (s.r(h), false),
            };
            if ok && let Some(r) = s.target_rect_at(pos) {
                p.rect_stroke(r, 2.0, Stroke::new(3.0, YELLOW), StrokeKind::Inside);
            }
            ghost(&p, pos, &text, ok, ctx.content_rect());
        }
    }
    if let Some((m, at, _)) = s.transient.clone() {
        let t = s.r(&m);
        ghost(&p, at, &t, false, ctx.content_rect());
    }
}

fn cursor(p: &Painter, at: Pos2) {
    let pts = [(0.0, 0.0), (0.0, 22.0), (5.0, 17.0), (9.0, 26.0), (13.0, 24.0), (9.0, 15.0), (16.0, 15.0)];
    let v: Vec<Pos2> = pts.iter().map(|(x, y)| at + vec2(*x, *y)).collect();
    p.add(egui::Shape::convex_polygon(v.clone(), WHITE, Stroke::NONE));
    p.add(egui::Shape::closed_line(v, Stroke::new(1.5, BLACK)));
}

pub(crate) fn ghost(p: &Painter, at: Pos2, text: &str, ok: bool, screen: Rect) {
    let g = p.layout(text.to_string(), bold(16.0), BLACK, 460.0);
    let size = g.size() + vec2(24.0, 16.0);
    let mut min = at + vec2(18.0, 22.0);
    if min.x + size.x > screen.right() - 4.0 {
        min.x = at.x - size.x - 10.0;
    }
    if min.y + size.y > screen.bottom() - 4.0 {
        min.y = at.y - size.y - 10.0;
    }
    let r = Rect::from_min_size(min, size);
    p.rect_filled(r.translate(vec2(0.0, 5.0)), 6.0, Color32::from_black_alpha(90));
    p.rect_filled(r, 6.0, if ok { YELLOW } else { Color32::from_rgb(0xFF, 0xE0, 0x8A) });
    p.rect_stroke(r, 6.0, Stroke::new(2.0, BLACK), StrokeKind::Inside);
    p.galley(r.min + vec2(12.0, 8.0), g, BLACK);
}

impl CommanderUi {
    fn target_rect_at(&self, pos: Pos2) -> Option<Rect> {
        self.frame.targets.iter().rev().find(|(r, _)| r.contains(pos)).map(|(r, _)| *r)
    }
}
