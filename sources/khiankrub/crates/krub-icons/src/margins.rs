//! Page margin pictures: the Margins button (`margins`) and its presets (`mg_normal`,
//! `mg_narrow`, `mg_moderate`, `mg_wide`, `mg_mirrored`, `mg_office2003`, `mg_custom`).
//! Adapted from Tabler Icons (MIT): the page of `file`, the dotted edge of `box-margin` and the
//! arrows of `arrows-horizontal`. A page outline in ink, the margin band tinted, and a dotted
//! line where the text area starts, as far in as the preset puts it. Drawn on the 24-unit grid
//! with Tabler's 1.75 line, in the blue of the coloured Tabler set (style A) when that is on.

use egui::{Color32, Painter, Pos2, Rect, Stroke, StrokeKind, vec2};

use crate::tabler_colour::{Hue, Part};

/// Every name drawn here.
pub const ALL: [&str; 8] = ["margins", "mg_normal", "mg_narrow", "mg_moderate", "mg_wide", "mg_mirrored", "mg_office2003", "mg_custom"];

/// Left, top, right and bottom insets of the text area on the 14 × 18 page, in grid units.
fn insets(name: &str) -> (f32, f32, f32, f32) {
    match name {
        "mg_narrow" => (2.4, 2.4, 2.4, 2.4),
        "mg_moderate" => (2.8, 3.6, 2.8, 3.6),
        "mg_wide" => (5.4, 3.6, 5.4, 3.6),
        "mg_office2003" => (4.4, 3.6, 4.4, 3.6),
        _ => (3.6, 3.6, 3.6, 3.6),
    }
}

/// Draw margin picture `name` in `r`; `false` when `name` is not one of [`ALL`].
pub fn paint(p: &Painter, r: Rect, name: &str, ink: Color32, disabled: bool) -> bool {
    if !ALL.contains(&name) {
        return false;
    }
    let size = r.width().min(r.height());
    if !size.is_finite() || size <= 0.5 || !r.center().is_finite() {
        return true;
    }
    let ink = if disabled { ink.gamma_multiply(0.35) } else { ink };
    let coloured = !disabled && crate::tabler_colour::enabled(p.ctx());
    let (blue, tint) = if coloured {
        let part = [Part { index: 0, hue: Hue::Blue, stroke: true, tint: true }];
        let (blue, tint) = crate::tabler_colour::colours(&part, 0, ink);
        (blue, tint.unwrap_or(Color32::TRANSPARENT))
    } else {
        (ink, ink.gamma_multiply(0.16))
    };
    let s = size / 24.0;
    let o = r.center() - vec2(12.0 * s, 12.0 * s);
    let pen = Pen { p, o, s, ink, blue, tint };
    if name == "mg_mirrored" {
        // Facing pages: the inside margins are the wider ones.
        pen.page((1.2, 4.0, 11.2, 20.0), (3.2, 6.6, 7.8, 17.4));
        pen.page((12.8, 4.0, 22.8, 20.0), (16.2, 6.6, 20.8, 17.4));
        return true;
    }
    let (l, t, rt, b) = insets(name);
    let page = (5.0, 3.0, 19.0, 21.0);
    pen.page(page, (page.0 + l, page.1 + t, page.2 - rt, page.3 - b));
    if name == "mg_custom" {
        pen.arrows(12.0, 12.0, 2.9);
    }
    true
}

struct Pen<'a> {
    p: &'a Painter,
    o: Pos2,
    s: f32,
    ink: Color32,
    blue: Color32,
    tint: Color32,
}

impl Pen<'_> {
    fn pt(&self, x: f32, y: f32) -> Pos2 {
        self.o + vec2(x, y) * self.s
    }
    fn rect(&self, (x0, y0, x1, y1): (f32, f32, f32, f32)) -> Rect {
        Rect::from_min_max(self.pt(x0, y0), self.pt(x1, y1))
    }
    fn line_width(&self) -> f32 {
        (1.75 * self.s).max(0.9)
    }

    /// A page `(x0, y0, x1, y1)` with its text area `inner`: the margin band tinted, the page
    /// outlined in ink and the text area's edge dotted in blue.
    fn page(&self, outer: (f32, f32, f32, f32), inner: (f32, f32, f32, f32)) {
        // The band, kept inside the outline so the page's round corners hide its square ones.
        let (x0, y0, x1, y1) = (outer.0 + 0.5, outer.1 + 0.5, outer.2 - 0.5, outer.3 - 0.5);
        let (l, t, r, b) = inner;
        for band in [(x0, y0, x1, t), (x0, b, x1, y1), (x0, t, l, b), (r, t, x1, b)] {
            if band.2 > band.0 && band.3 > band.1 {
                self.p.rect_filled(self.rect(band), 0.0, self.tint);
            }
        }
        self.p.rect_stroke(self.rect(outer), 2.0 * self.s, Stroke::new(self.line_width(), self.ink), StrokeKind::Middle);
        self.dots(inner);
    }

    /// Round dots along the edge of `(l, t, r, b)`, one on every corner and evenly spaced
    /// between them, about 2.2 units apart (`box-margin` spaces its dots 4 apart on a larger box).
    fn dots(&self, (l, t, r, b): (f32, f32, f32, f32)) {
        let radius = (0.675 * self.s).max(0.45);
        let side = |a: (f32, f32), z: (f32, f32)| {
            let len = (z.0 - a.0).abs().max((z.1 - a.1).abs());
            let n = (len / 2.2).round().max(1.0);
            for i in 0..n as usize {
                let f = i as f32 / n;
                self.p.circle_filled(self.pt(a.0 + (z.0 - a.0) * f, a.1 + (z.1 - a.1) * f), radius, self.blue);
            }
        };
        side((l, t), (r, t));
        side((r, t), (r, b));
        side((r, b), (l, b));
        side((l, b), (l, t));
    }

    /// `arrows-horizontal`, `half` units each way from `(cx, cy)`: the margins can be set freely.
    fn arrows(&self, cx: f32, cy: f32, half: f32) {
        let stroke = Stroke::new((1.5 * self.s).max(0.85), self.blue);
        let head = 1.6;
        let paths: [&[(f32, f32)]; 3] = [
            &[(cx - half, cy), (cx + half, cy)],
            &[(cx - half + head, cy - head), (cx - half, cy), (cx - half + head, cy + head)],
            &[(cx + half - head, cy - head), (cx + half, cy), (cx + half - head, cy + head)],
        ];
        for path in paths {
            let pts: Vec<Pos2> = path.iter().map(|&(x, y)| self.pt(x, y)).collect();
            for end in [pts.first(), pts.last()].into_iter().flatten() {
                self.p.circle_filled(*end, stroke.width * 0.5, self.blue);
            }
            self.p.add(egui::Shape::line(pts, stroke));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    #[test]
    fn draws_every_margin_name_and_nothing_else() {
        let ctx = egui::Context::default();
        let p = Painter::new(ctx, egui::LayerId::background(), Rect::EVERYTHING);
        for size in [16.0, 20.0, 32.0] {
            for name in ALL {
                assert!(paint(&p, Rect::from_min_size(pos2(0.0, 0.0), vec2(size, size)), name, Color32::BLACK, false), "{name}");
                assert!(paint(&p, Rect::from_min_size(pos2(0.0, 0.0), vec2(size, size)), name, Color32::WHITE, true), "{name}");
            }
        }
        assert!(!paint(&p, Rect::from_min_size(pos2(0.0, 0.0), vec2(20.0, 20.0)), "bold", Color32::BLACK, false));
    }

    #[test]
    fn every_preset_leaves_a_text_area() {
        for name in ALL {
            let (l, t, r, b) = insets(name);
            assert!(14.0 - l - r > 2.0 && 18.0 - t - b > 2.0, "{name}");
        }
    }
}
