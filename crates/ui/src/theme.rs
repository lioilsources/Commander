//! The single theme (plan 11.1) and fonts (11.2).

use egui::{Color32, FontData, FontDefinitions, FontFamily, FontId};
use std::sync::Arc;

pub const BLUE: Color32 = Color32::from_rgb(0x00, 0x00, 0xAA);
pub const CYAN_TEXT: Color32 = Color32::from_rgb(0x55, 0xFF, 0xFF);
pub const WHITE: Color32 = Color32::WHITE;
pub const YELLOW: Color32 = Color32::from_rgb(0xFF, 0xFF, 0x55);
pub const TEAL: Color32 = Color32::from_rgb(0x00, 0xAA, 0xAA);
pub const TEAL_DARK: Color32 = Color32::from_rgb(0x00, 0x88, 0x88);
pub const TEAL_LIGHT: Color32 = Color32::from_rgb(0x33, 0xBB, 0xBB);
pub const BLACK: Color32 = Color32::BLACK;
pub const GREY: Color32 = Color32::from_rgb(0xAA, 0xAA, 0xAA);
pub const GREY_DARK: Color32 = Color32::from_rgb(0x6F, 0x6F, 0x6F);
pub const RED: Color32 = Color32::from_rgb(0xAA, 0x00, 0x00);
pub const VIEWER_BG: Color32 = Color32::from_rgb(0x1E, 0x1E, 0x1E);
pub const BLUE_HOVER: Color32 = Color32::from_rgb(0x1A, 0x1A, 0xB8);
pub const BLUE_LINE: Color32 = Color32::from_rgb(0x33, 0x33, 0xBB);
pub const BLUE_DIM: Color32 = Color32::from_rgb(0x88, 0x88, 0xCC);

/// Base sizes in points (plan 11.2).
pub const TEXT: f32 = 15.0;
pub const SMALL: f32 = 13.0;
pub const ROW: f32 = 30.0;
pub const PLACES_W: f32 = 148.0;
pub const ACTIONS_W: f32 = 268.0;
pub const QUEUE_H: f32 = 40.0;
pub const TABS_H: f32 = 32.0;
pub const LOC_H: f32 = 40.0;
pub const CHIPS_H: f32 = 34.0;
pub const HEAD_H: f32 = 26.0;
pub const CHIP_W: f32 = 122.0;
pub const CHIP_H: f32 = 48.0;
pub const CHECK_W: f32 = 28.0;
pub const SHELF_W: f32 = 520.0;
pub const SHELF_H: f32 = 320.0;
pub const FORM_W: f32 = 280.0;

pub fn font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut defs = FontDefinitions::default();
    defs.font_data.insert("inter".into(), Arc::new(FontData::from_static(include_bytes!("../../../assets/fonts/Inter-Regular.ttf"))));
    defs.font_data.insert("inter-bold".into(), Arc::new(FontData::from_static(include_bytes!("../../../assets/fonts/Inter-Bold.ttf"))));
    // Inter first; egui's bundled fonts stay as fallback for symbols.
    if let Some(v) = defs.families.get_mut(&FontFamily::Proportional) {
        v.insert(0, "inter".into());
    }
    let mut boldf = vec!["inter-bold".to_string()];
    boldf.extend(defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default().into_iter().skip(1));
    defs.families.insert(FontFamily::Name("bold".into()), boldf);
    ctx.set_fonts(defs);
}
