//! Application state (plan 12.2). The UI never mutates it directly: it sends `Intent`s to `Model::apply`.

use crate::filter::{Chip, chips_match};
use crate::format::Clock;
use crate::fs::{MemFs, NodeId, RootKind, TrashToken};
use crate::settings::AllSettings;
use crate::text::{Lang, Msg};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PanelId {
    Left,
    Right,
}

impl PanelId {
    pub fn other(self) -> PanelId {
        match self {
            PanelId::Left => PanelId::Right,
            PanelId::Right => PanelId::Left,
        }
    }
    pub fn idx(self) -> usize {
        self as usize
    }
}

pub type TabId = u32;
pub type BasketId = u32;

/// Where a tab currently lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TabHost {
    Panel(PanelId),
    Shelf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SortCol {
    Name,
    Size,
    Modified,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Sort {
    pub col: SortCol,
    pub desc: bool,
}

impl Default for Sort {
    fn default() -> Self {
        Sort { col: SortCol::Name, desc: false }
    }
}

/// Manual toggles win over chips (plan 5.6).
#[derive(Clone, Debug, Default, PartialEq, Hash, Serialize, Deserialize)]
pub struct Selection {
    pub manual: BTreeMap<NodeId, bool>,
    pub chips: Vec<Chip>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub root: NodeId,
    pub dir: NodeId,
    pub flat: bool,
    pub sel: Selection,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum TabKind {
    /// `place.dir` always lies under `place.root` (plan 4.2).
    Folder {
        place: Place,
        history: Vec<Place>,
    },
    Basket {
        basket: BasketId,
        chips: Vec<Chip>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tab {
    pub id: TabId,
    pub kind: TabKind,
    pub sort: Sort,
    pub only_marked: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Panel {
    pub tabs: Vec<Tab>,
    pub active: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Basket {
    pub id: BasketId,
    pub number: u32,
    pub items: Vec<NodeId>,
    /// Items unticked while the basket is a tab in a panel; the basket remembers them (plan 7.3).
    pub unmarked: BTreeSet<NodeId>,
    pub saved_at: Option<i64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Shelf {
    pub tabs: Vec<BasketId>,
    pub active: Option<BasketId>,
    pub visible: bool,
    pub show_history: bool,
}

/// How to undo one step (plan 9.4).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Undo {
    RemoveCreated(NodeId),
    RestoreTrash(TrashToken),
    MoveBack {
        node: NodeId,
        parent: NodeId,
        name: String,
    },
    RenameBack {
        node: NodeId,
        name: String,
    },
    ModeBack {
        node: NodeId,
        mode: u32,
    },
    OwnerBack {
        node: NodeId,
        owner: String,
        group: String,
    },
    /// A step on a real disk; undone by a job on the worker (F2).
    Disk(crate::job::DiskUndo),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct JournalEntry {
    pub label: Msg,
    pub steps: Vec<Undo>,
    pub undone: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Editing {
    /// Typing a name on a row (Rename, New folder "Ask").
    Name { panel: PanelId, node: NodeId, text: String, journal: Option<usize>, error: Option<Msg> },
    /// "+ Přidat složku" path field in a places column.
    FavPath { side: PanelId, text: String, error: Option<Msg> },
    /// "+ Sdílená složka": the share's address (plan 10.3).
    ShareAddr { side: PanelId, text: String, error: Option<Msg> },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Sheet {
    /// Trash summary over 50 items or with folders (plan 6.13).
    TrashConfirm { panel: PanelId, items: Vec<NodeId>, files: u64, dirs: u64, bytes: u64, share: bool },
    /// Placeholder for later phases ("+ Sdílená složka" until F7).
    Later,
    /// "Podrobnosti" of the last operation's failed items (plan 9.5).
    Errors,
    /// An encrypted archive asks for its password (plan 6.12); `wrong` after a bad one.
    Password { name: String, wrong: bool },
    /// Srovnat preview (plan 6.15): never runs without it. `second` is the extra confirmation
    /// for deleting more than 20 items or more than a tenth of the target.
    SyncPreview { src_dir: NodeId, dst: NodeId, settings: crate::settings::SyncSettings, plan: crate::sync::SyncPlan, second: bool },
}

/// Users and groups for the Vlastník form (plan 6.16), filled by the host on a real disk.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Accounts {
    pub users: Vec<String>,
    pub groups: Vec<String>,
    /// Groups the user belongs to: changing to them needs no administrator.
    pub my_groups: Vec<String>,
}

impl Default for Accounts {
    /// The practice computer.
    fn default() -> Self {
        let v = |x: &[&str]| x.iter().map(|s| s.to_string()).collect();
        Accounts { users: v(&["ja", "rodina"]), groups: v(&["ja", "rodina", "staff"]), my_groups: v(&["ja", "rodina", "staff"]) }
    }
}

/// The Srovnat request while the host computes its preview.
#[derive(Clone, Debug, PartialEq)]
pub struct SyncAsk {
    pub src_dir: NodeId,
    pub dst: NodeId,
    pub settings: crate::settings::SyncSettings,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Model {
    pub fs: MemFs,
    pub clock: Clock,
    pub lang: Lang,
    pub panels: [Panel; 2],
    pub home: NodeId,
    pub favourites: Vec<NodeId>,
    pub baskets: BTreeMap<BasketId, Basket>,
    pub shelf: Shelf,
    pub basket_history: Vec<BasketId>,
    pub open_basket: Option<BasketId>,
    pub settings: AllSettings,
    pub journal: Vec<JournalEntry>,
    /// Last message in the queue strip (done/failed/notice).
    pub notice: Option<Msg>,
    pub more_open: bool,
    pub editing: Option<Editing>,
    pub sheet: Option<Sheet>,
    pub show_hidden: bool,
    pub next_tab: TabId,
    pub next_basket: BasketId,
    /// Shares removed from the places column (the share itself stays).
    pub removed_places: Vec<NodeId>,
    /// Bumped by every `apply`; with the tree's version it keys the row cache.
    #[serde(skip)]
    pub generation: u64,
    #[serde(skip)]
    cache: RowCache,
    // ---------------- real disk (F2); never persisted
    /// Work for the host: folder listings and jobs (plan 12.2 `Action`).
    #[serde(skip)]
    pub actions: Vec<crate::job::Action>,
    #[serde(skip)]
    pub running: Option<crate::job::JobStatus>,
    /// Jobs handed to the worker and not finished yet.
    #[serde(skip)]
    pub jobs: BTreeMap<crate::job::JobId, JobMeta>,
    #[serde(default)]
    pub next_job: crate::job::JobId,
    #[serde(skip)]
    pub list_errors: BTreeMap<NodeId, Msg>,
    #[serde(skip)]
    pub last_errors: Vec<crate::job::ItemError>,
    #[serde(skip)]
    pub(crate) pending_edit: Option<(PanelId, std::path::PathBuf)>,
    #[serde(skip)]
    pub(crate) requested: BTreeSet<NodeId>,
    #[serde(skip)]
    pub(crate) tree_listed: BTreeSet<NodeId>,
    #[serde(skip)]
    pub accounts: Accounts,
    #[serde(skip)]
    pub pending_sync: Option<SyncAsk>,
    /// Items a finished job created; marked when their folder is read again.
    #[serde(skip)]
    pub(crate) pending_marks: Vec<std::path::PathBuf>,
    /// Image viewers and galleries (plan 8); not kept across restarts.
    #[serde(skip)]
    pub windows: Vec<crate::open::Win>,
    #[serde(skip)]
    pub(crate) next_win: crate::open::WinId,
    /// No libmpv: video and sound go to the system (plan 8.2).
    #[serde(skip)]
    pub media_off: bool,
    /// The unpack waiting for a password.
    #[serde(skip)]
    pub(crate) pending_password: Option<crate::job::JobKind>,
    /// Shares added with "+ Sdílená složka", kept across starts (plan 10.3).
    #[serde(default)]
    pub extra_shares: Vec<crate::fs::Drive>,
}

/// What the model remembers about a job until it is done.
#[derive(Clone, Debug, PartialEq)]
pub struct JobMeta {
    pub label: Msg,
    pub undo_of: Option<usize>,
    pub from_basket: Option<BasketId>,
    pub refresh: Vec<std::path::PathBuf>,
    /// An unpack, kept so it can run again with a password.
    pub retry: Option<crate::job::JobKind>,
}

/// Rows of both panels for the current state; the UI asks for them many times per frame
/// (F0 S4: 100 000 rows). Never part of equality or persistence.
#[derive(Clone, Debug, Default)]
struct RowCache(std::cell::RefCell<CacheSlots>);

type Slot = Option<(u64, std::rc::Rc<Vec<Row>>)>;

#[derive(Clone, Debug, Default)]
struct CacheSlots {
    base: [Slot; 2],
    full: [Slot; 2],
}

impl PartialEq for RowCache {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

pub const FLAT_CAP: usize = 200_000;
pub const JOURNAL_CAP: usize = 50;
pub const HISTORY_CAP: usize = 20;

/// One visible row of a panel.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub node: NodeId,
    pub marked: bool,
    /// Sub line: relative path (flat view) or origin folder (basket).
    pub sub: Option<String>,
    pub gone: bool,
}

impl Model {
    pub fn new(fs: MemFs, home: NodeId, clock: Clock, lang: Lang) -> Model {
        let mut m = Model {
            fs,
            clock,
            lang,
            panels: [Panel { tabs: vec![], active: 0 }, Panel { tabs: vec![], active: 0 }],
            home,
            favourites: vec![],
            baskets: BTreeMap::new(),
            shelf: Shelf::default(),
            basket_history: vec![],
            open_basket: None,
            settings: AllSettings::default(),
            journal: vec![],
            notice: None,
            more_open: false,
            editing: None,
            sheet: None,
            show_hidden: false,
            next_tab: 1,
            next_basket: 1,
            removed_places: vec![],
            generation: 0,
            cache: RowCache::default(),
            actions: vec![],
            running: None,
            jobs: BTreeMap::new(),
            next_job: 1,
            list_errors: BTreeMap::new(),
            last_errors: vec![],
            pending_edit: None,
            requested: BTreeSet::new(),
            tree_listed: BTreeSet::new(),
            accounts: Accounts::default(),
            pending_sync: None,
            pending_marks: vec![],
            windows: vec![],
            next_win: 1,
            media_off: false,
            pending_password: None,
            extra_shares: vec![],
        };
        for p in [PanelId::Left, PanelId::Right] {
            let t = m.folder_tab(home, home);
            m.panels[p.idx()].tabs.push(t);
        }
        m
    }

    pub fn folder_tab(&mut self, root: NodeId, dir: NodeId) -> Tab {
        let id = self.next_tab;
        self.next_tab += 1;
        Tab {
            id,
            kind: TabKind::Folder { place: Place { root, dir, flat: false, sel: Selection::default() }, history: vec![] },
            sort: Sort::default(),
            only_marked: false,
        }
    }

    pub fn basket_tab(&mut self, basket: BasketId) -> Tab {
        let id = self.next_tab;
        self.next_tab += 1;
        Tab { id, kind: TabKind::Basket { basket, chips: vec![] }, sort: Sort::default(), only_marked: false }
    }

    pub fn panel(&self, p: PanelId) -> &Panel {
        &self.panels[p.idx()]
    }
    pub fn panel_mut(&mut self, p: PanelId) -> &mut Panel {
        &mut self.panels[p.idx()]
    }
    pub fn tab(&self, p: PanelId) -> &Tab {
        let pn = self.panel(p);
        &pn.tabs[pn.active.min(pn.tabs.len() - 1)]
    }
    pub fn tab_mut(&mut self, p: PanelId) -> &mut Tab {
        let pn = self.panel_mut(p);
        let i = pn.active.min(pn.tabs.len() - 1);
        &mut pn.tabs[i]
    }

    pub fn find_tab(&self, id: TabId) -> Option<(PanelId, usize)> {
        for p in [PanelId::Left, PanelId::Right] {
            if let Some(i) = self.panel(p).tabs.iter().position(|t| t.id == id) {
                return Some((p, i));
            }
        }
        None
    }

    /// The panel tab currently showing this basket, if any.
    pub fn basket_tab_in_panel(&self, b: BasketId) -> Option<(PanelId, usize)> {
        for p in [PanelId::Left, PanelId::Right] {
            if let Some(i) = self.panel(p).tabs.iter().position(|t| matches!(t.kind, TabKind::Basket { basket, .. } if basket == b)) {
                return Some((p, i));
            }
        }
        None
    }

    /// Current folder of the active tab (None for a basket tab).
    pub fn folder(&self, p: PanelId) -> Option<&Place> {
        match &self.tab(p).kind {
            TabKind::Folder { place, .. } => Some(place),
            TabKind::Basket { .. } => None,
        }
    }

    pub fn active_basket(&self, p: PanelId) -> Option<BasketId> {
        match &self.tab(p).kind {
            TabKind::Basket { basket, .. } => Some(*basket),
            _ => None,
        }
    }

    pub fn folder_count(&self, p: PanelId) -> usize {
        self.panel(p).tabs.iter().filter(|t| matches!(t.kind, TabKind::Folder { .. })).count()
    }

    pub fn tr(&self, m: &Msg) -> String {
        crate::text::render(self.lang, m)
    }

    // ------------------------------------------------------------ rows and marks
    /// All rows of the active tab, sorted, ignoring "selected only"; cached.
    /// Two levels: the sorted rows depend on the place, sort and tree; the marks only on the
    /// selection. Painting marks never re-reads or re-sorts a folder (F0 S4).
    pub fn all_rows(&self, p: PanelId) -> std::rc::Rc<Vec<Row>> {
        use std::hash::{Hash, Hasher};
        let tab = self.tab(p);
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (self.fs.version(), self.show_hidden, self.lang, tab.sort).hash(&mut h);
        match &tab.kind {
            TabKind::Folder { place, .. } => (0u8, place.root, place.dir, place.flat).hash(&mut h),
            TabKind::Basket { basket, .. } => (1u8, *basket, self.baskets.get(basket).map(|b| &b.items)).hash(&mut h),
        }
        let base_key = h.finish();
        match &tab.kind {
            TabKind::Folder { place, .. } => place.sel.hash(&mut h),
            TabKind::Basket { basket, chips } => (chips, self.baskets.get(basket).map(|b| &b.unmarked)).hash(&mut h),
        }
        let full_key = h.finish();
        if let Some((k, rows)) = &self.cache.0.borrow().full[p.idx()]
            && *k == full_key
        {
            return rows.clone();
        }
        let cached_base = self.cache.0.borrow().base[p.idx()].as_ref().filter(|(k, _)| *k == base_key).map(|(_, r)| r.clone());
        let base = match cached_base {
            Some(b) => b,
            None => {
                let mut rows = match &tab.kind {
                    TabKind::Folder { place, .. } => self.folder_rows(place),
                    TabKind::Basket { basket, .. } => self.basket_rows(*basket),
                };
                self.sort_rows(&mut rows, tab.sort);
                let rc = std::rc::Rc::new(rows);
                self.cache.0.borrow_mut().base[p.idx()] = Some((base_key, rc.clone()));
                rc
            }
        };
        let mut rows = (*base).clone();
        match &tab.kind {
            TabKind::Folder { place, .. } => {
                for r in rows.iter_mut() {
                    r.marked = self.marked_in(&place.sel, r.node);
                }
            }
            TabKind::Basket { basket, chips } => {
                let unmarked = self.baskets.get(basket).map(|b| &b.unmarked);
                for r in rows.iter_mut() {
                    r.marked = !r.gone
                        && !unmarked.is_some_and(|u| u.contains(&r.node))
                        && chips_match(chips, self.fs.node(r.node), &self.clock).unwrap_or(true);
                }
            }
        }
        let rc = std::rc::Rc::new(rows);
        self.cache.0.borrow_mut().full[p.idx()] = Some((full_key, rc.clone()));
        rc
    }

    pub fn rows(&self, p: PanelId) -> Vec<Row> {
        let all = self.all_rows(p);
        if self.tab(p).only_marked { all.iter().filter(|r| r.marked).cloned().collect() } else { (*all).clone() }
    }

    fn folder_rows(&self, place: &Place) -> Vec<Row> {
        let ids: Vec<NodeId> = if place.flat {
            let mut v = vec![];
            self.fs.walk_files(place.dir, &mut v, FLAT_CAP);
            v
        } else {
            self.fs.children(place.dir).iter().copied().filter(|c| self.show_hidden || !self.fs.node(*c).hidden()).collect()
        };
        // Sub paths of a flat view: computed once per folder, not per file.
        let mut subs: std::collections::HashMap<NodeId, std::rc::Rc<str>> = std::collections::HashMap::new();
        ids.into_iter()
            .map(|n| {
                let sub = if place.flat {
                    let parent = self.fs.node(n).parent.unwrap_or(place.dir);
                    let s = subs
                        .entry(parent)
                        .or_insert_with(|| {
                            let names = self.fs.names_between(place.dir, parent);
                            names[1..].join("/").into()
                        })
                        .clone();
                    Some(s.to_string())
                } else {
                    None
                };
                Row { node: n, marked: false, sub, gone: false }
            })
            .collect()
    }

    fn basket_rows(&self, b: BasketId) -> Vec<Row> {
        let Some(basket) = self.baskets.get(&b) else { return vec![] };
        basket
            .items
            .iter()
            .map(|&n| {
                let alive = self.fs.alive(n);
                Row { node: n, marked: false, sub: Some(self.origin_label(n)), gone: !alive }
            })
            .collect()
    }

    /// "USB disk › Dokumenty" — where an item lives, from its root (plan 7.1).
    pub fn origin_label(&self, n: NodeId) -> String {
        let Some(node) = self.fs.get(n) else { return String::new() };
        let Some(parent) = node.parent else { return String::new() };
        let Some(root) = self.fs.root_of(parent) else { return String::new() };
        let mut names = self.fs.names_between(root, parent);
        let mut first = root;
        // A favourite under home reads better from the favourite: "Stažené" rather than "Domů › Stažené".
        if root == self.home
            && let Some(f) =
                self.favourites.iter().copied().filter(|f| self.fs.is_ancestor_or_self(*f, parent)).max_by_key(|f| depth(&self.fs, *f))
        {
            names = self.fs.names_between(f, parent);
            first = f;
        }
        if names.is_empty() {
            return String::new();
        }
        names[0] = self.place_label(first);
        names.join(" › ")
    }

    pub fn marked_in(&self, sel: &Selection, n: NodeId) -> bool {
        if let Some(v) = sel.manual.get(&n) {
            return *v;
        }
        chips_match(&sel.chips, self.fs.node(n), &self.clock).unwrap_or(false)
    }

    /// Effectively marked items of the panel's active tab, in row order (ignores `only_marked`).
    pub fn marked(&self, p: PanelId) -> Vec<NodeId> {
        self.all_rows(p).iter().filter(|r| r.marked && !r.gone).map(|r| r.node).collect()
    }

    pub fn marked_size(&self, items: &[NodeId]) -> u64 {
        items.iter().map(|n| self.fs.total_size(*n)).sum()
    }

    fn sort_rows(&self, rows: &mut [Row], sort: Sort) {
        rows.sort_by(|a, b| {
            let na = self.fs.get(a.node);
            let nb = self.fs.get(b.node);
            let (Some(na), Some(nb)) = (na, nb) else { return std::cmp::Ordering::Equal };
            // Folders first, always (plan 4.1).
            let d = nb.is_dir().cmp(&na.is_dir());
            if d != std::cmp::Ordering::Equal {
                return d;
            }
            let o = match sort.col {
                SortCol::Name => natural_cmp(&na.name, &nb.name),
                SortCol::Size => self.fs.total_size(a.node).cmp(&self.fs.total_size(b.node)).then_with(|| natural_cmp(&na.name, &nb.name)),
                SortCol::Modified => na.mtime.cmp(&nb.mtime).then_with(|| natural_cmp(&na.name, &nb.name)),
            };
            if sort.desc { o.reverse() } else { o }
        });
    }

    /// Name of a place as shown in the places column and paths ("Domů", "2026 (Fotky)").
    pub fn place_label(&self, id: NodeId) -> String {
        if id == self.home {
            return crate::text::t(self.lang, "place.home");
        }
        let n = &self.fs.node(id).name;
        if self.favourites.contains(&id) {
            let dup = self.favourites.iter().filter(|f| **f != id && self.fs.get(**f).is_some_and(|x| &x.name == n)).count() > 0;
            if dup && let Some(p) = self.fs.node(id).parent {
                return format!("{n} ({})", self.fs.node(p).name);
            }
        }
        n.clone()
    }

    /// "Stažené › Faktury" — path label from the tab root (plan 4.2).
    pub fn path_label(&self, p: PanelId) -> String {
        match &self.tab(p).kind {
            TabKind::Folder { place, .. } => {
                let mut names = self.fs.names_between(place.root, place.dir);
                if names.is_empty() {
                    return String::new();
                }
                names[0] = self.place_label(place.root);
                names.join(" › ")
            }
            TabKind::Basket { basket, .. } => self.basket_name(*basket),
        }
    }

    pub fn tab_label(&self, t: &Tab) -> String {
        match &t.kind {
            TabKind::Folder { place, .. } => {
                if place.dir == place.root {
                    self.place_label(place.root)
                } else {
                    self.fs.get(place.dir).map(|n| n.name.clone()).unwrap_or_default()
                }
            }
            TabKind::Basket { basket, .. } => self.basket_name(*basket),
        }
    }

    pub fn basket_name(&self, b: BasketId) -> String {
        let n = self.baskets.get(&b).map(|x| x.number).unwrap_or(0);
        self.tr(&Msg::new("basket.name").a("k", n.to_string()))
    }

    /// Places column: (section, items). Disks and shares come from the fs roots.
    pub fn disks(&self) -> Vec<NodeId> {
        self.fs.roots.iter().filter(|r| r.kind == RootKind::Disk).map(|r| r.node).collect()
    }
    pub fn shares(&self) -> Vec<NodeId> {
        self.fs.roots.iter().filter(|r| r.kind == RootKind::Share && !self.removed_places.contains(&r.node)).map(|r| r.node).collect()
    }
    pub fn is_place_root(&self, id: NodeId) -> bool {
        id == self.home || self.favourites.contains(&id) || self.fs.roots.iter().any(|r| r.node == id)
    }

    /// Writable folder this tab drops into (a flat view drops into the folder where it is switched on).
    pub fn target_dir(&self, p: PanelId) -> Option<NodeId> {
        self.folder(p).map(|pl| pl.dir)
    }

    pub fn can_undo(&self) -> Option<usize> {
        let i = self.journal.iter().rposition(|j| !j.undone)?;
        if self.undo_valid(&self.journal[i]) { Some(i) } else { None }
    }

    /// "Zpět" holds while its premises hold: replaying it on a copy of the tree succeeds.
    pub fn undo_valid(&self, j: &JournalEntry) -> bool {
        let disk: Vec<crate::job::DiskUndo> =
            j.steps.iter().filter_map(|s| if let Undo::Disk(d) = s { Some(d.clone()) } else { None }).collect();
        if !disk.is_empty() {
            return !self.jobs.values().any(|m| m.undo_of.is_some()) && crate::job::undo_steps_valid(&disk);
        }
        let mut fs = self.fs.clone();
        run_undo(&mut fs, &j.steps).is_ok()
    }
}

/// Applies undo steps in reverse order; fails as soon as a premise does not hold.
/// A premise of an undo step no longer holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UndoBroken;

pub fn run_undo(fs: &mut MemFs, steps: &[Undo]) -> Result<(), UndoBroken> {
    for s in steps.iter().rev() {
        match s {
            Undo::RemoveCreated(n) => {
                if !fs.alive(*n) {
                    return Err(UndoBroken);
                }
                fs.remove(*n);
            }
            Undo::RestoreTrash(t) => {
                if fs.alive(t.node) || !fs.alive(t.parent) {
                    return Err(UndoBroken);
                }
                fs.restore(t).map_err(|_| UndoBroken)?;
            }
            Undo::MoveBack { node, parent, name } => {
                if !fs.alive(*node) || !fs.alive(*parent) {
                    return Err(UndoBroken);
                }
                fs.move_to(*node, *parent, name).map_err(|_| UndoBroken)?;
            }
            Undo::RenameBack { node, name } => {
                if !fs.alive(*node) {
                    return Err(UndoBroken);
                }
                fs.rename(*node, name).map_err(|_| UndoBroken)?;
            }
            Undo::ModeBack { node, mode } => {
                if !fs.alive(*node) {
                    return Err(UndoBroken);
                }
                fs.node_mut(*node).mode = *mode;
            }
            Undo::OwnerBack { node, owner, group } => {
                if !fs.alive(*node) {
                    return Err(UndoBroken);
                }
                let n = fs.node_mut(*node);
                n.owner = owner.clone();
                n.group = group.clone();
            }
            Undo::Disk(_) => {}
        }
    }
    Ok(())
}

fn depth(fs: &MemFs, mut id: NodeId) -> usize {
    let mut d = 0;
    while let Some(p) = fs.get(id).and_then(|n| n.parent) {
        d += 1;
        id = p;
    }
    d
}

/// Natural, case-insensitive order: "IMG_2" before "IMG_10"; accents sort next to their base letter.
pub fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let fold = |c: char| -> (char, u8) {
        let lc = c.to_lowercase().next().unwrap_or(c);
        let base = match lc {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'č' | 'ç' => 'c',
            'ď' => 'd',
            'é' | 'ě' | 'è' | 'ë' => 'e',
            'í' | 'ì' | 'ï' => 'i',
            'ň' | 'ñ' => 'n',
            'ó' | 'ö' | 'ô' => 'o',
            'ř' => 'r',
            'š' => 's',
            'ť' => 't',
            'ú' | 'ů' | 'ü' => 'u',
            'ý' => 'y',
            'ž' => 'z',
            other => other,
        };
        // Czech: č, ř, š, ž sort after their base letter.
        let rank = match lc {
            'č' | 'ř' | 'š' | 'ž' => 2,
            c if c != base => 1,
            _ => 0,
        };
        (base, rank)
    };
    let ac: Vec<char> = a.chars().collect();
    let bc: Vec<char> = b.chars().collect();
    let (mut i, mut j) = (0, 0);
    let mut tie = Ordering::Equal;
    while i < ac.len() && j < bc.len() {
        if ac[i].is_ascii_digit() && bc[j].is_ascii_digit() {
            let si = i;
            while i < ac.len() && ac[i].is_ascii_digit() {
                i += 1;
            }
            let sj = j;
            while j < bc.len() && bc[j].is_ascii_digit() {
                j += 1;
            }
            let na: String = ac[si..i].iter().collect::<String>().trim_start_matches('0').to_string();
            let nb: String = bc[sj..j].iter().collect::<String>().trim_start_matches('0').to_string();
            let o = na.len().cmp(&nb.len()).then_with(|| na.cmp(&nb));
            if o != Ordering::Equal {
                return o;
            }
            continue;
        }
        let (fa, ra) = fold(ac[i]);
        let (fb, rb) = fold(bc[j]);
        // Czech letters with háček are separate letters: compare (base, rank) for them.
        let ka = if ra == 2 { (fa, 2) } else { (fa, 0) };
        let kb = if rb == 2 { (fb, 2) } else { (fb, 0) };
        let o = ka.cmp(&kb);
        if o != Ordering::Equal {
            return o;
        }
        if tie == Ordering::Equal {
            tie = ra.cmp(&rb).then_with(|| ac[i].cmp(&bc[j]));
        }
        i += 1;
        j += 1;
    }
    (ac.len() - i).cmp(&(bc.len() - j)).then(tie)
}

#[cfg(test)]
mod tests {
    use super::natural_cmp;
    use std::cmp::Ordering::*;

    #[test]
    fn natural() {
        assert_eq!(natural_cmp("IMG_2", "IMG_10"), Less);
        assert!(natural_cmp("img_2.jpg", "IMG_2.jpg").is_ne());
        assert_eq!(natural_cmp("dovolena", "IMG_1"), Less);
        assert_eq!(natural_cmp("cesta", "čaj"), Less);
        assert_eq!(natural_cmp("Léto", "Podzim"), Less);
        assert_eq!(natural_cmp("a", "a"), Equal);
    }
}
