//! `Model::apply`: what every intent does to the model and the practice tree (plan 6, 7, 9).

use crate::filter::Chip;
use crate::fs::{NodeId, NodeKind, Spec, split_ext};
use crate::grammar::{Intent, folder_display};
use crate::model::*;
use crate::settings::*;
use crate::text::Msg;

#[derive(Default)]
struct Stats {
    done: u64,
    conflicts: u64,
    skipped: u64,
}

/// A chip as shown in the chip row: the flat view is a chip too (plan 6.7).
#[derive(Clone, Debug, PartialEq)]
pub enum ChipView {
    Flat,
    Chip(Chip),
}

const FORBIDDEN: [char; 9] = ['/', '\\', ':', '*', '?', '"', '<', '>', '|'];

impl Model {
    pub fn chip_views(&self, p: PanelId) -> Vec<ChipView> {
        match &self.tab(p).kind {
            TabKind::Folder { place, .. } => {
                let mut v = vec![];
                if place.flat {
                    v.push(ChipView::Flat);
                }
                v.extend(place.sel.chips.iter().cloned().map(ChipView::Chip));
                v
            }
            TabKind::Basket { chips, .. } => chips.iter().cloned().map(ChipView::Chip).collect(),
        }
    }

    pub fn apply(&mut self, intent: Intent) {
        self.generation += 1;
        self.apply_inner(intent);
        if self.fs.is_local() {
            self.ensure_listed();
        }
    }

    fn apply_inner(&mut self, intent: Intent) {
        match intent {
            Intent::Open { panel, items } => self.open(panel, items),
            Intent::CloseWindow { win } => self.close_win(win),
            Intent::CloseAllWindows => self.windows.clear(),
            Intent::WinStep { win, delta } => self.win_step(win, delta),
            Intent::WinFullscreen { win } => {
                if let Some(w) = self.win_mut(win) {
                    w.fullscreen = !w.fullscreen;
                }
            }
            Intent::WinMute { win } => self.win_mute(win),
            Intent::WinPin { win } => self.win_pin(win),
            Intent::GalleryToggle { win, node } => self.gallery_toggle(win, node),
            Intent::GallerySeparately { win, node } => self.open_separately(win, node),
            Intent::WinToSystem { win, failed } => self.win_to_system(win, failed),
            Intent::AddChip { panel, chip, enter } => {
                if let Some(d) = enter {
                    self.enter_dir(panel, d);
                }
                let tab = self.tab_mut(panel);
                let chips = match &mut tab.kind {
                    TabKind::Folder { place, .. } => &mut place.sel.chips,
                    TabKind::Basket { chips, .. } => chips,
                };
                if !chips.contains(&chip) {
                    chips.push(chip);
                }
            }
            Intent::Flat { panel, enter } => {
                if let Some(d) = enter {
                    self.enter_dir(panel, d);
                }
                if let TabKind::Folder { place, .. } = &mut self.tab_mut(panel).kind {
                    place.flat = true;
                }
            }
            Intent::Star { dir } => {
                if !self.favourites.contains(&dir) && dir != self.home {
                    self.favourites.push(dir);
                }
            }
            Intent::Shelve { items, settings } => self.shelve(items, settings),
            Intent::ShowShelf => self.shelf.visible = true,
            Intent::NewFolder { panel, dir, name } => self.new_folder(panel, dir, name),
            Intent::Rename { panel, node } => {
                let text = self.fs.node(node).name.clone();
                self.editing = Some(Editing::Name { panel, node, text, journal: None, error: None });
            }
            Intent::Pack { panel, items, settings } if self.fs.is_local() => self.local_pack(panel, items, settings),
            Intent::Unpack { panel, archives, settings } if self.fs.is_local() => self.local_unpack(panel, archives, settings),
            Intent::Pack { panel, items, settings } => self.pack(panel, items, settings),
            Intent::Unpack { panel, archives, settings } => self.unpack(panel, archives, settings),
            Intent::Trash { panel, items } => {
                let dirs = items.iter().filter(|n| self.fs.node(**n).is_dir()).count() as u64;
                // A share has no system trash: the summary always says where things go (6.13).
                let share = items.iter().any(|n| self.fs.root_kind(*n) == Some(crate::fs::RootKind::Share));
                if items.len() > 50 || dirs > 0 || (share && self.fs.is_local()) {
                    let files = items.iter().map(|n| self.fs.count_files(*n)).sum::<u64>();
                    let bytes = self.marked_size(&items);
                    let share = share && self.fs.is_local();
                    self.sheet = Some(Sheet::TrashConfirm { panel, items, files, dirs, bytes, share });
                } else {
                    self.trash_now(items);
                }
            }
            Intent::Unshelve { basket, items } => {
                if let Some(b) = self.baskets.get_mut(&basket) {
                    b.items.retain(|n| !items.contains(n));
                }
            }
            Intent::RemovePlace { node } => {
                self.favourites.retain(|f| *f != node);
                if self.shares().contains(&node) {
                    self.removed_places.push(node);
                }
            }
            Intent::Perms { items, settings } if self.fs.is_local() => self.local_perms(items, settings),
            Intent::Perms { items, settings } => self.perms(items, settings),
            Intent::Owner { items, settings } => self.owner(items, settings),
            Intent::Sync { src_dir, items, dst, settings } => self.sync_ask(src_dir, items, dst, settings),
            Intent::SyncPlanned(r) => self.sync_planned(r),
            Intent::SetAccounts(a) => self.accounts = a,
            Intent::Transfer { mv, settings, src, items, dst, from_basket } => self.transfer(mv, settings, src, items, dst, from_basket),
            Intent::PlaceTo { panel, place } => self.place_to(panel, place),
            Intent::PlaceNewTab { panel, place } => {
                let t = self.folder_tab(place, place);
                let pn = self.panel_mut(panel);
                pn.tabs.push(t);
                pn.active = pn.tabs.len() - 1;
            }
            Intent::MoveFavourite { node, index } => {
                if let Some(i) = self.favourites.iter().position(|f| *f == node) {
                    self.favourites.remove(i);
                    let idx = index.min(self.favourites.len());
                    self.favourites.insert(idx, node);
                }
            }
            Intent::MoveTab { tab, to, index } => self.move_tab(tab, to, index),
            Intent::BasketToPanel { basket, panel, index } => self.basket_to_panel(basket, panel, index),
            Intent::BasketToShelf { basket, index } => self.basket_to_shelf(basket, index),
            Intent::RemoveChip { panel, chip } => {
                let views = self.chip_views(panel);
                let Some(v) = views.get(chip).cloned() else { return };
                match (&mut self.tab_mut(panel).kind, v) {
                    (TabKind::Folder { place, .. }, ChipView::Flat) => place.flat = false,
                    (TabKind::Folder { place, .. }, ChipView::Chip(c)) => place.sel.chips.retain(|x| *x != c),
                    (TabKind::Basket { chips, .. }, ChipView::Chip(c)) => chips.retain(|x| *x != c),
                    _ => {}
                }
            }
            Intent::ToggleMark { panel, node } => {
                let cur = self.rows(panel).iter().find(|r| r.node == node).map(|r| r.marked).unwrap_or(false);
                self.set_marks(panel, &[node], !cur);
            }
            Intent::SetMarks { panel, nodes, value } => self.set_marks(panel, &nodes, value),
            Intent::EnterDir { panel, node } => self.enter_dir(panel, node),
            Intent::Back { panel } => self.back(panel),
            Intent::ToggleStar { panel } => {
                if let Some(d) = self.target_dir(panel) {
                    if self.favourites.contains(&d) {
                        self.favourites.retain(|f| *f != d);
                    } else if d != self.home {
                        self.favourites.push(d);
                    }
                }
            }
            Intent::ClickPlace { side, place } => {
                if !self.fs.alive(place) {
                    self.notice = Some(Msg::new("notice.place_unavailable"));
                } else {
                    self.place_to(side, place);
                }
            }
            Intent::OpenFavPath { side } => self.editing = Some(Editing::FavPath { side, text: String::new(), error: None }),
            Intent::SetEditText { text } => match &mut self.editing {
                Some(Editing::Name { text: t, error, .. })
                | Some(Editing::FavPath { text: t, error, .. })
                | Some(Editing::ShareAddr { text: t, error, .. }) => {
                    *t = text;
                    *error = None;
                }
                None => {}
            },
            Intent::CommitEdit => self.commit_edit(),
            Intent::CancelEdit => self.editing = None,
            Intent::AddShare { side } if self.fs.is_local() => {
                self.editing = Some(Editing::ShareAddr { side, text: String::new(), error: None })
            }
            Intent::AddShare { .. } => self.sheet = Some(Sheet::Later),
            Intent::ShareResult(r) => self.share_result(r),
            Intent::UnpackPassword { password } => self.unpack_with_password(password),
            Intent::SelectTab { panel, index } => {
                let pn = self.panel_mut(panel);
                if index < pn.tabs.len() {
                    pn.active = index;
                }
                if let TabKind::Basket { basket, .. } = self.tab(panel).kind {
                    self.open_basket = Some(basket);
                }
            }
            Intent::NewTab { panel } => {
                // Same place and root as the active tab, empty history (plan 4.2).
                let (root, dir) = match self.folder(panel) {
                    Some(p) => (p.root, p.dir),
                    None => (self.home, self.home),
                };
                let t = self.folder_tab(root, dir);
                let pn = self.panel_mut(panel);
                pn.tabs.push(t);
                pn.active = pn.tabs.len() - 1;
            }
            Intent::CloseTab { panel, index } => self.close_tab(panel, index),
            Intent::SortBy { panel, col } => {
                let t = self.tab_mut(panel);
                if t.sort.col == col {
                    t.sort.desc = !t.sort.desc;
                } else {
                    t.sort = Sort { col, desc: false };
                }
            }
            Intent::ClearMarks { panel } => {
                let rows: Vec<NodeId> = self.rows(panel).into_iter().map(|r| r.node).collect();
                match &mut self.tab_mut(panel).kind {
                    TabKind::Folder { place, .. } => {
                        place.sel.chips.clear();
                        place.sel.manual.clear();
                    }
                    TabKind::Basket { basket, chips } => {
                        chips.clear();
                        let b = *basket;
                        if let Some(bk) = self.baskets.get_mut(&b) {
                            bk.unmarked.extend(rows);
                        }
                    }
                }
            }
            Intent::ToggleOnlyMarked { panel } => {
                let t = self.tab_mut(panel);
                t.only_marked = !t.only_marked;
            }
            Intent::ToggleMore => self.more_open = !self.more_open,
            Intent::Undo => self.undo(),
            Intent::NewBasket => {
                let b = self.new_basket();
                self.shelf.tabs.push(b);
                self.shelf.active = Some(b);
                self.open_basket = Some(b);
            }
            Intent::SelectShelfTab { basket } => {
                self.shelf.active = Some(basket);
                self.open_basket = Some(basket);
                self.shelf.show_history = false;
            }
            Intent::CloseShelfTab { basket } => {
                self.shelf.tabs.retain(|b| *b != basket);
                self.save_basket(basket);
            }
            Intent::RemoveFromBasket { basket, node } => {
                if let Some(b) = self.baskets.get_mut(&basket) {
                    b.items.retain(|n| *n != node);
                }
            }
            Intent::ToggleBasketHistory => self.shelf.show_history = !self.shelf.show_history,
            Intent::RestoreBasket { basket } => {
                self.basket_history.retain(|b| *b != basket);
                let number = self.free_basket_number();
                if let Some(b) = self.baskets.get_mut(&basket) {
                    b.saved_at = None;
                    b.number = number;
                }
                self.shelf.tabs.push(basket);
                self.shelf.active = Some(basket);
                self.open_basket = Some(basket);
                self.shelf.show_history = false;
            }
            Intent::HideShelf => self.shelf.visible = false,
            Intent::ConfirmSheet => match self.sheet.take() {
                Some(Sheet::TrashConfirm { items, .. }) => self.trash_now(items),
                Some(Sheet::SyncPreview { src_dir, dst, settings, plan, second }) => {
                    if !second && plan.delete_items > 0 && plan.needs_second_confirm() {
                        self.sheet = Some(Sheet::SyncPreview { src_dir, dst, settings, plan, second: true });
                    } else {
                        self.sync_run(src_dir, dst, plan);
                    }
                }
                other => self.sheet = other,
            },
            Intent::CancelSheet => {
                self.sheet = None;
                self.pending_password = None;
            }
            Intent::SetSettings(s) => self.settings = *s,
            Intent::ClearOneShot => self.settings.clear_one_shot(),
            Intent::Notice(m) => self.notice = Some(m),
            Intent::Listed { path, entries } => self.on_listed(path, entries),
            Intent::Refresh { path } => self.on_refresh(path),
            Intent::JobProgress(st) => {
                if self.jobs.contains_key(&st.id) {
                    self.running = Some(st);
                }
            }
            Intent::JobDone(o) => self.on_job_done(o),
            Intent::PauseJob => {
                self.actions.push(crate::job::Action::Pause);
                if let Some(r) = &mut self.running {
                    r.paused = true;
                }
            }
            Intent::ResumeJob => {
                self.actions.push(crate::job::Action::Resume);
                if let Some(r) = &mut self.running {
                    r.paused = false;
                }
            }
            Intent::CancelJob => self.actions.push(crate::job::Action::Cancel),
            Intent::ShowErrors => self.sheet = Some(Sheet::Errors),
            Intent::SetDisks(d) => self.set_disks(d),
        }
    }

    // ------------------------------------------------------------ navigation
    pub fn enter_dir(&mut self, panel: PanelId, node: NodeId) {
        if !self.fs.get(node).is_some_and(|n| n.is_dir()) {
            return;
        }
        if let TabKind::Folder { place, history } = &mut self.tab_mut(panel).kind {
            history.push(place.clone());
            place.dir = node;
            place.flat = false;
            place.sel = Selection::default();
        }
    }

    fn place_to(&mut self, panel: PanelId, root: NodeId) {
        if !self.fs.alive(root) {
            self.notice = Some(Msg::new("notice.place_unavailable"));
            return;
        }
        if let TabKind::Basket { .. } = self.tab(panel).kind {
            // A place dropped on a basket tab opens in a new folder tab.
            let t = self.folder_tab(root, root);
            let pn = self.panel_mut(panel);
            pn.tabs.push(t);
            pn.active = pn.tabs.len() - 1;
            return;
        }
        if let TabKind::Folder { place, history } = &mut self.tab_mut(panel).kind {
            history.push(place.clone());
            *place = Place { root, dir: root, flat: false, sel: Selection::default() };
        }
    }

    fn back(&mut self, panel: PanelId) {
        let alive = |m: &Model, p: &Place| m.fs.alive(p.dir) && m.fs.alive(p.root);
        loop {
            let prev = match &mut self.tab_mut(panel).kind {
                TabKind::Folder { history, .. } => history.pop(),
                _ => None,
            };
            let Some(prev) = prev else { return };
            if alive(self, &prev) {
                if let TabKind::Folder { place, .. } = &mut self.tab_mut(panel).kind {
                    *place = prev;
                }
                return;
            }
        }
    }

    fn set_marks(&mut self, panel: PanelId, nodes: &[NodeId], value: bool) {
        match &mut self.tab_mut(panel).kind {
            TabKind::Folder { place, .. } => {
                for n in nodes {
                    place.sel.manual.insert(*n, value);
                }
            }
            TabKind::Basket { basket, .. } => {
                let b = *basket;
                if let Some(bk) = self.baskets.get_mut(&b) {
                    for n in nodes {
                        if value {
                            bk.unmarked.remove(n);
                        } else {
                            bk.unmarked.insert(*n);
                        }
                    }
                }
            }
        }
    }

    /// Only `nodes` marked in every folder tab showing `dir` (after Pack and Unpack).
    pub(crate) fn mark_only_in(&mut self, dir: NodeId, nodes: &[NodeId]) {
        for p in [PanelId::Left, PanelId::Right] {
            if self.folder(p).map(|pl| pl.dir) != Some(dir) {
                continue;
            }
            let rows: Vec<NodeId> = self.rows(p).into_iter().map(|r| r.node).collect();
            if let TabKind::Folder { place, .. } = &mut self.tab_mut(p).kind {
                place.sel.chips.clear();
                place.sel.manual.clear();
                for r in rows {
                    place.sel.manual.insert(r, false);
                }
                for n in nodes {
                    place.sel.manual.insert(*n, true);
                }
            }
        }
    }

    // ------------------------------------------------------------ tabs and baskets
    fn move_tab(&mut self, tab: TabId, to: PanelId, index: Option<usize>) {
        let Some((from, i)) = self.find_tab(tab) else { return };
        let is_folder = matches!(self.panel(from).tabs[i].kind, TabKind::Folder { .. });
        if from != to && is_folder && self.folder_count(from) <= 1 {
            return;
        }
        let t = self.panel_mut(from).tabs.remove(i);
        let pf = self.panel_mut(from);
        pf.active = pf.active.min(pf.tabs.len().saturating_sub(1));
        let pt = self.panel_mut(to);
        let idx = index.unwrap_or(pt.tabs.len()).min(pt.tabs.len());
        let idx = if from == to && idx > i { idx - 1 } else { idx };
        pt.tabs.insert(idx.min(pt.tabs.len()), t);
        pt.active = idx.min(pt.tabs.len() - 1);
    }

    fn new_basket(&mut self) -> BasketId {
        let id = self.next_basket;
        self.next_basket += 1;
        let number = self.free_basket_number();
        self.baskets.insert(id, Basket { id, number, items: vec![], unmarked: Default::default(), saved_at: None });
        id
    }

    fn shelve(&mut self, items: Vec<NodeId>, settings: ShelveSettings) {
        let target = match settings.into {
            ShelveInto::New => None,
            ShelveInto::Current => self.open_basket.filter(|b| self.baskets.get(b).is_some_and(|x| x.saved_at.is_none())),
        };
        let b = match target {
            Some(b) => b,
            None => {
                let b = self.new_basket();
                self.shelf.tabs.push(b);
                b
            }
        };
        if let Some(bk) = self.baskets.get_mut(&b) {
            for n in items {
                if !bk.items.contains(&n) {
                    bk.items.push(n);
                }
            }
        }
        self.open_basket = Some(b);
        self.shelf.visible = true;
        if self.shelf.tabs.contains(&b) {
            self.shelf.active = Some(b);
        }
        self.shelf.show_history = false;
    }

    fn save_basket(&mut self, basket: BasketId) {
        let now = self.clock.now;
        if let Some(b) = self.baskets.get_mut(&basket) {
            b.saved_at = Some(now);
        }
        self.basket_history.retain(|b| *b != basket);
        self.basket_history.insert(0, basket);
        while self.basket_history.len() > HISTORY_CAP {
            if let Some(old) = self.basket_history.pop() {
                self.baskets.remove(&old);
            }
        }
        if self.open_basket == Some(basket) {
            self.open_basket = self.shelf.tabs.last().copied();
        }
        if self.shelf.active == Some(basket) {
            self.shelf.active = self.shelf.tabs.last().copied();
        }
    }

    fn close_tab(&mut self, panel: PanelId, index: usize) {
        let Some(t) = self.panel(panel).tabs.get(index) else { return };
        match t.kind {
            TabKind::Folder { .. } => {
                if self.folder_count(panel) <= 1 {
                    return;
                }
            }
            TabKind::Basket { basket, .. } => self.save_basket(basket),
        }
        let pn = self.panel_mut(panel);
        pn.tabs.remove(index);
        if pn.active >= pn.tabs.len() || pn.active > index {
            pn.active = pn.active.saturating_sub(1);
        }
        pn.active = pn.active.min(pn.tabs.len() - 1);
    }

    fn basket_to_panel(&mut self, basket: BasketId, panel: PanelId, index: Option<usize>) {
        if let Some((p, i)) = self.basket_tab_in_panel(basket) {
            let id = self.panel(p).tabs[i].id;
            self.move_tab(id, panel, index);
            return;
        }
        self.shelf.tabs.retain(|b| *b != basket);
        if self.shelf.active == Some(basket) {
            self.shelf.active = self.shelf.tabs.last().copied();
        }
        if let Some(b) = self.baskets.get_mut(&basket) {
            b.unmarked.clear();
        }
        let t = self.basket_tab(basket);
        let pn = self.panel_mut(panel);
        let idx = index.unwrap_or(pn.tabs.len()).min(pn.tabs.len());
        pn.tabs.insert(idx, t);
        pn.active = idx;
        self.open_basket = Some(basket);
    }

    fn basket_to_shelf(&mut self, basket: BasketId, index: Option<usize>) {
        if let Some((p, i)) = self.basket_tab_in_panel(basket) {
            self.panel_mut(p).tabs.remove(i);
            let pn = self.panel_mut(p);
            pn.active = pn.active.min(pn.tabs.len() - 1);
        }
        self.shelf.tabs.retain(|b| *b != basket);
        let idx = index.unwrap_or(self.shelf.tabs.len()).min(self.shelf.tabs.len());
        self.shelf.tabs.insert(idx, basket);
        self.shelf.active = Some(basket);
        self.shelf.visible = true;
    }

    // ------------------------------------------------------------ editing
    fn commit_edit(&mut self) {
        match self.editing.clone() {
            Some(Editing::Name { panel, node, text, journal, .. }) => {
                let name = text.trim().to_string();
                let err = if name.is_empty() {
                    Some(Msg::new("hint.name_empty"))
                } else if let Some(c) = name.chars().find(|c| FORBIDDEN.contains(c)) {
                    Some(Msg::new("hint.bad_char").a("c", c.to_string()))
                } else if name == "." || name == ".." {
                    Some(Msg::new("hint.bad_name"))
                } else {
                    let parent = self.fs.node(node).parent;
                    match parent.and_then(|p| self.fs.child_by_name(p, &name)) {
                        Some(other) if other != node => Some(Msg::new("hint.name_exists")),
                        _ => None,
                    }
                };
                if let Some(e) = err {
                    if let Some(Editing::Name { error, .. }) = &mut self.editing {
                        *error = Some(e);
                    }
                    return;
                }
                let old = self.fs.node(node).name.clone();
                if old != name && self.fs.is_local() {
                    self.local_rename(node, &name);
                    self.editing = None;
                    return;
                }
                if old != name {
                    let _ = self.fs.rename(node, &name);
                    if journal.is_none() {
                        self.push_journal(Msg::new("notice.renamed").a("name", name.clone()), vec![Undo::RenameBack { node, name: old }]);
                    }
                }
                let _ = panel;
                self.editing = None;
            }
            Some(Editing::ShareAddr { text, side, .. }) => match share_url(&text) {
                Some(url) => {
                    let _ = side;
                    self.editing = None;
                    self.notice = Some(Msg::new("notice.share_mounting").a("addr", url.clone()));
                    self.actions.push(crate::job::Action::MountShare(url));
                }
                None => {
                    if let Some(Editing::ShareAddr { error, .. }) = &mut self.editing {
                        *error = Some(Msg::new("hint.share_addr"));
                    }
                }
            },
            Some(Editing::FavPath { text, side, .. }) => match self.resolve_path(&text) {
                Some(d) => {
                    if !self.favourites.contains(&d) && d != self.home {
                        self.favourites.push(d);
                    }
                    let _ = side;
                    self.editing = None;
                }
                None => {
                    if let Some(Editing::FavPath { error, .. }) = &mut self.editing {
                        *error = Some(Msg::new("hint.no_such_folder"));
                    }
                }
            },
            None => {}
        }
    }

    /// "~/Dokumenty/Smlouvy" or "<disk name>/folder" in the practice tree.
    pub fn resolve_path(&self, text: &str) -> Option<NodeId> {
        let t = text.trim().replace('\\', "/");
        let (mut cur, rest) = if let Some(r) = t.strip_prefix('~') {
            (self.home, r.to_string())
        } else {
            let t = t.trim_start_matches('/');
            let (first, rest) = t.split_once('/').unwrap_or((t, ""));
            let root = self.fs.roots.iter().map(|r| r.node).find(|r| self.fs.node(*r).name.eq_ignore_ascii_case(first))?;
            (root, rest.to_string())
        };
        for part in rest.split('/').filter(|p| !p.is_empty()) {
            cur = self.fs.child_by_name(cur, part)?;
        }
        if self.fs.node(cur).is_dir() { Some(cur) } else { None }
    }

    // ------------------------------------------------------------ journal
    pub(crate) fn push_journal(&mut self, label: Msg, steps: Vec<Undo>) {
        if steps.is_empty() {
            self.notice = Some(label);
            return;
        }
        self.journal.push(JournalEntry { label: label.clone(), steps, undone: false });
        if self.journal.len() > JOURNAL_CAP {
            self.journal.remove(0);
        }
        self.notice = Some(label);
    }

    fn undo(&mut self) {
        let Some(i) = self.can_undo() else {
            self.notice = Some(Msg::new("notice.cant_undo"));
            return;
        };
        if self.journal[i].steps.iter().any(|s| matches!(s, Undo::Disk(_))) {
            return self.local_undo(i);
        }
        let steps = self.journal[i].steps.clone();
        let _ = run_undo(&mut self.fs, &steps);
        self.journal[i].undone = true;
        let label = self.journal[i].label.clone();
        self.notice = Some(Msg::new("notice.undone").m("what", label));
    }

    // ------------------------------------------------------------ operations
    fn trash_now(&mut self, items: Vec<NodeId>) {
        if self.fs.is_local() {
            return self.local_trash(items);
        }
        let files = items.iter().all(|n| !self.fs.node(*n).is_dir());
        let count = items.len() as u64;
        let mut steps = vec![];
        for n in items {
            if self.fs.alive(n) {
                steps.push(Undo::RestoreTrash(self.fs.trash(n)));
            }
        }
        let things = Msg::new(if files { "count.files" } else { "count.items" }).n(count);
        self.push_journal(Msg::new("notice.trashed").m("things", things), steps);
    }

    fn new_folder(&mut self, panel: PanelId, dir: NodeId, name: FolderName) {
        if self.fs.is_local() {
            return self.local_new_folder(panel, dir, name);
        }
        let (base, ask) = match &name {
            FolderName::Ask => (self.tr(&Msg::new("newfolder.default_name")), true),
            FolderName::Today => (self.clock.iso_date(), false),
            FolderName::YearMonth => (self.clock.year_month(), false),
            FolderName::Custom(s) => (s.trim().to_string(), false),
        };
        let n = self.fs.unique_name(dir, &base, true);
        let Ok(id) = self.fs.create_dir(dir, &n, self.clock.now) else { return };
        self.push_journal(Msg::new("notice.folder_created").a("name", n.clone()), vec![Undo::RemoveCreated(id)]);
        if ask {
            let j = Some(self.journal.len() - 1);
            self.editing = Some(Editing::Name { panel, node: id, text: n, journal: j, error: None });
        }
    }

    fn perms(&mut self, items: Vec<NodeId>, s: PermSettings) {
        let mut steps = vec![];
        let mut todo: Vec<NodeId> = vec![];
        for n in &items {
            todo.push(*n);
            if s.recursive {
                let mut stack = self.fs.children(*n).to_vec();
                while let Some(c) = stack.pop() {
                    todo.push(c);
                    stack.extend(self.fs.children(c).iter().copied());
                }
            }
        }
        for n in todo {
            let node = self.fs.node(n);
            let old = node.mode;
            let new = s.spec.apply(old, node.is_dir());
            if new != old {
                steps.push(Undo::ModeBack { node: n, mode: old });
                self.fs.node_mut(n).mode = new;
            }
        }
        self.push_journal(Msg::new("notice.perms").m("things", Msg::new("count.items").n(items.len() as u64)), steps);
    }

    fn transfer(&mut self, mv: bool, s: TransferSettings, src: PanelId, items: Vec<NodeId>, dst: NodeId, from_basket: Option<BasketId>) {
        if self.fs.is_local() {
            return self.local_transfer(mv, s, items, dst, from_basket);
        }
        let mut steps = vec![];
        let mut st = Stats::default();
        let mut missing = 0;
        for n in &items {
            if !self.fs.alive(*n) {
                missing += 1;
                continue;
            }
            self.transfer_one(*n, dst, s.on_conflict, mv, &mut steps, &mut st);
        }
        let _ = src;
        let files = items.iter().all(|n| self.fs.get(*n).is_some_and(|x| !x.is_dir()));
        let things = Msg::new(if files { "count.files" } else { "count.items" }).n(items.len() as u64 - missing);
        let mut label = Msg::new(if mv { "notice.moved" } else { "notice.copied" }).m("things", things);
        if st.conflicts > 0 {
            let how = match s.on_conflict {
                OnConflict::KeepBoth => "notice.conflicts_kept",
                OnConflict::Skip => "notice.conflicts_skipped",
                OnConflict::Replace => "notice.conflicts_replaced",
            };
            label = Msg::new("notice.with").m("base", label).m("extra", Msg::new(how).n(st.conflicts));
        }
        if missing > 0 {
            label = Msg::new("notice.with").m("base", label).m("extra", Msg::new("notice.missing").n(missing));
        }
        let _ = (st.done, st.skipped);
        self.push_journal(label, steps);
        if let Some(b) = from_basket {
            // After a verb from a basket tab the basket goes to history and the tab closes (plan 7.3).
            if let Some((p, i)) = self.basket_tab_in_panel(b) {
                self.close_tab(p, i);
            }
        }
    }

    fn transfer_one(&mut self, src: NodeId, dst: NodeId, policy: OnConflict, mv: bool, steps: &mut Vec<Undo>, st: &mut Stats) {
        let name = self.fs.node(src).name.clone();
        let src_dir = self.fs.node(src).is_dir();
        match self.fs.child_by_name(dst, &name) {
            None => self.place_node(src, dst, &name, mv, steps, st),
            Some(existing) if existing == src => {}
            Some(existing) => {
                if src_dir && self.fs.node(existing).is_dir() {
                    // Folders with the same name merge (plan 9.2).
                    let kids: Vec<NodeId> = self.fs.children(src).to_vec();
                    for k in kids {
                        if self.fs.node(k).hidden() && !mv {
                            // hidden items travel too (plan 9.3)
                        }
                        self.transfer_one(k, existing, policy, mv, steps, st);
                    }
                    if mv && self.fs.children(src).is_empty() {
                        steps.push(Undo::RestoreTrash(self.fs.trash(src)));
                    }
                    return;
                }
                st.conflicts += 1;
                match policy {
                    OnConflict::KeepBoth => {
                        let n2 = self.fs.unique_name(dst, &name, src_dir);
                        self.place_node(src, dst, &n2, mv, steps, st);
                    }
                    OnConflict::Skip => st.skipped += 1,
                    OnConflict::Replace => {
                        steps.push(Undo::RestoreTrash(self.fs.trash(existing)));
                        self.place_node(src, dst, &name, mv, steps, st);
                    }
                }
            }
        }
    }

    fn place_node(&mut self, src: NodeId, dst: NodeId, name: &str, mv: bool, steps: &mut Vec<Undo>, st: &mut Stats) {
        if mv {
            let parent = self.fs.node(src).parent.expect("parent");
            let old = self.fs.node(src).name.clone();
            if self.fs.move_to(src, dst, name).is_ok() {
                steps.push(Undo::MoveBack { node: src, parent, name: old });
                st.done += 1;
            }
        } else if let Ok(id) = self.fs.copy_tree(src, dst, name) {
            steps.push(Undo::RemoveCreated(id));
            st.done += 1;
        }
    }

    fn pack(&mut self, panel: PanelId, items: Vec<NodeId>, s: PackSettings) {
        let out = match s.output {
            PackOutput::Here => self.target_dir(panel),
            PackOutput::OtherPanel => self.target_dir(panel.other()),
        };
        let Some(out) = out else { return };
        let name = archive_name(self, panel, &items, &s);
        let specs: Vec<Spec> = items.iter().map(|n| self.fs.spec_of(*n)).collect();
        let raw: u64 = items.iter().map(|n| self.fs.total_size(*n)).sum();
        let ratio = match s.compression {
            Compression::None => 1.0,
            Compression::Fast => 0.92,
            Compression::Normal => 0.88,
            Compression::Smallest => 0.85,
        };
        let size = ((raw as f64) * ratio) as u64 + 22;
        let Ok(id) = self.fs.create_file(out, &name, size, self.clock.now, Some(specs)) else { return };
        let mut steps = vec![Undo::RemoveCreated(id)];
        if s.trash_originals {
            for n in &items {
                steps.push(Undo::RestoreTrash(self.fs.trash(*n)));
            }
        }
        self.push_journal(Msg::new("notice.packed").a("name", name), steps);
        self.mark_only_in(out, &[id]);
    }

    fn unpack(&mut self, panel: PanelId, archives: Vec<NodeId>, s: UnpackSettings) {
        let out = match s.into {
            UnpackInto::OwnFolderOtherPanel => self.target_dir(panel.other()),
            _ => self.target_dir(panel),
        };
        let Some(out) = out else { return };
        let mut steps = vec![];
        let mut created = vec![];
        let mut st = Stats::default();
        for a in &archives {
            let Some(NodeKind::File { archive: Some(specs), .. }) = self.fs.get(*a).map(|n| n.kind.clone()) else { continue };
            match s.into {
                UnpackInto::OwnFolderHere | UnpackInto::OwnFolderOtherPanel => {
                    let stem = split_ext(&self.fs.node(*a).name, false).0;
                    let fname = self.fs.unique_name(out, &stem, true);
                    // A single top-level folder becomes the own folder: no double nesting (plan 6.12).
                    let (children, mtime) = match specs.as_slice() {
                        [Spec::Dir { children, mtime, .. }] => (children.clone(), *mtime),
                        _ => (specs.clone(), self.clock.now),
                    };
                    let spec = Spec::Dir { name: fname.clone(), mtime, children };
                    if let Ok(id) = self.fs.build(out, &spec, &fname) {
                        steps.push(Undo::RemoveCreated(id));
                        created.push(id);
                    }
                }
                UnpackInto::DirectlyHere => {
                    for sp in &specs {
                        let name = sp.name().to_string();
                        let is_dir = matches!(sp, Spec::Dir { .. });
                        let target = match self.fs.child_by_name(out, &name) {
                            None => Some(name),
                            Some(existing) => {
                                st.conflicts += 1;
                                match s.on_conflict {
                                    OnConflict::KeepBoth => Some(self.fs.unique_name(out, &name, is_dir)),
                                    OnConflict::Skip => None,
                                    OnConflict::Replace => {
                                        steps.push(Undo::RestoreTrash(self.fs.trash(existing)));
                                        Some(name)
                                    }
                                }
                            }
                        };
                        if let Some(n) = target
                            && let Ok(id) = self.fs.build(out, sp, &n)
                        {
                            steps.push(Undo::RemoveCreated(id));
                            created.push(id);
                        }
                    }
                }
            }
            if s.trash_archive {
                steps.push(Undo::RestoreTrash(self.fs.trash(*a)));
            }
        }
        let label = if archives.len() == 1 {
            Msg::new("notice.unpacked_one").a("name", self.fs.get(archives[0]).map(|n| n.name.clone()).unwrap_or_default())
        } else {
            Msg::new("notice.unpacked").m("things", Msg::new("count.archives").n(archives.len() as u64))
        };
        let label = if st.conflicts > 0 {
            let how = match s.on_conflict {
                OnConflict::KeepBoth => "notice.conflicts_kept",
                OnConflict::Skip => "notice.conflicts_skipped",
                OnConflict::Replace => "notice.conflicts_replaced",
            };
            Msg::new("notice.with").m("base", label).m("extra", Msg::new(how).n(st.conflicts))
        } else {
            label
        };
        self.push_journal(label, steps);
        self.mark_only_in(out, &created);
    }
}

/// Archive name for Pack (plan 6.11): one item -> its name, more -> the current folder's name.
pub fn archive_name(m: &Model, panel: PanelId, items: &[NodeId], s: &PackSettings) -> String {
    let ext = match s.format {
        ArchiveFormat::Zip => ".zip",
        ArchiveFormat::TarGz => ".tar.gz",
    };
    let base = match &s.name {
        ArchiveName::Custom(c) => c.trim().to_string(),
        _ => {
            let b = if items.len() == 1 {
                let n = m.fs.node(items[0]);
                split_ext(&n.name, n.is_dir()).0
            } else {
                m.target_dir(panel).map(|d| folder_display(m, d)).unwrap_or_else(|| "archiv".into())
            };
            if s.name == ArchiveName::AutoWithDate { format!("{b} {}", m.clock.iso_date()) } else { b }
        }
    };
    let out = match s.output {
        PackOutput::Here => m.target_dir(panel),
        PackOutput::OtherPanel => m.target_dir(panel.other()),
    };
    match out {
        Some(d) => m.fs.unique_name(d, &format!("{base}{ext}"), false),
        None => format!("{base}{ext}"),
    }
}

/// `\\server\share`, `smb://server/share` or `server/share` -> `smb://server/share`
/// (plan 10.3). None when there is no server and share.
pub fn share_url(text: &str) -> Option<String> {
    let t = text.trim().replace('\\', "/");
    let t = t.strip_prefix("smb://").unwrap_or(&t).trim_start_matches('/');
    let (server, share) = t.split_once('/')?;
    let share = share.trim_end_matches('/');
    if server.is_empty() || share.is_empty() || server.contains(' ') {
        return None;
    }
    Some(format!("smb://{server}/{share}"))
}

impl Model {
    pub(crate) fn share_result(&mut self, r: Result<crate::fs::Drive, Msg>) {
        match r {
            Ok(d) => {
                self.notice = Some(Msg::new("notice.share_added").a("name", d.name.clone()));
                // Remembered: a Windows `\\server\share` or a gvfs share is not a mount of its own.
                if !self.extra_shares.iter().any(|u| u.path == d.path) {
                    self.extra_shares.push(d.clone());
                }
                if !self.fs.roots.iter().any(|r| r.path.as_deref() == Some(&*d.path.to_string_lossy())) {
                    self.fs.add_disk_root(&d.name, crate::fs::RootKind::Share, &d.path);
                }
            }
            Err(m) => self.notice = Some(m),
        }
    }
}

#[cfg(test)]
mod share_tests {
    use super::share_url;

    #[test]
    fn share_addresses() {
        assert_eq!(share_url("smb://nas/data").as_deref(), Some("smb://nas/data"));
        assert_eq!(share_url("\\\\nas\\data\\").as_deref(), Some("smb://nas/data"));
        assert_eq!(share_url("nas/fotky").as_deref(), Some("smb://nas/fotky"));
        assert_eq!(share_url("nas"), None);
        assert_eq!(share_url("smb:///pool"), None);
    }

    #[test]
    fn an_added_share_stays_under_network() {
        use crate::fs::Drive;
        use crate::grammar::Intent;
        let mut m = crate::Model::new_local(std::path::Path::new("/h"), &[], None, crate::sample::clock(), crate::Lang::Cs);
        let d = Drive { name: "data (nas)".into(), path: "/Volumes/data".into(), network: true };
        m.apply(Intent::ShareResult(Ok(d.clone())));
        assert_eq!(m.shares().len(), 1);
        // The next look at the disks (the share is not a mount of its own) keeps it.
        m.apply(Intent::SetDisks(vec![]));
        assert_eq!(m.shares().len(), 1);
        m.apply(Intent::SetDisks(vec![d]));
        assert_eq!(m.shares().len(), 1, "no duplicate");
        assert_eq!(m.share_roots(), vec![std::path::PathBuf::from("/Volumes/data")]);
    }
}
