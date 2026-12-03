//! One libmpv player per video or sound window (plan 8.5); frames become textures.

use commander_core::open::WinId;
use commander_platform::media::{Cmd, Player};
use commander_ui::windows::{MediaCmd, MediaSource, MediaView};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

struct Slot {
    player: Option<Player>,
    texture: Option<egui::TextureHandle>,
    muted: bool,
}

pub struct Players {
    slots: HashMap<WinId, Slot>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl Players {
    pub fn new(wake: Arc<dyn Fn() + Send + Sync>) -> Players {
        Players { slots: HashMap::new(), wake }
    }
}

impl MediaSource for Players {
    fn view(&mut self, ctx: &egui::Context, win: WinId, path: &Path, muted: bool) -> MediaView {
        let wake = self.wake.clone();
        let slot = self.slots.entry(win).or_insert_with(|| Slot {
            player: Player::open(&Player::path(path), muted, wake).ok(),
            texture: None,
            muted,
        });
        let Some(p) = &slot.player else {
            return MediaView { texture: None, time: 0.0, duration: 0.0, paused: true, volume: 100.0, failed: true };
        };
        if slot.muted != muted {
            p.send(Cmd::Mute(muted));
            slot.muted = muted;
        }
        if let Some(f) = p.take_frame() {
            let img = egui::ColorImage::from_rgba_unmultiplied([f.width, f.height], &f.rgba);
            match &mut slot.texture {
                Some(t) if t.resolution() == [f.width, f.height] => t.set(img, egui::TextureOptions::LINEAR),
                _ => slot.texture = Some(ctx.load_texture(format!("cm-video-{win}"), img, egui::TextureOptions::LINEAR)),
            }
        }
        let st = p.state();
        MediaView {
            texture: slot.texture.clone(),
            time: st.time,
            duration: st.duration,
            paused: st.paused,
            volume: st.volume,
            failed: st.failed,
        }
    }

    fn control(&mut self, win: WinId, c: MediaCmd) {
        if let Some(p) = self.slots.get(&win).and_then(|s| s.player.as_ref()) {
            p.send(match c {
                MediaCmd::TogglePause => Cmd::TogglePause,
                MediaCmd::Seek(t) => Cmd::Seek(t),
                MediaCmd::Volume(v) => Cmd::Volume(v),
            });
        }
    }

    fn retain(&mut self, alive: &[WinId]) {
        self.slots.retain(|w, _| alive.contains(w));
    }
}
