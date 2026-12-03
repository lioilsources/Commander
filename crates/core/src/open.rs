//! Otevři (plan 8.1–8.4): images in Commander's own windows, everything else in the system's
//! default application, never more than five foreign applications per drop. Pure model; the
//! UI draws the windows and the host decodes images and talks to the system.

use crate::filter::{Kind, kind_of};
use crate::fs::NodeId;
use crate::model::*;
use crate::text::Msg;
use serde::{Deserialize, Serialize};

/// Up to this many files open one by one; more go into one gallery (plan 8.1).
pub const OPEN_ONE_BY_ONE: usize = 5;
/// Gallery grid 5 × 2 (plan 8.4).
pub const GALLERY_PAGE: usize = 10;
/// Raw camera formats have no decoder: they go to the system (plan 8.3).
const RAW: [&str; 9] = ["cr2", "cr3", "nef", "arw", "dng", "raf", "orf", "rw2", "svg"];

pub type WinId = u64;

/// Where a gallery came from: clicks toggle marks there while it still shows that folder.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Origin {
    pub panel: PanelId,
    pub tab: TabId,
    pub dir: NodeId,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum WinKind {
    /// One image; `list` are the images arrows step through (same folder, or the gallery).
    Image {
        list: Vec<NodeId>,
        index: usize,
    },
    Gallery {
        items: Vec<NodeId>,
        page: usize,
        origin: Option<Origin>,
    },
    /// Video or sound (plan 8.5). The newest one plays aloud, the others go quiet.
    Media {
        node: NodeId,
        audio: bool,
        muted: bool,
        pinned: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Win {
    pub id: WinId,
    pub kind: WinKind,
    pub fullscreen: bool,
}

impl Win {
    pub fn image(&self) -> Option<NodeId> {
        match &self.kind {
            WinKind::Image { list, index } => list.get(*index).copied(),
            WinKind::Media { node, .. } => Some(*node),
            _ => None,
        }
    }
    /// Remembered placement per kind (plan 8.6).
    pub fn kind_key(&self) -> &'static str {
        match self.kind {
            WinKind::Image { .. } => "image",
            WinKind::Gallery { .. } => "gallery",
            WinKind::Media { audio: false, .. } => "video",
            WinKind::Media { audio: true, .. } => "audio",
        }
    }
}

/// An image Commander shows itself (plan 8.3); RAW goes to the system.
pub fn shown_inside(m: &Model, n: NodeId) -> bool {
    let node = m.fs.node(n);
    kind_of(node) == Some(Kind::Images) && !node.ext().is_some_and(|e| RAW.contains(&e.as_str()))
}

/// Video (`Some(false)`) or sound (`Some(true)`) Commander plays itself when it can (plan 8.5).
pub fn media_kind(m: &Model, n: NodeId) -> Option<bool> {
    if m.media_off {
        return None;
    }
    match kind_of(m.fs.node(n)) {
        Some(Kind::Videos) => Some(false),
        Some(Kind::Music) => Some(true),
        _ => None,
    }
}

impl Model {
    fn new_win(&mut self, kind: WinKind) {
        let id = self.next_win.max(1);
        self.next_win = id + 1;
        self.windows.push(Win { id, kind, fullscreen: false });
    }

    /// Hands a file to the system's default application (plan 8.1). The practice tree only says
    /// what would happen.
    pub(crate) fn open_in_system(&mut self, n: NodeId) {
        match self.fs.path_of(n) {
            Some(p) if self.fs.is_local() => self.actions.push(crate::job::Action::OpenSystem(p)),
            _ => self.notice = Some(Msg::new("notice.open_system_practice").a("name", self.fs.node(n).name.clone())),
        }
    }

    pub(crate) fn open(&mut self, panel: PanelId, items: Vec<NodeId>) {
        let items: Vec<NodeId> = items.into_iter().filter(|n| self.fs.alive(*n) && !self.fs.node(*n).is_dir()).collect();
        if items.is_empty() {
            return;
        }
        if items.len() > OPEN_ONE_BY_ONE {
            let origin = self.folder(panel).map(|pl| Origin { panel, tab: self.tab(panel).id, dir: pl.dir });
            self.new_win(WinKind::Gallery { items, page: 0, origin });
            return;
        }
        // Arrows step through the images of the folder the image was opened in.
        for n in items {
            if let Some(audio) = media_kind(self, n) {
                self.open_media(n, audio);
            } else if shown_inside(self, n) {
                let parent = self.fs.node(n).parent;
                let list: Vec<NodeId> = match parent {
                    Some(d) => {
                        let mut v: Vec<NodeId> = self.fs.children(d).iter().copied().filter(|c| shown_inside(self, *c)).collect();
                        v.sort_by_key(|c| self.fs.node(*c).name.to_lowercase());
                        v
                    }
                    None => vec![n],
                };
                let index = list.iter().position(|c| *c == n).unwrap_or(0);
                self.new_win(WinKind::Image { list, index });
            } else {
                self.open_in_system(n);
            }
        }
    }

    /// The new window plays aloud; every other player goes quiet (plan 8.5).
    fn open_media(&mut self, node: NodeId, audio: bool) {
        for w in self.windows.iter_mut() {
            if let WinKind::Media { muted, .. } = &mut w.kind {
                *muted = true;
            }
        }
        self.new_win(WinKind::Media { node, audio, muted: false, pinned: false });
    }

    pub(crate) fn win_mute(&mut self, id: WinId) {
        if let Some(Win { kind: WinKind::Media { muted, .. }, .. }) = self.win_mut(id) {
            *muted = !*muted;
        }
    }

    pub(crate) fn win_pin(&mut self, id: WinId) {
        if let Some(Win { kind: WinKind::Media { pinned, .. }, .. }) = self.win_mut(id) {
            *pinned = !*pinned;
        }
    }

    pub(crate) fn win_mut(&mut self, id: WinId) -> Option<&mut Win> {
        self.windows.iter_mut().find(|w| w.id == id)
    }

    pub(crate) fn close_win(&mut self, id: WinId) {
        self.windows.retain(|w| w.id != id);
    }

    pub(crate) fn win_step(&mut self, id: WinId, delta: i64) {
        let Some(w) = self.win_mut(id) else { return };
        match &mut w.kind {
            WinKind::Image { list, index } => {
                if !list.is_empty() {
                    *index = (*index as i64 + delta).rem_euclid(list.len() as i64) as usize;
                }
            }
            WinKind::Media { .. } => {}
            WinKind::Gallery { items, page, .. } => {
                let pages = items.len().div_ceil(GALLERY_PAGE).max(1);
                *page = (*page as i64 + delta).clamp(0, pages as i64 - 1) as usize;
            }
        }
    }

    /// "zvlášť" on a gallery tile (plan 8.4): an image gets its own window, stepping through the
    /// gallery's images; anything else goes to the system.
    pub(crate) fn open_separately(&mut self, id: WinId, n: NodeId) {
        let list: Vec<NodeId> = match self.windows.iter().find(|w| w.id == id).map(|w| &w.kind) {
            Some(WinKind::Gallery { items, .. }) => items.iter().copied().filter(|c| shown_inside(self, *c)).collect(),
            _ => vec![],
        };
        if let Some(audio) = media_kind(self, n) {
            self.open_media(n, audio);
        } else if shown_inside(self, n) {
            let index = list.iter().position(|c| *c == n).unwrap_or(0);
            let list = if list.is_empty() { vec![n] } else { list };
            self.new_win(WinKind::Image { list, index });
        } else {
            self.open_in_system(n);
        }
    }

    /// A click on a gallery tile toggles the mark in the source tab, if it still shows the same
    /// folder (plan 8.4).
    pub(crate) fn gallery_toggle(&mut self, id: WinId, n: NodeId) {
        let Some(Win { kind: WinKind::Gallery { origin: Some(o), .. }, .. }) = self.windows.iter().find(|w| w.id == id).cloned() else {
            return;
        };
        let same = self.tab(o.panel).id == o.tab && self.folder(o.panel).is_some_and(|pl| pl.dir == o.dir);
        if same {
            self.apply(crate::grammar::Intent::ToggleMark { panel: o.panel, node: n });
        } else {
            self.notice = Some(Msg::new("notice.gallery_elsewhere"));
        }
    }

    /// Marked in the gallery's source tab right now (yellow frame).
    pub fn gallery_marked(&self, id: WinId) -> Vec<NodeId> {
        match self.windows.iter().find(|w| w.id == id).map(|w| &w.kind) {
            Some(WinKind::Gallery { origin: Some(o), .. })
                if self.tab(o.panel).id == o.tab && self.folder(o.panel).is_some_and(|pl| pl.dir == o.dir) =>
            {
                self.marked(o.panel)
            }
            _ => vec![],
        }
    }

    /// "Otevřít v systému" in a viewer, or an image the viewer could not decode (plan 8.2).
    pub(crate) fn win_to_system(&mut self, id: WinId, failed: bool) {
        let Some(n) = self.windows.iter().find(|w| w.id == id).and_then(|w| w.image()) else { return };
        self.close_win(id);
        self.open_in_system(n);
        if failed && self.fs.is_local() {
            self.notice = Some(Msg::new("notice.handed_to_system").a("name", self.fs.node(n).name.clone()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grammar::Intent;
    use crate::text::Lang;

    fn images(m: &mut Model, n: usize) -> (NodeId, Vec<NodeId>) {
        let d = m.fs.create_dir(m.home, "Galerie", 0).unwrap();
        let v = (0..n).map(|i| m.fs.create_file(d, &format!("IMG_{i:04}.jpg"), 1, 0, None).unwrap()).collect();
        (d, v)
    }

    #[test]
    fn five_open_one_by_one_six_in_a_gallery() {
        let mut m = crate::practice_model(Lang::Cs);
        let (_, imgs) = images(&mut m, 6);
        m.apply(Intent::Open { panel: PanelId::Left, items: imgs[..5].to_vec() });
        assert_eq!(m.windows.len(), 5);
        assert!(m.windows.iter().all(|w| matches!(w.kind, WinKind::Image { .. })));
        m.apply(Intent::CloseAllWindows);
        m.apply(Intent::Open { panel: PanelId::Left, items: imgs.clone() });
        assert_eq!(m.windows.len(), 1);
        assert!(matches!(&m.windows[0].kind, WinKind::Gallery { items, .. } if items.len() == 6));
    }

    #[test]
    fn others_go_to_the_system_and_never_more_than_five() {
        let mut m = crate::practice_model(Lang::Cs);
        let d = m.fs.create_dir(m.home, "Pdf", 0).unwrap();
        let pdfs: Vec<NodeId> = (0..20).map(|i| m.fs.create_file(d, &format!("{i}.pdf"), 1, 0, None).unwrap()).collect();
        m.apply(Intent::Open { panel: PanelId::Left, items: pdfs[..2].to_vec() });
        assert!(m.windows.is_empty());
        assert_eq!(m.notice.as_ref().map(|n| n.key.as_str()), Some("notice.open_system_practice"));
        m.apply(Intent::Open { panel: PanelId::Left, items: pdfs });
        assert_eq!(m.windows.len(), 1, "twenty PDFs: one gallery");
    }

    #[test]
    fn arrows_step_through_the_folder_and_gallery_pages() {
        let mut m = crate::practice_model(Lang::Cs);
        let (_, imgs) = images(&mut m, 23);
        m.apply(Intent::Open { panel: PanelId::Left, items: vec![imgs[22]] });
        let id = m.windows[0].id;
        m.apply(Intent::WinStep { win: id, delta: 1 });
        assert_eq!(m.windows[0].image(), Some(imgs[0]));
        m.apply(Intent::CloseAllWindows);
        m.apply(Intent::Open { panel: PanelId::Left, items: imgs.clone() });
        let g = m.windows[0].id;
        for _ in 0..5 {
            m.apply(Intent::WinStep { win: g, delta: 1 });
        }
        assert!(matches!(m.windows[0].kind, WinKind::Gallery { page: 2, .. }));
        m.apply(Intent::GallerySeparately { win: g, node: imgs[3] });
        assert_eq!(m.windows.len(), 2);
        assert!(matches!(&m.windows[1].kind, WinKind::Image { list, index: 3 } if list.len() == 23));
    }

    #[test]
    fn the_newest_player_is_loud_the_others_quiet() {
        let mut m = crate::practice_model(Lang::Cs);
        let d = m.fs.create_dir(m.home, "Prehravani", 0).unwrap();
        let v: Vec<NodeId> = (0..3).map(|i| m.fs.create_file(d, &format!("{i}.mp4"), 1, 0, None).unwrap()).collect();
        let song = m.fs.create_file(d, "pisen.mp3", 1, 0, None).unwrap();
        m.apply(Intent::Open { panel: PanelId::Left, items: v.clone() });
        let muted: Vec<bool> = m.windows.iter().map(|w| matches!(w.kind, WinKind::Media { muted: true, .. })).collect();
        assert_eq!(muted, vec![true, true, false]);
        m.apply(Intent::Open { panel: PanelId::Left, items: vec![song] });
        assert!(matches!(m.windows[3].kind, WinKind::Media { audio: true, muted: false, .. }));
        assert!(matches!(m.windows[2].kind, WinKind::Media { muted: true, .. }));
        let id = m.windows[2].id;
        m.apply(Intent::WinMute { win: id });
        m.apply(Intent::WinPin { win: id });
        assert!(matches!(m.windows[2].kind, WinKind::Media { muted: false, pinned: true, .. }));
        // Without libmpv videos go to the system.
        m.media_off = true;
        m.apply(Intent::CloseAllWindows);
        m.apply(Intent::Open { panel: PanelId::Left, items: vec![v[0]] });
        assert!(m.windows.is_empty());
    }

    #[test]
    fn gallery_clicks_toggle_marks_in_the_source_folder() {
        let mut m = crate::practice_model(Lang::Cs);
        let (d, imgs) = images(&mut m, 8);
        m.apply(Intent::EnterDir { panel: PanelId::Left, node: d });
        m.apply(Intent::Open { panel: PanelId::Left, items: imgs.clone() });
        let g = m.windows[0].id;
        m.apply(Intent::GalleryToggle { win: g, node: imgs[2] });
        assert_eq!(m.marked(PanelId::Left), vec![imgs[2]]);
        assert_eq!(m.gallery_marked(g), vec![imgs[2]]);
        // The panel went elsewhere: clicks no longer change anything there.
        m.apply(Intent::EnterDir { panel: PanelId::Left, node: m.home });
        m.apply(Intent::GalleryToggle { win: g, node: imgs[3] });
        assert!(m.gallery_marked(g).is_empty());
    }
}
