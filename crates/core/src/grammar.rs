//! Drag grammar as a pure function (plan 5 and 12.3). `resolve` is called continuously while
//! dragging (highlight, sentence at the cursor) and once on drop.

use crate::filter::{Chip, FilterSpec};
use crate::fs::NodeId;
use crate::model::{BasketId, Model, PanelId, TabHost, TabId, TabKind};
use crate::settings::*;
use crate::text::Msg;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Tool {
    Open,
    Filter(FilterSpec),
    SameType,
    Flat,
    Star,
    Shelve(ShelveSettings),
    NewFolder(FolderName),
    Rename,
    Pack(PackSettings),
    Unpack(UnpackSettings),
    Trash,
    Perms(PermSettings),
    Owner(OwnerSettings),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Verb {
    Copy(TransferSettings),
    Move(TransferSettings),
    Sync(SyncSettings),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum DragSource {
    /// Carries a snapshot of the settings from the moment it was grabbed.
    Tool(Tool),
    Verb(Verb),
    Place(NodeId),
    /// A folder tab of a panel.
    Tab {
        panel: PanelId,
        tab: TabId,
    },
    /// A basket tab, in a panel or in the shelf window.
    BasketTab {
        from: TabHost,
        basket: BasketId,
    },
    FilterChip {
        panel: PanelId,
        chip: usize,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum DropTarget {
    PanelBackground(PanelId),
    Row {
        panel: PanelId,
        node: NodeId,
    },
    TabHeader {
        panel: PanelId,
        tab: TabId,
    },
    TabStrip {
        host: TabHost,
        index: usize,
    },
    TabPlus(PanelId),
    PlaceChip(NodeId),
    PlaceList {
        index: usize,
    },
    ShelfWindow,
    /// The commands column (a place dropped there gets a hint).
    Commands,
    ChipRow(PanelId),
    Nowhere,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Intent {
    // ---------------- drops
    Open {
        panel: PanelId,
        items: Vec<NodeId>,
    },
    AddChip {
        panel: PanelId,
        chip: Chip,
        enter: Option<NodeId>,
    },
    Flat {
        panel: PanelId,
        enter: Option<NodeId>,
    },
    Star {
        dir: NodeId,
    },
    Shelve {
        items: Vec<NodeId>,
        settings: ShelveSettings,
    },
    ShowShelf,
    NewFolder {
        panel: PanelId,
        dir: NodeId,
        name: FolderName,
    },
    Rename {
        panel: PanelId,
        node: NodeId,
    },
    Pack {
        panel: PanelId,
        items: Vec<NodeId>,
        settings: PackSettings,
    },
    Unpack {
        panel: PanelId,
        archives: Vec<NodeId>,
        settings: UnpackSettings,
    },
    Trash {
        panel: PanelId,
        items: Vec<NodeId>,
    },
    Unshelve {
        basket: BasketId,
        items: Vec<NodeId>,
    },
    RemovePlace {
        node: NodeId,
    },
    Perms {
        items: Vec<NodeId>,
        settings: PermSettings,
    },
    Owner {
        items: Vec<NodeId>,
        settings: OwnerSettings,
    },
    Transfer {
        mv: bool,
        settings: TransferSettings,
        src: PanelId,
        items: Vec<NodeId>,
        dst: NodeId,
        from_basket: Option<BasketId>,
    },
    Sync {
        src_dir: NodeId,
        items: Vec<NodeId>,
        dst: NodeId,
        settings: SyncSettings,
    },
    PlaceTo {
        panel: PanelId,
        place: NodeId,
    },
    PlaceNewTab {
        panel: PanelId,
        place: NodeId,
    },
    MoveFavourite {
        node: NodeId,
        index: usize,
    },
    MoveTab {
        tab: TabId,
        to: PanelId,
        index: Option<usize>,
    },
    BasketToPanel {
        basket: BasketId,
        panel: PanelId,
        index: Option<usize>,
    },
    BasketToShelf {
        basket: BasketId,
        index: Option<usize>,
    },
    RemoveChip {
        panel: PanelId,
        chip: usize,
    },
    // ---------------- clicks and typing (plan 5.5, 5.8)
    ToggleMark {
        panel: PanelId,
        node: NodeId,
    },
    SetMarks {
        panel: PanelId,
        nodes: Vec<NodeId>,
        value: bool,
    },
    EnterDir {
        panel: PanelId,
        node: NodeId,
    },
    Back {
        panel: PanelId,
    },
    ToggleStar {
        panel: PanelId,
    },
    ClickPlace {
        side: PanelId,
        place: NodeId,
    },
    OpenFavPath {
        side: PanelId,
    },
    SetEditText {
        text: String,
    },
    CommitEdit,
    CancelEdit,
    AddShare {
        side: PanelId,
    },
    SelectTab {
        panel: PanelId,
        index: usize,
    },
    NewTab {
        panel: PanelId,
    },
    CloseTab {
        panel: PanelId,
        index: usize,
    },
    SortBy {
        panel: PanelId,
        col: crate::model::SortCol,
    },
    ClearMarks {
        panel: PanelId,
    },
    ToggleOnlyMarked {
        panel: PanelId,
    },
    ToggleMore,
    Undo,
    NewBasket,
    SelectShelfTab {
        basket: BasketId,
    },
    CloseShelfTab {
        basket: BasketId,
    },
    RemoveFromBasket {
        basket: BasketId,
        node: NodeId,
    },
    ToggleBasketHistory,
    RestoreBasket {
        basket: BasketId,
    },
    HideShelf,
    ConfirmSheet,
    CancelSheet,
    SetSettings(Box<AllSettings>),
    /// After a drop: one-shot options go back to safe (plan 6.2).
    ClearOneShot,
    Notice(Msg),
    // ---------------- from the host (real disk, F2)
    /// The Srovnat preview the host computed for `Model::pending_sync`.
    SyncPlanned(Result<crate::sync::SyncPlan, Msg>),
    SetAccounts(crate::model::Accounts),
    /// The password for the archive in the password sheet.
    UnpackPassword {
        password: String,
    },
    /// The system mounted a share, or said why not (plan 10.3).
    ShareResult(Result<crate::fs::Drive, Msg>),
    // ---------------- windows (plan 8)
    CloseWindow {
        win: crate::open::WinId,
    },
    CloseAllWindows,
    /// Arrows: next or previous image, next or previous gallery page.
    WinStep {
        win: crate::open::WinId,
        delta: i64,
    },
    WinFullscreen {
        win: crate::open::WinId,
    },
    WinMute {
        win: crate::open::WinId,
    },
    /// Připínáček: above all applications, visible when the main window is minimised.
    WinPin {
        win: crate::open::WinId,
    },
    GalleryToggle {
        win: crate::open::WinId,
        node: NodeId,
    },
    GallerySeparately {
        win: crate::open::WinId,
        node: NodeId,
    },
    /// "Otevřít v systému", or `failed` when the viewer could not decode the image.
    WinToSystem {
        win: crate::open::WinId,
        failed: bool,
    },
    Listed {
        path: std::path::PathBuf,
        entries: Result<Vec<crate::fs::EntryInfo>, Msg>,
    },
    /// A watched folder changed (plan 10.2).
    Refresh {
        path: std::path::PathBuf,
    },
    JobProgress(crate::job::JobStatus),
    JobDone(crate::job::JobOutcome),
    PauseJob,
    ResumeJob,
    CancelJob,
    ShowErrors,
    /// Drives come and go by themselves (plan 4.3, 10.2).
    SetDisks(Vec<crate::fs::Drive>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Resolution {
    Do(Intent),
    Hint(Msg),
}

fn hint(key: &str) -> Resolution {
    Resolution::Hint(Msg::new(key))
}

pub fn resolve(src: &DragSource, dst: &DropTarget, m: &Model) -> Resolution {
    match resolve_inner(src, dst, m) {
        // In the test mode the usual reason for "cannot write here" is the sandbox (plan 13).
        Resolution::Hint(h) if h.key == "hint.readonly" && m.fs.sandbox.is_some() => hint("hint.sandbox"),
        r => r,
    }
}

fn resolve_inner(src: &DragSource, dst: &DropTarget, m: &Model) -> Resolution {
    match src {
        DragSource::Verb(v) => resolve_verb(v, dst, m),
        DragSource::Tool(t) => resolve_tool(t, dst, m),
        DragSource::Place(p) => resolve_place(*p, dst, m),
        DragSource::Tab { panel, tab } => resolve_tab(*panel, *tab, dst, m),
        DragSource::BasketTab { from, basket } => resolve_basket_tab(*from, *basket, dst, m),
        DragSource::FilterChip { panel, chip } => match dst {
            DropTarget::ChipRow(p) if p == panel => hint("hint.cant_drop"),
            _ => Resolution::Do(Intent::RemoveChip { panel: *panel, chip: *chip }),
        },
    }
}

/// Items a bulk tool works on when dropped on a row: the row, or every marked item if the row is marked.
fn row_star(m: &Model, panel: PanelId, node: NodeId) -> Vec<NodeId> {
    let marked = m.marked(panel);
    if marked.contains(&node) { marked } else { vec![node] }
}

fn is_dir(m: &Model, n: NodeId) -> bool {
    m.fs.get(n).is_some_and(|x| x.is_dir())
}

fn in_basket(m: &Model, p: PanelId) -> bool {
    m.active_basket(p).is_some()
}

fn resolve_verb(v: &Verb, dst: &DropTarget, m: &Model) -> Resolution {
    let (x, dst_dir) = match dst {
        DropTarget::PanelBackground(x) => (*x, m.target_dir(*x)),
        DropTarget::Row { panel, node } => {
            if in_basket(m, *panel) {
                (*panel, None)
            } else if is_dir(m, *node) {
                (*panel, Some(*node))
            } else {
                // A file row counts as the panel area (docs/decisions/F1-grammar.md).
                (*panel, m.target_dir(*panel))
            }
        }
        DropTarget::TabHeader { panel, tab } => {
            let Some((_, i)) = m.find_tab(*tab) else { return hint("hint.cant_drop") };
            match &m.panel(*panel).tabs[i].kind {
                TabKind::Folder { place, .. } => (*panel, Some(place.dir)),
                TabKind::Basket { .. } => (*panel, None),
            }
        }
        DropTarget::ShelfWindow => return hint("hint.basket_first"),
        _ => return hint("hint.cant_drop"),
    };
    let Some(dst_dir) = dst_dir else { return hint("hint.basket_not_folder") };
    let src = x.other();
    if let Verb::Sync(s) = v {
        let Some(src_dir) = m.target_dir(src) else { return hint("hint.sync_folders_only") };
        if src_dir == dst_dir {
            return hint("hint.already_here");
        }
        if m.fs.is_ancestor_or_self(src_dir, dst_dir) || m.fs.is_ancestor_or_self(dst_dir, src_dir) {
            return hint("hint.sync_nested");
        }
        if !m.fs.writable(dst_dir) {
            return hint("hint.readonly");
        }
        return Resolution::Do(Intent::Sync { src_dir, items: m.marked(src), dst: dst_dir, settings: s.clone() });
    }
    let items = m.marked(src);
    if items.is_empty() {
        return hint("hint.mark_other_first");
    }
    if items.iter().all(|n| m.fs.node(*n).parent == Some(dst_dir)) {
        return hint("hint.already_here");
    }
    if items.iter().any(|n| is_dir(m, *n) && m.fs.is_ancestor_or_self(*n, dst_dir)) {
        return hint("hint.into_self");
    }
    if !m.fs.writable(dst_dir) {
        return hint("hint.readonly");
    }
    let (mv, settings) = match v {
        Verb::Copy(s) => (false, s.clone()),
        Verb::Move(s) => (true, s.clone()),
        Verb::Sync(_) => unreachable!(),
    };
    Resolution::Do(Intent::Transfer { mv, settings, src, items, dst: dst_dir, from_basket: m.active_basket(src) })
}

fn resolve_tool(t: &Tool, dst: &DropTarget, m: &Model) -> Resolution {
    // Targets that are never valid for a tool.
    let (panel, row) = match dst {
        DropTarget::PanelBackground(p) => (*p, None),
        DropTarget::Row { panel, node } => (*panel, Some(*node)),
        DropTarget::TabHeader { panel, tab } if *t == Tool::Star => {
            let Some((_, i)) = m.find_tab(*tab) else { return hint("hint.cant_drop") };
            return match &m.panel(*panel).tabs[i].kind {
                TabKind::Folder { place, .. } => star(m, place.dir),
                TabKind::Basket { .. } => hint("hint.folder_only"),
            };
        }
        DropTarget::PlaceChip(node) if *t == Tool::Trash => {
            return if *node == m.home || m.disks().contains(node) {
                hint("hint.cant_remove_place")
            } else {
                Resolution::Do(Intent::RemovePlace { node: *node })
            };
        }
        DropTarget::ShelfWindow => return hint("hint.basket_first"),
        _ => return hint("hint.cant_drop"),
    };
    let basket = m.active_basket(panel);
    let marked = || m.marked(panel);
    let items_for = |row: Option<NodeId>| match row {
        Some(n) => row_star(m, panel, n),
        None => marked(),
    };
    let folder_only =
        matches!(t, Tool::Flat | Tool::NewFolder(_) | Tool::Rename | Tool::Pack(_) | Tool::Unpack(_) | Tool::Perms(_) | Tool::Owner(_));
    if basket.is_some() && folder_only {
        return hint("hint.folder_only");
    }
    let need_marks = |items: &Vec<NodeId>| items.is_empty();
    match t {
        Tool::Open => {
            let items = match row {
                Some(n) if is_dir(m, n) && !marked().contains(&n) => {
                    let files = direct_files(m, n);
                    if files.is_empty() {
                        return hint("hint.nothing_to_open");
                    }
                    files
                }
                _ => items_for(row),
            };
            if need_marks(&items) {
                return hint("hint.mark_first");
            }
            let mut files = vec![];
            for n in items {
                if is_dir(m, n) { files.extend(direct_files(m, n)) } else { files.push(n) }
            }
            if files.is_empty() {
                return hint("hint.nothing_to_open");
            }
            Resolution::Do(Intent::Open { panel, items: files })
        }
        Tool::Filter(f) => {
            let enter = match row {
                Some(n) if is_dir(m, n) && basket.is_none() => Some(n),
                _ => None,
            };
            Resolution::Do(Intent::AddChip { panel, chip: Chip::Filter(*f), enter })
        }
        Tool::SameType => match row {
            Some(n) if !is_dir(m, n) => match m.fs.node(n).ext() {
                Some(e) => Resolution::Do(Intent::AddChip { panel, chip: Chip::Ext(e), enter: None }),
                None => hint("hint.no_ext"),
            },
            _ => hint("hint.same_type_on_file"),
        },
        Tool::Flat => {
            let enter = row.filter(|n| is_dir(m, *n));
            Resolution::Do(Intent::Flat { panel, enter })
        }
        Tool::Star => {
            let dir = match row {
                Some(n) if is_dir(m, n) => n,
                _ => match m.target_dir(panel) {
                    Some(d) => d,
                    None => return hint("hint.folder_only"),
                },
            };
            star(m, dir)
        }
        Tool::Shelve(s) => {
            if basket.is_some() {
                return hint("hint.already_shelved");
            }
            let items = items_for(row);
            if items.is_empty() {
                return Resolution::Do(Intent::ShowShelf);
            }
            Resolution::Do(Intent::Shelve { items, settings: s.clone() })
        }
        Tool::NewFolder(name) => {
            if let Err(h) = name.ready() {
                return Resolution::Hint(h);
            }
            let dir = match row {
                Some(n) if is_dir(m, n) => n,
                _ => m.target_dir(panel).expect("folder tab"),
            };
            if !m.fs.writable(dir) {
                return hint("hint.readonly");
            }
            Resolution::Do(Intent::NewFolder { panel, dir, name: name.clone() })
        }
        Tool::Rename => match row {
            Some(n) => {
                let parent = m.fs.node(n).parent.unwrap_or(n);
                if !m.fs.writable(parent) {
                    return hint("hint.readonly");
                }
                Resolution::Do(Intent::Rename { panel, node: n })
            }
            None => hint("hint.rename_on_row"),
        },
        Tool::Pack(s) => {
            if let Err(h) = s.ready() {
                return Resolution::Hint(h);
            }
            let items = items_for(row);
            if need_marks(&items) {
                return hint("hint.mark_first");
            }
            let out = match s.output {
                PackOutput::Here => m.target_dir(panel),
                PackOutput::OtherPanel => m.target_dir(panel.other()),
            };
            match out {
                Some(d) if m.fs.writable(d) => {}
                _ if s.output == PackOutput::OtherPanel => return hint("hint.other_readonly"),
                _ => return hint("hint.readonly"),
            }
            Resolution::Do(Intent::Pack { panel, items, settings: s.clone() })
        }
        Tool::Unpack(s) => {
            let items = items_for(row);
            if row.is_some() && items.len() == 1 {
                match archive_kind(m, items[0]) {
                    ArchiveKind::Rar => return hint("hint.rar"),
                    ArchiveKind::None => return hint("hint.not_archive"),
                    ArchiveKind::Ok => {}
                }
            }
            let archives: Vec<NodeId> = items.iter().copied().filter(|n| archive_kind(m, *n) == ArchiveKind::Ok).collect();
            if archives.is_empty() {
                if items.iter().any(|n| archive_kind(m, *n) == ArchiveKind::Rar) {
                    return hint("hint.rar");
                }
                return hint("hint.mark_archive");
            }
            let out = match s.into {
                UnpackInto::OwnFolderOtherPanel => m.target_dir(panel.other()),
                _ => m.target_dir(panel),
            };
            match out {
                Some(d) if m.fs.writable(d) => {}
                _ if s.into == UnpackInto::OwnFolderOtherPanel => return hint("hint.other_readonly"),
                _ => return hint("hint.readonly"),
            }
            Resolution::Do(Intent::Unpack { panel, archives, settings: s.clone() })
        }
        Tool::Trash => {
            let items = items_for(row);
            if need_marks(&items) {
                return hint("hint.mark_first");
            }
            if let Some(b) = basket {
                return Resolution::Do(Intent::Unshelve { basket: b, items });
            }
            let dir = m.target_dir(panel).expect("folder tab");
            if !m.fs.writable(dir) {
                return hint("hint.readonly");
            }
            Resolution::Do(Intent::Trash { panel, items })
        }
        Tool::Perms(s) => {
            if let Err(h) = s.ready() {
                return Resolution::Hint(h);
            }
            let items = items_for(row);
            if need_marks(&items) {
                return hint("hint.mark_first");
            }
            if let Some(h) = attr_guard(m, &items, s.recursive) {
                return h;
            }
            Resolution::Do(Intent::Perms { items, settings: s.clone() })
        }
        Tool::Owner(s) => {
            if let Err(h) = s.ready() {
                return Resolution::Hint(h);
            }
            let items = items_for(row);
            if need_marks(&items) {
                return hint("hint.mark_first");
            }
            if let Some(h) = attr_guard(m, &items, s.recursive) {
                return h;
            }
            Resolution::Do(Intent::Owner { items, settings: s.clone() })
        }
    }
}

/// Práva and Vlastník never touch system roots, nor the home folder with its contents, and on a
/// real disk only what lies inside the sandbox (plan 6.16, 13).
fn attr_guard(m: &Model, items: &[NodeId], recursive: bool) -> Option<Resolution> {
    for n in items {
        if m.fs.node(*n).parent.is_none() || (recursive && *n == m.home) {
            return Some(hint("hint.system_root"));
        }
        if let Some(p) = m.fs.path_of(*n)
            && crate::sync_ops::is_system_root(&p)
        {
            return Some(hint("hint.system_root"));
        }
        if !m.fs.in_sandbox(*n) {
            return Some(hint("hint.readonly"));
        }
    }
    None
}

fn star(m: &Model, dir: NodeId) -> Resolution {
    if dir == m.home || m.favourites.contains(&dir) { hint("hint.already_fav") } else { Resolution::Do(Intent::Star { dir }) }
}

pub fn direct_files(m: &Model, dir: NodeId) -> Vec<NodeId> {
    m.fs.children(dir).iter().copied().filter(|c| !m.fs.node(*c).is_dir() && !m.fs.node(*c).hidden()).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArchiveKind {
    Ok,
    Rar,
    None,
}

/// An archive is known by its contents, not only its extension (plan 6.12).
pub fn archive_kind(m: &Model, n: NodeId) -> ArchiveKind {
    let Some(node) = m.fs.get(n) else { return ArchiveKind::None };
    match &node.kind {
        crate::fs::NodeKind::File { archive: Some(_), .. } => ArchiveKind::Ok,
        crate::fs::NodeKind::File { .. } if node.ext().as_deref() == Some("rar") => ArchiveKind::Rar,
        // On a real disk the worker checks the content; the name only has to look like one.
        crate::fs::NodeKind::File { .. }
            if m.fs.is_local()
                && node.ext().is_some_and(|e| ["zip", "7z", "tar", "gz", "tgz", "bz2", "tbz2", "xz", "txz"].contains(&e.as_str())) =>
        {
            ArchiveKind::Ok
        }
        _ => ArchiveKind::None,
    }
}

fn resolve_place(place: NodeId, dst: &DropTarget, m: &Model) -> Resolution {
    match dst {
        DropTarget::PanelBackground(p)
        | DropTarget::Row { panel: p, .. }
        | DropTarget::TabHeader { panel: p, .. }
        | DropTarget::ChipRow(p) => Resolution::Do(Intent::PlaceTo { panel: *p, place }),
        DropTarget::TabStrip { host: TabHost::Panel(p), .. } => Resolution::Do(Intent::PlaceTo { panel: *p, place }),
        DropTarget::TabPlus(p) => Resolution::Do(Intent::PlaceNewTab { panel: *p, place }),
        DropTarget::PlaceList { index } if m.favourites.contains(&place) => {
            Resolution::Do(Intent::MoveFavourite { node: place, index: *index })
        }
        DropTarget::PlaceChip(other) if m.favourites.contains(&place) && m.favourites.contains(other) => {
            let index = m.favourites.iter().position(|f| f == other).unwrap_or(0);
            Resolution::Do(Intent::MoveFavourite { node: place, index })
        }
        DropTarget::Commands => hint("hint.drop_in_panel"),
        DropTarget::ShelfWindow | DropTarget::TabStrip { host: TabHost::Shelf, .. } => hint("hint.basket_first"),
        _ => hint("hint.cant_drop"),
    }
}

fn resolve_tab(from: PanelId, tab: TabId, dst: &DropTarget, m: &Model) -> Resolution {
    let to = match dst {
        DropTarget::TabStrip { host: TabHost::Panel(p), index } => {
            if *p == from {
                return Resolution::Do(Intent::MoveTab { tab, to: from, index: Some(*index) });
            }
            (*p, Some(*index))
        }
        DropTarget::PanelBackground(p)
        | DropTarget::Row { panel: p, .. }
        | DropTarget::TabHeader { panel: p, .. }
        | DropTarget::TabPlus(p)
        | DropTarget::ChipRow(p)
            if *p != from =>
        {
            (*p, None)
        }
        DropTarget::ShelfWindow | DropTarget::TabStrip { host: TabHost::Shelf, .. } => return hint("hint.shelf_baskets_only"),
        _ => return hint("hint.cant_drop"),
    };
    if m.folder_count(from) <= 1 {
        return hint("hint.last_folder_tab");
    }
    Resolution::Do(Intent::MoveTab { tab, to: to.0, index: to.1 })
}

fn resolve_basket_tab(from: TabHost, basket: BasketId, dst: &DropTarget, m: &Model) -> Resolution {
    let _ = m;
    match dst {
        DropTarget::TabStrip { host: TabHost::Panel(p), index } => {
            if from == TabHost::Panel(*p) {
                let tab = m.basket_tab_in_panel(basket).map(|(pp, i)| m.panel(pp).tabs[i].id).unwrap_or(0);
                return Resolution::Do(Intent::MoveTab { tab, to: *p, index: Some(*index) });
            }
            Resolution::Do(Intent::BasketToPanel { basket, panel: *p, index: Some(*index) })
        }
        DropTarget::PanelBackground(p)
        | DropTarget::Row { panel: p, .. }
        | DropTarget::TabHeader { panel: p, .. }
        | DropTarget::TabPlus(p)
        | DropTarget::ChipRow(p) => {
            if from == TabHost::Panel(*p) {
                return hint("hint.cant_drop");
            }
            Resolution::Do(Intent::BasketToPanel { basket, panel: *p, index: None })
        }
        DropTarget::ShelfWindow => Resolution::Do(Intent::BasketToShelf { basket, index: None }),
        DropTarget::TabStrip { host: TabHost::Shelf, index } => Resolution::Do(Intent::BasketToShelf { basket, index: Some(*index) }),
        DropTarget::Nowhere | DropTarget::Commands => hint("hint.basket_to_panel"),
        _ => hint("hint.cant_drop"),
    }
}

// ---------------------------------------------------------------- sentences at the cursor

/// Noun for a count of items: "souborů" when all are files, "položek" otherwise.
fn things(m: &Model, items: &[NodeId]) -> Msg {
    let key = if items.iter().all(|n| !is_dir(m, *n)) { "count.files" } else { "count.items" };
    Msg::new(key).n(items.len() as u64)
}

fn name_of(m: &Model, n: NodeId) -> String {
    m.fs.get(n).map(|x| x.name.clone()).unwrap_or_default()
}

/// The sentence for a valid drop (plan 5.7): names the source folder and count for verbs, the
/// file or count for tools, every non-default option and every dangerous one.
pub fn describe(intent: &Intent, m: &Model) -> Msg {
    match intent {
        Intent::Transfer { mv, settings, src, items, dst, from_basket } => {
            let verb = if *mv { "do.move" } else { "do.copy" };
            let from = match from_basket {
                Some(b) => Msg::new("from.basket").a("basket", m.basket_name_gen(*b)),
                None => Msg::new("from.folder").a("name", m.target_dir(*src).map(|d| folder_display(m, d)).unwrap_or_default()),
            };
            let to = if m.folder(src.other()).is_some() && m.target_dir(src.other()) == Some(*dst) {
                Msg::new("to.here")
            } else {
                Msg::new("to.folder").a("name", name_of(m, *dst))
            };
            let opt = match settings.on_conflict {
                OnConflict::KeepBoth => Msg::new("opt.none"),
                OnConflict::Skip => Msg::new("opt.skip_same"),
                OnConflict::Replace => Msg::new("opt.replace_same"),
            };
            Msg::new(verb).m("things", things(m, items)).m("from", from).m("to", to).m("opt", opt)
        }
        Intent::Sync { src_dir, dst, settings, .. } => {
            let k = if settings.delete_extra { "do.sync_delete" } else { "do.sync" };
            let mut msg = Msg::new(k).a("src", folder_display(m, *src_dir)).a("dst", name_of(m, *dst));
            if settings.overwrite_newer {
                msg = Msg::new("do.with_overwrite_newer").m("base", msg);
            }
            msg
        }
        Intent::Open { items, .. } => {
            if items.len() == 1 {
                Msg::new("do.open_one").a("name", name_of(m, items[0]))
            } else {
                Msg::new("do.open_many").m("things", things(m, items))
            }
        }
        Intent::AddChip { chip, enter, .. } => {
            let what = match chip {
                Chip::Filter(f) => Msg::new(&format!("filter.{}.acc", f.key())),
                Chip::Ext(e) => Msg::new("filter.ext.acc").a("ext", e.clone()),
            };
            match enter {
                Some(d) => Msg::new("do.filter_enter").a("name", name_of(m, *d)).m("what", what),
                None => Msg::new("do.filter").m("what", what),
            }
        }
        Intent::Flat { enter, .. } => match enter {
            Some(d) => Msg::new("do.flat_enter").a("name", name_of(m, *d)),
            None => Msg::new("do.flat"),
        },
        Intent::Star { dir } => Msg::new("do.star").a("name", name_of(m, *dir)),
        Intent::Shelve { items, settings } => {
            let into = match settings.into {
                ShelveInto::New => Msg::new("into.new_basket"),
                ShelveInto::Current => match m.open_basket.filter(|b| m.baskets.contains_key(b)) {
                    Some(b) => Msg::new("into.basket").a("basket", m.basket_name_gen(b)),
                    None => Msg::new("into.basket").a("basket", m.next_basket_name_gen()),
                },
            };
            if items.len() == 1 {
                Msg::new("do.shelve_one").a("name", name_of(m, items[0])).m("into", into)
            } else {
                Msg::new("do.shelve").m("things", things(m, items)).m("into", into)
            }
        }
        Intent::ShowShelf => Msg::new("do.show_shelf"),
        Intent::NewFolder { dir, name, panel } => {
            let n = match name {
                FolderName::Ask => Msg::new("opt.none"),
                FolderName::Today => Msg::new("opt.named").a("name", m.clock.iso_date()),
                FolderName::YearMonth => Msg::new("opt.named").a("name", m.clock.year_month()),
                FolderName::Custom(s) => Msg::new("opt.named").a("name", s.clone()),
            };
            if m.target_dir(*panel) == Some(*dir) {
                Msg::new("do.newfolder_here").m("opt", n)
            } else {
                Msg::new("do.newfolder_in").a("name", name_of(m, *dir)).m("opt", n)
            }
        }
        Intent::Rename { node, .. } => Msg::new("do.rename").a("name", name_of(m, *node)),
        Intent::Pack { panel, items, settings } => {
            let archive = crate::ops::archive_name(m, *panel, items, settings);
            let mut msg = if items.len() == 1 {
                Msg::new("do.pack_one").a("name", name_of(m, items[0])).a("archive", archive)
            } else {
                Msg::new("do.pack").m("things", things(m, items)).a("archive", archive)
            };
            if settings.output == PackOutput::OtherPanel {
                msg = Msg::new("do.with_other_panel").m("base", msg);
            }
            if settings.trash_originals {
                msg = Msg::new("do.with_trash_originals").m("base", msg);
            }
            msg
        }
        Intent::Unpack { archives, settings, .. } => {
            let mut msg = if archives.len() == 1 {
                match settings.into {
                    UnpackInto::DirectlyHere => Msg::new("do.unpack_here").a("name", name_of(m, archives[0])),
                    _ => Msg::new("do.unpack_own").a("name", crate::fs::split_ext(&name_of(m, archives[0]), false).0),
                }
            } else {
                Msg::new("do.unpack_many").m("things", Msg::new("count.archives").n(archives.len() as u64))
            };
            if settings.into == UnpackInto::OwnFolderOtherPanel {
                msg = Msg::new("do.with_other_panel").m("base", msg);
            }
            match settings.on_conflict {
                OnConflict::Skip => msg = Msg::new("do.with_opt").m("base", msg).m("opt", Msg::new("opt.skip_same")),
                OnConflict::Replace => msg = Msg::new("do.with_opt").m("base", msg).m("opt", Msg::new("opt.replace_same")),
                OnConflict::KeepBoth => {}
            }
            if settings.trash_archive {
                msg = Msg::new("do.with_trash_archive").m("base", msg);
            }
            msg
        }
        Intent::Trash { items, .. } => {
            if items.len() == 1 {
                Msg::new("do.trash_one").a("name", name_of(m, items[0]))
            } else {
                Msg::new("do.trash").m("things", things(m, items))
            }
        }
        Intent::Unshelve { items, basket } => {
            Msg::new("do.unshelve").m("things", Msg::new("count.items").n(items.len() as u64)).a("basket", m.basket_name_gen(*basket))
        }
        Intent::RemovePlace { node } => Msg::new("do.remove_place").a("name", m.place_label(*node)),
        Intent::Perms { items, settings } => {
            let base = Msg::new("do.perms").m("things", things(m, items)).m("how", settings.summary());
            if settings.recursive { Msg::new("do.with_recursive").m("base", base) } else { base }
        }
        Intent::Owner { items, settings } => {
            let base = Msg::new("do.owner").m("things", things(m, items)).m("how", settings.summary());
            if settings.recursive { Msg::new("do.with_recursive").m("base", base) } else { base }
        }
        Intent::PlaceTo { place, .. } => Msg::new("do.place_to").a("name", m.place_label(*place)),
        Intent::PlaceNewTab { place, .. } => Msg::new("do.place_new_tab").a("name", m.place_label(*place)),
        Intent::MoveFavourite { .. } => Msg::new("do.move_fav"),
        Intent::MoveTab { tab, to, .. } => {
            if m.find_tab(*tab).map(|(p, _)| p) == Some(*to) {
                Msg::new("do.reorder_tab")
            } else {
                Msg::new("do.move_tab")
            }
        }
        Intent::BasketToPanel { basket, .. } => Msg::new("do.basket_to_panel").a("basket", m.basket_name(*basket)),
        Intent::BasketToShelf { basket, .. } => Msg::new("do.basket_to_shelf").a("basket", m.basket_name(*basket)),
        Intent::RemoveChip { .. } => Msg::new("do.remove_chip"),
        _ => Msg::new("opt.none"),
    }
}

/// Folder name for sentences: the place label for roots ("Domů"), the folder name otherwise.
pub fn folder_display(m: &Model, dir: NodeId) -> String {
    if m.is_place_root(dir) { m.place_label(dir) } else { name_of(m, dir) }
}

impl Model {
    /// "Košíku 1" — basket names may be declined (plan 11.3).
    pub fn basket_name_gen(&self, b: BasketId) -> String {
        let n = self.baskets.get(&b).map(|x| x.number).unwrap_or(0);
        self.tr(&Msg::new("basket.name_gen").a("k", n.to_string()))
    }
    pub fn next_basket_name_gen(&self) -> String {
        self.tr(&Msg::new("basket.name_gen").a("k", self.free_basket_number().to_string()))
    }
    pub fn free_basket_number(&self) -> u32 {
        let used: Vec<u32> = self.baskets.values().filter(|b| b.saved_at.is_none()).map(|b| b.number).collect();
        (1..).find(|n| !used.contains(n)).unwrap_or(1)
    }
}
