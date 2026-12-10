//! Image viewers and galleries as windows next to the main window (plan 8.2–8.4, 8.6).
//! Native: real system windows (egui viewports) that keep their place relative to the main
//! window. Web and screenshots: the same content inside the main window.

use crate::CommanderUi;
use crate::theme::*;
use commander_core::fs::NodeId;
use commander_core::grammar::Intent;
use commander_core::open::{GALLERY_PAGE, Win, WinId, WinKind, shown_inside};
use commander_core::text::Msg;
use egui::{Align2, Color32, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2, ViewportBuilder, ViewportCommand, ViewportId, pos2, vec2};
use std::collections::HashMap;
use std::path::PathBuf;

/// Viewer background: neutral so the blue does not tint photos (plan 8.3).
pub const VIEWER_BG: Color32 = Color32::from_rgb(0x1E, 0x1E, 0x1E);
/// Longest side of a decoded image for the viewer and for gallery thumbnails.
pub const VIEW_SIDE: u32 = 3000;
pub const THUMB_SIDE: u32 = 320;
const SNAP: f32 = 16.0;
const CASCADE: f32 = 32.0;
const BESIDE_MIN: f32 = 360.0;

/// A decoded image as the host delivers it.
pub enum Img {
    Loading,
    Ready(egui::TextureHandle),
    Failed,
}

/// Decodes images off the UI thread (the app); the web demo and the practice tree have none.
pub trait ImageSource {
    fn get(&mut self, ctx: &egui::Context, path: &std::path::Path, max_side: u32) -> Img;
}

/// Per-window state that only the UI needs.
#[derive(Clone, Debug, Default)]
pub struct WinState {
    /// Offset of the window's top-left corner from the main window's, and its size.
    pub offset: Vec2,
    pub size: Vec2,
    pub placed: bool,
    pub zoom: f32,
    pub pan: Vec2,
    pub pinned: bool,
    /// The window's level as last set: above others or normal.
    pub on_top: bool,
    /// The time-line knob while it is being dragged.
    pub scrub: Option<f64>,
}

pub fn default_size(w: &Win) -> Vec2 {
    match w.kind {
        WinKind::Image { .. } => vec2(640.0, 400.0),
        WinKind::Gallery { .. } => vec2(900.0, 520.0),
        WinKind::Media { audio: false, .. } => vec2(640.0, 400.0),
        WinKind::Media { audio: true, .. } => vec2(420.0, 120.0),
    }
}

/// What the host's player shows this frame (plan 8.5).
pub struct MediaView {
    pub texture: Option<egui::TextureHandle>,
    pub time: f64,
    pub duration: f64,
    pub paused: bool,
    pub volume: f64,
    pub failed: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MediaCmd {
    TogglePause,
    Seek(f64),
    Volume(f64),
}

/// Plays video and sound (the app, through libmpv); none in the web demo and the practice tree.
pub trait MediaSource {
    /// Starts the player on first ask, keeps its mute in step with the model.
    fn view(&mut self, ctx: &egui::Context, win: WinId, path: &std::path::Path, muted: bool) -> MediaView;
    fn control(&mut self, win: WinId, c: MediaCmd);
    /// Stops players whose windows closed.
    fn retain(&mut self, alive: &[WinId]);
}

/// Where a new window goes (plan 8.6): beside the main window on the side with more room,
/// top-aligned; without 360 points there, over the main window's top-right corner. Each
/// further window 32 points right and down, starting over at the screen's edge.
pub fn place(main: Rect, monitor: Vec2, size: Vec2, nth: usize) -> Vec2 {
    let right_room = monitor.x - main.right();
    let left_room = main.left();
    let first = if right_room >= left_room && right_room >= BESIDE_MIN {
        pos2(main.right(), main.top())
    } else if left_room >= BESIDE_MIN {
        pos2(main.left() - size.x.min(left_room), main.top())
    } else {
        pos2(main.right() - size.x - 24.0, main.top() + 24.0)
    };
    let mut p = first + vec2(CASCADE, CASCADE) * nth as f32;
    if p.x + size.x > monitor.x || p.y + size.y > monitor.y {
        let fit = ((monitor.y - first.y - size.y) / CASCADE).max(0.0) as usize + 1;
        p = first + vec2(CASCADE, CASCADE) * (nth % fit) as f32;
    }
    p - main.min
}

/// Snaps a window within 16 points of the main window's or the screen's edges (plan 8.6).
pub fn snap(win: Rect, main: Rect, monitor: Vec2) -> Pos2 {
    let mut p = win.min;
    let xs = [main.right(), main.left() - win.width(), main.left(), main.right() - win.width(), 0.0, monitor.x - win.width()];
    let ys = [main.top(), main.bottom() - win.height(), main.bottom(), main.top() - win.height(), 0.0, monitor.y - win.height()];
    if let Some(x) = xs.iter().find(|x| (win.left() - **x).abs() < SNAP) {
        p.x = *x;
    }
    if let Some(y) = ys.iter().find(|y| (win.top() - **y).abs() < SNAP) {
        p.y = *y;
    }
    p
}

/// Keeps a window on the screen; it stops at the edge when the main window moves.
pub fn clamp_to_screen(p: Pos2, size: Vec2, monitor: Vec2) -> Pos2 {
    pos2(p.x.clamp(0.0, (monitor.x - size.x).max(0.0)), p.y.clamp(0.0, (monitor.y - size.y).max(0.0)))
}

fn title(s: &CommanderUi, w: &Win) -> String {
    match &w.kind {
        WinKind::Image { .. } | WinKind::Media { .. } => {
            w.image().and_then(|n| s.model.fs.get(n)).map(|n| n.name.clone()).unwrap_or_default()
        }
        WinKind::Gallery { items, .. } => s.r(&Msg::new("count.files").n(items.len() as u64)),
    }
}

/// Draws every open window; called once per frame from the main viewport.
pub(crate) fn windows(s: &mut CommanderUi, ctx: &egui::Context) {
    let main_info = ctx.input(|i| (i.viewport().outer_rect, i.viewport().monitor_size, i.viewport().minimized));
    // Minimising the main window hides its windows (plan 8.6); they come back with it. Pinned
    // players stay.
    let minimized = main_info.2 == Some(true);
    if let Some(m) = s.media.as_mut() {
        let alive: Vec<WinId> = s.model.windows.iter().filter(|w| matches!(w.kind, WinKind::Media { .. })).map(|w| w.id).collect();
        m.retain(&alive);
    }
    let main = main_info.0.unwrap_or(Rect::from_min_size(Pos2::ZERO, ctx.content_rect().size()));
    let monitor = main_info.1.unwrap_or(vec2(main.right() + 1200.0, main.bottom() + 400.0));
    let main_moved = s.last_main.is_some_and(|m| (m - main.min).length() > 0.5);
    s.last_main = Some(main.min);
    let wins = s.model.windows.clone();
    s.win_state.retain(|id, _| wins.iter().any(|w| w.id == *id));
    let mut focused = ctx.input(|i| i.viewport().focused) == Some(true);
    let mut intents: Vec<Intent> = vec![];
    for (nth, w) in wins.iter().enumerate() {
        let pinned = matches!(w.kind, WinKind::Media { pinned: true, .. });
        if minimized && !pinned {
            continue;
        }
        let st = s.win_state.entry(w.id).or_default();
        if !st.placed {
            st.size = s.prefs.win_rects.get(w.kind_key()).map(|r| vec2(r[2], r[3])).unwrap_or(default_size(w));
            let first_of_kind = !wins[..nth].iter().any(|o| o.kind_key() == w.kind_key());
            st.offset = match s.prefs.win_rects.get(w.kind_key()) {
                Some(r) if first_of_kind => vec2(r[0], r[1]),
                _ => place(main, monitor, st.size, nth),
            };
            st.zoom = 1.0;
        }
        // Inside the main window (web, screenshots): over its right part, cascading.
        let want = if ctx.embed_viewports() {
            let c = main.size();
            pos2((c.x - st.size.x - 24.0).max(0.0), 24.0) + vec2(CASCADE, CASCADE) * (nth % 6) as f32
        } else {
            clamp_to_screen(main.min + st.offset, st.size, monitor)
        };
        let (placed, size) = (st.placed, st.size);
        let vid = ViewportId::from_hash_of(("cm-win", w.id));
        let mut b = ViewportBuilder::default().with_title(title(s, w)).with_min_inner_size([320.0, 120.0]);
        if !placed {
            b = b.with_inner_size(size).with_position(want);
        }
        if placed && main_moved && !ctx.embed_viewports() {
            ctx.send_viewport_cmd_to(vid, ViewportCommand::OuterPosition(want));
        }
        // Always above the main window while Commander is in use; above every application
        // only when pinned (plan 8.6).
        let top = on_top(pinned, s.app_focused);
        let level = if top { egui::WindowLevel::AlwaysOnTop } else { egui::WindowLevel::Normal };
        if !placed {
            b = b.with_window_level(level);
        } else if s.win_state.get(&w.id).is_some_and(|st| st.on_top != top) {
            ctx.send_viewport_cmd_to(vid, ViewportCommand::WindowLevel(level));
        }
        if let Some(st) = s.win_state.get_mut(&w.id) {
            st.pinned = pinned;
            st.on_top = top;
        }
        let mut out = WinOut::default();
        if ctx.embed_viewports() {
            // Web and screenshots: a plain area with a title strip, where we put it.
            let t = title(s, w);
            egui::Area::new(egui::Id::unique(("cm-win-embedded", w.id)))
                .fixed_pos(want)
                .order(egui::Order::Foreground)
                .fade_in(false)
                .show(ctx, |ui| {
                    let (r, _) = ui.allocate_exact_size(size + vec2(0.0, 28.0), Sense::hover());
                    // The panels underneath must not see clicks meant for this window.
                    s.hit(r, crate::HitKind::Absorb);
                    let p = ui.painter();
                    p.rect_filled(r.translate(vec2(0.0, 6.0)), 8.0, Color32::from_black_alpha(90));
                    p.rect_filled(r, 8.0, VIEWER_BG);
                    let bar = Rect::from_min_size(r.min, vec2(r.width(), 28.0));
                    p.rect_filled(bar, egui::CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 }, Color32::from_gray(0xD6));
                    p.text(bar.center(), Align2::CENTER_CENTER, t, bold(SMALL), Color32::from_gray(0x33));
                    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(bar.left_bottom(), r.max)));
                    out = content(s, &mut inner, w);
                });
        } else {
            ctx.show_viewport_immediate(vid, b, |ui, _class| {
                out = content(s, ui, w);
                let i = ui.ctx().input(|i| (i.viewport().close_requested(), i.viewport().outer_rect, i.viewport().focused));
                out.close |= i.0;
                out.rect = i.1;
                out.focused = i.2 == Some(true);
            });
        }
        focused |= out.focused;
        let st = s.win_state.entry(w.id).or_default();
        st.placed = true;
        if let Some(r) = out.rect {
            st.size = r.size();
            // The user moved it: remember where, snapped to the main window or the screen.
            if !main_moved && !ctx.embed_viewports() && (r.min - (main.min + st.offset)).length() > 0.5 {
                let snapped = snap(r, main, monitor);
                if (snapped - r.min).length() > 0.5 && !ctx.input(|i| i.pointer.any_down()) {
                    ctx.send_viewport_cmd_to(vid, ViewportCommand::OuterPosition(snapped));
                }
                st.offset = snapped - main.min;
            }
        }
        if out.close {
            s.prefs.win_rects.insert(w.kind_key().to_string(), [st.offset.x, st.offset.y, st.size.x, st.size.y]);
            s.dirty = true;
            intents.push(Intent::CloseWindow { win: w.id });
        }
        if out.fullscreen {
            ctx.send_viewport_cmd_to(vid, ViewportCommand::Fullscreen(!w.fullscreen));
        }
        intents.extend(out.intents);
    }
    // Seen next frame: a window that just became active turns its siblings on top.
    s.app_focused = focused;
    for i in intents {
        s.apply(i);
    }
}

#[derive(Default)]
struct WinOut {
    intents: Vec<Intent>,
    close: bool,
    fullscreen: bool,
    rect: Option<Rect>,
    focused: bool,
}

/// A window floats above others while Commander is the active application (so it never hides
/// behind the main window) or when it is pinned; otherwise it is an ordinary window and does
/// not cover other applications.
pub fn on_top(pinned: bool, app_focused: bool) -> bool {
    pinned || app_focused
}

fn content(s: &mut CommanderUi, ui: &mut egui::Ui, w: &Win) -> WinOut {
    let mut out = WinOut::default();
    let rect = ui.max_rect();
    match &w.kind {
        WinKind::Image { list, index } => {
            ui.painter().rect_filled(rect, 0.0, VIEWER_BG);
            let bar = Rect::from_min_size(rect.left_bottom() - vec2(0.0, 44.0), vec2(rect.width(), 44.0));
            let area = Rect::from_min_max(rect.min, pos2(rect.right(), bar.top()));
            if let Some(n) = list.get(*index).copied() {
                image_area(s, ui, w.id, n, area, &mut out);
            }
            ui.painter().rect_filled(bar, 0.0, Color32::from_rgb(0x2A, 0x2A, 0x2A));
            let mut x = bar.left() + 10.0;
            let mut btn = |ui: &mut egui::Ui, label: &str, i: Option<Intent>, out: &mut WinOut| -> bool {
                let r =
                    Rect::from_min_size(pos2(x, bar.top() + 7.0), vec2(crate::draw::text_w(ui.painter(), label, &bold(TEXT)) + 24.0, 30.0));
                x = r.right() + 8.0;
                crate::draw::button(ui.painter(), r, label, Color32::from_gray(0x44), Color32::WHITE);
                let clicked = ui.interact(r, ui.scope_id().with(label), Sense::click()).clicked();
                if clicked && let Some(i) = i {
                    out.intents.push(i);
                }
                clicked
            };
            if list.len() > 1 {
                btn(ui, "◀", Some(Intent::WinStep { win: w.id, delta: -1 }), &mut out);
                btn(ui, "▶", Some(Intent::WinStep { win: w.id, delta: 1 }), &mut out);
            }
            let sys = s.t("ui.open_in_system");
            btn(ui, &sys, Some(Intent::WinToSystem { win: w.id, failed: false }), &mut out);
            let fs = s.t("ui.fullscreen");
            if btn(ui, &fs, Some(Intent::WinFullscreen { win: w.id }), &mut out) {
                out.fullscreen = true;
            }
            let close = s.t("ui.close");
            if btn(ui, &close, None, &mut out) {
                out.close = true;
            }
            if list.len() > 1 {
                let t = format!("{} / {}", index + 1, list.len());
                ui.painter().text(bar.right_center() - vec2(12.0, 0.0), Align2::RIGHT_CENTER, t, font(TEXT), Color32::from_gray(0xCC));
            }
        }
        WinKind::Gallery { items, page, .. } => gallery(s, ui, w.id, items, *page, rect, &mut out),
        WinKind::Media { node, audio, muted, pinned } => media(s, ui, w.id, *node, *audio, *muted, *pinned, rect, &mut out),
    }
    out
}

fn clock(t: f64) -> String {
    let t = t.max(0.0) as u64;
    if t >= 3600 { format!("{}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60) } else { format!("{}:{:02}", t / 60, t % 60) }
}

/// Video and sound window (plan 8.5): click on the picture plays and pauses; a time line to
/// drag, volume, mute, the pin, open in the system, full screen, close.
#[allow(clippy::too_many_arguments)]
fn media(
    s: &mut CommanderUi,
    ui: &mut egui::Ui,
    id: WinId,
    n: NodeId,
    audio: bool,
    muted: bool,
    pinned: bool,
    rect: Rect,
    out: &mut WinOut,
) {
    let p = ui.painter().clone();
    p.rect_filled(rect, 0.0, VIEWER_BG);
    let path = s.model.fs.is_local().then(|| s.model.fs.path_of(n)).flatten();
    let view = match (path, s.media.as_mut()) {
        (Some(path), Some(src)) => Some(src.view(ui.ctx(), id, &path, muted)),
        _ => None,
    };
    if view.as_ref().is_some_and(|v| v.failed) {
        out.intents.push(Intent::WinToSystem { win: id, failed: true });
        return;
    }
    let bar_h = 76.0;
    let bar = Rect::from_min_size(pos2(rect.left(), rect.bottom() - bar_h), vec2(rect.width(), bar_h));
    let area = Rect::from_min_max(rect.min, pos2(rect.right(), bar.top()));
    if !audio {
        match view.as_ref().and_then(|v| v.texture.clone()) {
            Some(t) => {
                let sz = t.resolution_vec2();
                let f = (area.width() / sz.x).min(area.height() / sz.y);
                p.image(
                    t.id(),
                    Rect::from_center_size(area.center(), sz * f),
                    Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
            None if view.is_none() => placeholder(s, &p, area.shrink(16.0), n, true),
            None => {
                let t = s.t("ui.loading");
                p.text(area.center(), Align2::CENTER_CENTER, t, font(TEXT), Color32::from_gray(0xAA));
            }
        }
        if view.as_ref().is_some_and(|v| v.paused) {
            let c = area.center();
            p.circle_filled(c, 30.0, Color32::from_black_alpha(140));
            p.add(egui::Shape::convex_polygon(
                vec![c + vec2(-9.0, -14.0), c + vec2(15.0, 0.0), c + vec2(-9.0, 14.0)],
                Color32::WHITE,
                Stroke::NONE,
            ));
        }
        if ui.interact(area, ui.scope_id().with(("pic", id)), Sense::click()).clicked()
            && let Some(m) = s.media.as_mut()
        {
            m.control(id, MediaCmd::TogglePause);
        }
    } else {
        let name = s.model.fs.node(n).name.clone();
        p.text(
            pos2(rect.left() + 14.0, rect.top() + 14.0),
            Align2::LEFT_TOP,
            elide_name(&p, &name, rect.width() - 28.0),
            bold(TEXT),
            Color32::WHITE,
        );
    }
    p.rect_filled(bar, 0.0, Color32::from_rgb(0x2A, 0x2A, 0x2A));
    // Time line, dragged to seek.
    let (time, dur, paused, vol) = view.as_ref().map(|v| (v.time, v.duration, v.paused, v.volume)).unwrap_or((0.0, 0.0, true, 100.0));
    let line = Rect::from_min_size(pos2(bar.left() + 14.0, bar.top() + 10.0), vec2(bar.width() - 28.0 - 110.0, 12.0));
    let resp = ui.interact(line.expand2(vec2(0.0, 6.0)), ui.scope_id().with(("time", id)), Sense::click_and_drag());
    let st = s.win_state.entry(id).or_default();
    if let Some(pos) = resp.interact_pointer_pos()
        && dur > 0.0
        && (resp.dragged() || resp.clicked())
    {
        st.scrub = Some(((pos.x - line.left()) / line.width()).clamp(0.0, 1.0) as f64 * dur);
    }
    let shown = st.scrub.unwrap_or(time);
    if (resp.drag_stopped() || resp.clicked())
        && let Some(t) = st.scrub.take()
        && let Some(m) = s.media.as_mut()
    {
        m.control(id, MediaCmd::Seek(t));
    }
    p.rect_filled(line.shrink2(vec2(0.0, 3.0)), 3.0, Color32::from_gray(0x55));
    let frac = if dur > 0.0 { (shown / dur).clamp(0.0, 1.0) as f32 } else { 0.0 };
    p.rect_filled(Rect::from_min_size(line.min + vec2(0.0, 3.0), vec2(line.width() * frac, 6.0)), 3.0, CYAN_TEXT);
    p.circle_filled(pos2(line.left() + line.width() * frac, line.center().y), 7.0, Color32::WHITE);
    p.text(
        pos2(bar.right() - 14.0, line.center().y),
        Align2::RIGHT_CENTER,
        format!("{} / {}", clock(shown), clock(dur)),
        font(SMALL),
        Color32::from_gray(0xCC),
    );
    // Buttons.
    let mut x = bar.left() + 10.0;
    let y = bar.top() + 34.0;
    let btn = |ui: &mut egui::Ui, x: &mut f32, label: &str, on: bool| -> bool {
        let r = Rect::from_min_size(pos2(*x, y), vec2(crate::draw::text_w(ui.painter(), label, &bold(SMALL)) + 20.0, 30.0));
        *x = r.right() + 6.0;
        crate::draw::button(ui.painter(), r, label, if on { BLUE } else { Color32::from_gray(0x44) }, Color32::WHITE);
        ui.interact(r, ui.scope_id().with((label, id)), Sense::click()).clicked()
    };
    // Play / pause drawn, not a font glyph (F1 decision 9).
    let pr = Rect::from_min_size(pos2(x, y), vec2(40.0, 30.0));
    let play_clicked = btn(ui, &mut x, "      ", false);
    let c = pr.center();
    if paused {
        p.add(egui::Shape::convex_polygon(
            vec![c + vec2(-5.0, -8.0), c + vec2(8.0, 0.0), c + vec2(-5.0, 8.0)],
            Color32::WHITE,
            Stroke::NONE,
        ));
    } else {
        p.rect_filled(Rect::from_center_size(c - vec2(4.0, 0.0), vec2(4.0, 15.0)), 1.0, Color32::WHITE);
        p.rect_filled(Rect::from_center_size(c + vec2(4.0, 0.0), vec2(4.0, 15.0)), 1.0, Color32::WHITE);
    }
    if play_clicked && let Some(m) = s.media.as_mut() {
        m.control(id, MediaCmd::TogglePause);
    }
    let mute_t = s.t(if muted { "ui.unmute" } else { "ui.mute" });
    if btn(ui, &mut x, &mute_t, muted) {
        out.intents.push(Intent::WinMute { win: id });
    }
    // Volume: a short bar, click or drag.
    let vr = Rect::from_min_size(pos2(x + 4.0, y + 9.0), vec2(80.0, 12.0));
    x = vr.right() + 10.0;
    let vresp = ui.interact(vr.expand(4.0), ui.scope_id().with(("vol", id)), Sense::click_and_drag());
    if let Some(pos) = vresp.interact_pointer_pos()
        && (vresp.dragged() || vresp.clicked())
        && let Some(m) = s.media.as_mut()
    {
        m.control(id, MediaCmd::Volume(((pos.x - vr.left()) / vr.width()).clamp(0.0, 1.0) as f64 * 100.0));
    }
    p.rect_filled(vr.shrink2(vec2(0.0, 3.0)), 3.0, Color32::from_gray(0x55));
    p.rect_filled(
        Rect::from_min_size(vr.min + vec2(0.0, 3.0), vec2(vr.width() * (vol / 100.0).clamp(0.0, 1.0) as f32, 6.0)),
        3.0,
        Color32::from_gray(0xDD),
    );
    let pin_t = s.t("ui.pin");
    if btn(ui, &mut x, &pin_t, pinned) {
        out.intents.push(Intent::WinPin { win: id });
    }
    let sys = s.t("ui.open_in_system");
    if btn(ui, &mut x, &sys, false) {
        out.intents.push(Intent::WinToSystem { win: id, failed: false });
    }
    if !audio {
        let fs = s.t("ui.fullscreen");
        if btn(ui, &mut x, &fs, false) {
            out.intents.push(Intent::WinFullscreen { win: id });
            out.fullscreen = true;
        }
    }
    let close = s.t("ui.close");
    if btn(ui, &mut x, &close, false) {
        out.close = true;
    }
}

fn elide_name(p: &egui::Painter, s: &str, w: f32) -> String {
    crate::draw::elide(p, s, &bold(TEXT), w)
}

/// Fit, wheel zoom, drag to pan (plan 8.3).
fn image_area(s: &mut CommanderUi, ui: &mut egui::Ui, id: WinId, n: NodeId, area: Rect, out: &mut WinOut) {
    let resp = ui.interact(area, ui.scope_id().with(("img", id)), Sense::drag());
    let st = s.win_state.entry(id).or_default();
    if resp.hovered() {
        let wheel = ui.ctx().input(|i| i.smooth_scroll_delta.y);
        if wheel != 0.0 {
            st.zoom = (st.zoom * (1.0 + wheel / 400.0)).clamp(1.0, 12.0);
        }
    }
    st.pan += resp.drag_delta();
    if st.zoom <= 1.0 {
        st.pan = Vec2::ZERO;
    }
    let (zoom, pan) = (st.zoom, st.pan);
    match texture(s, ui.ctx(), n, VIEW_SIDE) {
        Some(Img::Ready(t)) => {
            let sz = t.resolution_vec2();
            let fit = (area.width() / sz.x).min(area.height() / sz.y).min(1.0) * zoom;
            let r = Rect::from_center_size(area.center() + pan, sz * fit);
            ui.painter().with_clip_rect(area).image(t.id(), r, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
        }
        Some(Img::Failed) => out.intents.push(Intent::WinToSystem { win: id, failed: true }),
        Some(Img::Loading) => {
            let t = s.t("ui.loading");
            ui.painter().text(area.center(), Align2::CENTER_CENTER, t, font(TEXT), Color32::from_gray(0xAA));
        }
        None => placeholder(s, ui.painter(), area.shrink(24.0), n, true),
    }
}

/// The host's decoded image, or None for the practice tree (a drawn stand-in).
fn texture(s: &mut CommanderUi, ctx: &egui::Context, n: NodeId, side: u32) -> Option<Img> {
    if !s.model.fs.is_local() {
        return None;
    }
    let path: PathBuf = s.model.fs.path_of(n)?;
    let src = s.images.as_mut()?;
    Some(src.get(ctx, &path, side))
}

/// A stand-in picture for practice files: a colour from the name, the kind and the name.
fn placeholder(s: &CommanderUi, p: &egui::Painter, r: Rect, n: NodeId, big: bool) {
    stand_in(s, p, r, n, big, shown_inside(&s.model, n));
}

fn stand_in(s: &CommanderUi, p: &egui::Painter, r: Rect, n: NodeId, big: bool, picture: bool) {
    let node = s.model.fs.node(n);
    let h = node.name.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    let c = Color32::from_rgb(60 + (h % 120) as u8, 70 + (h / 7 % 110) as u8, 90 + (h / 13 % 120) as u8);
    if picture {
        p.rect_filled(r, 6.0, c);
        let sun = r.center() + vec2(r.width() * 0.22, -r.height() * 0.18);
        p.circle_filled(sun, r.height().min(r.width()) * 0.09, Color32::from_rgba_unmultiplied(255, 240, 200, 200));
        let base = r.bottom() - r.height() * 0.08;
        p.add(egui::Shape::convex_polygon(
            vec![
                pos2(r.left() + r.width() * 0.1, base),
                pos2(r.left() + r.width() * 0.4, r.top() + r.height() * 0.4),
                pos2(r.left() + r.width() * 0.7, base),
            ],
            Color32::from_black_alpha(90),
            Stroke::NONE,
        ));
    } else {
        // A sheet of paper with the extension: the kind at a glance.
        p.rect_filled(r, 6.0, Color32::from_gray(0x3A));
        let side = r.height().min(r.width()) * 0.55;
        let page = Rect::from_center_size(r.center() - vec2(0.0, 8.0), vec2(side * 0.75, side));
        p.rect_filled(page, 3.0, Color32::from_gray(0xE8));
        let ext = node.ext().unwrap_or_default().to_uppercase();
        p.text(page.center(), Align2::CENTER_CENTER, ext, bold(TEXT), Color32::from_gray(0x33));
    }
    if big {
        p.text(r.center_bottom() - vec2(0.0, 12.0), Align2::CENTER_BOTTOM, &node.name, bold(TEXT), Color32::WHITE);
    }
}

/// 5 × 2 tiles, arrows and "Strana 3 z 1000" (plan 8.4). Only this page and the next load.
fn gallery(s: &mut CommanderUi, ui: &mut egui::Ui, id: WinId, items: &[NodeId], page: usize, rect: Rect, out: &mut WinOut) {
    let p = ui.painter().clone();
    p.rect_filled(rect, 0.0, VIEWER_BG);
    let pages = items.len().div_ceil(GALLERY_PAGE).max(1);
    let bar = Rect::from_min_size(rect.left_bottom() - vec2(0.0, 48.0), vec2(rect.width(), 48.0));
    let grid = Rect::from_min_max(rect.min + vec2(12.0, 12.0), pos2(rect.right() - 12.0, bar.top() - 8.0));
    let (cols, rows) = (5usize, 2usize);
    let cell = vec2(grid.width() / cols as f32, grid.height() / rows as f32);
    let marked = s.model.gallery_marked(id);
    let start = page * GALLERY_PAGE;
    for (k, n) in items.iter().copied().enumerate().skip(start).take(GALLERY_PAGE) {
        let i = k - start;
        let r = Rect::from_min_size(grid.min + vec2((i % cols) as f32 * cell.x, (i / cols) as f32 * cell.y), cell).shrink(6.0);
        let pic = Rect::from_min_max(r.min, pos2(r.right(), r.bottom() - 22.0));
        let alive = s.model.fs.alive(n);
        if alive {
            let thumb = shown_inside(&s.model, n) || commander_core::open::media_kind(&s.model, n) == Some(false);
            match thumb.then(|| texture(s, ui.ctx(), n, THUMB_SIDE)).flatten() {
                Some(Img::Ready(t)) => {
                    let sz = t.resolution_vec2();
                    let f = (pic.width() / sz.x).min(pic.height() / sz.y);
                    p.image(
                        t.id(),
                        Rect::from_center_size(pic.center(), sz * f),
                        Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
                Some(Img::Loading) => {
                    p.rect_filled(pic, 6.0, Color32::from_gray(0x2C));
                }
                // No decoder (HEIC until F5's decoder test, RAW): the kind's icon instead.
                Some(Img::Failed) => stand_in(s, &p, pic, n, false, false),
                None => placeholder(s, &p, pic, n, false),
            }
            let name = s.model.fs.node(n).name.clone();
            let shown = crate::draw::elide(&p, &name, &font(SMALL), r.width());
            p.text(pos2(r.center().x, r.bottom()), Align2::CENTER_BOTTOM, shown, font(SMALL), Color32::from_gray(0xDD));
        }
        // Video tiles carry a play mark (plan 8.4).
        if alive && commander_core::filter::kind_of(s.model.fs.node(n)) == Some(commander_core::filter::Kind::Videos) {
            let c = pic.center();
            p.circle_filled(c, 18.0, Color32::from_black_alpha(150));
            p.add(egui::Shape::convex_polygon(
                vec![c + vec2(-6.0, -9.0), c + vec2(10.0, 0.0), c + vec2(-6.0, 9.0)],
                Color32::WHITE,
                Stroke::NONE,
            ));
        }
        if marked.contains(&n) {
            p.rect_stroke(r.expand(3.0), 6.0, Stroke::new(4.0, YELLOW), StrokeKind::Outside);
        }
        // "zvlášť" in the corner opens the item on its own.
        let sep_label = s.t("ui.separately");
        let sep = Rect::from_min_size(
            pic.right_top() + vec2(-(crate::draw::text_w(&p, &sep_label, &font(SMALL)) + 14.0), 4.0),
            vec2(crate::draw::text_w(&p, &sep_label, &font(SMALL)) + 10.0, 20.0),
        );
        if alive {
            p.rect_filled(sep, 4.0, Color32::from_black_alpha(160));
            p.text(sep.center(), Align2::CENTER_CENTER, &sep_label, font(SMALL), Color32::WHITE);
            if ui.interact(sep, ui.scope_id().with(("sep", id, n)), Sense::click()).clicked() {
                out.intents.push(Intent::GallerySeparately { win: id, node: n });
            } else if ui.interact(r, ui.scope_id().with(("tile", id, n)), Sense::click()).clicked() {
                out.intents.push(Intent::GalleryToggle { win: id, node: n });
            }
        }
    }
    // Warm the next page (plan 8.4).
    for n in items.iter().copied().skip(start + GALLERY_PAGE).take(GALLERY_PAGE) {
        if s.model.fs.alive(n) && shown_inside(&s.model, n) {
            let _ = texture(s, ui.ctx(), n, THUMB_SIDE);
        }
    }
    p.rect_filled(bar, 0.0, Color32::from_rgb(0x2A, 0x2A, 0x2A));
    let label = s.r(&Msg::new("ui.page").a("n", (page + 1).to_string()).a("total", pages.to_string()));
    p.text(bar.center(), Align2::CENTER_CENTER, label, bold(TEXT), Color32::WHITE);
    let prev = Rect::from_center_size(bar.center() - vec2(150.0, 0.0), vec2(44.0, 32.0));
    let next = Rect::from_center_size(bar.center() + vec2(150.0, 0.0), vec2(44.0, 32.0));
    for (r, d, t) in [(prev, -1, "◀"), (next, 1, "▶")] {
        crate::draw::button(&p, r, t, Color32::from_gray(0x44), Color32::WHITE);
        if ui.interact(r, ui.scope_id().with(("page", id, d)), Sense::click()).clicked() {
            out.intents.push(Intent::WinStep { win: id, delta: d });
        }
    }
    let close_t = s.t("ui.close");
    let close = Rect::from_min_size(
        pos2(bar.right() - crate::draw::text_w(&p, &close_t, &bold(TEXT)) - 36.0, bar.top() + 8.0),
        vec2(crate::draw::text_w(&p, &close_t, &bold(TEXT)) + 24.0, 32.0),
    );
    crate::draw::button(&p, close, &close_t, Color32::from_gray(0x44), Color32::WHITE);
    if ui.interact(close, ui.scope_id().with(("close", id)), Sense::click()).clicked() {
        out.close = true;
    }
}

/// Remembered last-closed placement per window kind, kept with the preferences.
pub type WinRects = std::collections::BTreeMap<String, [f32; 4]>;

pub(crate) type WinStates = HashMap<WinId, WinState>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_window_beside_the_main_window_then_cascade() {
        let main = Rect::from_min_size(pos2(100.0, 80.0), vec2(1200.0, 800.0));
        let monitor = vec2(2560.0, 1440.0);
        let size = vec2(640.0, 400.0);
        assert_eq!(place(main, monitor, size, 0), vec2(1200.0, 0.0));
        assert_eq!(place(main, monitor, size, 1), vec2(1232.0, 32.0));
        // No room beside: over the main window's top-right corner.
        let wide = Rect::from_min_size(pos2(0.0, 0.0), vec2(2400.0, 1400.0));
        assert_eq!(place(wide, monitor, size, 0), vec2(2400.0 - 640.0 - 24.0, 24.0));
    }

    #[test]
    fn windows_float_only_while_commander_is_in_use_or_pinned() {
        assert!(on_top(false, true));
        assert!(!on_top(false, false));
        assert!(on_top(true, false));
    }

    #[test]
    fn snapping_and_screen_edges() {
        let main = Rect::from_min_size(pos2(100.0, 100.0), vec2(1000.0, 700.0));
        let w = Rect::from_min_size(pos2(1110.0, 95.0), vec2(400.0, 300.0));
        assert_eq!(snap(w, main, vec2(2000.0, 1200.0)), pos2(1100.0, 100.0));
        assert_eq!(clamp_to_screen(pos2(1900.0, -20.0), vec2(400.0, 300.0), vec2(2000.0, 1200.0)), pos2(1600.0, 0.0));
    }
}
