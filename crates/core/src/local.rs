//! The model over a real disk (F2): listings come back from the host, changes go out as jobs.
//! The mirror in `MemFs` is only refreshed from listings, never edited by guesswork.

use crate::fs::{EntryInfo, NodeId, RootKind};
use crate::job::{Action, DiskUndo, Job, JobKind, JobOutcome};
use crate::model::*;
use crate::settings::{FolderName, PackOutput, PackSettings, TransferSettings, UnpackInto, UnpackSettings};
use crate::text::Msg;
use std::path::{Path, PathBuf};

impl Model {
    /// A model over the real disk: home (named "Domů"), drives, and the sandbox folder if any
    /// (plan 13: until F2 dogfood the app writes only inside it).
    pub fn new_local(
        home: &Path,
        disks: &[crate::fs::Drive],
        sandbox: Option<&Path>,
        clock: crate::format::Clock,
        lang: crate::text::Lang,
    ) -> Model {
        let mut fs = crate::fs::MemFs::new();
        let home_name = home.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "home".into());
        let h = fs.add_disk_root(&home_name, RootKind::Home, home);
        for d in disks {
            fs.add_disk_root(&d.name, if d.network { RootKind::Share } else { RootKind::Disk }, &d.path);
        }
        let start = sandbox.and_then(|sb| fs.intern_path(sb));
        fs.sandbox = start;
        let mut m = Model::new(fs, h, clock, lang);
        if let Some(sb) = start {
            m.favourites.push(sb);
            for p in [PanelId::Left, PanelId::Right] {
                if let TabKind::Folder { place, .. } = &mut m.tab_mut(p).kind {
                    place.root = sb;
                    place.dir = sb;
                }
            }
        }
        m.ensure_listed();
        m
    }

    /// Asks the host for listings the panels need (current folders; everything below a flat view).
    pub(crate) fn ensure_listed(&mut self) {
        for p in [PanelId::Left, PanelId::Right] {
            let Some(place) = self.folder(p).cloned() else { continue };
            if place.flat {
                if !self.tree_listed.contains(&place.dir) {
                    self.tree_listed.insert(place.dir);
                    self.request_list(place.dir, true);
                }
            } else if self.fs.needs_listing(place.dir) {
                self.request_list(place.dir, false);
            }
        }
        // Basket items and favourites need their own folders known only for labels; skip.
    }

    fn request_list(&mut self, dir: NodeId, recursive: bool) {
        if self.requested.contains(&dir) && !recursive {
            return;
        }
        if let Some(path) = self.fs.path_of(dir) {
            self.requested.insert(dir);
            self.actions.push(Action::List { path, recursive });
        }
    }

    /// Takes the work queued for the host.
    pub fn take_actions(&mut self) -> Vec<Action> {
        std::mem::take(&mut self.actions)
    }

    pub(crate) fn on_listed(&mut self, path: PathBuf, entries: Result<Vec<EntryInfo>, Msg>) {
        let Some(dir) = self.fs.intern_path(&path) else { return };
        self.requested.remove(&dir);
        match entries {
            Ok(e) => {
                self.list_errors.remove(&dir);
                self.fs.replace_listing(dir, e);
            }
            Err(m) => {
                self.fs.replace_listing(dir, vec![]);
                self.list_errors.insert(dir, m);
            }
        }
        if !self.pending_marks.is_empty() {
            self.mark_created(&path);
        }
        if let Some((panel, p)) = self.pending_edit.clone()
            && p.parent() == Some(path.as_path())
        {
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if let Some(node) = self.fs.child_by_name(dir, &name) {
                self.pending_edit = None;
                self.editing =
                    Some(Editing::Name { panel, node, text: name, journal: Some(self.journal.len().saturating_sub(1)), error: None });
            }
        }
    }

    pub(crate) fn on_refresh(&mut self, path: PathBuf) {
        let Some(dir) = self.fs.intern_path(&path) else { return };
        // Folders on screen are read again at once, a flat view only on demand (plan 10.2).
        let shown = [PanelId::Left, PanelId::Right].iter().any(|p| self.folder(*p).is_some_and(|pl| pl.dir == dir && !pl.flat));
        if shown {
            self.request_list(dir, false);
        } else {
            self.fs.replace_listing_later(dir);
        }
    }

    fn submit(&mut self, kind: JobKind, label: Msg, refresh: Vec<PathBuf>, undo_of: Option<usize>, from_basket: Option<BasketId>) {
        let id = self.next_job.max(1);
        self.next_job = id + 1;
        let mut refresh = refresh;
        refresh.sort();
        refresh.dedup();
        // An unpack is kept to ask for a password and run again (plan 6.12).
        let retry = matches!(kind, JobKind::Unpack { .. }).then(|| kind.clone());
        self.jobs.insert(id, JobMeta { label: label.clone(), undo_of, from_basket, refresh: refresh.clone(), retry });
        self.actions.push(Action::Run(Job { id, kind, label, refresh }));
    }

    /// The password typed into the sheet: the same unpack again, with it.
    pub(crate) fn unpack_with_password(&mut self, password: String) {
        let Some(JobKind::Unpack { archives, out_dir, into, policy, trash_archive, offset, .. }) = self.pending_password.take() else {
            return;
        };
        self.sheet = None;
        let name = archives.first().and_then(|a| a.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let mut refresh = vec![out_dir.clone()];
        refresh.extend(archives.iter().filter_map(|a| a.parent().map(|p| p.to_path_buf())));
        let kind = JobKind::Unpack { archives, out_dir, into, policy, trash_archive, offset, password: Some(password) };
        self.submit(kind, Msg::new("notice.unpacked_one").a("name", name), refresh, None, None);
    }

    pub(crate) fn submit_disk_job(&mut self, kind: JobKind, label: Msg, refresh: Vec<PathBuf>) {
        self.submit(kind, label, refresh, None, None);
    }

    fn parents(&self, items: &[NodeId]) -> Vec<PathBuf> {
        items.iter().filter_map(|n| self.fs.node(*n).parent).filter_map(|p| self.fs.path_of(p)).collect()
    }

    pub(crate) fn local_transfer(&mut self, mv: bool, s: TransferSettings, items: Vec<NodeId>, dst: NodeId, from_basket: Option<BasketId>) {
        let paths: Vec<PathBuf> = items.iter().filter(|n| self.fs.alive(**n)).filter_map(|n| self.fs.path_of(*n)).collect();
        let Some(dst_path) = self.fs.path_of(dst) else { return };
        let files = items.iter().all(|n| !self.fs.node(*n).is_dir());
        let things = Msg::new(if files { "count.files" } else { "count.items" }).n(paths.len() as u64);
        let label = Msg::new(if mv { "notice.moved" } else { "notice.copied" }).m("things", things);
        let mut refresh = self.parents(&items);
        refresh.push(dst_path.clone());
        self.submit(JobKind::Transfer { mv, policy: s.on_conflict, items: paths, dst: dst_path }, label, refresh, None, from_basket);
    }

    pub(crate) fn local_trash(&mut self, items: Vec<NodeId>) {
        let files = items.iter().all(|n| !self.fs.node(*n).is_dir());
        let paths: Vec<PathBuf> = items.iter().filter_map(|n| self.fs.path_of(*n)).collect();
        let things = Msg::new(if files { "count.files" } else { "count.items" }).n(paths.len() as u64);
        let refresh = self.parents(&items);
        self.submit(JobKind::Trash { items: paths }, Msg::new("notice.trashed").m("things", things), refresh, None, None);
    }

    pub(crate) fn local_new_folder(&mut self, panel: PanelId, dir: NodeId, name: FolderName) {
        let (base, ask) = match &name {
            FolderName::Ask => (self.tr(&Msg::new("newfolder.default_name")), true),
            FolderName::Today => (self.clock.iso_date(), false),
            FolderName::YearMonth => (self.clock.year_month(), false),
            FolderName::Custom(s) => (s.trim().to_string(), false),
        };
        let n = self.fs.unique_name(dir, &base, true);
        let Some(dpath) = self.fs.path_of(dir) else { return };
        let path = dpath.join(&n);
        if ask {
            self.pending_edit = Some((panel, path.clone()));
        }
        self.submit(JobKind::NewFolder { path }, Msg::new("notice.folder_created").a("name", n), vec![dpath], None, None);
    }

    pub(crate) fn local_rename(&mut self, node: NodeId, name: &str) {
        let Some(from) = self.fs.path_of(node) else { return };
        let to = from.with_file_name(name);
        let refresh = from.parent().map(|p| vec![p.to_path_buf()]).unwrap_or_default();
        // A freshly created folder is renamed as part of its creation: no extra journal entry.
        let label = Msg::new("notice.renamed").a("name", name.to_string());
        self.submit(JobKind::Rename { from, to }, label, refresh, None, None);
    }

    /// Zabal on the disk (plan 6.11): the name is chosen here from the mirror, the worker checks
    /// it again.
    pub(crate) fn local_pack(&mut self, panel: PanelId, items: Vec<NodeId>, s: PackSettings) {
        let out = match s.output {
            PackOutput::Here => self.target_dir(panel),
            PackOutput::OtherPanel => self.target_dir(panel.other()),
        };
        let (Some(out), Some(base)) = (out, self.target_dir(panel)) else { return };
        let name = crate::ops::archive_name(self, panel, &items, &s);
        let (Some(out_path), Some(base_path)) = (self.fs.path_of(out), self.fs.path_of(base)) else { return };
        let paths: Vec<PathBuf> = items.iter().filter(|n| self.fs.alive(**n)).filter_map(|n| self.fs.path_of(*n)).collect();
        let mut refresh = self.parents(&items);
        refresh.push(out_path.clone());
        let kind = JobKind::Pack {
            items: paths,
            base: base_path,
            out: out_path.join(&name),
            format: s.format,
            compression: s.compression,
            trash_originals: s.trash_originals,
            offset: self.clock.offset,
        };
        self.submit(kind, Msg::new("notice.packed").a("name", name), refresh, None, None);
    }

    pub(crate) fn local_unpack(&mut self, panel: PanelId, archives: Vec<NodeId>, s: UnpackSettings) {
        let out = match s.into {
            UnpackInto::OwnFolderOtherPanel => self.target_dir(panel.other()),
            _ => self.target_dir(panel),
        };
        let Some(out_path) = out.and_then(|o| self.fs.path_of(o)) else { return };
        let paths: Vec<PathBuf> = archives.iter().filter_map(|n| self.fs.path_of(*n)).collect();
        let label = if paths.len() == 1 {
            Msg::new("notice.unpacked_one").a("name", self.fs.node(archives[0]).name.clone())
        } else {
            Msg::new("notice.unpacked").m("things", Msg::new("count.archives").n(paths.len() as u64))
        };
        let mut refresh = self.parents(&archives);
        refresh.push(out_path.clone());
        let kind = JobKind::Unpack {
            archives: paths,
            out_dir: out_path,
            into: s.into,
            policy: s.on_conflict,
            trash_archive: s.trash_archive,
            offset: self.clock.offset,
            password: None,
        };
        self.submit(kind, label, refresh, None, None);
    }

    /// Marks what a job created once its folder is read again (plan 6.11, 6.12).
    fn mark_created(&mut self, dir_path: &Path) {
        let (here, rest): (Vec<PathBuf>, Vec<PathBuf>) =
            std::mem::take(&mut self.pending_marks).into_iter().partition(|p| p.parent() == Some(dir_path));
        self.pending_marks = rest;
        if here.is_empty() {
            return;
        }
        let Some(dir) = self.fs.intern_path(dir_path) else { return };
        let nodes: Vec<NodeId> =
            here.iter().filter_map(|p| p.file_name()).filter_map(|n| self.fs.child_by_name(dir, &n.to_string_lossy())).collect();
        self.mark_only_in(dir, &nodes);
    }

    pub(crate) fn local_undo(&mut self, i: usize) {
        let steps: Vec<DiskUndo> =
            self.journal[i].steps.iter().filter_map(|s| if let Undo::Disk(d) = s { Some(d.clone()) } else { None }).collect();
        let refresh: Vec<PathBuf> = steps.iter().flat_map(|s| s.dirs()).collect();
        let label = Msg::new("notice.undone").m("what", self.journal[i].label.clone());
        self.submit(JobKind::Undo { entry: i, steps }, label, refresh, Some(i), None);
    }

    pub(crate) fn on_job_done(&mut self, o: JobOutcome) {
        let Some(meta) = self.jobs.remove(&o.id) else { return };
        if self.running.as_ref().is_some_and(|r| r.id == o.id) {
            self.running = None;
        }
        for p in &meta.refresh {
            if let Some(n) = self.fs.intern_path(p) {
                self.fs.replace_listing_later(n);
                self.requested.remove(&n);
            }
            self.tree_listed.clear();
        }
        self.last_errors = o.errors.clone();
        // An encrypted archive: ask for its password instead of listing it as failed.
        if let Some(JobKind::Unpack { archives, out_dir, into, policy, trash_archive, offset, .. }) = &meta.retry
            && let Some(e) = o.errors.iter().find(|e| e.msg.key == "hint.encrypted" || e.msg.key == "hint.wrong_password")
            && let Some(a) = archives.iter().find(|a| a.to_string_lossy() == e.path)
        {
            let wrong = e.msg.key == "hint.wrong_password";
            let path = e.path.clone();
            self.last_errors.retain(|x| x.path != path);
            self.pending_password = Some(JobKind::Unpack {
                archives: vec![a.clone()],
                out_dir: out_dir.clone(),
                into: *into,
                policy: *policy,
                trash_archive: *trash_archive,
                offset: *offset,
                password: None,
            });
            self.sheet = Some(Sheet::Password { name: a.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), wrong });
        }
        self.pending_marks.extend(o.created.iter().cloned());
        if let Some(refused) = o.refused {
            self.notice = Some(refused);
            self.pending_edit = None;
            return;
        }
        let mut label = meta.label.clone();
        if o.conflicts > 0 {
            label = Msg::new("notice.with").m("base", label).m("extra", Msg::new("notice.conflicts").n(o.conflicts));
        }
        if o.renamed > 0 {
            label = Msg::new("notice.with").m("base", label).m("extra", Msg::new("notice.names_changed").n(o.renamed));
        }
        if !o.errors.is_empty() {
            label = Msg::new("notice.with").m("base", label).m("extra", Msg::new("notice.failed").n(o.errors.len() as u64));
        }
        if o.cancelled {
            label = Msg::new("notice.with").m("base", label).m("extra", Msg::new("notice.cancelled"));
        }
        match meta.undo_of {
            Some(i) => {
                if let Some(j) = self.journal.get_mut(i) {
                    j.undone = true;
                }
                self.notice = Some(label);
            }
            None => {
                let steps: Vec<Undo> = o.undo.into_iter().map(Undo::Disk).collect();
                // Naming a just created folder is part of creating it: one Undo removes it.
                let fold = match (self.journal.last(), steps.first()) {
                    (Some(j), Some(Undo::Disk(DiskUndo::RenameBack { now, back })))
                        if meta.label.key == "notice.renamed" && j.steps == vec![Undo::Disk(DiskUndo::RemoveCreated(back.clone()))] =>
                    {
                        Some(now.clone())
                    }
                    _ => None,
                };
                match fold {
                    Some(now) => {
                        if let Some(j) = self.journal.last_mut() {
                            j.steps = vec![Undo::Disk(DiskUndo::RemoveCreated(now))];
                        }
                        self.notice = Some(label);
                    }
                    None => self.push_journal(label, steps),
                }
            }
        }
        if let Some(b) = meta.from_basket
            && o.errors.is_empty()
            && !o.cancelled
            && let Some((p, i)) = self.basket_tab_in_panel(b)
        {
            self.apply(crate::grammar::Intent::CloseTab { panel: p, index: i });
        }
    }

    /// Disks and system-mounted shares come and go (plan 10.2, 10.3).
    pub(crate) fn set_disks(&mut self, mut disks: Vec<crate::fs::Drive>) {
        disks.extend(self.extra_shares.iter().cloned());
        let mut seen = std::collections::HashSet::new();
        disks.retain(|d| seen.insert(d.path.clone()));
        let mounted = |r: &crate::fs::Root| matches!(r.kind, RootKind::Disk | RootKind::Share) && r.path.is_some();
        let have: Vec<String> = self.fs.roots.iter().filter(|r| mounted(r)).filter_map(|r| r.path.clone()).collect();
        let want: Vec<String> = disks.iter().map(|d| d.path.to_string_lossy().into_owned()).collect();
        self.fs.roots.retain(|r| !mounted(r) || r.path.as_ref().is_some_and(|p| want.contains(p)));
        for d in disks {
            if !have.contains(&d.path.to_string_lossy().into_owned()) {
                self.fs.add_disk_root(&d.name, if d.network { RootKind::Share } else { RootKind::Disk }, &d.path);
            }
        }
    }

    /// Roots of shares on a real disk: their trash is `.commander-kos` (plan 6.13, 10.3).
    pub fn share_roots(&self) -> Vec<PathBuf> {
        self.fs.roots.iter().filter(|r| r.kind == RootKind::Share).filter_map(|r| r.path.as_ref().map(PathBuf::from)).collect()
    }

    /// Node ids that persistence must translate to paths on a real disk.
    pub fn referenced_nodes(&self) -> std::collections::BTreeSet<NodeId> {
        let mut s = std::collections::BTreeSet::new();
        s.extend(self.favourites.iter().copied());
        for b in self.baskets.values() {
            s.extend(b.items.iter().copied());
            s.extend(b.unmarked.iter().copied());
        }
        for p in &self.panels {
            for t in &p.tabs {
                if let TabKind::Folder { place, history } = &t.kind {
                    for pl in std::iter::once(place).chain(history.iter()) {
                        s.insert(pl.root);
                        s.insert(pl.dir);
                        s.extend(pl.sel.manual.keys().copied());
                    }
                }
            }
        }
        s
    }

    /// Replaces node ids after a restart over a real disk; ids that do not map are dropped.
    pub fn remap_nodes(&mut self, map: &std::collections::HashMap<NodeId, NodeId>) {
        let f = |n: &NodeId| map.get(n).copied();
        self.favourites = self.favourites.iter().filter_map(f).collect();
        for b in self.baskets.values_mut() {
            b.items = b.items.iter().filter_map(f).collect();
            b.unmarked = b.unmarked.iter().filter_map(f).collect();
        }
        let home = self.home;
        for p in self.panels.iter_mut() {
            p.tabs.retain_mut(|t| match &mut t.kind {
                TabKind::Folder { place, history } => {
                    let fix = |pl: &mut Place| -> bool {
                        match (f(&pl.root), f(&pl.dir)) {
                            (Some(r), Some(d)) => {
                                pl.root = r;
                                pl.dir = d;
                                pl.sel.manual = pl.sel.manual.iter().filter_map(|(k, v)| f(k).map(|k| (k, *v))).collect();
                                true
                            }
                            _ => false,
                        }
                    };
                    history.retain_mut(|pl| fix(pl));
                    if !fix(place) {
                        *place = Place { root: home, dir: home, flat: false, sel: Selection::default() };
                    }
                    true
                }
                TabKind::Basket { .. } => true,
            });
            if p.tabs.is_empty() {
                // filled below
            }
            p.active = p.active.min(p.tabs.len().saturating_sub(1));
        }
        for pid in [PanelId::Left, PanelId::Right] {
            if self.panel(pid).tabs.is_empty() {
                let t = self.folder_tab(home, home);
                self.panel_mut(pid).tabs.push(t);
            }
        }
        self.ensure_listed();
    }
}
