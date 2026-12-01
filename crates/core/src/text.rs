//! UI text catalogs `i18n/<lang>.tsv` (key TAB text), bundled into the binary (plan 11.3).
//! Plurals: `key.one`, `key.few`, `key.many` (cs) and `key.one`, `key.other` (en); `{n}` is the count.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum Lang {
    #[default]
    Cs,
    En,
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::Cs => "cs",
            Lang::En => "en",
        }
    }
    pub fn from_code(code: &str) -> Lang {
        if code.to_lowercase().starts_with("cs") { Lang::Cs } else { Lang::En }
    }
}

const CS: &str = include_str!("../../../i18n/cs.tsv");
const EN: &str = include_str!("../../../i18n/en.tsv");

fn parse(src: &str) -> HashMap<&str, &str> {
    src.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).filter_map(|l| l.split_once('\t')).collect()
}

fn catalog(lang: Lang) -> &'static HashMap<&'static str, &'static str> {
    static C: OnceLock<HashMap<&str, &str>> = OnceLock::new();
    static E: OnceLock<HashMap<&str, &str>> = OnceLock::new();
    match lang {
        Lang::Cs => C.get_or_init(|| parse(CS)),
        Lang::En => E.get_or_init(|| parse(EN)),
    }
}

/// A sentence to be rendered later in the current language.
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Msg {
    pub key: String,
    pub n: Option<u64>,
    pub args: Vec<(String, Msgish)>,
}

/// An argument is either literal text (file names) or a nested message (translated part).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Msgish {
    Lit(String),
    Msg(Box<Msg>),
}

impl Msg {
    pub fn new(key: &str) -> Msg {
        Msg { key: key.into(), n: None, args: vec![] }
    }
    pub fn n(mut self, n: u64) -> Msg {
        self.n = Some(n);
        self
    }
    pub fn a(mut self, name: &str, val: impl Into<String>) -> Msg {
        self.args.push((name.into(), Msgish::Lit(val.into())));
        self
    }
    pub fn m(mut self, name: &str, val: Msg) -> Msg {
        self.args.push((name.into(), Msgish::Msg(Box::new(val))));
        self
    }
}

pub fn plural_suffix(lang: Lang, n: u64) -> &'static str {
    match lang {
        Lang::Cs => match n {
            1 => "one",
            2..=4 => "few",
            _ => "many",
        },
        Lang::En => {
            if n == 1 {
                "one"
            } else {
                "other"
            }
        }
    }
}

/// Raw lookup; a missing key shows itself so gaps are visible (and caught by tests).
pub fn t(lang: Lang, key: &str) -> String {
    catalog(lang).get(key).map(|s| s.to_string()).unwrap_or_else(|| format!("‹{key}›"))
}

pub fn has(lang: Lang, key: &str) -> bool {
    catalog(lang).contains_key(key)
}

pub fn render(lang: Lang, msg: &Msg) -> String {
    let mut s = match msg.n {
        Some(n) => {
            let k = format!("{}.{}", msg.key, plural_suffix(lang, n));
            let base = if has(lang, &k) { t(lang, &k) } else { t(lang, &msg.key) };
            base.replace("{n}", &crate::format::count(lang, n))
        }
        None => t(lang, &msg.key),
    };
    for (name, val) in &msg.args {
        let v = match val {
            Msgish::Lit(s) => s.clone(),
            Msgish::Msg(m) => render(lang, m),
        };
        s = s.replace(&format!("{{{name}}}"), &v);
    }
    s
}

pub fn keys(lang: Lang) -> Vec<&'static str> {
    let mut v: Vec<_> = catalog(lang).keys().copied().collect();
    v.sort();
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogs_have_same_base_keys() {
        // Plural suffixes differ by language; compare keys without them.
        let base = |l: Lang| {
            let mut v: Vec<String> = keys(l)
                .into_iter()
                .map(|k| {
                    for s in [".one", ".few", ".many", ".other"] {
                        if let Some(b) = k.strip_suffix(s) {
                            return b.to_string();
                        }
                    }
                    k.to_string()
                })
                .collect();
            v.sort();
            v.dedup();
            v
        };
        let cs = base(Lang::Cs);
        let en = base(Lang::En);
        let only_cs: Vec<_> = cs.iter().filter(|k| !en.contains(k)).collect();
        let only_en: Vec<_> = en.iter().filter(|k| !cs.contains(k)).collect();
        assert!(only_cs.is_empty() && only_en.is_empty(), "cs only: {only_cs:?}\nen only: {only_en:?}");
    }

    #[test]
    fn czech_plurals() {
        let m = |n| render(Lang::Cs, &Msg::new("count.files").n(n));
        assert_eq!(m(1), "1 soubor");
        assert_eq!(m(3), "3 soubory");
        assert_eq!(m(12), "12 souborů");
    }

    #[test]
    fn no_forbidden_words() {
        for l in [Lang::Cs, Lang::En] {
            for k in keys(l) {
                let v = t(l, k).to_lowercase();
                assert!(!v.contains("norton"), "{k}");
                if l == Lang::Cs {
                    for w in ["symlink", "mount", "smb", "chmod", "rekurziv", "adresář", "komprim", "extrah"] {
                        assert!(!v.contains(w), "jargon '{w}' in {k}");
                    }
                }
            }
        }
    }
}
