//! commander-core: model, drag grammar, practice tree, operations and journal.
//! Knows nothing about the UI or the platform and builds for wasm32 (plan 12.1).

pub mod filter;
pub mod format;
pub mod fs;
pub mod grammar;
pub mod model;
pub mod ops;
pub mod sample;
pub mod settings;
pub mod text;

pub use grammar::{DragSource, DropTarget, Intent, Resolution, Tool, Verb, describe, resolve};
pub use model::{Model, PanelId};
pub use text::{Lang, Msg};

/// Commands that belong to later phases are grey with this sentence (plan F1 items 8 and 9).
pub fn phase_gate(src: &DragSource) -> Option<Msg> {
    match src {
        DragSource::Verb(Verb::Sync(_)) | DragSource::Tool(Tool::Perms(_)) | DragSource::Tool(Tool::Owner(_)) => {
            Some(Msg::new("hint.later"))
        }
        _ => None,
    }
}

/// A fresh model over the practice tree, both panels at home (plan 4.2: first start).
pub fn practice_model(lang: Lang) -> Model {
    let s = sample::build();
    Model::new(s.fs, s.home, sample::clock(), lang)
}
