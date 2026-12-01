//! F0 / S4: frame time of the UI over a folder with 100 000 rows and a flat view of 200 000
//! files, measured headless (layout and tessellation on the CPU, no GPU). Prints percentiles.
//!
//!   cargo run --release -p commander-ui --example frame_time

use commander_core::fs::{MemFs, RootKind};
use commander_core::grammar::Intent;
use commander_core::model::{Model, PanelId};
use commander_core::text::Lang;
use commander_ui::{CommanderUi, Prefs};
use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};
use std::time::Instant;

fn world(n: usize) -> (Model, u32, u32) {
    let mut fs = MemFs::new();
    let home = fs.add_root("Domů", RootKind::Home, 0);
    let big = fs.create_dir(home, "Velká", 0).unwrap();
    for i in 0..n {
        fs.create_file(big, &format!("IMG_{i:06}.jpg"), 3_000_000, 1_700_000_000 + i as i64, None).unwrap();
    }
    let deep = fs.create_dir(home, "Hluboko", 0).unwrap();
    for d in 0..200 {
        let sub = fs.create_dir(deep, &format!("slozka-{d:03}"), 0).unwrap();
        for i in 0..1000 {
            fs.create_file(sub, &format!("f{i:04}.jpg"), 1000, 0, None).unwrap();
        }
    }
    let m = Model::new(fs, home, commander_core::sample::clock(), Lang::Cs);
    (m, big, deep)
}

fn pct(v: &mut [f64], p: f64) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[((v.len() as f64 - 1.0) * p) as usize]
}

fn main() {
    let t0 = Instant::now();
    let (mut m, big, deep) = world(100_000);
    println!("build tree: {:.1} s", t0.elapsed().as_secs_f64());
    m.apply(Intent::PlaceTo { panel: PanelId::Left, place: big });
    m.apply(Intent::PlaceTo { panel: PanelId::Right, place: deep });
    let t = Instant::now();
    m.apply(Intent::Flat { panel: PanelId::Right, enter: None });
    let rows = m.rows(PanelId::Right).len();
    println!("flat view of {rows} files: {:.0} ms", t.elapsed().as_secs_f64() * 1000.0);
    let mut ui = CommanderUi::new(m, Prefs { tour_done: true, ..Default::default() });
    let ctx = egui::Context::default();
    let mut time = 0.0;
    let mut frame = |ui: &mut CommanderUi, events: Vec<Event>| -> f64 {
        time += 1.0 / 60.0;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 860.0))),
            time: Some(time),
            events,
            ..Default::default()
        };
        let s = Instant::now();
        let mut out = ctx.run_ui(input, |eui| ui.show(eui));
        let _ = ctx.tessellate(std::mem::take(&mut out.shapes), out.pixels_per_point);
        out.textures_delta.clear();
        s.elapsed().as_secs_f64() * 1000.0
    };
    for _ in 0..3 {
        frame(&mut ui, vec![]);
    }
    // idle frames
    let mut idle: Vec<f64> = (0..60).map(|_| frame(&mut ui, vec![])).collect();
    // painting over rows of the 100 000 row panel
    let x = 400.0;
    let mut paint = vec![];
    paint.push(frame(&mut ui, vec![Event::PointerMoved(Pos2::new(x, 200.0))]));
    paint.push(frame(
        &mut ui,
        vec![Event::PointerButton { pos: Pos2::new(x, 200.0), button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }],
    ));
    for i in 0..120 {
        paint.push(frame(&mut ui, vec![Event::PointerMoved(Pos2::new(x, 200.0 + i as f32 * 5.0))]));
    }
    paint.push(frame(
        &mut ui,
        vec![Event::PointerButton { pos: Pos2::new(x, 800.0), button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE }],
    ));
    // dragging a command over both panels
    let mut dragging = vec![];
    let chip = ui.chip_rect(commander_ui::ActionId::Copy).unwrap().center();
    dragging.push(frame(&mut ui, vec![Event::PointerMoved(chip)]));
    dragging.push(frame(
        &mut ui,
        vec![Event::PointerButton { pos: chip, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }],
    ));
    for i in 0..120 {
        let p = Pos2::new(200.0 + i as f32 * 9.0, 400.0);
        dragging.push(frame(&mut ui, vec![Event::PointerMoved(p)]));
    }
    println!("marked after painting: {}", ui.model.marked(PanelId::Left).len());
    for (name, v) in [("idle", &mut idle), ("painting", &mut paint), ("dragging a command", &mut dragging)] {
        println!("{name:>20}: p50 {:.1} ms, p95 {:.1} ms, max {:.1} ms", pct(v, 0.5), pct(v, 0.95), pct(v, 1.0));
    }
}
