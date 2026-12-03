//! The settings form attached to an action chip (plan 6.1): presets on top, properties below.
//! Changes apply at once; nothing is confirmed.

use crate::draw::{button, text_w, toggle, txt};
use crate::theme::*;
use crate::{ActionId, Click, CommanderUi, HitKind};
use commander_core::filter::{FilterSpec, Group};
use commander_core::grammar::Intent;
use commander_core::settings::*;
use egui::{Align2, Color32, Id, LayerId, Order, Rect, Stroke, StrokeKind, pos2, vec2};

type Apply = Box<dyn Fn(&AllSettings, String) -> AllSettings>;

enum Row {
    Title(String),
    Radio { label: String, on: bool, set: AllSettings, warn: bool },
    Sep,
    Label(String),
    Toggle { label: String, on: bool, set: AllSettings, warn: bool },
    Text { key: &'static str, value: String, apply: Apply },
    Grid { file_mode: u32 },
    Warn(String),
    Ok,
}

fn height(r: &Row) -> f32 {
    match r {
        Row::Title(_) => 28.0,
        Row::Radio { .. } => 25.0,
        Row::Sep => 10.0,
        Row::Label(_) => 22.0,
        Row::Toggle { label, .. } => {
            if label.chars().count() > 26 {
                46.0
            } else {
                32.0
            }
        }
        Row::Text { .. } => 32.0,
        Row::Grid { .. } => 4.0 * 24.0 + 4.0,
        Row::Warn(_) => 40.0,
        Row::Ok => 38.0,
    }
}

fn with(s: &AllSettings, f: impl FnOnce(&mut AllSettings)) -> AllSettings {
    let mut n = s.clone();
    f(&mut n);
    n
}

fn rows(ui: &CommanderUi, a: ActionId) -> Vec<Row> {
    let st = &ui.model.settings;
    let t = |k: &str| ui.t(k);
    let warn = |k: &str| format!("{} ⚠", ui.t(k));
    let mut v = vec![Row::Title(t(a.key()))];
    match a {
        ActionId::Copy | ActionId::Move => {
            let cur = if a == ActionId::Copy { &st.copy } else { &st.mv };
            v.push(Row::Label(t("prop.on_conflict")));
            for p in TransferSettings::presets() {
                let danger = p.value.is_dangerous();
                let set = with(st, |n| if a == ActionId::Copy { n.copy = p.value.clone() } else { n.mv = p.value.clone() });
                v.push(Row::Radio { label: if danger { warn(p.key) } else { t(p.key) }, on: *cur == p.value, set, warn: danger });
            }
        }
        ActionId::Sync => {
            let key = st.sync.preset_key();
            for p in SyncSettings::presets() {
                let danger = p.value.is_dangerous();
                let set = with(st, |n| n.sync = SyncSettings { include_hidden: st.sync.include_hidden, ..p.value.clone() });
                v.push(Row::Radio { label: if danger { warn(p.key) } else { t(p.key) }, on: key == p.key, set, warn: danger });
            }
            v.push(Row::Radio { label: t("preset.custom"), on: key == "preset.custom", set: st.clone(), warn: false });
            v.push(Row::Sep);
            let sy = &st.sync;
            v.push(Row::Toggle {
                label: t("prop.update_changed"),
                on: sy.update_changed,
                set: with(st, |n| n.sync.update_changed = !sy.update_changed),
                warn: false,
            });
            v.push(Row::Toggle {
                label: warn("prop.delete_extra"),
                on: sy.delete_extra,
                set: with(st, |n| n.sync.delete_extra = !sy.delete_extra),
                warn: true,
            });
            v.push(Row::Toggle {
                label: warn("prop.overwrite_newer"),
                on: sy.overwrite_newer,
                set: with(st, |n| n.sync.overwrite_newer = !sy.overwrite_newer),
                warn: true,
            });
            v.push(Row::Toggle {
                label: t("prop.include_hidden"),
                on: sy.include_hidden,
                set: with(st, |n| n.sync.include_hidden = !sy.include_hidden),
                warn: false,
            });
        }
        ActionId::Filter => {
            for (g, gk) in [(Group::Kind, "group.kind"), (Group::Time, "group.time"), (Group::Size, "group.size")] {
                v.push(Row::Label(t(gk)));
                for f in FilterSpec::ALL.iter().filter(|f| f.group() == g) {
                    let key = filter_key(*f);
                    let long = format!("{key}.long");
                    let label = if commander_core::text::has(ui.model.lang, &long) { t(&long) } else { t(key) };
                    v.push(Row::Radio { label, on: st.filter == *f, set: with(st, |n| n.filter = *f), warn: false });
                }
            }
        }
        ActionId::Shelve => {
            for p in ShelveSettings::presets() {
                v.push(Row::Radio {
                    label: t(p.key),
                    on: st.shelve == p.value,
                    set: with(st, |n| n.shelve = p.value.clone()),
                    warn: false,
                });
            }
        }
        ActionId::NewFolder => {
            v.push(Row::Label(t("prop.name")));
            for p in FolderName::presets() {
                v.push(Row::Radio {
                    label: t(p.key),
                    on: st.new_folder == p.value,
                    set: with(st, |n| n.new_folder = p.value.clone()),
                    warn: false,
                });
            }
            let custom = matches!(st.new_folder, FolderName::Custom(_));
            let text = match &st.new_folder {
                FolderName::Custom(s) => s.clone(),
                _ => String::new(),
            };
            v.push(Row::Radio {
                label: t("prop.custom_text"),
                on: custom,
                set: with(st, |n| n.new_folder = FolderName::Custom(text.clone())),
                warn: false,
            });
            if custom {
                v.push(Row::Text {
                    key: "newfolder",
                    value: text,
                    apply: Box::new(|s, x| with(s, |n| n.new_folder = FolderName::Custom(x))),
                });
            }
        }
        ActionId::Pack => {
            let key = st.pack.preset_key();
            for p in PackSettings::presets() {
                let set = with(st, |n| {
                    n.pack.format = p.value.format;
                    n.pack.compression = p.value.compression;
                });
                let on = st.pack.format == p.value.format && st.pack.compression == p.value.compression;
                v.push(Row::Radio { label: t(p.key), on, set, warn: false });
            }
            let _ = key;
            v.push(Row::Sep);
            let pk = &st.pack;
            v.push(Row::Label(format!("{}: {}", t("prop.format"), if pk.format == ArchiveFormat::Zip { "ZIP" } else { "TAR.GZ" })));
            for (c, k) in [
                (Compression::None, "compression.none"),
                (Compression::Fast, "compression.fast"),
                (Compression::Normal, "compression.normal"),
                (Compression::Smallest, "compression.smallest"),
            ] {
                v.push(Row::Radio {
                    label: format!("{}: {}", t("prop.compression"), t(k)),
                    on: pk.compression == c,
                    set: with(st, |n| n.pack.compression = c),
                    warn: false,
                });
            }
            let next_name = match pk.name {
                ArchiveName::Auto => ArchiveName::AutoWithDate,
                ArchiveName::AutoWithDate => ArchiveName::Custom(String::new()),
                ArchiveName::Custom(_) => ArchiveName::Auto,
            };
            let name_label = match &pk.name {
                ArchiveName::Auto => t("name.auto"),
                ArchiveName::AutoWithDate => t("name.with_date"),
                ArchiveName::Custom(_) => t("prop.custom_text"),
            };
            v.push(Row::Toggle {
                label: format!("{}: {name_label}", t("prop.name")),
                on: pk.name != ArchiveName::Auto,
                set: with(st, |n| n.pack.name = next_name),
                warn: false,
            });
            if let ArchiveName::Custom(x) = &pk.name {
                v.push(Row::Text {
                    key: "pack",
                    value: x.clone(),
                    apply: Box::new(|s, x| with(s, |n| n.pack.name = ArchiveName::Custom(x))),
                });
            }
            let other = pk.output == PackOutput::OtherPanel;
            v.push(Row::Toggle {
                label: format!("{}: {}", t("prop.into"), t(if other { "output.other" } else { "output.here" })),
                on: other,
                set: with(st, |n| n.pack.output = if other { PackOutput::Here } else { PackOutput::OtherPanel }),
                warn: false,
            });
            v.push(Row::Toggle {
                label: warn("prop.trash_originals"),
                on: pk.trash_originals,
                set: with(st, |n| n.pack.trash_originals = !pk.trash_originals),
                warn: true,
            });
        }
        ActionId::Unpack => {
            let u = &st.unpack;
            v.push(Row::Label(t("prop.into")));
            for (i, k) in [
                (UnpackInto::OwnFolderHere, "unpack.own_here"),
                (UnpackInto::DirectlyHere, "unpack.directly"),
                (UnpackInto::OwnFolderOtherPanel, "unpack.own_other"),
            ] {
                v.push(Row::Radio { label: t(k), on: u.into == i, set: with(st, |n| n.unpack.into = i), warn: false });
            }
            v.push(Row::Label(t("prop.on_conflict")));
            for (c, k) in [
                (OnConflict::KeepBoth, "conflict.keep_both"),
                (OnConflict::Skip, "conflict.skip"),
                (OnConflict::Replace, "conflict.replace"),
            ] {
                let danger = c == OnConflict::Replace;
                v.push(Row::Radio {
                    label: if danger { warn(k) } else { t(k) },
                    on: u.on_conflict == c,
                    set: with(st, |n| n.unpack.on_conflict = c),
                    warn: danger,
                });
            }
            v.push(Row::Toggle {
                label: warn("prop.trash_archive"),
                on: u.trash_archive,
                set: with(st, |n| n.unpack.trash_archive = !u.trash_archive),
                warn: true,
            });
        }
        // Windows (plan 6.16): one switch, "Jen pro čtení"; the worker maps it to the read-only flag.
        ActionId::Perms if cfg!(windows) => {
            let ro = st.perms.spec.modes().is_some_and(|(f, _)| f & 0o200 == 0);
            v.push(Row::Toggle {
                label: t("perm.readonly"),
                on: ro,
                set: with(st, |n| {
                    n.perms.spec = if ro {
                        PermSpec::Exact { file_mode: 0o644, dir_mode: 0o755 }
                    } else {
                        PermSpec::Exact { file_mode: 0o444, dir_mode: 0o555 }
                    }
                }),
                warn: false,
            });
            let pr = &st.perms;
            v.push(Row::Toggle {
                label: warn("prop.recursive"),
                on: pr.recursive,
                set: with(st, |n| n.perms.recursive = !pr.recursive),
                warn: true,
            });
        }
        ActionId::Perms => {
            let key = st.perms.preset_key();
            for p in PermSettings::presets() {
                let set = with(st, |n| n.perms.spec = p.value.spec);
                v.push(Row::Radio { label: t(p.key), on: key == p.key || st.perms.spec == p.value.spec, set, warn: false });
            }
            let (f, d) = st.perms.spec.modes().unwrap_or((0o644, 0o755));
            let custom = matches!(st.perms.spec, PermSpec::Exact { .. });
            v.push(Row::Radio {
                label: t("preset.custom"),
                on: custom,
                set: with(st, |n| n.perms.spec = PermSpec::Exact { file_mode: f, dir_mode: d }),
                warn: false,
            });
            v.push(Row::Sep);
            v.push(Row::Grid { file_mode: f });
            v.push(Row::Text {
                key: "perms",
                value: format!("{f:o}"),
                apply: Box::new(|s, x| match u32::from_str_radix(x.trim(), 8) {
                    Ok(m) if m <= 0o777 => {
                        let dm = m | ((m & 0o444) >> 2);
                        with(s, |n| n.perms.spec = PermSpec::Exact { file_mode: m, dir_mode: dm })
                    }
                    _ => s.clone(),
                }),
            });
            let pr = &st.perms;
            v.push(Row::Toggle {
                label: warn("prop.recursive"),
                on: pr.recursive,
                set: with(st, |n| n.perms.recursive = !pr.recursive),
                warn: true,
            });
            if f & 0o400 == 0 {
                v.push(Row::Warn(t("hint.perm_unreadable")));
                v.push(Row::Toggle {
                    label: t("perm.ack"),
                    on: pr.ack_owner_unreadable,
                    set: with(st, |n| n.perms.ack_owner_unreadable = !pr.ack_owner_unreadable),
                    warn: false,
                });
            }
        }
        ActionId::Owner => {
            let o = &st.owner;
            // Filled from the system on a real disk; "beze změny" first (plan 6.16).
            let acc = &ui.model.accounts;
            let users: Vec<Option<&str>> = std::iter::once(None).chain(acc.users.iter().map(|u| Some(u.as_str()))).collect();
            let groups: Vec<Option<&str>> = std::iter::once(None).chain(acc.groups.iter().map(|g| Some(g.as_str()))).collect();
            let cycle = |cur: &Option<String>, list: &[Option<&str>]| {
                let i = list.iter().position(|x| x.map(|s| s.to_string()) == *cur).unwrap_or(0);
                list[(i + 1) % list.len()].map(|s| s.to_string())
            };
            let show = |x: &Option<String>| x.clone().unwrap_or_else(|| t("owner.unchanged"));
            v.push(Row::Toggle {
                label: format!("{}: {}", t("prop.user"), show(&o.user)),
                on: o.user.is_some(),
                set: with(st, |n| n.owner.user = cycle(&o.user, &users)),
                warn: false,
            });
            v.push(Row::Toggle {
                label: format!("{}: {}", t("prop.group"), show(&o.group)),
                on: o.group.is_some(),
                set: with(st, |n| n.owner.group = cycle(&o.group, &groups)),
                warn: false,
            });
            v.push(Row::Toggle {
                label: warn("prop.recursive"),
                on: o.recursive,
                set: with(st, |n| n.owner.recursive = !o.recursive),
                warn: true,
            });
        }
        _ => {}
    }
    v.push(Row::Ok);
    v
}

pub(crate) fn form(s: &mut CommanderUi, ctx: &egui::Context, a: ActionId) {
    let Some(chip) = s.frame.chip_rects.get(&a).copied() else { return };
    let rows = rows(s, a);
    let h: f32 = rows.iter().map(height).sum::<f32>() + 20.0;
    let main = s.frame.main;
    // Column A opens to the left, column B to the right, so the chip stays visible.
    let left_col = chip.center().x < s.frame.chip_rects.values().map(|r| r.center().x).fold(f32::MIN, f32::max) - 1.0;
    let x = if left_col { chip.left() - FORM_W - 10.0 } else { chip.right() + 10.0 };
    let y = chip.top().min(main.bottom() - QUEUE_H - h - 6.0).max(main.top() + 6.0);
    let r = Rect::from_min_size(pos2(x, y), vec2(FORM_W, h));
    s.frame.form = Some(r);
    let p = ctx.layer_painter(LayerId::new(Order::Foreground, Id::unique("cm-form")));
    p.rect_filled(r.translate(vec2(0.0, 8.0)), 9.0, Color32::from_black_alpha(110));
    p.rect_filled(r, 9.0, GREY);
    p.rect_stroke(r, 9.0, Stroke::new(2.0, BLACK), StrokeKind::Inside);
    s.frame.hits.push(crate::Hit { rect: r, kind: HitKind::Absorb });
    let mut y = r.top() + 10.0;
    let x0 = r.left() + 12.0;
    let w = r.width() - 24.0;
    for row in rows {
        let hh = height(&row);
        let rr = Rect::from_min_size(pos2(x0, y), vec2(w, hh));
        match row {
            Row::Title(t) => {
                txt(&p, rr.left_center(), Align2::LEFT_CENTER, &t, bold(TEXT + 1.0), BLACK);
            }
            Row::Label(t) => {
                txt(&p, rr.left_center(), Align2::LEFT_CENTER, &t, bold(SMALL), Color32::from_gray(0x22));
            }
            Row::Radio { label, on, set, warn } => {
                let c = pos2(rr.left() + 8.0, rr.center().y);
                p.circle_stroke(c, 7.0, Stroke::new(2.0, BLACK));
                if on {
                    p.circle_filled(c, 3.5, BLACK);
                }
                txt(
                    &p,
                    pos2(rr.left() + 24.0, rr.center().y),
                    Align2::LEFT_CENTER,
                    &label,
                    if on { bold(TEXT) } else { font(TEXT) },
                    if warn { RED } else { BLACK },
                );
                s.frame.hits.push(crate::Hit { rect: rr, kind: HitKind::Click(Click::I(Intent::SetSettings(Box::new(set)))) });
            }
            Row::Sep => {
                p.line_segment(
                    [pos2(rr.left(), rr.center().y), pos2(rr.right(), rr.center().y)],
                    Stroke::new(2.0, Color32::from_gray(0x77)),
                );
            }
            Row::Toggle { label, on, set, warn } => {
                toggle(&p, rr, &label, on, warn);
                s.frame.hits.push(crate::Hit { rect: rr, kind: HitKind::Click(Click::I(Intent::SetSettings(Box::new(set)))) });
            }
            Row::Warn(t) => {
                let g = p.layout(t, bold(SMALL), RED, rr.width());
                p.galley(rr.min, g, RED);
            }
            Row::Grid { file_mode } => {
                let cols = [s.t("perm.read"), s.t("perm.write"), s.t("perm.exec")];
                let rows_l = [s.t("perm.row_owner"), s.t("perm.row_group"), s.t("perm.row_others")];
                let cw = (rr.width() - 86.0) / 3.0;
                for (ci, c) in cols.iter().enumerate() {
                    txt(&p, pos2(rr.left() + 86.0 + cw * (ci as f32 + 0.5), rr.top() + 10.0), Align2::CENTER_CENTER, c, bold(SMALL), BLACK);
                }
                for (ri, rl) in rows_l.iter().enumerate() {
                    let yy = rr.top() + 24.0 * (ri as f32 + 1.0) + 10.0;
                    txt(&p, pos2(rr.left(), yy), Align2::LEFT_CENTER, rl, font(SMALL), BLACK);
                    for ci in 0..3 {
                        let bit = 1u32 << (8 - (ri * 3 + ci));
                        let on = file_mode & bit != 0;
                        let br = Rect::from_center_size(pos2(rr.left() + 86.0 + cw * (ci as f32 + 0.5), yy), vec2(18.0, 18.0));
                        p.rect_filled(br, 3.0, if on { BLUE } else { WHITE });
                        p.rect_stroke(br, 3.0, Stroke::new(2.0, BLACK), StrokeKind::Inside);
                        let nm = file_mode ^ bit;
                        let dm = nm | ((nm & 0o444) >> 2);
                        let set = with(&s.model.settings, |n| n.perms.spec = PermSpec::Exact { file_mode: nm, dir_mode: dm });
                        s.frame
                            .hits
                            .push(crate::Hit { rect: br.expand(3.0), kind: HitKind::Click(Click::I(Intent::SetSettings(Box::new(set)))) });
                    }
                }
            }
            Row::Text { key, value, apply } => {
                let fr = Rect::from_min_size(rr.min + vec2(0.0, 3.0), vec2(rr.width(), 26.0));
                s.frame.hits.push(crate::Hit { rect: fr, kind: HitKind::Absorb });
                let buf = s.form_text.entry(key).or_insert_with(|| value.clone());
                let mut b = buf.clone();
                let mut changed = false;
                egui::Area::new(Id::unique(("cm-form-text", key))).fixed_pos(fr.min).order(Order::Tooltip).movable(false).show(ctx, |ui| {
                    let resp = ui.add_sized(
                        fr.size(),
                        egui::TextEdit::singleline(&mut b).font(font(TEXT)).text_color(BLACK).background_color(WHITE),
                    );
                    changed = resp.changed();
                });
                if changed {
                    s.form_text.insert(key, b.clone());
                    let n = apply(&s.model.settings, b);
                    s.apply(Intent::SetSettings(Box::new(n)));
                }
            }
            Row::Ok => {
                let br = Rect::from_min_size(pos2(rr.right() - 56.0, rr.top() + 4.0), vec2(56.0, 30.0));
                button(&p, br, "✓", BLUE, WHITE);
                s.frame.hits.push(crate::Hit { rect: br, kind: HitKind::Click(Click::CloseForm) });
            }
        }
        y += hh;
    }
    let _ = text_w;
}
