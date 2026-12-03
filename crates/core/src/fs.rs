//! In-memory file tree (`MemPlace` of plan 10.1). Practice data, tests and the web demo run on it.
//! F1 keeps it synchronous; the async `Place` trait arrives with `LocalPlace` in F2
//! (docs/decisions/F1-memfs.md).

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

pub type NodeId = u32;

/// Contents of an archive in the practice tree (plan 12.8: Pack stores the subtree, Unpack rebuilds it).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Spec {
    Dir { name: String, mtime: i64, children: Vec<Spec> },
    File { name: String, size: u64, mtime: i64, archive: Option<Vec<Spec>> },
}

impl Spec {
    pub fn name(&self) -> &str {
        match self {
            Spec::Dir { name, .. } | Spec::File { name, .. } => name,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum NodeKind {
    Dir { children: Vec<NodeId> },
    File { size: u64, archive: Option<Vec<Spec>> },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub name: String,
    pub parent: Option<NodeId>,
    pub kind: NodeKind,
    pub mtime: i64,
    pub mode: u32,
    pub owner: String,
    pub group: String,
    /// A symbolic link on a real disk (never followed, plan 6.7, 9.3).
    #[serde(default)]
    pub link: bool,
    /// Hidden or system attribute on a real disk (plan 10.2).
    #[serde(default)]
    pub attr_hidden: bool,
}

impl Node {
    pub fn is_dir(&self) -> bool {
        matches!(self.kind, NodeKind::Dir { .. })
    }
    pub fn size(&self) -> u64 {
        match &self.kind {
            NodeKind::File { size, .. } => *size,
            NodeKind::Dir { .. } => 0,
        }
    }
    pub fn hidden(&self) -> bool {
        self.attr_hidden || self.name.starts_with('.') || self.name == "desktop.ini" || self.name == "Thumbs.db"
    }
    pub fn ext(&self) -> Option<String> {
        if self.is_dir() {
            return None;
        }
        let n = self.name.as_str();
        let dot = n.rfind('.')?;
        if dot == 0 {
            return None;
        }
        Some(n[dot + 1..].to_lowercase())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RootKind {
    Home,
    Disk,
    Share,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Root {
    pub node: NodeId,
    pub kind: RootKind,
    /// Real path of a root on disk; None for practice files.
    #[serde(default)]
    pub path: Option<String>,
}

/// A mounted disk, or a share the system mounted (plan 10.3: shares go under Síť).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Drive {
    pub name: String,
    pub path: PathBuf,
    pub network: bool,
}

/// One entry of a real folder listing (plan 10.1 `Entry`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EntryInfo {
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    pub mtime: i64,
    pub mode: u32,
    pub link: bool,
    pub hidden: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrashToken {
    pub node: NodeId,
    pub parent: NodeId,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FsError {
    NotFound,
    NotADir,
    Exists,
    ReadOnly,
}

/// The whole practice world: several roots (home, disks, shares) and a trash.
/// `index` maps (folder, name) to the child, so lookups stay O(log n) with 100 000 rows (F0 S4).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(from = "MemFsRaw", into = "MemFsRaw")]
pub struct MemFs {
    nodes: BTreeMap<NodeId, Node>,
    next: NodeId,
    pub roots: Vec<Root>,
    pub trash: NodeId,
    index: HashMap<(NodeId, String), NodeId>,
    version: u64,
    /// Folders of a real disk whose contents were not read yet.
    unlisted: HashSet<NodeId>,
    /// Writing is allowed only inside this folder (plan 13, sandbox).
    pub sandbox: Option<NodeId>,
}

impl PartialEq for MemFs {
    fn eq(&self, o: &Self) -> bool {
        self.nodes == o.nodes && self.next == o.next && self.roots == o.roots && self.trash == o.trash
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct MemFsRaw {
    nodes: BTreeMap<NodeId, Node>,
    next: NodeId,
    roots: Vec<Root>,
    trash: NodeId,
    #[serde(default)]
    sandbox: Option<NodeId>,
}

impl From<MemFsRaw> for MemFs {
    fn from(r: MemFsRaw) -> MemFs {
        let index = r.nodes.iter().filter_map(|(id, n)| n.parent.map(|p| ((p, n.name.clone()), *id))).collect();
        MemFs {
            nodes: r.nodes,
            next: r.next,
            roots: r.roots,
            trash: r.trash,
            index,
            version: 0,
            unlisted: HashSet::new(),
            sandbox: r.sandbox,
        }
    }
}

impl From<MemFs> for MemFsRaw {
    fn from(m: MemFs) -> MemFsRaw {
        MemFsRaw { nodes: m.nodes, next: m.next, roots: m.roots, trash: m.trash, sandbox: m.sandbox }
    }
}

impl Default for MemFs {
    fn default() -> Self {
        Self::new()
    }
}

impl MemFs {
    pub fn new() -> Self {
        let mut fs = MemFs {
            nodes: BTreeMap::new(),
            next: 1,
            roots: vec![],
            trash: 0,
            index: HashMap::new(),
            version: 0,
            unlisted: HashSet::new(),
            sandbox: None,
        };
        fs.trash = fs.alloc(Node {
            name: ".trash".into(),
            parent: None,
            kind: NodeKind::Dir { children: vec![] },
            mtime: 0,
            mode: 0o700,
            owner: "ja".into(),
            group: "ja".into(),
            link: false,
            attr_hidden: false,
        });
        fs
    }

    fn alloc(&mut self, node: Node) -> NodeId {
        let id = self.next;
        self.next += 1;
        self.nodes.insert(id, node);
        id
    }

    pub fn add_root(&mut self, name: &str, kind: RootKind, mtime: i64) -> NodeId {
        let id = self.alloc(Node {
            name: name.into(),
            parent: None,
            kind: NodeKind::Dir { children: vec![] },
            mtime,
            mode: 0o755,
            owner: "ja".into(),
            group: "ja".into(),
            link: false,
            attr_hidden: false,
        });
        self.roots.push(Root { node: id, kind, path: None });
        id
    }

    pub fn get(&self, id: NodeId) -> Option<&Node> {
        self.nodes.get(&id)
    }

    pub fn node(&self, id: NodeId) -> &Node {
        &self.nodes[&id]
    }

    /// Changes whenever the tree changes (row cache key).
    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn node_mut(&mut self, id: NodeId) -> &mut Node {
        self.version += 1;
        self.nodes.get_mut(&id).expect("node")
    }

    pub fn exists(&self, id: NodeId) -> bool {
        self.nodes.contains_key(&id)
    }

    /// Exists and is reachable from a root (not in the trash, not detached).
    pub fn alive(&self, id: NodeId) -> bool {
        let mut cur = id;
        loop {
            let Some(n) = self.nodes.get(&cur) else { return false };
            match n.parent {
                None => return self.roots.iter().any(|r| r.node == cur),
                Some(p) if p == self.trash => return false,
                Some(p) => cur = p,
            }
        }
    }

    pub fn children(&self, dir: NodeId) -> &[NodeId] {
        match self.nodes.get(&dir).map(|n| &n.kind) {
            Some(NodeKind::Dir { children }) => children,
            _ => &[],
        }
    }

    pub fn child_by_name(&self, dir: NodeId, name: &str) -> Option<NodeId> {
        self.index.get(&(dir, name.to_string())).copied()
    }

    pub fn root_of(&self, id: NodeId) -> Option<NodeId> {
        let mut cur = id;
        loop {
            let n = self.nodes.get(&cur)?;
            match n.parent {
                None => return Some(cur),
                Some(p) => cur = p,
            }
        }
    }

    pub fn root_kind(&self, id: NodeId) -> Option<RootKind> {
        let r = self.root_of(id)?;
        self.roots.iter().find(|x| x.node == r).map(|x| x.kind)
    }

    /// `anc` is `id` or one of its ancestors.
    pub fn is_ancestor_or_self(&self, anc: NodeId, id: NodeId) -> bool {
        let mut cur = Some(id);
        while let Some(c) = cur {
            if c == anc {
                return true;
            }
            cur = self.nodes.get(&c).and_then(|n| n.parent);
        }
        false
    }

    /// Names from `from` (inclusive) down to `to` (inclusive). Empty when `to` is not under `from`.
    pub fn names_between(&self, from: NodeId, to: NodeId) -> Vec<String> {
        let mut out = vec![];
        let mut cur = Some(to);
        while let Some(c) = cur {
            out.push(self.node(c).name.clone());
            if c == from {
                out.reverse();
                return out;
            }
            cur = self.node(c).parent;
        }
        vec![]
    }

    pub fn writable(&self, dir: NodeId) -> bool {
        self.nodes.get(&dir).is_some_and(|n| n.is_dir() && n.mode & 0o200 != 0) && self.in_sandbox(dir)
    }

    /// Inside the sandbox folder, or no sandbox at all.
    pub fn in_sandbox(&self, id: NodeId) -> bool {
        self.sandbox.is_none_or(|sb| self.is_ancestor_or_self(sb, id))
    }

    // ------------------------------------------------------------ real disk mirror

    /// Adds a root backed by a real folder; its contents are read on demand.
    pub fn add_disk_root(&mut self, name: &str, kind: RootKind, path: &Path) -> NodeId {
        let id = self.add_root(name, kind, 0);
        if let Some(r) = self.roots.iter_mut().find(|r| r.node == id) {
            r.path = Some(path.to_string_lossy().into_owned());
        }
        self.unlisted.insert(id);
        id
    }

    pub fn is_local(&self) -> bool {
        self.roots.iter().any(|r| r.path.is_some())
    }

    /// The folder will be read again next time it is needed.
    pub fn replace_listing_later(&mut self, dir: NodeId) {
        if self.is_local() && self.get(dir).is_some_and(|n| n.is_dir()) {
            self.unlisted.insert(dir);
        }
    }

    pub fn needs_listing(&self, dir: NodeId) -> bool {
        self.unlisted.contains(&dir)
    }

    /// Real path of a node, from its root's path and the names below it.
    pub fn path_of(&self, id: NodeId) -> Option<PathBuf> {
        let root = self.root_of(id)?;
        let base = self.roots.iter().find(|r| r.node == root)?.path.clone()?;
        let mut p = PathBuf::from(base);
        for n in self.names_between(root, id).into_iter().skip(1) {
            p.push(n);
        }
        Some(p)
    }

    /// Finds or creates the node for a real path under one of the roots (deepest root wins).
    /// New folders on the way are created unlisted.
    pub fn intern_path(&mut self, path: &Path) -> Option<NodeId> {
        let (root, base) = self
            .roots
            .iter()
            .filter_map(|r| r.path.as_ref().map(|p| (r.node, PathBuf::from(p))))
            .filter(|(_, p)| path.starts_with(p))
            .max_by_key(|(_, p)| p.components().count())?;
        let rest = path.strip_prefix(&base).ok()?;
        let mut cur = root;
        for c in rest.components() {
            let name = c.as_os_str().to_string_lossy().into_owned();
            cur = match self.child_by_name(cur, &name) {
                Some(n) => n,
                None => {
                    let id = self.alloc(Node {
                        name: name.clone(),
                        parent: None,
                        kind: NodeKind::Dir { children: vec![] },
                        mtime: 0,
                        mode: 0o755,
                        owner: String::new(),
                        group: String::new(),
                        link: false,
                        attr_hidden: false,
                    });
                    self.attach(id, cur);
                    self.unlisted.insert(id);
                    id
                }
            };
        }
        Some(cur)
    }

    /// Replaces the contents of `dir` with a fresh listing. Entries keep their node ids by name,
    /// so marks and baskets survive a refresh (plan 10.2: folders refresh by themselves).
    pub fn replace_listing(&mut self, dir: NodeId, entries: Vec<EntryInfo>) {
        if !self.exists(dir) {
            return;
        }
        self.unlisted.remove(&dir);
        let names: HashSet<String> = entries.iter().map(|e| e.name.clone()).collect();
        let gone: Vec<NodeId> = self.children(dir).iter().copied().filter(|c| !names.contains(&self.node(*c).name)).collect();
        for g in gone {
            self.remove(g);
        }
        for e in entries {
            match self.child_by_name(dir, &e.name) {
                Some(id) if self.node(id).is_dir() == e.is_dir => {
                    let n = self.node_mut(id);
                    n.mtime = e.mtime;
                    n.mode = e.mode;
                    n.link = e.link;
                    n.attr_hidden = e.hidden;
                    if let NodeKind::File { size, .. } = &mut n.kind {
                        *size = e.size;
                    }
                }
                other => {
                    if let Some(id) = other {
                        self.remove(id);
                    }
                    let kind = if e.is_dir { NodeKind::Dir { children: vec![] } } else { NodeKind::File { size: e.size, archive: None } };
                    let id = self.alloc(Node {
                        name: e.name.clone(),
                        parent: None,
                        kind,
                        mtime: e.mtime,
                        mode: e.mode,
                        owner: String::new(),
                        group: String::new(),
                        link: e.link,
                        attr_hidden: e.hidden,
                    });
                    self.attach(id, dir);
                    if e.is_dir {
                        self.unlisted.insert(id);
                    }
                }
            }
        }
        self.version += 1;
    }

    pub fn total_size(&self, id: NodeId) -> u64 {
        match &self.node(id).kind {
            NodeKind::File { size, .. } => *size,
            NodeKind::Dir { children } => children.iter().map(|c| self.total_size(*c)).sum(),
        }
    }

    pub fn count_files(&self, id: NodeId) -> u64 {
        match &self.node(id).kind {
            NodeKind::File { .. } => 1,
            NodeKind::Dir { children } => children.iter().map(|c| self.count_files(*c)).sum(),
        }
    }

    /// All non-hidden files below `dir` (Naplocho, plan 6.7), depth first, skipping hidden folders.
    pub fn walk_files(&self, dir: NodeId, out: &mut Vec<NodeId>, cap: usize) {
        for &c in self.children(dir) {
            if out.len() >= cap {
                return;
            }
            let n = self.node(c);
            if n.hidden() {
                continue;
            }
            if n.is_dir() {
                self.walk_files(c, out, cap);
            } else {
                out.push(c);
            }
        }
    }

    fn attach(&mut self, id: NodeId, parent: NodeId) {
        self.version += 1;
        self.node_mut(id).parent = Some(parent);
        let name = self.node(id).name.clone();
        self.index.insert((parent, name), id);
        if let NodeKind::Dir { children } = &mut self.node_mut(parent).kind {
            children.push(id);
        }
    }

    fn detach(&mut self, id: NodeId) {
        self.version += 1;
        if let Some(p) = self.node(id).parent {
            let key = (p, self.node(id).name.clone());
            if self.index.get(&key) == Some(&id) {
                self.index.remove(&key);
            }
        }
        if let Some(p) = self.node(id).parent
            && let NodeKind::Dir { children } = &mut self.node_mut(p).kind
        {
            children.retain(|c| *c != id);
        }
        self.node_mut(id).parent = None;
    }

    pub fn create_dir(&mut self, parent: NodeId, name: &str, mtime: i64) -> Result<NodeId, FsError> {
        self.check_parent(parent, name)?;
        let id = self.alloc(Node {
            name: name.into(),
            parent: None,
            kind: NodeKind::Dir { children: vec![] },
            mtime,
            mode: 0o755,
            owner: "ja".into(),
            group: "ja".into(),
            link: false,
            attr_hidden: false,
        });
        self.attach(id, parent);
        Ok(id)
    }

    pub fn create_file(
        &mut self,
        parent: NodeId,
        name: &str,
        size: u64,
        mtime: i64,
        archive: Option<Vec<Spec>>,
    ) -> Result<NodeId, FsError> {
        self.check_parent(parent, name)?;
        let id = self.alloc(Node {
            name: name.into(),
            parent: None,
            kind: NodeKind::File { size, archive },
            mtime,
            mode: 0o644,
            owner: "ja".into(),
            group: "ja".into(),
            link: false,
            attr_hidden: false,
        });
        self.attach(id, parent);
        Ok(id)
    }

    fn check_parent(&self, parent: NodeId, name: &str) -> Result<(), FsError> {
        let p = self.get(parent).ok_or(FsError::NotFound)?;
        if !p.is_dir() {
            return Err(FsError::NotADir);
        }
        if self.child_by_name(parent, name).is_some() {
            return Err(FsError::Exists);
        }
        Ok(())
    }

    /// Builds a subtree from a spec under `parent` with exactly `name` at the top.
    pub fn build(&mut self, parent: NodeId, spec: &Spec, name: &str) -> Result<NodeId, FsError> {
        match spec {
            Spec::Dir { mtime, children, .. } => {
                let id = self.create_dir(parent, name, *mtime)?;
                for c in children {
                    self.build(id, c, c.name())?;
                }
                Ok(id)
            }
            Spec::File { size, mtime, archive, .. } => self.create_file(parent, name, *size, *mtime, archive.clone()),
        }
    }

    pub fn spec_of(&self, id: NodeId) -> Spec {
        let n = self.node(id);
        match &n.kind {
            NodeKind::Dir { children } => {
                Spec::Dir { name: n.name.clone(), mtime: n.mtime, children: children.iter().map(|c| self.spec_of(*c)).collect() }
            }
            NodeKind::File { size, archive } => Spec::File { name: n.name.clone(), size: *size, mtime: n.mtime, archive: archive.clone() },
        }
    }

    /// Deep copy of `src` into `parent` under `name`, keeping times and modes.
    pub fn copy_tree(&mut self, src: NodeId, parent: NodeId, name: &str) -> Result<NodeId, FsError> {
        let spec = self.spec_of(src);
        let id = self.build(parent, &spec, name)?;
        self.copy_modes(src, id);
        Ok(id)
    }

    fn copy_modes(&mut self, src: NodeId, dst: NodeId) {
        let (mode, owner, group) = {
            let n = self.node(src);
            (n.mode, n.owner.clone(), n.group.clone())
        };
        let d = self.node_mut(dst);
        d.mode = mode;
        d.owner = owner;
        d.group = group;
        let pairs: Vec<(NodeId, NodeId)> = self.children(src).iter().copied().zip(self.children(dst).iter().copied()).collect();
        for (a, b) in pairs {
            self.copy_modes(a, b);
        }
    }

    pub fn move_to(&mut self, id: NodeId, parent: NodeId, name: &str) -> Result<(), FsError> {
        if self.child_by_name(parent, name).is_some_and(|c| c != id) {
            return Err(FsError::Exists);
        }
        self.detach(id);
        self.node_mut(id).name = name.into();
        self.attach(id, parent);
        Ok(())
    }

    pub fn rename(&mut self, id: NodeId, name: &str) -> Result<(), FsError> {
        let parent = self.node(id).parent.ok_or(FsError::NotFound)?;
        self.move_to(id, parent, name)
    }

    pub fn trash(&mut self, id: NodeId) -> TrashToken {
        let parent = self.node(id).parent.expect("trash: no parent");
        let name = self.node(id).name.clone();
        self.detach(id);
        let t = self.trash;
        self.attach(id, t);
        TrashToken { node: id, parent, name }
    }

    pub fn restore(&mut self, tok: &TrashToken) -> Result<(), FsError> {
        if !self.exists(tok.node) || !self.exists(tok.parent) {
            return Err(FsError::NotFound);
        }
        self.move_to(tok.node, tok.parent, &tok.name)
    }

    /// Permanently removes a subtree (only used to undo what the app itself created).
    pub fn remove(&mut self, id: NodeId) {
        if !self.exists(id) {
            return;
        }
        self.detach(id);
        let kids: Vec<NodeId> = self.children(id).to_vec();
        for k in kids {
            self.remove_rec(k);
        }
        self.nodes.remove(&id);
    }

    fn remove_rec(&mut self, id: NodeId) {
        self.version += 1;
        let kids: Vec<NodeId> = self.children(id).to_vec();
        for k in kids {
            self.remove_rec(k);
        }
        if let Some(n) = self.nodes.remove(&id)
            && let Some(p) = n.parent
        {
            self.index.remove(&(p, n.name));
        }
    }

    /// "name (2).ext" style free name in `dir` (plan 9.2).
    pub fn unique_name(&self, dir: NodeId, name: &str, is_dir: bool) -> String {
        if self.child_by_name(dir, name).is_none() {
            return name.to_string();
        }
        let (stem, ext) = split_ext(name, is_dir);
        for i in 2.. {
            let cand = format!("{stem} ({i}){ext}");
            if self.child_by_name(dir, &cand).is_none() {
                return cand;
            }
        }
        unreachable!()
    }

    /// Fingerprint of the visible tree (names, kinds, sizes, times, modes); used by undo tests.
    pub fn fingerprint(&self) -> Vec<String> {
        let mut out = vec![];
        for r in &self.roots {
            self.fp(r.node, String::new(), &mut out);
        }
        out.sort();
        out
    }

    fn fp(&self, id: NodeId, prefix: String, out: &mut Vec<String>) {
        let n = self.node(id);
        let path = format!("{prefix}/{}", n.name);
        out.push(format!("{path}|{}|{}|{}|{:o}", n.is_dir(), n.size(), n.mtime, n.mode));
        for c in self.children(id) {
            self.fp(*c, path.clone(), out);
        }
    }
}

/// Splits "a.tar.gz" into ("a", ".tar.gz"); folders have no extension.
pub fn split_ext(name: &str, is_dir: bool) -> (String, String) {
    if is_dir {
        return (name.to_string(), String::new());
    }
    let lower = name.to_lowercase();
    for multi in [".tar.gz", ".tar.bz2", ".tar.xz"] {
        if lower.ends_with(multi) && name.len() > multi.len() {
            let cut = name.len() - multi.len();
            return (name[..cut].to_string(), name[cut..].to_string());
        }
    }
    match name.rfind('.') {
        Some(i) if i > 0 => (name[..i].to_string(), name[i..].to_string()),
        _ => (name.to_string(), String::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unique_names() {
        let mut fs = MemFs::new();
        let r = fs.add_root("r", RootKind::Home, 0);
        fs.create_file(r, "a.jpg", 1, 0, None).unwrap();
        assert_eq!(fs.unique_name(r, "a.jpg", false), "a (2).jpg");
        fs.create_file(r, "a (2).jpg", 1, 0, None).unwrap();
        assert_eq!(fs.unique_name(r, "a.jpg", false), "a (3).jpg");
        assert_eq!(fs.unique_name(r, "b.jpg", false), "b.jpg");
        assert_eq!(split_ext("x.tar.gz", false), ("x".into(), ".tar.gz".into()));
    }

    #[test]
    fn trash_and_restore() {
        let mut fs = MemFs::new();
        let r = fs.add_root("r", RootKind::Home, 0);
        let f = fs.create_file(r, "a", 1, 0, None).unwrap();
        let before = fs.fingerprint();
        let t = fs.trash(f);
        assert!(!fs.alive(f));
        fs.restore(&t).unwrap();
        assert_eq!(before, fs.fingerprint());
    }
}
