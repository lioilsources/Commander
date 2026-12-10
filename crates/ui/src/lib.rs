//! commander-ui: the egui front end. Layout is computed by hand (plan 4.1), input goes through
//! one drag controller (12.4) and every change of state is an `Intent` for the model (12.2).

mod draw;
mod forms;
pub mod icons;
pub mod scenes;
pub mod theme;
pub mod windows;

use commander_core::grammar::{DragSource, DropTarget, Intent, Resolution, Tool, Verb, describe, resolve};
use commander_core::model::{Editing, Model, PanelId, TabId};
use commander_core::settings::AllSettings;
use commander_core::text::{Lang, Msg, render};
use commander_core::{fs::NodeId, phase_gate};
use egui::{Id, LayerId, Order, Pos2, Rect, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub use commander_core;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum FontSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl FontSize {
    pub fn zoom(self) -> f32 {
        match self {
            FontSize::Small => 0.9,
            FontSize::Medium => 1.0,
            FontSize::Large => 1.15,
        }
    }
}

/// App settings that are not part of the model (plan 11.4) plus window memory.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct Prefs {
    pub font: FontSize,
    pub tour_done: bool,
    /// Shelf window offset from the main window's top left corner, and its size.
    pub shelf_rect: Option<[f32; 4]>,
    /// Last closed viewer and gallery per kind: offset from the main window and size (plan 8.6).
    #[serde(default)]
    pub win_rects: windows::WinRects,
}

/// Commands in the commands column.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ActionId {
    Copy,
    Move,
    Sync,
    Open,
    Shelve,
    Filter,
    SameType,
    Flat,
    Star,
    NewFolder,
    Rename,
    Pack,
    Unpack,
    Trash,
    More,
    Perms,
    Owner,
}

impl ActionId {
    pub const BETWEEN: [ActionId; 3] = [ActionId::Copy, ActionId::Move, ActionId::Sync];
    pub const ON_FILE: [ActionId; 12] = [
        ActionId::Open,
        ActionId::Shelve,
        ActionId::Filter,
        ActionId::SameType,
        ActionId::Flat,
        ActionId::Star,
        ActionId::NewFolder,
        ActionId::Rename,
        ActionId::Pack,
        ActionId::Unpack,
        ActionId::Trash,
        ActionId::More,
    ];
    pub const MORE: [ActionId; 2] = [ActionId::Perms, ActionId::Owner];

    /// Under "Více": Windows has no owner to change (plan 6.16).
    pub fn more() -> &'static [ActionId] {
        if cfg!(windows) { &Self::MORE[..1] } else { &Self::MORE }
    }

    pub fn key(self) -> &'static str {
        match self {
            ActionId::Copy => "action.copy",
            ActionId::Move => "action.move",
            ActionId::Sync => "action.sync",
            ActionId::Open => "action.open",
            ActionId::Shelve => "action.shelve",
            ActionId::Filter => "action.filter",
            ActionId::SameType => "action.same_type",
            ActionId::Flat => "action.flat",
            ActionId::Star => "action.star",
            ActionId::NewFolder => "action.new_folder",
            ActionId::Rename => "action.rename",
            ActionId::Pack => "action.pack",
            ActionId::Unpack => "action.unpack",
            ActionId::Trash => "action.trash",
            ActionId::More => "action.more",
            ActionId::Perms => "action.perms",
            ActionId::Owner => "action.owner",
        }
    }

    pub fn icon(self) -> icons::Icon {
        use icons::Icon;
        match self {
            ActionId::Copy => Icon::Copy,
            ActionId::Move => Icon::Move,
            ActionId::Sync => Icon::Sync,
            ActionId::Open => Icon::Open,
            ActionId::Shelve => Icon::Shelve,
            ActionId::Filter => Icon::Filter,
            ActionId::SameType => Icon::SameType,
            ActionId::Flat => Icon::Flat,
            ActionId::Star => Icon::Star,
            ActionId::NewFolder => Icon::Plus,
            ActionId::Rename => Icon::Rename,
            ActionId::Pack => Icon::Pack,
            ActionId::Unpack => Icon::Unpack,
            ActionId::Trash => Icon::Trash,
            ActionId::More => Icon::More,
            ActionId::Perms => Icon::Lock,
            ActionId::Owner => Icon::Person,
        }
    }

    pub fn has_form(self) -> bool {
        !matches!(
            self,
            ActionId::Open | ActionId::SameType | ActionId::Flat | ActionId::Star | ActionId::Rename | ActionId::Trash | ActionId::More
        )
    }

    /// What is dragged, with a snapshot of the current settings (plan 12.3).
    pub fn source(self, s: &AllSettings) -> Option<DragSource> {
        Some(match self {
            ActionId::Copy => DragSource::Verb(Verb::Copy(s.copy.clone())),
            ActionId::Move => DragSource::Verb(Verb::Move(s.mv.clone())),
            ActionId::Sync => DragSource::Verb(Verb::Sync(s.sync.clone())),
            ActionId::Open => DragSource::Tool(Tool::Open),
            ActionId::Shelve => DragSource::Tool(Tool::Shelve(s.shelve.clone())),
            ActionId::Filter => DragSource::Tool(Tool::Filter(s.filter)),
            ActionId::SameType => DragSource::Tool(Tool::SameType),
            ActionId::Flat => DragSource::Tool(Tool::Flat),
            ActionId::Star => DragSource::Tool(Tool::Star),
            ActionId::NewFolder => DragSource::Tool(Tool::NewFolder(s.new_folder.clone())),
            ActionId::Rename => DragSource::Tool(Tool::Rename),
            ActionId::Pack => DragSource::Tool(Tool::Pack(s.pack.clone())),
            ActionId::Unpack => DragSource::Tool(Tool::Unpack(s.unpack.clone())),
            ActionId::Trash => DragSource::Tool(Tool::Trash),
            ActionId::Perms => DragSource::Tool(Tool::Perms(s.perms.clone())),
            ActionId::Owner => DragSource::Tool(Tool::Owner(s.owner.clone())),
            ActionId::More => return None,
        })
    }
}

/// What a click does.
#[derive(Clone, Debug, PartialEq)]
pub enum Click {
    I(Intent),
    OpenForm(ActionId),
    CloseForm,
    Settings(bool),
    Lang(Lang),
    Font(FontSize),
    ToggleHidden,
    TourNext,
    TourSkip,
    TourRestart,
    ClearCache,
    /// A web page in the browser: licences, new versions (plan F8; no automatic updates).
    Url(&'static str),
    /// "Rozbalit" in the password sheet.
    PasswordOk,
}

#[derive(Clone, Debug)]
pub(crate) enum HitKind {
    Grab { src: DragSource, click: Option<Click> },
    Row { panel: PanelId, node: NodeId, dir: bool, check: Rect },
    Click(Click),
    Scroll { tab: TabId, track: Rect, total: f32, view: f32 },
    ShelfTitle,
    Absorb,
}

#[derive(Clone, Debug)]
pub(crate) struct Hit {
    pub rect: Rect,
    pub kind: HitKind,
}

#[derive(Clone, Debug, Default)]
pub(crate) enum Drag {
    #[default]
    Idle,
    Armed {
        src: Option<DragSource>,
        click: Option<Click>,
        origin: Pos2,
    },
    ArmedRow {
        panel: PanelId,
        node: NodeId,
        dir: bool,
        on_check: bool,
        origin: Pos2,
    },
    /// `started` turns true once the pointer leaves the first row vertically; a sideways
    /// drag out of the panel before that marks nothing (plan 5.6, F1 dogfood).
    Painting {
        panel: PanelId,
        value: bool,
        start: NodeId,
        started: bool,
    },
    Dragging {
        src: DragSource,
    },
    Scroll {
        tab: TabId,
        track: Rect,
        total: f32,
        view: f32,
    },
    MoveShelf {
        grab: Vec2,
    },
    /// Swallows the rest of a press (after painting stopped at the panel edge).
    Swallow,
}

/// Per-frame collections built while drawing.
pub(crate) struct Frame {
    pub hits: Vec<Hit>,
    pub targets: Vec<(Rect, DropTarget)>,
    /// List areas per panel (for painting and auto-scroll).
    pub lists: Vec<(PanelId, TabId, Rect, f32)>,
    pub panels: Vec<(PanelId, Rect)>,
    pub rows: Vec<(PanelId, Rect, NodeId)>,
    pub chip_rects: HashMap<ActionId, Rect>,
    pub form: Option<Rect>,
    pub main: Rect,
    pub shelf: Option<Rect>,
}

impl Default for Frame {
    fn default() -> Self {
        Frame {
            hits: vec![],
            targets: vec![],
            lists: vec![],
            panels: vec![],
            rows: vec![],
            chip_rects: HashMap::new(),
            form: None,
            main: Rect::NOTHING,
            shelf: None,
        }
    }
}

pub struct CommanderUi {
    pub model: Model,
    pub prefs: Prefs,
    pub(crate) drag: Drag,
    pub(crate) scroll: HashMap<TabId, f32>,
    pub(crate) form: Option<ActionId>,
    pub(crate) settings_open: bool,
    pub(crate) transient: Option<(Msg, Pos2, f64)>,
    pub(crate) tour: Option<u8>,
    pub(crate) frame: Frame,
    pub(crate) focus_edit: bool,
    pub(crate) edit_buf: String,
    pub(crate) form_text: HashMap<&'static str, String>,
    /// Set whenever something worth saving changed; the host clears it after saving.
    pub dirty: bool,
    fonts_ready: bool,
    /// Fixed time for screenshots and tests; None uses egui's clock.
    pub frozen: bool,
    pub version: &'static str,
    pub demo_pointer: Option<scenes::DemoPointer>,
    pub demo_hint: Option<(Msg, scenes::DemoPointer)>,
    /// Image decoding from the host; None in the web demo and over the practice tree.
    pub images: Option<Box<dyn windows::ImageSource>>,
    /// Video and sound from the host (libmpv); None in the web demo and over the practice tree.
    pub media: Option<Box<dyn windows::MediaSource>>,
    pub(crate) win_state: windows::WinStates,
    pub(crate) last_main: Option<Pos2>,
    /// The main window or one of Commander's own windows has the focus.
    pub(crate) app_focused: bool,
    /// The archive password while it is typed; cleared when sent.
    pub(crate) password_buf: String,
}

impl CommanderUi {
    pub fn new(model: Model, prefs: Prefs) -> CommanderUi {
        let tour = if prefs.tour_done { None } else { Some(1) };
        CommanderUi {
            model,
            prefs,
            drag: Drag::Idle,
            scroll: HashMap::new(),
            form: None,
            settings_open: false,
            transient: None,
            tour,
            frame: Frame::default(),
            focus_edit: false,
            edit_buf: String::new(),
            form_text: HashMap::new(),
            dirty: false,
            fonts_ready: false,
            frozen: false,
            version: env!("CARGO_PKG_VERSION"),
            demo_pointer: None,
            demo_hint: None,
            images: None,
            media: None,
            win_state: HashMap::new(),
            last_main: None,
            app_focused: false,
            password_buf: String::new(),
        }
    }

    pub fn lang(&self) -> Lang {
        self.model.lang
    }

    pub(crate) fn t(&self, key: &str) -> String {
        commander_core::text::t(self.model.lang, key)
    }

    pub(crate) fn r(&self, m: &Msg) -> String {
        render(self.model.lang, m)
    }

    pub fn apply(&mut self, i: Intent) {
        let was_editing = self.model.editing.is_some();
        self.model.apply(i);
        if !was_editing && self.model.editing.is_some() {
            self.focus_edit = true;
            self.edit_buf = match &self.model.editing {
                Some(Editing::Name { text, .. }) | Some(Editing::FavPath { text, .. }) | Some(Editing::ShareAddr { text, .. }) => {
                    text.clone()
                }
                None => String::new(),
            };
        }
        self.dirty = true;
    }

    /// Shows the whole app in `ui` (the root viewport's ui).
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if !self.fonts_ready {
            theme::install_fonts(&ctx);
            self.fonts_ready = true;
        }
        if (ctx.zoom_factor() - self.prefs.font.zoom()).abs() > 0.001 {
            ctx.set_zoom_factor(self.prefs.font.zoom());
        }
        let rect = ui.max_rect();
        self.frame = Frame { main: rect, ..Default::default() };
        let painter = ui.painter().clone();
        draw::main_window(self, ui, &painter, rect);
        if self.model.shelf.visible {
            draw::shelf(self, &ctx, rect);
        }
        if let Some(a) = self.form {
            forms::form(self, &ctx, a);
        }
        draw::sheets(self, &ctx, rect);
        draw::tour(self, &ctx, rect);
        if self.frozen {
            // Screenshots capture one viewport: windows render inside it.
            ctx.set_embed_viewports(true);
        }
        windows::windows(self, &ctx);
        if !self.frozen {
            self.handle_input(&ctx);
        }
        draw::overlay(self, &ctx);
    }

    fn now(&self, ctx: &egui::Context) -> f64 {
        ctx.input(|i| i.time)
    }

    pub(crate) fn hit_at(&self, pos: Pos2) -> Option<Hit> {
        self.frame.hits.iter().rev().find(|h| h.rect.contains(pos)).cloned()
    }

    pub(crate) fn target_at(&self, pos: Pos2) -> DropTarget {
        self.frame.targets.iter().rev().find(|(r, _)| r.contains(pos)).map(|(_, t)| t.clone()).unwrap_or(DropTarget::Nowhere)
    }

    /// What a drag would do here: the gate for later phases first, then the grammar.
    pub(crate) fn resolution(&self, src: &DragSource, dst: &DropTarget) -> Resolution {
        if let Some(m) = phase_gate(src, self.model.fs.is_local()) {
            return Resolution::Hint(m);
        }
        resolve(src, dst, &self.model)
    }

    fn do_click(&mut self, c: Click, ctx: &egui::Context) {
        match c {
            Click::I(i) => {
                if let Intent::Undo = i {
                    self.form = None;
                }
                self.apply(i);
            }
            Click::OpenForm(a) => {
                self.form = if self.form == Some(a) { None } else { Some(a) };
            }
            Click::CloseForm => self.form = None,
            Click::Settings(open) => self.settings_open = open,
            Click::Url(u) => ctx.open_url(egui::OpenUrl::new_tab(u)),
            Click::PasswordOk => {
                let password = std::mem::take(&mut self.password_buf);
                self.apply(Intent::UnpackPassword { password });
            }
            Click::Lang(l) => {
                self.model.lang = l;
                self.dirty = true;
            }
            Click::Font(f) => {
                self.prefs.font = f;
                self.dirty = true;
            }
            Click::ToggleHidden => {
                self.model.show_hidden = !self.model.show_hidden;
                self.dirty = true;
            }
            Click::TourNext => {
                self.tour = match self.tour {
                    Some(n) if n < 3 => Some(n + 1),
                    _ => {
                        self.prefs.tour_done = true;
                        self.dirty = true;
                        None
                    }
                }
            }
            Click::TourSkip => {
                self.tour = None;
                self.prefs.tour_done = true;
                self.dirty = true;
            }
            Click::TourRestart => {
                self.tour = Some(1);
                self.settings_open = false;
            }
            Click::ClearCache => {
                self.apply(Intent::Notice(Msg::new("settings.clear_cache")));
            }
        }
        let _ = ctx;
    }

    fn handle_input(&mut self, ctx: &egui::Context) {
        let (pos, pressed, released, down, scroll, dt) = ctx.input(|i| {
            (
                i.pointer.interact_pos().or(i.pointer.hover_pos()),
                i.pointer.primary_pressed(),
                i.pointer.primary_released(),
                i.pointer.primary_down(),
                i.smooth_scroll_delta(),
                i.stable_dt,
            )
        });
        let now = self.now(ctx);
        if let Some((_, _, until)) = &self.transient
            && (*until < now || pressed)
        {
            self.transient = None;
        }

        // Wheel scrolls the list under the pointer (plan 5.6: dragging over rows never scrolls).
        if let Some(p) = pos
            && scroll.y != 0.0
            && let Some((_, tab, _, max)) = self.frame.lists.iter().find(|(_, _, r, _)| r.contains(p)).cloned()
        {
            let s = self.scroll.entry(tab).or_insert(0.0);
            *s = (*s - scroll.y).clamp(0.0, max.max(0.0));
        }

        let Some(pos) = pos else { return };

        if pressed {
            let hit = self.hit_at(pos);
            if self.form.is_some() && !matches!(hit, Some(Hit { kind: HitKind::Click(_) | HitKind::Absorb, .. })) && !self.in_form(pos) {
                // A click outside the form only closes it (plan 6.1).
                self.form = None;
                if !matches!(hit, Some(Hit { kind: HitKind::Grab { .. }, .. })) {
                    self.drag = Drag::Swallow;
                    return;
                }
            }
            self.drag = match hit.map(|h| h.kind) {
                Some(HitKind::Grab { src, click }) => Drag::Armed { src: Some(src), click, origin: pos },
                Some(HitKind::Click(c)) => Drag::Armed { src: None, click: Some(c), origin: pos },
                Some(HitKind::Row { panel, node, dir, check }) => {
                    Drag::ArmedRow { panel, node, dir, on_check: check.contains(pos), origin: pos }
                }
                Some(HitKind::Scroll { tab, track, total, view, .. }) => {
                    self.scroll_to(tab, track, total, view, pos.y);
                    Drag::Scroll { tab, track, total, view }
                }
                Some(HitKind::ShelfTitle) => {
                    let r = self.frame.shelf.unwrap_or(Rect::NOTHING);
                    Drag::MoveShelf { grab: pos - r.min }
                }
                Some(HitKind::Absorb) | None => Drag::Swallow,
            };
        }

        let moved = |origin: Pos2| (pos - origin).length() > 6.0;
        match self.drag.clone() {
            Drag::Armed { src: Some(src), origin, .. } if down && moved(origin) => {
                self.form = None;
                self.drag = Drag::Dragging { src };
            }
            Drag::ArmedRow { panel, node, origin, .. } if down && moved(origin) => {
                // Direction from the first row (plan 5.6).
                let was = self.model.rows(panel).iter().find(|r| r.node == node).map(|r| r.marked).unwrap_or(false);
                self.drag = Drag::Painting { panel, value: !was, start: node, started: false };
            }
            Drag::Painting { panel, value, start, started } => {
                let prect = self.frame.panels.iter().find(|(p, _)| *p == panel).map(|(_, r)| *r);
                if let Some(pr) = prect
                    && (pos.x < pr.left() || pos.x > pr.right())
                {
                    // Leaving the panel sideways ends painting with a sentence (plan 5.6).
                    self.transient = Some((Msg::new("hint.files_dont_drag"), pos, now + 3.0));
                    self.drag = Drag::Swallow;
                } else if down {
                    let hits: Vec<NodeId> = self
                        .frame
                        .rows
                        .iter()
                        .filter(|(p, r, _)| *p == panel && r.top() <= pos.y && pos.y < r.bottom())
                        .map(|(_, _, n)| *n)
                        .collect();
                    let started = started || hits.iter().any(|n| *n != start);
                    if started {
                        let marked: Vec<NodeId> = self.model.marked(panel);
                        let mut need: Vec<NodeId> = hits.into_iter().filter(|n| marked.contains(n) != value).collect();
                        if marked.contains(&start) != value {
                            need.push(start);
                        }
                        if !need.is_empty() {
                            self.apply(Intent::SetMarks { panel, nodes: need, value });
                        }
                        self.drag = Drag::Painting { panel, value, start, started: true };
                    }
                    self.autoscroll(panel, pos, dt, ctx);
                }
            }
            Drag::Dragging { .. } => {
                if let Some((p, _, _, _)) =
                    self.frame.lists.iter().find(|(_, _, r, _)| r.expand2(Vec2::new(0.0, 4.0)).contains(pos)).cloned()
                {
                    self.autoscroll(p, pos, dt, ctx);
                }
                ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
            }
            Drag::Scroll { tab, track, total, view } if down => self.scroll_to(tab, track, total, view, pos.y),
            Drag::MoveShelf { grab } if down => {
                let main = self.frame.main;
                let size = self.shelf_size();
                let min = pos - grab;
                let x = min.x.clamp(main.left(), (main.right() - size.x).max(main.left()));
                let y = min.y.clamp(main.top(), (main.bottom() - size.y).max(main.top()));
                self.prefs.shelf_rect = Some([x - main.left(), y - main.top(), size.x, size.y]);
                self.dirty = true;
            }
            _ => {}
        }

        if released {
            let d = std::mem::take(&mut self.drag);
            match d {
                Drag::Armed { click: Some(c), origin, .. } => {
                    if !moved(origin) {
                        self.do_click(c, ctx);
                    }
                }
                Drag::Painting { panel, value, start, started: false } => {
                    // Released inside the first row: a short paint stroke marks just that row.
                    self.apply(Intent::SetMarks { panel, nodes: vec![start], value });
                }
                Drag::ArmedRow { panel, node, dir, on_check, .. } => {
                    if dir && !on_check {
                        self.apply(Intent::EnterDir { panel, node });
                    } else {
                        self.apply(Intent::ToggleMark { panel, node });
                    }
                }
                Drag::Dragging { src } => {
                    let dst = self.target_at(pos);
                    match self.resolution(&src, &dst) {
                        Resolution::Do(i) => {
                            self.apply(i);
                            if matches!(src, DragSource::Tool(_) | DragSource::Verb(_)) {
                                self.apply(Intent::ClearOneShot);
                            }
                        }
                        Resolution::Hint(h) => self.transient = Some((h, pos, now + 2.5)),
                    }
                }
                _ => {}
            }
        }
        // Hover cursor
        if matches!(self.drag, Drag::Idle) {
            match self.hit_at(pos).map(|h| h.kind) {
                Some(HitKind::Grab { .. }) => ctx.set_cursor_icon(egui::CursorIcon::Grab),
                Some(HitKind::Click(_)) => ctx.set_cursor_icon(egui::CursorIcon::PointingHand),
                _ => {}
            }
        }
        if !matches!(self.drag, Drag::Idle) || self.transient.is_some() {
            ctx.request_repaint();
        }
    }

    fn in_form(&self, pos: Pos2) -> bool {
        self.frame.form.is_some_and(|r| r.contains(pos))
    }

    fn scroll_to(&mut self, tab: TabId, track: Rect, total: f32, view: f32, y: f32) {
        if total <= view {
            return;
        }
        let frac = ((y - track.top()) / track.height()).clamp(0.0, 1.0);
        let max = total - view;
        self.scroll.insert(tab, (frac * total - view / 2.0).clamp(0.0, max));
    }

    fn autoscroll(&mut self, panel: PanelId, pos: Pos2, dt: f32, ctx: &egui::Context) {
        let Some((_, tab, r, max)) = self.frame.lists.iter().find(|(p, _, _, _)| *p == panel).cloned() else { return };
        let edge = 28.0;
        let speed = 600.0 * dt.min(0.05);
        let s = self.scroll.entry(tab).or_insert(0.0);
        if pos.y < r.top() + edge && *s > 0.0 {
            *s = (*s - speed).max(0.0);
            ctx.request_repaint();
        } else if pos.y > r.bottom() - edge && *s < max {
            *s = (*s + speed).min(max);
            ctx.request_repaint();
        }
    }

    pub(crate) fn shelf_size(&self) -> Vec2 {
        match self.prefs.shelf_rect {
            Some([_, _, w, h]) => Vec2::new(w, h),
            None => Vec2::new(theme::SHELF_W, theme::SHELF_H),
        }
    }

    /// Sentence for the current drag, for tests and screenshots.
    pub fn drag_sentence(&self, src: &DragSource, dst: &DropTarget) -> String {
        match self.resolution(src, dst) {
            Resolution::Do(i) => self.r(&describe(&i, &self.model)),
            Resolution::Hint(h) => self.r(&h),
        }
    }

    pub(crate) fn demo_pos(&self, d: &scenes::DemoPointer) -> Option<Pos2> {
        let scenes::DemoPointer::Target(t, dx, dy) = d;
        self.frame.targets.iter().find(|(_, x)| x == t).map(|(r, _)| r.center() + Vec2::new(*dx, *dy))
    }

    pub fn ghost_layer() -> LayerId {
        LayerId::new(Order::Tooltip, Id::unique("cm-ghost"))
    }

    /// For deterministic screenshots: pretend the pointer drags `src` to `dst`.
    pub fn set_demo_drag(&mut self, src: DragSource) {
        self.drag = Drag::Dragging { src };
    }

    /// Rect of a drop target from the last frame (tests, screenshots).
    pub fn target_rect(&self, t: &DropTarget) -> Option<Rect> {
        self.frame.targets.iter().find(|(_, x)| x == t).map(|(r, _)| *r)
    }

    pub fn chip_rect(&self, a: ActionId) -> Option<Rect> {
        self.frame.chip_rects.get(&a).copied()
    }

    pub fn form_is_open(&self) -> Option<ActionId> {
        self.form
    }

    pub fn transient_hint(&self) -> Option<&Msg> {
        self.transient.as_ref().map(|t| &t.0)
    }

    pub fn open_form(&mut self, a: Option<ActionId>) {
        self.form = a;
    }

    pub fn skip_tour(&mut self) {
        self.tour = None;
    }
}
