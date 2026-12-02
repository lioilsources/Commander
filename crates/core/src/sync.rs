//! Srovnat (plan 6.15): a one-way plan from two listings, computed and shown before anything
//! runs. Pure data: the host lists the disk, the practice tree lists `MemFs`.

use crate::settings::SyncSettings;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

/// Shared size and time tolerance: equal size and change time within 2 s count as the same file.
pub const MTIME_SLACK: i64 = 2;
/// Deleting more than this many items, or more than a tenth of the target, asks twice.
pub const DELETE_ASK_TWICE: u64 = 20;

/// One item below a synced folder. `rel` uses `/` and has no leading slash.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncEntry {
    pub rel: String,
    pub is_dir: bool,
    pub size: u64,
    pub mtime: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SyncStep {
    /// A folder missing in the target.
    MakeDir { rel: String },
    /// A file missing in the target.
    Copy { rel: String, bytes: u64 },
    /// A changed file; the target's version goes to the trash first.
    Update { rel: String, bytes: u64 },
    /// Only with "Smazat navíc": an item the source does not have goes to the trash.
    Delete { rel: String, is_dir: bool },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct SyncPlan {
    pub steps: Vec<SyncStep>,
    pub new_files: u64,
    pub new_dirs: u64,
    pub new_bytes: u64,
    pub update_files: u64,
    pub update_bytes: u64,
    /// Files that are newer in the target and stay as they are.
    pub newer_kept: u64,
    /// Everything that goes to the trash, counted with the contents of deleted folders.
    pub delete_items: u64,
    /// A file against a folder of the same name: skipped and reported.
    pub clashes: Vec<String>,
    /// Items in the target the plan looked at (for "more than 10 % of the target").
    pub dst_items: u64,
}

impl SyncPlan {
    /// Nothing to do: "Všechno je stejné".
    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }
    pub fn needs_second_confirm(&self) -> bool {
        self.delete_items > DELETE_ASK_TWICE || self.delete_items * 10 > self.dst_items
    }
    pub fn total_bytes(&self) -> u64 {
        self.new_bytes + self.update_bytes
    }
}

fn hidden(rel: &str) -> bool {
    rel.split('/').any(|c| c.starts_with('.'))
}

/// Ancestors of `rel`, nearest first ("a/b/c" -> "a/b", "a").
fn ancestors(rel: &str) -> impl Iterator<Item = &str> {
    let mut cur = rel;
    std::iter::from_fn(move || {
        let i = cur.rfind('/')?;
        cur = &cur[..i];
        Some(cur)
    })
}

fn under_any(rel: &str, set: &HashSet<String>) -> bool {
    !set.is_empty() && ancestors(rel).any(|a| set.contains(a))
}

/// The plan for syncing `src` into `dst`. `items` limits it to these top-level names (the marked
/// items of the source panel); empty means the whole folder.
pub fn plan(src: &[SyncEntry], dst: &[SyncEntry], items: &[String], s: &SyncSettings) -> SyncPlan {
    let keep = |e: &&SyncEntry| {
        (s.include_hidden || !hidden(&e.rel)) && (items.is_empty() || items.iter().any(|i| e.rel.split('/').next() == Some(i.as_str())))
    };
    let src: BTreeMap<&str, &SyncEntry> = src.iter().filter(keep).map(|e| (e.rel.as_str(), e)).collect();
    let dst: BTreeMap<&str, &SyncEntry> = dst.iter().filter(keep).map(|e| (e.rel.as_str(), e)).collect();
    let mut p = SyncPlan { dst_items: dst.len() as u64, ..Default::default() };
    // Below a type clash nothing is touched on either side.
    let mut blocked: HashSet<String> = HashSet::new();
    let mut deletes = vec![];
    for (rel, e) in &src {
        if under_any(rel, &blocked) {
            continue;
        }
        match dst.get(rel) {
            None if e.is_dir => {
                p.new_dirs += 1;
                p.steps.push(SyncStep::MakeDir { rel: rel.to_string() });
            }
            None => {
                p.new_files += 1;
                p.new_bytes += e.size;
                p.steps.push(SyncStep::Copy { rel: rel.to_string(), bytes: e.size });
            }
            Some(d) if d.is_dir != e.is_dir => {
                p.clashes.push(rel.to_string());
                blocked.insert(rel.to_string());
            }
            Some(d) if d.is_dir => {}
            Some(d) => {
                if d.size == e.size && (d.mtime - e.mtime).abs() <= MTIME_SLACK {
                    continue;
                }
                if !s.update_changed {
                    continue;
                }
                if d.mtime > e.mtime + MTIME_SLACK && !s.overwrite_newer {
                    p.newer_kept += 1;
                    continue;
                }
                p.update_files += 1;
                p.update_bytes += e.size;
                p.steps.push(SyncStep::Update { rel: rel.to_string(), bytes: e.size });
            }
        }
    }
    if s.delete_extra {
        let mut gone: HashSet<String> = HashSet::new();
        for (rel, d) in &dst {
            if src.contains_key(rel) || under_any(rel, &blocked) {
                continue;
            }
            p.delete_items += 1;
            if under_any(rel, &gone) {
                continue;
            }
            if d.is_dir {
                gone.insert(rel.to_string());
            }
            deletes.push(SyncStep::Delete { rel: rel.to_string(), is_dir: d.is_dir });
        }
    }
    p.steps.extend(deletes);
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(rel: &str, size: u64, mtime: i64) -> SyncEntry {
        SyncEntry { rel: rel.into(), is_dir: false, size, mtime }
    }
    fn d(rel: &str) -> SyncEntry {
        SyncEntry { rel: rel.into(), is_dir: true, size: 0, mtime: 0 }
    }

    #[test]
    fn add_copies_new_updates_older_keeps_newer() {
        let src = vec![d("a"), f("a/x", 10, 100), f("b", 5, 100), f("c", 7, 200), f("e", 1, 100)];
        let dst = vec![f("b", 5, 101), f("c", 8, 100), f("e", 2, 300), f("z", 1, 1)];
        let p = plan(&src, &dst, &[], &SyncSettings::default());
        assert_eq!(p.new_dirs, 1);
        assert_eq!(p.new_files, 1);
        assert_eq!(p.new_bytes, 10);
        assert_eq!(p.update_files, 1);
        assert_eq!(p.newer_kept, 1);
        assert_eq!(p.delete_items, 0);
        assert!(p.steps.iter().all(|s| !matches!(s, SyncStep::Delete { .. })));
    }

    #[test]
    fn mirror_deletes_top_level_extras_and_counts_contents() {
        let src = vec![f("keep", 1, 1)];
        let dst = vec![f("keep", 1, 1), d("old"), f("old/1", 1, 1), f("old/2", 1, 1), f("loose", 1, 1)];
        let mirror = SyncSettings { delete_extra: true, ..Default::default() };
        let p = plan(&src, &dst, &[], &mirror);
        assert_eq!(p.delete_items, 4);
        assert_eq!(
            p.steps,
            vec![SyncStep::Delete { rel: "loose".into(), is_dir: false }, SyncStep::Delete { rel: "old".into(), is_dir: true }]
        );
        assert!(p.needs_second_confirm());
    }

    #[test]
    fn hidden_and_clashes_are_left_alone() {
        let src = vec![f(".secret", 1, 1), d("x"), f("x/in", 1, 1), f("y", 1, 1)];
        let dst = vec![f("x", 3, 3), d("y"), f("y/keep", 1, 1), f(".dot", 1, 1)];
        let mirror = SyncSettings { delete_extra: true, ..Default::default() };
        let p = plan(&src, &dst, &[], &mirror);
        assert_eq!(p.clashes, vec!["x".to_string(), "y".to_string()]);
        assert!(p.steps.is_empty(), "{:?}", p.steps);
    }

    #[test]
    fn marked_items_limit_both_sides() {
        let src = vec![f("a", 1, 1), f("b", 1, 1)];
        let dst = vec![f("c", 1, 1)];
        let mirror = SyncSettings { delete_extra: true, ..Default::default() };
        let p = plan(&src, &dst, &["a".into()], &mirror);
        assert_eq!(p.steps, vec![SyncStep::Copy { rel: "a".into(), bytes: 1 }]);
    }

    #[test]
    fn same_after_sync() {
        let src = vec![d("a"), f("a/x", 10, 100), f("b", 5, 100)];
        let p = plan(&src, &src, &[], &SyncSettings::default());
        assert!(p.is_empty());
    }

    #[test]
    fn name_prefix_is_not_a_parent() {
        // "a b" sorts between "a" and "a/x"; it must not count as inside "a".
        let src = vec![f("a", 1, 1), f("a b", 1, 1)];
        let dst = vec![d("a"), f("a/x", 1, 1)];
        let p = plan(&src, &dst, &[], &SyncSettings::default());
        assert_eq!(p.clashes, vec!["a".to_string()]);
        assert_eq!(p.steps, vec![SyncStep::Copy { rel: "a b".into(), bytes: 1 }]);
    }
}
