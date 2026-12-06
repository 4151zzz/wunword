//! Pictures for the object submenus (PICMENU.1, owner 2026-12-01): Picture Styles, Rotate,
//! Border weight, Wrap Text and its sides, Shadow offsets, Text Effects and Layout › Columns.
//! Adapted from Tabler Icons (MIT): `photo`, `photo-square-rounded`, `square`,
//! `rotate-clockwise`, `rotate`, `flip-horizontal`, `flip-vertical`, `align-justified`,
//! `text-wrap`, `shadow-off`, `letter-a` and `columns-1` / `columns-2` / `columns-3`. Only the Border weights (`pm_border_*`) are our own
//! drawing. 24-unit grid, Tabler's 1.75 line, ink plus the blue (and its tint) of the coloured
//! Tabler set, the same as the Margins pictures (`margins.rs`).

use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, vec2};

use crate::tabler_colour::{Hue, Part};

/// Every name drawn here.
pub const ALL: [&str; 56] = [
    // Picture › Styles
    "pm_style_simple",
    "pm_style_thick",
    "pm_style_rounded",
    "pm_style_soft",
    "pm_style_shadow",
    // Rotate
    "pm_rotate_right",
    "pm_rotate_left",
    "pm_flip_vertical",
    "pm_flip_horizontal",
    // Picture › Border weight
    "pm_border_thin",
    "pm_border_medium",
    "pm_border_thick",
    // Wrap Text
    "pm_wrap_inline",
    "pm_wrap_square",
    "pm_wrap_tight",
    "pm_wrap_through",
    "pm_wrap_top_bottom",
    "pm_wrap_behind",
    "pm_wrap_front",
    "pm_wrap_sides",
    // Wrap Text › Wrap Text Sides
    "pm_side_both",
    "pm_side_left",
    "pm_side_right",
    "pm_side_largest",
    // Shadow (shape effects and Text Effects › Shadow)
    "pm_shadow_none",
    "pm_shadow_bottom_right",
    "pm_shadow_bottom",
    "pm_shadow_bottom_left",
    "pm_shadow_right",
    "pm_shadow_center",
    "pm_shadow_left",
    "pm_shadow_top_right",
    "pm_shadow_top",
    "pm_shadow_top_left",
    "pm_shadow_inner",
    "pm_shadow_perspective",
    // Text Effects
    "pm_fx_shadow",
    "pm_fx_glow",
    "pm_fx_reflection",
    "pm_fx_transform",
    "pm_fx_fill",
    "pm_fx_outline",
    "pm_fx_soft_edges",
    "pm_fx_bevel",
    // Layout › Columns (KhianKrub's own names for its presets)
    "cols_one",
    "cols_two",
    "cols_three",
    "cols_left",
    "cols_right",
    // Layout › Breaks
    "pm_break_page",
    "pm_break_column",
    "pm_break_next",
    "pm_break_continuous",
    // spare aliases kept in the table so callers can map old names
    "pm_flip_v",
    "pm_flip_h",
    "pm_rotate",
];

/// The picture name for a shadow preset id or label ("offsetBottomRight", "Offset: Bottom Right",
/// PhutKrub's "outer" / "bottom" / "center" / "inner" / "perspective", "none").
pub fn shadow_name(id: &str) -> Option<&'static str> {
    let k: String = id.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase();
    let k = k.trim_start_matches("offset");
    Some(match k {
        "none" | "noshadow" | "" => "pm_shadow_none",
        "bottomright" | "outer" | "br" => "pm_shadow_bottom_right",
        "bottom" | "b" => "pm_shadow_bottom",
        "bottomleft" | "bl" => "pm_shadow_bottom_left",
        "right" | "r" => "pm_shadow_right",
        "center" | "centered" | "c" => "pm_shadow_center",
        "left" | "l" => "pm_shadow_left",
        "topright" | "tr" => "pm_shadow_top_right",
        "top" | "t" => "pm_shadow_top",
        "topleft" | "tl" => "pm_shadow_top_left",
        "inner" => "pm_shadow_inner",
        "perspective" => "pm_shadow_perspective",
        _ => return None,
    })
}

/// Draw picture `name` in `r`; `false` when `name` is not one of [`ALL`].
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
    let bg = p.ctx().global_style().visuals.window_fill;
    let s = size / 24.0;
    let pen = Pen {
        p,
        o: r.center() - vec2(12.0 * s, 12.0 * s),
        s,
        ink,
        blue,
        tint,
        bg,
        shade: ink.gamma_multiply(0.45),
        faint: ink.gamma_multiply(0.38),
        solid_tint: lerp(bg, blue, 0.22),
    };
    pen.draw(name);
    true
}

fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

type Pt = (f32, f32);
const SW: f32 = 1.75;
const LW: f32 = 1.6;

struct Pen<'a> {
    p: &'a Painter,
    o: Pos2,
    s: f32,
    ink: Color32,
    blue: Color32,
    tint: Color32,
    bg: Color32,
    shade: Color32,
    faint: Color32,
    solid_tint: Color32,
}

/// An affine map on the grid (`x * sx + tx`, `y * sy + ty`), for the scaled `letter-a`.
#[derive(Clone, Copy)]
struct Fit {
    sx: f32,
    sy: f32,
    tx: f32,
    ty: f32,
}
const ID: Fit = Fit { sx: 1.0, sy: 1.0, tx: 0.0, ty: 0.0 };
impl Fit {
    fn at(self, (x, y): Pt) -> Pt {
        (x * self.sx + self.tx, y * self.sy + self.ty)
    }
}

/// Points along a circle arc from `a0` to `a1` degrees (y down, so increasing is clockwise).
fn arc(c: Pt, r: f32, a0: f32, a1: f32) -> Vec<Pt> {
    let n = (((a1 - a0).abs() / 10.0).ceil() as usize).max(2);
    (0..=n)
        .map(|i| {
            let a = (a0 + (a1 - a0) * i as f32 / n as f32).to_radians();
            (c.0 + r * a.cos(), c.1 + r * a.sin())
        })
        .collect()
}

/// Points along a quadratic curve.
fn quad(a: Pt, c: Pt, b: Pt) -> Vec<Pt> {
    (0..=8)
        .map(|i| {
            let t = i as f32 / 8.0;
            let u = 1.0 - t;
            (u * u * a.0 + 2.0 * u * t * c.0 + t * t * b.0, u * u * a.1 + 2.0 * u * t * c.1 + t * t * b.1)
        })
        .collect()
}

impl Pen<'_> {
    /// `c` (premultiplied) laid over the background, opaque.
    fn solid(&self, c: Color32) -> Color32 {
        if c.a() == 255 {
            return c;
        }
        let k = 1.0 - f32::from(c.a()) / 255.0;
        let m = |x: u8, b: u8| (f32::from(x) + f32::from(b) * k).round().min(255.0) as u8;
        Color32::from_rgb(m(c.r(), self.bg.r()), m(c.g(), self.bg.g()), m(c.b(), self.bg.b()))
    }
    fn pt(&self, (x, y): Pt) -> Pos2 {
        self.o + vec2(x, y) * self.s
    }
    fn w(&self, units: f32) -> f32 {
        (units * self.s).max(0.8)
    }
    fn rect(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> Rect {
        Rect::from_min_max(self.pt((x0, y0)), self.pt((x1, y1)))
    }

    /// A stroked open path with round ends (and round corners where it bends).
    fn path(&self, pts: &[Pt], width: f32, c: Color32) {
        // Translucent strokes are flattened onto the background, so the round end caps don't
        // show as darker dots where they overlap the line.
        let c = self.solid(c);
        let w = self.w(width);
        let v: Vec<Pos2> = pts.iter().map(|&q| self.pt(q)).collect();
        if v.len() <= 6 {
            for q in &v {
                self.p.circle_filled(*q, w * 0.5, c);
            }
        } else {
            for q in [v.first(), v.last()].into_iter().flatten() {
                self.p.circle_filled(*q, w * 0.5, c);
            }
        }
        self.p.add(Shape::line(v, Stroke::new(w, c)));
    }
    fn seg(&self, a: Pt, b: Pt, width: f32, c: Color32) {
        self.path(&[a, b], width, c);
    }
    fn hline(&self, x0: f32, x1: f32, y: f32, c: Color32) {
        self.seg((x0, y), (x1, y), LW, c);
    }
    fn fill(&self, x0: f32, y0: f32, x1: f32, y1: f32, rx: f32, c: Color32) {
        self.p.rect_filled(self.rect(x0, y0, x1, y1), rx * self.s, c);
    }
    #[allow(clippy::too_many_arguments)]
    fn frame(&self, x0: f32, y0: f32, x1: f32, y1: f32, rx: f32, width: f32, c: Color32) {
        self.p.rect_stroke(self.rect(x0, y0, x1, y1), rx * self.s, Stroke::new(self.w(width), c), StrokeKind::Middle);
    }
    fn poly(&self, pts: &[Pt], fill: Color32, stroke: Option<Color32>) {
        let v: Vec<Pos2> = pts.iter().map(|&q| self.pt(q)).collect();
        self.p.add(Shape::convex_polygon(v, fill, Stroke::NONE));
        if let Some(c) = stroke {
            let mut closed = pts.to_vec();
            closed.push(pts[0]);
            self.path(&closed, SW, c);
        }
    }

    /// Tabler `photo` (frame, sun, two hills) fitted into `(x0, y0)–(x1, y1)`.
    fn photo(&self, (x0, y0, x1, y1): (f32, f32, f32, f32), rx: f32, frame: bool, width: f32) {
        let f = Fit { sx: (x1 - x0) / 18.0, sy: (y1 - y0) / 18.0, tx: x0 - 3.0 * (x1 - x0) / 18.0, ty: y0 - 3.0 * (y1 - y0) / 18.0 };
        if frame {
            self.frame(x0, y0, x1, y1, rx, width, self.ink);
        }
        let mut a = vec![f.at((3.0, 16.0)), f.at((8.0, 11.0))];
        a.extend(quad(f.at((8.0, 11.0)), f.at((9.5, 9.7)), f.at((11.0, 11.0))));
        a.push(f.at((16.0, 16.0)));
        self.path(&a, width, self.blue);
        let mut b = vec![f.at((14.0, 14.0)), f.at((15.0, 13.0))];
        b.extend(quad(f.at((15.0, 13.0)), f.at((16.5, 11.7)), f.at((18.0, 13.0))));
        b.push(f.at((21.0, 16.0)));
        self.path(&b, width, self.blue);
        let sun = f.at((15.0, 8.0));
        self.p.circle_filled(self.pt(sun), (0.95 * f.sx.min(f.sy) + 0.25) * self.s, self.blue);
    }

    /// Tabler `letter-a` through `fit`.
    fn letter(&self, fit: Fit, width: f32, c: Color32) {
        let mut a = vec![fit.at((7.0, 20.0)), fit.at((7.0, 8.0))];
        a.extend(arc((11.0, 8.0), 4.0, 180.0, 270.0).into_iter().map(|q| fit.at(q)));
        a.extend(arc((13.0, 8.0), 4.0, 270.0, 360.0).into_iter().map(|q| fit.at(q)));
        a.push(fit.at((17.0, 20.0)));
        self.path(&a, width, c);
        self.seg(fit.at((7.0, 13.0)), fit.at((17.0, 13.0)), width, c);
    }

    /// The pictured object in the Wrap Text pictures.
    fn obj(&self, x0: f32, y0: f32, x1: f32, y1: f32, opaque: bool) {
        self.fill(x0, y0, x1, y1, 1.2, if opaque { self.solid_tint } else { self.tint });
        self.frame(x0, y0, x1, y1, 1.2, 1.5, self.blue);
    }

    /// The card of the Shadow pictures (Tabler `square`, 11 units), filled so its shadow hides.
    fn card(&self, x0: f32, y0: f32) {
        self.fill(x0 + 0.5, y0 + 0.5, x0 + 11.5, y0 + 11.5, 2.0, self.bg);
        self.frame(x0 + 0.5, y0 + 0.5, x0 + 11.5, y0 + 11.5, 2.0, SW, self.ink);
    }
    fn offset_shadow(&self, dx: f32, dy: f32) {
        self.fill(6.0 + dx, 6.0 + dy, 18.0 + dx, 18.0 + dy, 2.5, self.shade);
        self.card(6.0, 6.0);
    }

    /// Tabler `columns-*`: the page frame, short ink text lines in each column, blue dividers.
    fn columns(&self, x0: f32, x1: f32, dividers: &[f32]) {
        self.frame(x0, 3.0, x1, 21.0, 2.0, SW, self.ink);
        let mut edges = vec![x0 + 2.5];
        for &d in dividers {
            edges.push(d - 1.6);
            edges.push(d + 1.6);
        }
        edges.push(x1 - 2.5);
        for pair in edges.chunks(2) {
            let (a, b) = (pair[0], pair[1]);
            for y in [7.0, 10.5, 14.0] {
                self.seg((a, y), (b, y), 1.4, self.ink);
            }
            self.seg((a, 17.5), (a + (b - a) * 0.6, 17.5), 1.4, self.ink);
        }
        for &d in dividers {
            self.seg((d, 5.5), (d, 18.5), 1.5, self.blue);
        }
    }

    /// A dashed horizontal line from `x0` to `x1` (dash and gap in grid units).
    #[allow(clippy::too_many_arguments)]
    fn dashes(&self, x0: f32, x1: f32, y: f32, dash: f32, gap: f32, width: f32, c: Color32) {
        let mut x = x0;
        while x < x1 - 0.05 {
            let e = (x + dash).min(x1);
            self.seg((x, y), (e, y), width, c);
            x = e + gap;
        }
    }

    fn sides(&self, left: bool, right: bool, ox0: f32, ox1: f32) {
        self.hline(3.0, 21.0, 4.0, self.ink);
        self.obj(ox0, 7.5, ox1, 16.5, false);
        for y in [9.0, 12.0, 15.0] {
            if left {
                self.hline(3.0, ox0 - 2.5, y, self.ink);
            }
            if right {
                self.hline(ox1 + 2.5, 21.0, y, self.ink);
            }
        }
        self.hline(3.0, 21.0, 20.0, self.ink);
    }

    fn rotate(&self, clockwise: bool) {
        self.fill(9.0, 9.0, 15.0, 15.0, 1.0, self.tint);
        self.frame(9.0, 9.0, 15.0, 15.0, 1.0, 1.5, self.ink);
        // Tabler rotate-clockwise: "M4.05 11a8 8 0 1 1 .5 4m-.5 5v-5h5"; `rotate` is its mirror.
        let m = |(x, y): Pt| if clockwise { (x, y) } else { (24.0 - x, y) };
        let a0 = (-1.0f32).atan2(-7.95).to_degrees().rem_euclid(360.0);
        let a1 = 3.0f32.atan2(-7.45).to_degrees() + 360.0;
        let circle: Vec<Pt> = arc((12.0, 12.0), 8.0, a0, a1).into_iter().map(m).collect();
        self.path(&circle, SW, self.blue);
        self.path(&[m((4.05, 20.0)), m((4.05, 15.0)), m((9.05, 15.0))], SW, self.blue);
    }

    /// Tabler flip-horizontal (`vertical == true`: mirror across a horizontal axis) or flip-vertical.
    fn flip(&self, vertical: bool) {
        let m = |(x, y): Pt| if vertical { (x, y) } else { (y, x) };
        let axis: Vec<Pos2> = [m((3.0, 12.0)), m((21.0, 12.0))].iter().map(|&q| self.pt(q)).collect();
        let dash = 2.0 * self.s;
        self.p.extend(Shape::dashed_line(&axis, Stroke::new(self.w(1.5), self.ink), dash, 2.6 * self.s));
        self.poly(&[m((7.0, 8.0)), m((17.0, 8.0)), m((7.0, 3.0))], self.tint, Some(self.ink));
        self.poly(&[m((7.0, 16.0)), m((17.0, 16.0)), m((7.0, 21.0))], self.blue, Some(self.blue));
    }

    fn draw(&self, name: &str) {
        let (ink, blue) = (self.ink, self.blue);
        match name {
            "pm_style_simple" => {
                self.frame(2.5, 2.5, 21.5, 21.5, 1.5, 1.5, ink);
                self.photo((6.0, 6.0, 18.0, 18.0), 0.6, true, 1.5);
            }
            "pm_style_thick" => {
                self.frame(4.0, 4.0, 20.0, 20.0, 1.2, 3.6, ink);
                self.photo((7.0, 7.0, 17.0, 17.0), 0.4, false, 1.5);
            }
            "pm_style_rounded" => {
                // Tabler photo-square-rounded: a squircle "M12 3c7.2 0 9 1.8 9 9s-1.8 9 -9 9s-9 -1.8 -9 -9s1.8 -9 9 -9z".
                let mut sq = Vec::new();
                for (a, c, b) in [
                    ((12.0, 3.0), (21.0, 3.0), (21.0, 12.0)),
                    ((21.0, 12.0), (21.0, 21.0), (12.0, 21.0)),
                    ((12.0, 21.0), (3.0, 21.0), (3.0, 12.0)),
                    ((3.0, 12.0), (3.0, 3.0), (12.0, 3.0)),
                ] {
                    sq.extend(quad(a, c, b));
                }
                self.path(&sq, SW, ink);
                let mut a = vec![(3.5, 15.5), (8.0, 11.0)];
                a.extend(quad((8.0, 11.0), (9.5, 9.7), (11.0, 11.0)));
                a.push((16.0, 16.0));
                self.path(&a, SW, blue);
                let mut b = vec![(14.0, 14.0), (15.0, 13.0)];
                b.extend(quad((15.0, 13.0), (16.5, 11.7), (18.0, 13.0)));
                b.push((20.5, 15.5));
                self.path(&b, SW, blue);
                self.p.circle_filled(self.pt((15.0, 8.0)), 1.2 * self.s, blue);
            }
            "pm_style_soft" => {
                self.fill(3.0, 3.0, 21.0, 21.0, 3.0, self.tint.gamma_multiply(0.55));
                self.fill(6.0, 6.0, 18.0, 18.0, 2.0, self.tint);
                // The frame dissolves into dots (Tabler's dotted-edge idiom).
                let r = (0.8 * self.s).max(0.5);
                let n = 6;
                for i in 0..n {
                    let f = 3.0 + 18.0 * i as f32 / n as f32;
                    for q in [(f, 3.0), (21.0, f), (24.0 - f, 21.0), (3.0, 24.0 - f)] {
                        self.p.circle_filled(self.pt(q), r, ink);
                    }
                }
                self.photo((5.5, 5.5, 18.5, 18.5), 0.0, false, 1.5);
            }
            "pm_style_shadow" => {
                self.fill(7.0, 7.0, 22.0, 22.0, 2.5, self.shade);
                self.fill(2.5, 2.5, 17.5, 17.5, 2.5, self.bg);
                self.photo((2.5, 2.5, 17.5, 17.5), 2.5, true, 1.6);
            }
            "pm_rotate_right" => self.rotate(true),
            "pm_rotate_left" | "pm_rotate" => self.rotate(false),
            "pm_flip_vertical" | "pm_flip_v" => self.flip(true),
            "pm_flip_horizontal" | "pm_flip_h" => self.flip(false),
            "pm_border_thin" | "pm_border_medium" | "pm_border_thick" => {
                let w = match name {
                    "pm_border_thin" => 1.2,
                    "pm_border_medium" => 2.4,
                    _ => 4.0,
                };
                self.frame(3.5, 3.5, 20.5, 20.5, 2.0, w, ink);
                self.fill(7.5, 7.5, 16.5, 16.5, 1.0, self.tint);
            }
            "pm_wrap_inline" => {
                self.hline(3.0, 21.0, 4.0, ink);
                self.hline(3.0, 21.0, 8.0, ink);
                self.hline(3.0, 7.0, 17.0, ink);
                self.obj(9.0, 11.5, 15.0, 17.5, false);
                self.hline(17.0, 21.0, 17.0, ink);
                self.hline(3.0, 21.0, 21.0, ink);
            }
            "pm_wrap_square" => self.sides(true, true, 8.0, 16.0),
            "pm_wrap_tight" => {
                self.hline(3.0, 21.0, 4.0, ink);
                self.p.circle_filled(self.pt((12.0, 12.0)), 4.6 * self.s, self.tint);
                self.p.circle_stroke(self.pt((12.0, 12.0)), 4.6 * self.s, Stroke::new(self.w(1.5), blue));
                for (y, x0, x1) in [(9.0, 8.2, 15.8), (12.0, 6.4, 17.6), (15.0, 8.2, 15.8)] {
                    self.hline(3.0, x0, y, ink);
                    self.hline(x1, 21.0, y, ink);
                }
                self.hline(3.0, 21.0, 20.0, ink);
            }
            "pm_wrap_through" => {
                self.hline(3.0, 21.0, 4.0, ink);
                // An open shape: text runs into its hollow.
                let mut u = vec![(7.5, 8.0), (7.5, 14.5)];
                u.extend(quad((7.5, 14.5), (7.5, 16.5), (9.5, 16.5)));
                u.push((14.5, 16.5));
                u.extend(quad((14.5, 16.5), (16.5, 16.5), (16.5, 14.5)));
                u.push((16.5, 8.0));
                self.fill(7.5, 8.0, 16.5, 16.5, 2.0, self.tint);
                self.path(&u, 1.5, blue);
                for y in [9.0, 12.0, 15.0] {
                    self.hline(3.0, 5.5, y, ink);
                    self.hline(18.5, 21.0, y, ink);
                }
                self.hline(9.6, 14.4, 9.0, ink);
                self.hline(9.6, 14.4, 12.0, ink);
                self.hline(3.0, 21.0, 20.0, ink);
            }
            "pm_wrap_top_bottom" => {
                self.hline(3.0, 21.0, 4.0, ink);
                self.obj(7.0, 7.5, 17.0, 16.5, false);
                self.hline(3.0, 21.0, 20.0, ink);
            }
            "pm_wrap_behind" => {
                self.obj(7.0, 6.0, 17.0, 18.0, false);
                for y in [4.0, 8.0, 12.0, 16.0, 20.0] {
                    self.hline(3.0, 21.0, y, ink);
                }
            }
            "pm_wrap_front" => {
                for y in [4.0, 8.0, 12.0, 16.0, 20.0] {
                    self.hline(3.0, 21.0, y, self.faint);
                }
                self.obj(7.0, 6.0, 17.0, 18.0, true);
            }
            "pm_wrap_sides" => {
                // Tabler text-wrap.
                self.seg((4.0, 6.0), (20.0, 6.0), SW, ink);
                self.seg((4.0, 18.0), (9.0, 18.0), SW, ink);
                let mut c = vec![(4.0, 12.0), (17.0, 12.0)];
                c.extend(arc((17.0, 15.0), 3.0, -90.0, 90.0));
                c.push((13.0, 18.0));
                self.path(&c, SW, ink);
                self.path(&[(15.0, 16.0), (13.0, 18.0), (15.0, 20.0)], SW, blue);
            }
            "pm_side_both" => self.sides(true, true, 8.0, 16.0),
            "pm_side_left" => self.sides(true, false, 8.0, 16.0),
            "pm_side_right" => self.sides(false, true, 8.0, 16.0),
            "pm_side_largest" => self.sides(false, true, 3.0, 10.0),
            "pm_shadow_none" => {
                self.card(6.0, 6.0);
                self.seg((3.0, 3.0), (21.0, 21.0), SW, blue);
            }
            "pm_shadow_center" => {
                self.fill(4.2, 4.2, 19.8, 19.8, 3.8, self.shade);
                self.card(6.0, 6.0);
            }
            "pm_shadow_inner" => {
                self.card(6.0, 6.0);
                self.path(&[(7.5, 16.5), (7.5, 8.5), (8.5, 7.5), (16.5, 7.5)], 3.0, self.shade);
            }
            "pm_shadow_perspective" => {
                self.poly(&[(6.0, 18.0), (18.0, 18.0), (22.0, 13.0), (10.0, 13.0)], self.shade, None);
                self.card(6.0, 5.0);
            }
            "pm_fx_shadow" => {
                self.letter(Fit { tx: 1.0, ty: 0.8, ..ID }, 2.4, self.faint);
                self.letter(Fit { tx: -0.8, ty: -0.8, ..ID }, SW, ink);
            }
            "pm_fx_glow" => {
                self.letter(ID, 6.5, self.tint);
                self.letter(ID, 1.9, blue);
            }
            "pm_fx_reflection" => {
                self.letter(Fit { sx: 0.6, sy: 0.6, tx: 4.8, ty: 1.0 }, 2.6 * 0.6, ink);
                self.seg((4.0, 14.0), (20.0, 14.0), 1.2, ink);
                self.letter(Fit { sx: 0.6, sy: -0.4, tx: 4.8, ty: 23.0 }, 2.6 * 0.5, blue.gamma_multiply(0.6));
            }
            "pm_fx_fill" => {
                self.letter(Fit { sx: 0.8, sy: 0.8, tx: 2.4, ty: -1.2 }, 2.4, ink);
                self.fill(4.0, 17.5, 20.0, 21.0, 0.8, blue);
            }
            "pm_fx_outline" => {
                let fit = Fit { sx: 0.8, sy: 0.8, tx: 2.4, ty: -1.2 };
                self.letter(fit, 3.4, ink);
                self.letter(fit, 1.2, self.bg);
                self.frame(4.5, 18.0, 19.5, 20.5, 0.6, 1.2, blue);
            }
            "pm_fx_soft_edges" => self.draw("pm_style_soft"),
            "pm_fx_bevel" => {
                // Tabler box-model-2 with the corners joined: top and left faces lit, bottom shaded.
                self.poly(&[(4.0, 4.0), (20.0, 4.0), (16.0, 8.0), (8.0, 8.0)], self.tint, None);
                self.poly(&[(4.0, 4.0), (8.0, 8.0), (8.0, 16.0), (4.0, 20.0)], self.tint, None);
                self.poly(&[(4.0, 20.0), (8.0, 16.0), (16.0, 16.0), (20.0, 20.0)], self.shade.gamma_multiply(0.35), None);
                self.frame(4.0, 4.0, 20.0, 20.0, 1.0, SW, ink);
                self.frame(8.0, 8.0, 16.0, 16.0, 0.5, SW, blue);
                for (a, b) in [((4.0, 4.0), (8.0, 8.0)), ((20.0, 4.0), (16.0, 8.0)), ((4.0, 20.0), (8.0, 16.0)), ((20.0, 20.0), (16.0, 16.0))] {
                    self.seg(a, b, SW, ink);
                }
            }
            "cols_one" => self.columns(5.0, 19.0, &[]),
            "cols_two" => self.columns(3.0, 21.0, &[12.0]),
            "cols_three" => self.columns(3.0, 21.0, &[9.0, 15.0]),
            "cols_left" => self.columns(3.0, 21.0, &[9.5]),
            "cols_right" => self.columns(3.0, 21.0, &[14.5]),
            "pm_break_page" => {
                // Tabler page-break.
                let mut a = vec![(14.0, 3.0), (14.0, 7.0)];
                a.extend(arc((15.0, 7.0), 1.0, 180.0, 90.0));
                a.push((19.0, 8.0));
                self.path(&a, SW, ink);
                let mut b = vec![(19.0, 18.0), (19.0, 19.0)];
                b.extend(arc((17.0, 19.0), 2.0, 0.0, 90.0));
                b.push((7.0, 21.0));
                b.extend(arc((7.0, 19.0), 2.0, 90.0, 180.0));
                b.push((5.0, 18.0));
                self.path(&b, SW, ink);
                let mut c = vec![(5.0, 10.0), (5.0, 5.0)];
                c.extend(arc((7.0, 5.0), 2.0, 180.0, 270.0));
                c.extend([(14.0, 3.0), (19.0, 8.0), (19.0, 10.0)]);
                self.path(&c, SW, ink);
                for (x0, x1) in [(3.0, 6.0), (10.5, 13.5), (18.0, 21.0)] {
                    self.seg((x0, 14.0), (x1, 14.0), SW, blue);
                }
            }
            "pm_break_column" => {
                self.frame(3.0, 3.0, 21.0, 21.0, 1.0, SW, ink);
                self.seg((12.0, 3.0), (12.0, 21.0), 1.2, ink);
                for y in [7.0, 10.5] {
                    self.seg((5.0, y), (10.0, y), 1.5, ink);
                }
                self.dashes(4.8, 10.2, 14.0, 1.6, 1.6, 1.5, blue);
                for y in [7.0, 10.5, 14.0] {
                    self.seg((14.0, y), (19.0, y), 1.5, ink);
                }
                self.seg((14.0, 17.5), (16.5, 17.5), 1.5, ink);
            }
            "pm_break_next" => {
                self.frame(3.0, 3.0, 11.0, 21.0, 1.5, SW, ink);
                self.frame(13.0, 3.0, 21.0, 21.0, 1.5, SW, ink);
                for y in [6.5, 9.5] {
                    self.seg((5.0, y), (9.0, y), 1.5, ink);
                    self.seg((15.0, y), (19.0, y), 1.5, ink);
                }
                self.dashes(4.6, 9.4, 12.8, 1.6, 1.6, 1.5, blue);
                self.seg((15.0, 12.5), (17.5, 12.5), 1.5, ink);
                let mut a = vec![(7.0, 15.5), (7.0, 17.0)];
                a.extend(arc((8.5, 17.0), 1.5, 180.0, 90.0));
                a.push((16.0, 18.5));
                self.path(&a, 1.5, blue);
                self.path(&[(14.0, 16.5), (16.0, 18.5), (14.0, 20.5)], 1.5, blue);
            }
            "pm_break_continuous" => {
                self.frame(5.0, 3.0, 19.0, 21.0, 2.0, SW, ink);
                for y in [6.5, 9.5, 15.5] {
                    self.seg((8.0, y), (16.0, y), 1.5, ink);
                }
                self.seg((8.0, 18.5), (13.0, 18.5), 1.5, ink);
                self.dashes(3.0, 21.0, 12.5, 3.0, 2.4, 1.5, blue);
            }
            "pm_fx_transform" => {
                self.path(&quad((3.0, 6.0), (12.0, 1.0), (21.0, 6.0)), 1.6, blue);
                self.path(&quad((3.0, 21.0), (12.0, 16.0), (21.0, 21.0)), 1.6, blue);
                self.letter(Fit { sx: 0.55, sy: 0.66, tx: 5.4, ty: 3.2 }, 2.8 * 0.6, ink);
            }
            other => {
                if let Some(rest) = other.strip_prefix("pm_shadow_") {
                    let d = 3.8;
                    let (dx, dy) = match rest {
                        "bottom_right" => (d, d),
                        "bottom" => (0.0, d),
                        "bottom_left" => (-d, d),
                        "right" => (d, 0.0),
                        "left" => (-d, 0.0),
                        "top_right" => (d, -d),
                        "top" => (0.0, -d),
                        _ => (-d, -d),
                    };
                    self.offset_shadow(dx, dy);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    #[test]
    fn draws_every_name_and_nothing_else() {
        let ctx = egui::Context::default();
        let p = Painter::new(ctx, egui::LayerId::background(), Rect::EVERYTHING);
        for size in [16.0, 18.0, 20.0, 32.0] {
            for name in ALL {
                let r = Rect::from_min_size(pos2(0.0, 0.0), vec2(size, size));
                assert!(paint(&p, r, name, Color32::BLACK, false), "{name}");
                assert!(paint(&p, r, name, Color32::WHITE, true), "{name}");
            }
        }
        assert!(!paint(&p, Rect::from_min_size(pos2(0.0, 0.0), vec2(20.0, 20.0)), "bold", Color32::BLACK, false));
    }

    #[test]
    fn shadow_presets_have_pictures() {
        for id in ["none", "Offset: Bottom Right", "offsetTopLeft", "outer", "centered", "inner", "perspective", "Offset: Center"] {
            let n = shadow_name(id).unwrap_or_else(|| panic!("{id}"));
            assert!(ALL.contains(&n), "{id} -> {n}");
        }
    }
}
