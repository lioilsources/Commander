//! F3 in the model: Srovnat with its preview (plan 6.15), Práva and Vlastník (plan 6.16).
//! The practice tree does the work at once; a real disk gets jobs for the worker.

use crate::fs::{MemFs, NodeId};
use crate::job::{Action, JobKind};
use crate::model::*;
use crate::settings::{OwnerSettings, PermSettings, SyncSettings};
use crate::sync::{SyncEntry, SyncPlan, SyncStep};
use crate::text::Msg;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Folders Práva and Vlastník never touch (plan 6.16).
pub const SYSTEM_ROOTS: [&str; 8] = ["/", "/bin", "/etc", "/usr", "/var", "/System", "/Library", "/Applications"];

pub fn is_system_root(p: &Path) -> bool {
    SYSTEM_ROOTS.iter().any(|r| p == Path::new(r)) || p.parent().is_none()
}

/// Everything below `dir` of the practice tree as a sync listing.
pub fn mem_entries(fs: &MemFs, dir: NodeId) -> Vec<SyncEntry> {
    let mut out = vec![];
    let mut stack: Vec<(NodeId, String)> = fs.children(dir).iter().map(|c| (*c, fs.node(*c).name.clone())).collect();
    while let Some((n, rel)) = stack.pop() {
        let node = fs.node(n);
        out.push(SyncEntry { rel: rel.clone(), is_dir: node.is_dir(), size: node.size(), mtime: node.mtime });
        for c in fs.children(n) {
            stack.push((*c, format!("{rel}/{}", fs.node(*c).name)));
        }
    }
    out
}

fn node_at(fs: &MemFs, base: NodeId, rel: &str) -> Option<NodeId> {
    rel.split('/').try_fold(base, |cur, name| fs.child_by_name(cur, name))
}

fn split_rel(rel: &str) -> (&str, &str) {
    match rel.rfind('/') {
        Some(i) => (&rel[..i], &rel[i + 1..]),
        None => ("", rel),
    }
}

fn parent_created(rel: &str, made: &HashSet<String>) -> bool {
    let (parent, _) = split_rel(rel);
    !parent.is_empty() && made.contains(parent)
}

impl Model {
    fn sync_names(&self, items: &[NodeId]) -> Vec<String> {
        items.iter().filter(|n| self.fs.alive(**n)).map(|n| self.fs.node(*n).name.clone()).collect()
    }

    /// The drop of Srovnat: compute the preview first, never run at once.
    pub(crate) fn sync_ask(&mut self, src_dir: NodeId, items: Vec<NodeId>, dst: NodeId, settings: SyncSettings) {
        let names = self.sync_names(&items);
        if self.fs.is_local() {
            let (Some(src), Some(dpath)) = (self.fs.path_of(src_dir), self.fs.path_of(dst)) else { return };
            self.pending_sync = Some(SyncAsk { src_dir, dst, settings: settings.clone() });
            self.notice = Some(Msg::new("notice.sync_computing"));
            self.actions.push(Action::PlanSync { src, dst: dpath, items: names, settings });
            return;
        }
        let plan = crate::sync::plan(&mem_entries(&self.fs, src_dir), &mem_entries(&self.fs, dst), &names, &settings);
        self.show_sync_plan(src_dir, dst, settings, plan);
    }

    pub(crate) fn sync_planned(&mut self, r: Result<SyncPlan, Msg>) {
        let Some(ask) = self.pending_sync.take() else { return };
        match r {
            Ok(plan) => self.show_sync_plan(ask.src_dir, ask.dst, ask.settings, plan),
            Err(m) => self.notice = Some(m),
        }
    }

    fn show_sync_plan(&mut self, src_dir: NodeId, dst: NodeId, settings: SyncSettings, plan: SyncPlan) {
        if plan.is_empty() {
            let same = Msg::new("notice.sync_same");
            self.notice = Some(if plan.clashes.is_empty() {
                same
            } else {
                Msg::new("notice.with").m("base", same).m("extra", Msg::new("notice.sync_clashes").n(plan.clashes.len() as u64))
            });
            return;
        }
        self.sheet = Some(Sheet::SyncPreview { src_dir, dst, settings, plan, second: false });
    }

    pub(crate) fn sync_run(&mut self, src_dir: NodeId, dst: NodeId, plan: SyncPlan) {
        let label = Msg::new("notice.synced").a("dst", self.fs.node(dst).name.clone());
        if self.fs.is_local() {
            let (Some(src), Some(dpath)) = (self.fs.path_of(src_dir), self.fs.path_of(dst)) else { return };
            // Every folder below the target may change; they are read again when shown.
            let mut refresh = vec![dpath.clone()];
            for st in &plan.steps {
                let rel = match st {
                    SyncStep::MakeDir { rel }
                    | SyncStep::Copy { rel, .. }
                    | SyncStep::Update { rel, .. }
                    | SyncStep::Delete { rel, .. } => rel,
                };
                let (parent, _) = split_rel(rel);
                if !parent.is_empty() {
                    refresh.push(dpath.join(parent));
                }
            }
            self.submit_disk_job(JobKind::Sync { src, dst: dpath, plan }, label, refresh);
            return;
        }
        let mut steps = vec![];
        let mut made: HashSet<String> = HashSet::new();
        let now = self.clock.now;
        for st in &plan.steps {
            match st {
                SyncStep::MakeDir { rel } => {
                    let (parent, name) = split_rel(rel);
                    let Some(p) = (if parent.is_empty() { Some(dst) } else { node_at(&self.fs, dst, parent) }) else { continue };
                    let mtime = node_at(&self.fs, src_dir, rel).map(|n| self.fs.node(n).mtime).unwrap_or(now);
                    if let Ok(id) = self.fs.create_dir(p, name, mtime) {
                        if !parent_created(rel, &made) {
                            steps.push(Undo::RemoveCreated(id));
                        }
                        made.insert(rel.clone());
                    }
                }
                SyncStep::Copy { rel, .. } | SyncStep::Update { rel, .. } => {
                    let (parent, name) = split_rel(rel);
                    let Some(s) = node_at(&self.fs, src_dir, rel) else { continue };
                    let Some(p) = (if parent.is_empty() { Some(dst) } else { node_at(&self.fs, dst, parent) }) else { continue };
                    if matches!(st, SyncStep::Update { .. })
                        && let Some(old) = self.fs.child_by_name(p, name)
                    {
                        steps.push(Undo::RestoreTrash(self.fs.trash(old)));
                    }
                    if let Ok(id) = self.fs.copy_tree(s, p, name)
                        && !parent_created(rel, &made)
                    {
                        steps.push(Undo::RemoveCreated(id));
                    }
                }
                SyncStep::Delete { rel, .. } => {
                    if let Some(n) = node_at(&self.fs, dst, rel) {
                        steps.push(Undo::RestoreTrash(self.fs.trash(n)));
                    }
                }
            }
        }
        self.push_journal(label, steps);
    }

    pub(crate) fn local_perms(&mut self, items: Vec<NodeId>, s: PermSettings) {
        let paths: Vec<PathBuf> = items.iter().filter_map(|n| self.fs.path_of(*n)).collect();
        let refresh = paths.iter().filter_map(|p| p.parent().map(|x| x.to_path_buf())).collect();
        let label = Msg::new("notice.perms").m("things", Msg::new("count.items").n(paths.len() as u64));
        self.submit_disk_job(JobKind::Perms { items: paths, spec: s.spec, recursive: s.recursive }, label, refresh);
    }

    /// Vlastník: changing to one of the user's own groups works without an administrator; any
    /// other change needs one (plan 6.16; asking the system for it is left out, see F3-sync.md).
    pub(crate) fn owner(&mut self, items: Vec<NodeId>, s: OwnerSettings) {
        if s.group.as_ref().is_some_and(|g| !self.accounts.my_groups.contains(g)) {
            self.notice = Some(Msg::new("hint.owner_admin"));
            return;
        }
        if self.fs.is_local() {
            let paths: Vec<PathBuf> = items.iter().filter_map(|n| self.fs.path_of(*n)).collect();
            let refresh = paths.iter().filter_map(|p| p.parent().map(|x| x.to_path_buf())).collect();
            let label = Msg::new("notice.owner").m("things", Msg::new("count.items").n(paths.len() as u64));
            let kind = JobKind::Owner { items: paths, user: s.user, group: s.group, recursive: s.recursive };
            self.submit_disk_job(kind, label, refresh);
            return;
        }
        // The practice computer has no administrator: only the group can change.
        let mut todo = vec![];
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
        if s.user.as_ref().is_some_and(|u| todo.iter().any(|n| self.fs.node(*n).owner != *u)) {
            self.notice = Some(Msg::new("hint.owner_admin"));
            return;
        }
        let mut steps = vec![];
        for n in todo {
            let node = self.fs.node(n);
            let (owner, group) = (node.owner.clone(), node.group.clone());
            if let Some(g) = &s.group
                && *g != group
            {
                steps.push(Undo::OwnerBack { node: n, owner, group });
                self.fs.node_mut(n).group = g.clone();
            }
        }
        self.push_journal(Msg::new("notice.owner").m("things", Msg::new("count.items").n(items.len() as u64)), steps);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grammar::Intent;
    use crate::text::Lang;

    fn practice() -> Model {
        crate::practice_model(Lang::Cs)
    }

    #[test]
    fn practice_sync_previews_runs_and_undoes() {
        let mut m = practice();
        let src = m.fs.children(m.home).iter().copied().find(|n| m.fs.node(*n).is_dir() && !m.fs.children(*n).is_empty()).unwrap();
        let src_name = m.fs.node(src).name.clone();
        let dst = m.fs.create_dir(m.home, "Zaloha", 0).unwrap();
        m.apply(Intent::Sync { src_dir: src, items: vec![], dst, settings: SyncSettings::default() });
        let Some(Sheet::SyncPreview { plan, .. }) = m.sheet.clone() else { panic!("no preview, notice {:?}", m.notice) };
        assert!(plan.new_files > 0);
        m.apply(Intent::ConfirmSheet);
        assert!(m.sheet.is_none());
        // Hidden files stay behind with the default settings.
        let visible = |d| mem_entries(&m.fs, d).into_iter().filter(|e| !e.rel.split('/').any(|c| c.starts_with('.'))).count();
        assert_eq!(visible(src), mem_entries(&m.fs, dst).len(), "{src_name}");
        // A second run right after: everything is the same.
        m.apply(Intent::Sync { src_dir: src, items: vec![], dst, settings: SyncSettings::default() });
        assert!(m.sheet.is_none());
        assert_eq!(m.notice.as_ref().map(|n| n.key.as_str()), Some("notice.sync_same"));
        m.apply(Intent::Undo);
        assert!(m.fs.children(dst).is_empty());
    }

    #[test]
    fn mirror_asks_twice_and_trashes() {
        let mut m = practice();
        let src = m.fs.create_dir(m.home, "A", 0).unwrap();
        let dst = m.fs.create_dir(m.home, "B", 0).unwrap();
        for i in 0..30 {
            m.fs.create_file(dst, &format!("f{i}"), 1, 0, None).unwrap();
        }
        let mirror = SyncSettings { delete_extra: true, ..Default::default() };
        m.apply(Intent::Sync { src_dir: src, items: vec![], dst, settings: mirror });
        m.apply(Intent::ConfirmSheet);
        assert!(matches!(m.sheet, Some(Sheet::SyncPreview { second: true, .. })));
        assert_eq!(m.fs.children(dst).len(), 30);
        m.apply(Intent::ConfirmSheet);
        assert!(m.fs.children(dst).is_empty());
        m.apply(Intent::Undo);
        assert_eq!(m.fs.children(dst).len(), 30);
    }

    #[test]
    fn practice_owner_changes_group_only() {
        let mut m = practice();
        let f = m.fs.create_file(m.home, "x.txt", 1, 0, None).unwrap();
        let before = m.fs.node(f).group.clone();
        m.apply(Intent::Owner { items: vec![f], settings: OwnerSettings { group: Some("rodina".into()), ..Default::default() } });
        assert_eq!(m.fs.node(f).group, "rodina");
        m.apply(Intent::Undo);
        assert_eq!(m.fs.node(f).group, before);
        m.apply(Intent::Owner { items: vec![f], settings: OwnerSettings { user: Some("rodina".into()), ..Default::default() } });
        assert_eq!(m.notice.as_ref().map(|n| n.key.as_str()), Some("hint.owner_admin"));
    }

    #[test]
    fn system_roots() {
        assert!(is_system_root(Path::new("/")));
        assert!(is_system_root(Path::new("/etc")));
        assert!(!is_system_root(Path::new("/etc/hosts.d")));
    }
}
