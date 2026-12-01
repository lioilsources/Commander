//! Small vector icons, so nothing depends on symbol glyphs in the bundled font.

use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Copy,
    Move,
    Sync,
    Open,
    Shelve,
    Filter,
    SameType,
    Flat,
    Star,
    Plus,
    Rename,
    Pack,
    Unpack,
    Trash,
    More,
    Lock,
    Person,
    Home,
    Folder,
    Disk,
    Share,
    Gear,
    Down,
    Up,
}

fn tri(p: &Painter, a: Pos2, b: Pos2, c: Pos2, col: Color32) {
    p.add(Shape::convex_polygon(vec![a, b, c], col, Stroke::NONE));
}

/// Draws `icon` centred at `c` in a box of about 14 points.
pub fn icon(p: &Painter, icon: Icon, c: Pos2, col: Color32) {
    let s = Stroke::new(1.6, col);
    let r = |w: f32, h: f32| Rect::from_center_size(c, vec2(w, h));
    match icon {
        Icon::Copy => {
            p.rect_stroke(Rect::from_min_size(c + vec2(-6.0, -6.0), vec2(9.0, 10.0)), 1.5, s, StrokeKind::Middle);
            p.rect_filled(Rect::from_min_size(c + vec2(-2.0, -2.0), vec2(9.0, 10.0)), 1.5, col);
        }
        Icon::Move => {
            p.line_segment([c + vec2(-7.0, 0.0), c + vec2(4.0, 0.0)], Stroke::new(2.2, col));
            tri(p, c + vec2(2.0, -5.0), c + vec2(8.0, 0.0), c + vec2(2.0, 5.0), col);
        }
        Icon::Sync => {
            p.line_segment([c + vec2(-6.0, -3.0), c + vec2(4.0, -3.0)], s);
            tri(p, c + vec2(3.0, -6.5), c + vec2(7.5, -3.0), c + vec2(3.0, 0.5), col);
            p.line_segment([c + vec2(6.0, 3.0), c + vec2(-4.0, 3.0)], s);
            tri(p, c + vec2(-3.0, -0.5), c + vec2(-7.5, 3.0), c + vec2(-3.0, 6.5), col);
        }
        Icon::Open => tri(p, c + vec2(-5.0, -6.5), c + vec2(7.0, 0.0), c + vec2(-5.0, 6.5), col),
        Icon::Shelve => {
            p.line_segment([c + vec2(0.0, -7.0), c + vec2(0.0, 2.0)], Stroke::new(2.0, col));
            tri(p, c + vec2(-4.5, 0.0), c + vec2(0.0, 5.0), c + vec2(4.5, 0.0), col);
            p.line_segment([c + vec2(-7.0, 7.0), c + vec2(7.0, 7.0)], s);
        }
        Icon::Filter => {
            tri(p, c + vec2(-7.0, -6.0), c + vec2(7.0, -6.0), c + vec2(0.0, 2.0), col);
            p.line_segment([c + vec2(0.0, 1.0), c + vec2(0.0, 7.0)], Stroke::new(2.4, col));
        }
        Icon::SameType => {
            for (i, y) in [-5.0, 0.0, 5.0].iter().enumerate() {
                p.circle_filled(c + vec2(-5.5, *y), 1.6, col);
                let _ = i;
                p.line_segment([c + vec2(-2.0, *y), c + vec2(7.0, *y)], s);
            }
        }
        Icon::Flat => {
            for y in [-5.0, 0.0, 5.0] {
                p.line_segment([c + vec2(-7.0, y), c + vec2(7.0, y)], s);
            }
        }
        Icon::Star => {
            let pts: Vec<Pos2> = (0..10)
                .map(|i| {
                    let a = std::f32::consts::PI * (i as f32) / 5.0 - std::f32::consts::FRAC_PI_2;
                    let rr = if i % 2 == 0 { 7.5 } else { 3.2 };
                    c + vec2(a.cos() * rr, a.sin() * rr + 0.5)
                })
                .collect();
            p.add(Shape::closed_line(pts.clone(), Stroke::new(1.2, col)));
            p.add(Shape::convex_polygon(vec![pts[1], pts[3], pts[5], pts[7], pts[9]], col, Stroke::NONE));
            for i in 0..5 {
                p.add(Shape::convex_polygon(vec![pts[(i * 2 + 9) % 10], pts[i * 2], pts[(i * 2 + 1) % 10]], col, Stroke::NONE));
            }
        }
        Icon::Plus => {
            p.line_segment([c + vec2(-6.0, 0.0), c + vec2(6.0, 0.0)], Stroke::new(2.2, col));
            p.line_segment([c + vec2(0.0, -6.0), c + vec2(0.0, 6.0)], Stroke::new(2.2, col));
        }
        Icon::Rename => {
            p.line_segment([c + vec2(-6.0, 6.0), c + vec2(5.0, -5.0)], Stroke::new(3.0, col));
            p.line_segment([c + vec2(-7.0, 7.5), c + vec2(7.0, 7.5)], Stroke::new(1.2, col));
        }
        Icon::Pack => {
            p.rect_filled(r(13.0, 11.0).translate(vec2(0.0, 1.5)), 1.5, col);
            p.line_segment([c + vec2(-1.5, -4.0), c + vec2(-1.5, 7.0)], Stroke::new(1.2, Color32::from_gray(0xAA)));
            p.line_segment([c + vec2(-7.0, -6.0), c + vec2(7.0, -6.0)], s);
        }
        Icon::Unpack => {
            p.rect_stroke(r(13.0, 10.0).translate(vec2(0.0, 2.0)), 1.5, s, StrokeKind::Middle);
            p.line_segment([c + vec2(-6.5, -3.0), c + vec2(-9.0, -7.0)], s);
            p.line_segment([c + vec2(6.5, -3.0), c + vec2(9.0, -7.0)], s);
        }
        Icon::Trash => {
            p.rect_stroke(Rect::from_min_size(c + vec2(-5.0, -4.0), vec2(10.0, 11.0)), 1.5, s, StrokeKind::Middle);
            p.line_segment([c + vec2(-7.0, -5.5), c + vec2(7.0, -5.5)], s);
            p.line_segment([c + vec2(-2.0, -7.5), c + vec2(2.0, -7.5)], s);
            p.line_segment([c + vec2(-1.6, -1.0), c + vec2(-1.6, 4.5)], Stroke::new(1.2, col));
            p.line_segment([c + vec2(1.6, -1.0), c + vec2(1.6, 4.5)], Stroke::new(1.2, col));
        }
        Icon::More => {
            for x in [-5.0, 0.0, 5.0] {
                p.circle_filled(c + vec2(x, 1.0), 1.9, col);
            }
        }
        Icon::Lock => {
            p.rect_filled(Rect::from_min_size(c + vec2(-6.0, -1.0), vec2(12.0, 9.0)), 1.5, col);
            p.circle_stroke(c + vec2(0.0, -2.5), 4.0, s);
        }
        Icon::Person => {
            p.circle_filled(c + vec2(0.0, -3.5), 3.5, col);
            p.add(Shape::convex_polygon(
                vec![c + vec2(-6.5, 7.5), c + vec2(-4.0, 1.5), c + vec2(4.0, 1.5), c + vec2(6.5, 7.5)],
                col,
                Stroke::NONE,
            ));
        }
        Icon::Home => {
            tri(p, c + vec2(-7.0, -0.5), c + vec2(0.0, -7.0), c + vec2(7.0, -0.5), col);
            p.rect_filled(Rect::from_min_size(c + vec2(-5.0, -1.0), vec2(10.0, 8.0)), 0.0, col);
        }
        Icon::Folder => {
            p.rect_filled(Rect::from_min_size(c + vec2(-7.0, -4.0), vec2(14.0, 10.0)), 1.5, col);
            p.rect_filled(Rect::from_min_size(c + vec2(-7.0, -6.0), vec2(6.0, 3.0)), 1.0, col);
        }
        Icon::Disk => {
            p.rect_stroke(r(14.0, 9.0), 2.0, s, StrokeKind::Middle);
            p.circle_filled(c + vec2(4.0, 0.0), 1.4, col);
        }
        Icon::Share => {
            p.rect_stroke(Rect::from_min_size(c + vec2(-7.0, -7.0), vec2(14.0, 9.0)), 1.5, s, StrokeKind::Middle);
            p.line_segment([c + vec2(0.0, 2.0), c + vec2(0.0, 6.0)], s);
            p.line_segment([c + vec2(-6.0, 6.5), c + vec2(6.0, 6.5)], s);
        }
        Icon::Gear => {
            for i in 0..8 {
                let a = std::f32::consts::PI * i as f32 / 4.0;
                p.line_segment([c + vec2(a.cos() * 5.0, a.sin() * 5.0), c + vec2(a.cos() * 9.0, a.sin() * 9.0)], Stroke::new(3.0, col));
            }
            p.circle_filled(c, 6.5, col);
            p.circle_filled(c, 2.6, Color32::BLACK);
        }
        Icon::Down => tri(p, c + vec2(-4.5, -2.5), c + vec2(4.5, -2.5), c + vec2(0.0, 3.0), col),
        Icon::Up => tri(p, c + vec2(-4.5, 2.5), c + vec2(4.5, 2.5), c + vec2(0.0, -3.0), col),
    }
    let _ = pos2;
}
