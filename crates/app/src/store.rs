//! SQLite persistence (plan 12.5). One file in the user's config folder; schema with a version.
//! F1 also stores the practice tree (`memfs`) so baskets and Undo stay consistent after a restart.

use commander_core::model::{Basket, JournalEntry, Model, Panel, Shelf};
use commander_core::settings::AllSettings;
use commander_core::text::Lang;
use commander_ui::Prefs;
use rusqlite::{Connection, params};
use std::path::Path;

const SCHEMA: i64 = 1;

pub struct Store {
    db: Connection,
}

fn migrate(db: &Connection) -> rusqlite::Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS meta(key TEXT PRIMARY KEY, value TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS favourites(pos INTEGER PRIMARY KEY, node INTEGER NOT NULL);
         CREATE TABLE IF NOT EXISTS baskets(id INTEGER PRIMARY KEY, number INTEGER NOT NULL, saved_at INTEGER, unmarked TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS basket_items(basket INTEGER NOT NULL, pos INTEGER NOT NULL, node INTEGER NOT NULL, PRIMARY KEY(basket, pos));
         CREATE TABLE IF NOT EXISTS journal_ops(pos INTEGER PRIMARY KEY, json TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS tabs(panel INTEGER NOT NULL, pos INTEGER NOT NULL, active INTEGER NOT NULL, json TEXT NOT NULL, PRIMARY KEY(panel, pos));
         CREATE TABLE IF NOT EXISTS shares(node INTEGER PRIMARY KEY, removed INTEGER NOT NULL);
         CREATE TABLE IF NOT EXISTS action_settings(action TEXT PRIMARY KEY, json TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS windows(kind TEXT PRIMARY KEY, x REAL, y REAL, w REAL, h REAL, visible INTEGER NOT NULL);
         CREATE TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY, value TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS memfs(id INTEGER PRIMARY KEY CHECK(id = 1), json TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS node_paths(id INTEGER PRIMARY KEY, path TEXT NOT NULL);",
    )?;
    db.execute("INSERT OR IGNORE INTO meta(key, value) VALUES('schema', ?1)", params![SCHEMA.to_string()])?;
    Ok(())
}

impl Store {
    pub fn open(path: &Path) -> rusqlite::Result<Store> {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let db = Connection::open(path)?;
        migrate(&db)?;
        Ok(Store { db })
    }

    fn setting(&self, key: &str) -> Option<String> {
        self.db.query_row("SELECT value FROM settings WHERE key = ?1", params![key], |r| r.get(0)).ok()
    }

    /// Restores what was saved over a fresh model; anything missing keeps the fresh value.
    pub fn load(&self, mut m: Model) -> (Model, Prefs) {
        let mut prefs = Prefs::default();
        // On a real disk node ids live only for one run: they are saved as paths (node_paths).
        let local = m.fs.is_local();
        if local {
            let n: i64 = self.db.query_row("SELECT COUNT(*) FROM settings", [], |r| r.get(0)).unwrap_or(0);
            if n == 0 {
                return (m, prefs);
            }
        } else {
            let Ok(json) = self.db.query_row("SELECT json FROM memfs WHERE id = 1", [], |r| r.get::<_, String>(0)) else {
                return (m, prefs);
            };
            if let Ok(fs) = serde_json::from_str(&json) {
                m.fs = fs;
            } else {
                return (m, prefs);
            }
        }
        if let Ok(mut st) = self.db.prepare("SELECT node FROM favourites ORDER BY pos") {
            m.favourites = st.query_map([], |r| r.get::<_, u32>(0)).map(|it| it.flatten().collect()).unwrap_or_default();
        }
        let mut baskets = std::collections::BTreeMap::new();
        if let Ok(mut st) = self.db.prepare("SELECT id, number, saved_at, unmarked FROM baskets") {
            let rows =
                st.query_map([], |r| Ok((r.get::<_, u32>(0)?, r.get::<_, u32>(1)?, r.get::<_, Option<i64>>(2)?, r.get::<_, String>(3)?)));
            if let Ok(rows) = rows {
                for (id, number, saved_at, unmarked) in rows.flatten() {
                    let unmarked = serde_json::from_str(&unmarked).unwrap_or_default();
                    baskets.insert(id, Basket { id, number, items: vec![], unmarked, saved_at });
                }
            }
        }
        if let Ok(mut st) = self.db.prepare("SELECT basket, node FROM basket_items ORDER BY basket, pos")
            && let Ok(rows) = st.query_map([], |r| Ok((r.get::<_, u32>(0)?, r.get::<_, u32>(1)?)))
        {
            for (b, n) in rows.flatten() {
                if let Some(bk) = baskets.get_mut(&b) {
                    bk.items.push(n);
                }
            }
        }
        m.baskets = baskets;
        if let Ok(mut st) = self.db.prepare("SELECT json FROM journal_ops ORDER BY pos") {
            m.journal = st
                .query_map([], |r| r.get::<_, String>(0))
                .map(|it| it.flatten().filter_map(|j| serde_json::from_str::<JournalEntry>(&j).ok()).collect())
                .unwrap_or_default();
        }
        let mut panels: [Panel; 2] = [Panel { tabs: vec![], active: 0 }, Panel { tabs: vec![], active: 0 }];
        if let Ok(mut st) = self.db.prepare("SELECT panel, active, json FROM tabs ORDER BY panel, pos")
            && let Ok(rows) = st.query_map([], |r| Ok((r.get::<_, i64>(0)? as usize, r.get::<_, i64>(1)? as usize, r.get::<_, String>(2)?)))
        {
            for (p, active, j) in rows.flatten() {
                if p < 2
                    && let Ok(t) = serde_json::from_str(&j)
                {
                    panels[p].tabs.push(t);
                    panels[p].active = active;
                }
            }
        }
        if panels.iter().all(|p| !p.tabs.is_empty()) {
            for p in panels.iter_mut() {
                p.active = p.active.min(p.tabs.len() - 1);
            }
            m.panels = panels;
        }
        if let Ok(mut st) = self.db.prepare("SELECT node FROM shares WHERE removed = 1") {
            m.removed_places = st.query_map([], |r| r.get::<_, u32>(0)).map(|it| it.flatten().collect()).unwrap_or_default();
        }
        if let Ok(mut st) = self.db.prepare("SELECT action, json FROM action_settings") {
            let rows: Vec<(String, String)> =
                st.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).map(|it| it.flatten().collect()).unwrap_or_default();
            m.settings = AllSettings::from_rows(rows.iter().map(|(a, b)| (a.as_str(), b.as_str())));
        }
        if let Ok((x, y, w, h, visible)) = self.db.query_row("SELECT x, y, w, h, visible FROM windows WHERE kind = 'shelf'", [], |r| {
            Ok((
                r.get::<_, Option<f64>>(0)?,
                r.get::<_, Option<f64>>(1)?,
                r.get::<_, Option<f64>>(2)?,
                r.get::<_, Option<f64>>(3)?,
                r.get::<_, bool>(4)?,
            ))
        }) {
            if let (Some(x), Some(y), Some(w), Some(h)) = (x, y, w, h) {
                prefs.shelf_rect = Some([x as f32, y as f32, w as f32, h as f32]);
            }
            m.shelf.visible = visible;
        }
        // Last closed viewer and gallery per kind (plan 8.6).
        if let Ok(mut st) = self.db.prepare("SELECT kind, x, y, w, h FROM windows WHERE kind != 'shelf'") {
            let rows: Vec<(String, f64, f64, f64, f64)> = st
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
                .map(|it| it.flatten().collect())
                .unwrap_or_default();
            for (k, x, y, w, h) in rows {
                prefs.win_rects.insert(k, [x as f32, y as f32, w as f32, h as f32]);
            }
        }
        let get = |k: &str| self.setting(k);
        if let Some(v) = get("shelf").and_then(|j| serde_json::from_str::<Shelf>(&j).ok()) {
            let visible = m.shelf.visible;
            m.shelf = v;
            m.shelf.visible = visible;
        }
        if let Some(v) = get("basket_history").and_then(|j| serde_json::from_str(&j).ok()) {
            m.basket_history = v;
        }
        m.open_basket = get("open_basket").and_then(|v| v.parse().ok());
        if let Some(v) = get("next_tab").and_then(|v| v.parse().ok()) {
            m.next_tab = v;
        }
        if let Some(v) = get("next_basket").and_then(|v| v.parse().ok()) {
            m.next_basket = v;
        }
        if let Some(v) = get("lang") {
            m.lang = Lang::from_code(&v);
        }
        m.show_hidden = get("show_hidden").as_deref() == Some("1");
        if let Some(v) = get("extra_shares").and_then(|j| serde_json::from_str(&j).ok()) {
            m.extra_shares = v;
        }
        m.more_open = get("more_open").as_deref() == Some("1");
        if let Some(v) = get("font").and_then(|j| serde_json::from_str(&j).ok()) {
            prefs.font = v;
        }
        prefs.tour_done = get("tour_done").as_deref() == Some("1");
        if local {
            let mut map = std::collections::HashMap::new();
            if let Ok(mut st) = self.db.prepare("SELECT id, path FROM node_paths") {
                let rows: Vec<(u32, String)> =
                    st.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).map(|it| it.flatten().collect()).unwrap_or_default();
                for (old, path) in rows {
                    if std::fs::symlink_metadata(&path).is_ok()
                        && let Some(new) = m.fs.intern_path(std::path::Path::new(&path))
                    {
                        map.insert(old, new);
                    }
                }
            }
            m.remap_nodes(&map);
        }
        (m, prefs)
    }

    pub fn save(&mut self, m: &Model, prefs: &Prefs) -> rusqlite::Result<()> {
        let tx = self.db.transaction()?;
        tx.execute_batch(
            "DELETE FROM favourites; DELETE FROM baskets; DELETE FROM basket_items; DELETE FROM journal_ops;
             DELETE FROM tabs; DELETE FROM shares; DELETE FROM action_settings;",
        )?;
        for (i, f) in m.favourites.iter().enumerate() {
            tx.execute("INSERT INTO favourites(pos, node) VALUES(?1, ?2)", params![i as i64, f])?;
        }
        for b in m.baskets.values() {
            tx.execute(
                "INSERT INTO baskets(id, number, saved_at, unmarked) VALUES(?1, ?2, ?3, ?4)",
                params![b.id, b.number, b.saved_at, serde_json::to_string(&b.unmarked).unwrap_or_default()],
            )?;
            for (i, n) in b.items.iter().enumerate() {
                tx.execute("INSERT INTO basket_items(basket, pos, node) VALUES(?1, ?2, ?3)", params![b.id, i as i64, n])?;
            }
        }
        for (i, j) in m.journal.iter().enumerate() {
            tx.execute(
                "INSERT INTO journal_ops(pos, json) VALUES(?1, ?2)",
                params![i as i64, serde_json::to_string(j).unwrap_or_default()],
            )?;
        }
        for (pi, p) in m.panels.iter().enumerate() {
            for (i, t) in p.tabs.iter().enumerate() {
                tx.execute(
                    "INSERT INTO tabs(panel, pos, active, json) VALUES(?1, ?2, ?3, ?4)",
                    params![pi as i64, i as i64, p.active as i64, serde_json::to_string(t).unwrap_or_default()],
                )?;
            }
        }
        for s in m.fs.roots.iter().filter(|r| r.kind == commander_core::fs::RootKind::Share) {
            tx.execute("INSERT INTO shares(node, removed) VALUES(?1, ?2)", params![s.node, m.removed_places.contains(&s.node)])?;
        }
        // One-shot values are cleared inside to_rows (plan 6.2).
        for (a, j) in m.settings.to_rows() {
            tx.execute("INSERT INTO action_settings(action, json) VALUES(?1, ?2)", params![a, j])?;
        }
        let (x, y, w, h) = match prefs.shelf_rect {
            Some([x, y, w, h]) => (Some(x as f64), Some(y as f64), Some(w as f64), Some(h as f64)),
            None => (None, None, None, None),
        };
        tx.execute(
            "INSERT OR REPLACE INTO windows(kind, x, y, w, h, visible) VALUES('shelf', ?1, ?2, ?3, ?4, ?5)",
            params![x, y, w, h, m.shelf.visible],
        )?;
        for (k, [x, y, w, h]) in &prefs.win_rects {
            tx.execute(
                "INSERT OR REPLACE INTO windows(kind, x, y, w, h, visible) VALUES(?1, ?2, ?3, ?4, ?5, 0)",
                params![k, *x as f64, *y as f64, *w as f64, *h as f64],
            )?;
        }
        let set = |k: &str, v: String| tx.execute("INSERT OR REPLACE INTO settings(key, value) VALUES(?1, ?2)", params![k, v]).map(|_| ());
        set("shelf", serde_json::to_string(&m.shelf).unwrap_or_default())?;
        set("basket_history", serde_json::to_string(&m.basket_history).unwrap_or_default())?;
        set("open_basket", m.open_basket.map(|b| b.to_string()).unwrap_or_default())?;
        set("next_tab", m.next_tab.to_string())?;
        set("next_basket", m.next_basket.to_string())?;
        set("lang", m.lang.code().to_string())?;
        set("show_hidden", if m.show_hidden { "1" } else { "0" }.to_string())?;
        set("extra_shares", serde_json::to_string(&m.extra_shares).unwrap_or_default())?;
        set("more_open", if m.more_open { "1" } else { "0" }.to_string())?;
        set("font", serde_json::to_string(&prefs.font).unwrap_or_default())?;
        set("tour_done", if prefs.tour_done { "1" } else { "0" }.to_string())?;
        tx.execute("DELETE FROM node_paths", [])?;
        if m.fs.is_local() {
            for n in m.referenced_nodes() {
                if let Some(p) = m.fs.path_of(n) {
                    tx.execute("INSERT INTO node_paths(id, path) VALUES(?1, ?2)", params![n, p.to_string_lossy()])?;
                }
            }
        } else {
            tx.execute("INSERT OR REPLACE INTO memfs(id, json) VALUES(1, ?1)", params![serde_json::to_string(&m.fs).unwrap_or_default()])?;
        }
        tx.commit()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use commander_core::grammar::Intent;
    use commander_core::model::PanelId;
    use commander_core::settings::OnConflict;

    #[test]
    fn roundtrip_and_no_dangerous_values() {
        let dir = std::env::temp_dir().join(format!("commander-store-{}", std::process::id()));
        let path = dir.join("t.sqlite");
        let _ = std::fs::remove_file(&path);
        let s = commander_core::sample::build();
        let mut m = commander_core::practice_model(Lang::Cs);
        m.apply(Intent::Star { dir: s.downloads });
        m.apply(Intent::PlaceTo { panel: PanelId::Left, place: s.downloads });
        let f = m.fs.child_by_name(s.downloads, "smlouva.pdf").unwrap();
        m.apply(Intent::Shelve { items: vec![f], settings: Default::default() });
        m.apply(Intent::Trash { panel: PanelId::Left, items: vec![m.fs.child_by_name(s.downloads, "jizdenka.pdf").unwrap()] });
        m.settings.copy.on_conflict = OnConflict::Replace;
        let mut st = Store::open(&path).unwrap();
        st.save(&m, &Prefs { tour_done: true, ..Default::default() }).unwrap();
        let st = Store::open(&path).unwrap();
        let (back, prefs) = st.load(commander_core::practice_model(Lang::En));
        assert!(prefs.tour_done);
        assert_eq!(back.favourites, m.favourites);
        assert_eq!(back.baskets, m.baskets);
        assert_eq!(back.panels, m.panels);
        assert_eq!(back.fs, m.fs);
        assert_eq!(back.journal, m.journal);
        assert_eq!(back.lang, Lang::Cs);
        assert_eq!(back.settings.copy.on_conflict, OnConflict::KeepBoth, "dangerous value never stored");
        let _ = std::fs::remove_dir_all(dir);
    }
}
