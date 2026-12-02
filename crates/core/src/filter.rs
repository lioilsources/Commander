//! Filters (plan 6.5), Same type chips (6.6) and file kinds from `data/kinds.toml`.

use crate::format::Clock;
use crate::fs::Node;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Kind {
    Images,
    Videos,
    Music,
    Documents,
    Archives,
}

const KINDS: &str = include_str!("../../../data/kinds.toml");

fn ext_map() -> &'static HashMap<String, Kind> {
    static M: OnceLock<HashMap<String, Kind>> = OnceLock::new();
    M.get_or_init(|| {
        let t: HashMap<String, Vec<String>> = toml::from_str(KINDS).expect("kinds.toml");
        let mut m = HashMap::new();
        for (k, list) in t {
            let kind = match k.as_str() {
                "images" => Kind::Images,
                "videos" => Kind::Videos,
                "music" => Kind::Music,
                "documents" => Kind::Documents,
                "archives" => Kind::Archives,
                other => panic!("unknown kind {other}"),
            };
            for e in list {
                m.insert(e.to_lowercase(), kind);
            }
        }
        m
    })
}

pub fn kind_of(node: &Node) -> Option<Kind> {
    ext_map().get(&node.ext()?).copied()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum FilterSpec {
    #[default]
    Images,
    Videos,
    Music,
    Documents,
    Archives,
    Folders,
    Today,
    ThisWeek,
    ThisYear,
    OlderThanYear,
    Large,
    Huge,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Kind,
    Time,
    Size,
}

impl FilterSpec {
    pub const ALL: [FilterSpec; 12] = [
        FilterSpec::Images,
        FilterSpec::Videos,
        FilterSpec::Music,
        FilterSpec::Documents,
        FilterSpec::Archives,
        FilterSpec::Folders,
        FilterSpec::Today,
        FilterSpec::ThisWeek,
        FilterSpec::ThisYear,
        FilterSpec::OlderThanYear,
        FilterSpec::Large,
        FilterSpec::Huge,
    ];

    pub fn key(self) -> &'static str {
        match self {
            FilterSpec::Images => "images",
            FilterSpec::Videos => "videos",
            FilterSpec::Music => "music",
            FilterSpec::Documents => "documents",
            FilterSpec::Archives => "archives",
            FilterSpec::Folders => "folders",
            FilterSpec::Today => "today",
            FilterSpec::ThisWeek => "week",
            FilterSpec::ThisYear => "year",
            FilterSpec::OlderThanYear => "older",
            FilterSpec::Large => "large",
            FilterSpec::Huge => "huge",
        }
    }

    pub fn group(self) -> Group {
        use FilterSpec::*;
        match self {
            Images | Videos | Music | Documents | Archives | Folders => Group::Kind,
            Today | ThisWeek | ThisYear | OlderThanYear => Group::Time,
            Large | Huge => Group::Size,
        }
    }

    pub fn matches(self, n: &Node, clock: &Clock) -> bool {
        use FilterSpec::*;
        let k = kind_of(n);
        match self {
            Images => k == Some(Kind::Images),
            Videos => k == Some(Kind::Videos),
            Music => k == Some(Kind::Music),
            Documents => k == Some(Kind::Documents),
            Archives => k == Some(Kind::Archives),
            Folders => n.is_dir(),
            Today => clock.local_days(n.mtime) == clock.local_days(clock.now),
            ThisWeek => {
                let today = clock.local_days(clock.now);
                // 1970-01-01 was a Thursday; Monday-based week.
                let monday = today - (today + 3).rem_euclid(7);
                let d = clock.local_days(n.mtime);
                d >= monday && d <= today
            }
            ThisYear => clock.ymd(n.mtime).0 == clock.ymd(clock.now).0,
            OlderThanYear => n.mtime < clock.now - 365 * 86_400,
            Large => !n.is_dir() && n.size() > 100_000_000,
            Huge => !n.is_dir() && n.size() > 1_000_000_000,
        }
    }
}

/// A chip in a panel's chip row.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Chip {
    Filter(FilterSpec),
    Ext(String),
}

/// Chips of the same group add up (OR), different groups multiply (AND). Ext chips form one group.
/// Returns None when there are no selecting chips.
pub fn chips_match(chips: &[Chip], n: &Node, clock: &Clock) -> Option<bool> {
    if chips.is_empty() {
        return None;
    }
    let mut groups: Vec<(u8, bool)> = vec![];
    for c in chips {
        let (g, m) = match c {
            Chip::Filter(f) => (f.group() as u8, f.matches(n, clock)),
            Chip::Ext(e) => (9, n.ext().as_deref() == Some(e.as_str())),
        };
        match groups.iter_mut().find(|(gg, _)| *gg == g) {
            Some((_, acc)) => *acc |= m,
            None => groups.push((g, m)),
        }
    }
    Some(groups.iter().all(|(_, m)| *m))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs::{MemFs, RootKind};

    #[test]
    fn kinds_and_groups() {
        let clock = Clock::fixed(2026, 12, 1, 12, 0);
        let mut fs = MemFs::new();
        let r = fs.add_root("r", RootKind::Home, 0);
        let old = Clock::fixed(2024, 5, 1, 12, 0).now;
        let a = fs.create_file(r, "A.JPG", 10, old, None).unwrap();
        let b = fs.create_file(r, "b.mp4", 10, clock.now, None).unwrap();
        let c = fs.create_file(r, "c.pdf", 10, clock.now, None).unwrap();
        let chips = [Chip::Filter(FilterSpec::Images), Chip::Filter(FilterSpec::Videos)];
        assert_eq!(chips_match(&chips, fs.node(a), &clock), Some(true));
        assert_eq!(chips_match(&chips, fs.node(b), &clock), Some(true));
        assert_eq!(chips_match(&chips, fs.node(c), &clock), Some(false));
        let chips = [Chip::Filter(FilterSpec::Images), Chip::Filter(FilterSpec::OlderThanYear)];
        assert_eq!(chips_match(&chips, fs.node(a), &clock), Some(true));
        let chips = [Chip::Filter(FilterSpec::Videos), Chip::Filter(FilterSpec::OlderThanYear)];
        assert_eq!(chips_match(&chips, fs.node(b), &clock), Some(false));
        assert_eq!(chips_match(&[Chip::Ext("pdf".into())], fs.node(c), &clock), Some(true));
        assert!(FilterSpec::Today.matches(fs.node(b), &clock));
        assert!(FilterSpec::ThisWeek.matches(fs.node(b), &clock));
    }
}
