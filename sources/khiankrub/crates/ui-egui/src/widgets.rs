//! Ribbon widgets: large and small buttons, split buttons, groups, combo fields, colour grids.

use egui::{Color32, CornerRadius, Rect, Response, Sense, Stroke, Ui, pos2, vec2};
use serde_json::Value;

use crate::theme::{Tokens, regular};
use crate::{WordApp, icons};

/// Height of the ribbon content area (without group labels): two rows of small buttons, or one
/// large button as tall as both (owner's two-size ribbon, 2026-11-13).
pub const CONTENT_H: f32 = krub_icons::chrome::CONTENT_H;
/// Height of the group title row under the content.
/// Large buttons: centre of the [`BIG_ICON`] icon, top of the first label line, and the pitch and
/// height of a label line (`regular(11.5)`; a test checks the font's real line height).
pub const BIG_ICON: f32 = 24.0;
pub const BIG_ICON_Y: f32 = 17.0;
pub const BIG_LABEL_Y: f32 = 31.0;
pub const LABEL_PITCH: f32 = 13.0;
pub const LABEL_LINE_H: f32 = 14.0;
// #653: a two-line label ends inside the content, above the group title row.
const _: () = assert!(BIG_LABEL_Y + LABEL_PITCH + LABEL_LINE_H <= CONTENT_H);
const _: () = assert!(BIG_ICON_Y + BIG_ICON / 2.0 <= BIG_LABEL_Y);
/// Small buttons: a 20 px icon, no text, in a 28 × 28 button; two rows fill the content height
/// with [`ROW_GAP`] between them. Their name is in the tooltip.
pub const SMALL_W: f32 = 28.0;
pub const SMALL_H: f32 = 28.0;
pub const SMALL_ICON: f32 = 20.0;
/// Space between the two rows of a group.
pub const ROW_GAP: f32 = 4.0;
const _: () = assert!(2.0 * SMALL_H + ROW_GAP <= CONTENT_H);

// ---- UI experiment (branch `ui-pages-layout`, 2026-11-23): the one-line ribbon ----

const COMPACT_ID: &str = "krub_compact_controls";
const LINE_ID: &str = "krub_ribbon_line";

/// Compact controls: large buttons draw small with their name beside the icon, and a group's
/// stacked rows stand side by side. On while the one-line ribbon and the side panel draw.
pub(crate) fn compact(ui: &Ui) -> bool {
    ui.ctx().data(|d| d.get_temp::<bool>(egui::Id::new(COMPACT_ID))).unwrap_or(false)
}

/// Turn compact controls on or off ([`compact`]).
pub(crate) fn set_compact(ctx: &egui::Context, on: bool) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(COMPACT_ID), on));
}

/// The keys (command ids or icon names) of the controls the one-line ribbon draws now, `None`
/// outside it; `*` keeps every control.
pub(crate) fn line(ui: &Ui) -> Option<std::sync::Arc<Vec<String>>> {
    ui.ctx().data(|d| d.get_temp::<Option<std::sync::Arc<Vec<String>>>>(egui::Id::new(LINE_ID))).flatten()
}

/// Set the keys the one-line ribbon draws now (`None`: every control draws, as the two-row
/// ribbon and the side panels do).
pub(crate) fn set_line(ctx: &egui::Context, keys: Option<Vec<String>>) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(LINE_ID), keys.map(std::sync::Arc::new)));
}

/// One control of a ribbon tab, as the census ([`set_census`]) found it on the one-line ribbon.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LineItem {
    /// What keeps it on the line: its command id, or its icon when it has none.
    pub key: String,
    pub id: String,
    pub icon: String,
    /// Its English name (translated where shown).
    pub name: String,
    /// The English title of the group it is drawn in.
    pub group: String,
    /// About the width it takes on the line.
    pub est: f32,
    /// The control shows its own name (a check box, a labelled box), so More's tray adds none.
    pub named: bool,
}

impl LineItem {
    /// Whether `key` (a command id or an icon name) names this control.
    pub fn is(&self, key: &str) -> bool {
        key == self.key || (!self.id.is_empty() && key == self.id) || key == self.icon
    }
}

/// Whether the control keyed `key` draws now (or the census wants it): the one-line ribbon draws
/// one control a pass, so a tab skips the work behind the others (the font list…).
pub(crate) fn wants(ui: &Ui, key: &str) -> bool {
    match line(ui) {
        None => true,
        Some(keys) => census_on(ui) || keys.iter().any(|k| k == "*" || k == key),
    }
}

const CENSUS_ID: &str = "krub_ribbon_line_census";
const GROUP_ID: &str = "krub_ribbon_line_group";
const NO_DIVIDERS_ID: &str = "krub_ribbon_line_no_dividers";

/// Start (`true`) or end a census: while it runs, every control the one-line ribbon would draw
/// notes itself ([`census`]) instead of drawing.
pub(crate) fn set_census(ctx: &egui::Context, on: bool) {
    ctx.data_mut(|d| {
        d.insert_temp(egui::Id::new((CENSUS_ID, "on")), on);
        if on {
            d.insert_temp(egui::Id::new(CENSUS_ID), Vec::<LineItem>::new());
        }
    });
}

/// The controls the last census found, in drawing order, each once.
pub(crate) fn census(ctx: &egui::Context) -> Vec<LineItem> {
    ctx.data(|d| d.get_temp::<Vec<LineItem>>(egui::Id::new(CENSUS_ID))).unwrap_or_default()
}

fn census_on(ui: &Ui) -> bool {
    ui.ctx().data(|d| d.get_temp::<bool>(egui::Id::new((CENSUS_ID, "on")))).unwrap_or(false)
}

/// Groups draw no dividers of their own (`true`): the line draws them between its buttons.
pub(crate) fn set_no_group_dividers(ctx: &egui::Context, on: bool) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(NO_DIVIDERS_ID), on));
}

/// Whether a control for command `id` with `icon` draws: always, except while the one-line ribbon
/// draws and neither is among its essentials (the rest are in the line's More menu), or the
/// essential is one the line has no room for this time ([`set_line_included`]).
pub(crate) fn kept(ui: &Ui, id: &str, icon: &str, name: &str) -> bool {
    kept_est(ui, id, icon, 48.0, name)
}

/// [`kept`]; `est` is about the width the control takes on the line and `name` its English
/// name, for the census.
pub(crate) fn kept_est(ui: &Ui, id: &str, icon: &str, est: f32, name: &str) -> bool {
    kept_impl(ui, id, icon, est, name, false)
}

/// [`kept_est`] for a control that shows its own name (a check box, a box with its label): More's
/// tray draws it without repeating the name.
pub(crate) fn kept_named(ui: &Ui, id: &str, est: f32, name: &str) -> bool {
    kept_impl(ui, id, "", est, name, true)
}

fn kept_impl(ui: &Ui, id: &str, icon: &str, est: f32, name: &str, named: bool) -> bool {
    let Some(keys) = line(ui) else { return true };
    if census_on(ui) {
        let key = if id.is_empty() { icon } else { id };
        if !key.is_empty() {
            let group: String = ui.ctx().data(|d| d.get_temp(egui::Id::new(GROUP_ID))).unwrap_or_default();
            ui.ctx().data_mut(|d| {
                let found = d.get_temp_mut_or_default::<Vec<LineItem>>(egui::Id::new(CENSUS_ID));
                if !found.iter().any(|f| f.key == key) {
                    found.push(LineItem { key: key.into(), id: id.into(), icon: icon.into(), name: name.into(), group, est, named });
                }
            });
        }
        return false;
    }
    let keep = keys.iter().any(|k| k == "*" || (!id.is_empty() && k == id) || k == icon);
    if keep {
        // Where it starts, for the line drawing one button at a time ([`kept_at`]).
        // The first control kept this pass (a key can draw two, as Unicode | LaTeX share one).
        let x = ui.cursor().min.x;
        ui.ctx().data_mut(|d| {
            let at = d.get_temp_mut_or_insert_with(egui::Id::new(KEPT_AT_ID), || None::<f32>);
            if at.is_none() {
                *at = Some(x);
            }
        });
    }
    keep
}

const KEPT_AT_ID: &str = "krub_ribbon_line_kept_at";
const KEPT_END_ID: &str = "krub_ribbon_line_kept_end";

/// A ribbon control's face ends at `x`: the right edge of the control the line draws on its own.
fn note_kept_end(ui: &Ui, x: f32) {
    ui.ctx().data_mut(|d| {
        let end = d.get_temp_mut_or_insert_with(egui::Id::new(KEPT_END_ID), || f32::NEG_INFINITY);
        *end = end.max(x);
    });
}

/// Forget or read the right edge of the control drawn since the last call ([`note_kept_end`]).
pub(crate) fn take_kept_end(ctx: &egui::Context) -> Option<f32> {
    ctx.data_mut(|d| d.remove_temp::<f32>(egui::Id::new(KEPT_END_ID))).filter(|x| x.is_finite())
}

/// Forget (`None`) or read where the last control kept on the line started ([`kept_est`]).
pub(crate) fn take_kept_at(ctx: &egui::Context) -> Option<f32> {
    ctx.data_mut(|d| d.remove_temp::<Option<f32>>(egui::Id::new(KEPT_AT_ID))).flatten()
}

/// The one-line ribbon's button height and icon size (UI experiment): 32/22 (owner,
/// 2026-11-23); `KRUB_LINE_BUTTON` = 28 or 36 on the desktop tries the others.
pub(crate) fn line_button() -> (f32, f32) {
    static SIZE: std::sync::OnceLock<(f32, f32)> = std::sync::OnceLock::new();
    *SIZE.get_or_init(|| match std::env::var("KRUB_LINE_BUTTON").ok().and_then(|v| v.parse::<u32>().ok()) {
        Some(28) => (SMALL_H, SMALL_ICON),
        Some(36) => (36.0, 24.0),
        _ => (32.0, 22.0),
    })
}

/// A small button's width, height and icon size: larger in the one-line ribbon if chosen.
fn small_size(ui: &Ui) -> (f32, f32, f32) {
    if line(ui).is_some() {
        let (h, i) = line_button();
        (SMALL_W + (h - SMALL_H), h, i)
    } else {
        (SMALL_W, SMALL_H, SMALL_ICON)
    }
}

const LIMIT_ID: &str = "krub_ribbon_line_limit";

/// Where the one-line ribbon's buttons must end (before More), or `None` for no limit. Once a
/// button doesn't fit, every later one is left out too, so the line never has gaps.
pub(crate) fn set_line_limit(ctx: &egui::Context, limit: Option<f32>) {
    ctx.data_mut(|d| {
        d.insert_temp(egui::Id::new(LIMIT_ID), limit);
        d.insert_temp(egui::Id::new((LIMIT_ID, "full")), false);
    });
}

/// Whether a control `w` wide still fits on the one-line ribbon (always, elsewhere).
pub(crate) fn room(ui: &Ui, w: f32) -> bool {
    if line(ui).is_none() {
        return true;
    }
    let Some(limit) = ui.ctx().data(|d| d.get_temp::<Option<f32>>(egui::Id::new(LIMIT_ID))).flatten() else { return true };
    let full = egui::Id::new((LIMIT_ID, "full"));
    if ui.ctx().data(|d| d.get_temp::<bool>(full)).unwrap_or(false) {
        return false;
    }
    let fits = ui.cursor().min.x + w <= limit;
    if !fits {
        ui.ctx().data_mut(|d| d.insert_temp(full, true));
    }
    fits
}

/// An empty response for a control the one-line ribbon leaves out.
fn left_out(ui: &mut Ui) -> Response {
    // Takes no room and no spacing, so the line can draw its buttons one at a time.
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    ui.interact(Rect::NOTHING, egui::Id::new(("krub_left_out", n)), Sense::hover())
}

/// Shortcut text for a command (`⌘B` on macOS, `Ctrl+B` elsewhere): its first key in effect,
/// custom keys included (Customize Keyboard).
pub fn shortcut_text(app: &WordApp, id: &str) -> String {
    let keys = app.session.keymap.keys_for(&app.session.registry, id);
    keys.first().map(|k| key_text(k)).unwrap_or_default()
}

/// A key as the platform writes it (`⌘⇧K` on macOS, `Ctrl+Shift+K` elsewhere).
pub fn key_text(sc: &str) -> String {
    if sc.is_empty() {
        return String::new();
    }
    if cfg!(target_os = "macos") {
        sc.replace("Mod+", "⌘").replace("Shift+", "⇧").replace("Alt+", "⌥").replace("Ctrl+", "⌃")
    } else {
        sc.replace("Mod+", "Ctrl+")
    }
}

/// `label` is already in the interface language.
fn tooltip(app: &WordApp, resp: Response, label: &str, id: &str) -> Response {
    let sc = shortcut_text(app, id);
    let desc = app.session.registry.get(id).map(|s| crate::i18n::location(s.location)).unwrap_or_default();
    // Commands the front end runs itself, described in a line of their own.
    let desc = if id == "ui.qrCode" { tl!(crate::qr::TIP).to_string() } else { desc };
    let enabled = app.session.registry.get(id).map(|s| (s.enabled)(&app.session).is_none()).unwrap_or(true);
    resp.on_hover_ui(|ui| {
        ui.set_max_width(260.0);
        if sc.is_empty() {
            ui.label(egui::RichText::new(label).font(crate::theme::semibold(12.0)));
        } else {
            ui.label(egui::RichText::new(format!("{label} ({sc})")).font(crate::theme::semibold(12.0)));
        }
        if !desc.is_empty() {
            ui.label(egui::RichText::new(desc).small().weak());
        }
        if !enabled {
            ui.label(egui::RichText::new(tl!("Not available right now")).small().weak());
        }
    })
}

/// Record a keytip badge over a control's rect when keytips are showing commands. `ui` reaches
/// the phase and badge list through egui memory, so widgets without `&mut WordApp` can record too.
fn keytip_badge(ui: &Ui, rect: Rect, id: &str, name: &str) {
    if ui.data(|d| d.get_temp::<crate::keytips::Phase>(crate::keytips::phase_id())) != Some(crate::keytips::Phase::Commands) {
        return;
    }
    let tab = ui.data(|d| d.get_temp::<String>(crate::keytips::tab_id())).unwrap_or_default();
    let controls = crate::keytips::controls_public(&tab);
    // Match by command id first; fall back to tooltip prefix, since widget tooltips carry
    // extra text ("Paste (⌘V)") the canonical control name does not.
    let Some(i) = controls
        .iter()
        .position(|c| c.id == id && id != "ui.dialog")
        .or_else(|| controls.iter().position(|c| c.tip == name))
        .or_else(|| controls.iter().position(|c| name.starts_with(c.tip)))
    else {
        return;
    };
    let letter = ui.data(|d| d.get_temp::<Vec<String>>(crate::keytips::letters_id().with(&tab))).and_then(|l| l.get(i).cloned());
    if let Some(l) = letter {
        ui.data_mut(|d| {
            let mut v: Vec<(Rect, String)> = d.get_temp::<Vec<(Rect, String)>>(crate::keytips::rects_id()).unwrap_or_default();
            v.push((rect, l));
            d.insert_temp(crate::keytips::rects_id(), v);
        });
    }
}

/// Whether a command exists and is enabled.
pub fn enabled(app: &WordApp, id: &str) -> bool {
    // No document open (#1129): only what opens one, Help and the settings.
    if !app.has_document() && !crate::works_without_document(id) {
        return false;
    }
    match app.session.registry.get(id) {
        Some(s) => {
            (s.enabled)(&app.session).is_none()
                && !app.session.view_blocks(id, s.mutates)
                // A locked object's commands are greyed (owner, 2026-11-23).
                && !(s.mutates && wordcraft_engine::cmd::objects::object_lock_refuses(&app.session, id))
        }
        // Zotero: one command at a time, and only in the desktop app.
        None if id.starts_with("ui.zotero.") => app.zotero.busy.is_none() && !cfg!(target_arch = "wasm32"),
        None if id == "ui.linkTextBox" => enabled(app, "shape.link"),
        None if id == "ui.changePicture" => !wordcraft_engine::cmd::objects::selection_locked(&app.session),
        None if id == "ui.crop" => crate::crop::can_toggle(app) && !wordcraft_engine::cmd::objects::selection_locked(&app.session),
        None => id.starts_with("ui."),
    }
}

pub(crate) fn bg(ui: &Ui, r: Rect, resp: &Response, checked: bool, t: &Tokens) {
    let fill = if resp.is_pointer_button_down_on() {
        t.pressed
    } else if checked {
        t.checked
    } else if resp.hovered() {
        t.hover
    } else {
        return;
    };
    ui.painter().rect_filled(r, CornerRadius::same(4), fill);
    if checked {
        ui.painter().rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, t.checked_border), egui::StrokeKind::Inside);
    }
}

pub(crate) const RIBBON_CONTROL_TAG: &str = "wordcraft_ribbon_controls";

/// Ribbon controls have a light face, a fine outline, and a small visual gap.
pub(crate) fn ribbon_control_bg(ui: &Ui, rect: Rect, response: &Response, checked: bool, t: &Tokens) {
    note_kept_end(ui, rect.max.x);
    if !ui.stack().iter().any(|stack| stack.tags().contains(RIBBON_CONTROL_TAG)) {
        bg(ui, rect, response, checked, t);
        return;
    }
    let pressed = response.is_pointer_button_down_on();
    let fill = if pressed {
        t.pressed
    } else if checked {
        t.checked
    } else if response.hovered() {
        t.hover
    } else {
        t.ribbon_button
    };
    let border = if checked || pressed {
        t.checked_border
    } else if response.hovered() {
        t.border_strong
    } else {
        t.ribbon_button_border
    };
    let radius = CornerRadius::same(3);
    let rect = rect.shrink(0.75);
    ui.painter().rect(rect, radius, fill, Stroke::new(0.6, border), egui::StrokeKind::Inside);
    if pressed || checked {
        ui.painter().line_segment(
            [pos2(rect.left() + 3.0, rect.top() + 1.5), pos2(rect.right() - 3.0, rect.top() + 1.5)],
            Stroke::new(1.0, t.icon.gamma_multiply(0.22)),
        );
    }
}

/// Runs a ribbon button's command, then hands keyboard focus back to the document so typing
/// continues without another click, as in Word (#686). Interface commands (`ui.*`) open dialogs,
/// panes and tabs that take focus themselves, so they keep it.
pub(crate) fn run_from_ribbon(app: &mut WordApp, id: &str, params: Value) {
    let _ = app.run(id, params);
    if !id.starts_with("ui.") {
        app.canvas.want_focus = true;
    }
}

/// A large ribbon button: [`BIG_ICON`] icon over a (possibly two-line) label, as tall as two rows.
pub fn big(ui: &mut Ui, app: &mut WordApp, icon: &str, label: &str, id: &str, params: Value, menu: bool) -> Response {
    big_button(ui, app, icon, label, id, params, menu, false)
}

/// A large ribbon button for a mode that stays on (`checked` draws it pressed), run without params.
pub fn big_toggle(ui: &mut Ui, app: &mut WordApp, icon: &str, label: &str, id: &str, checked: bool) -> Response {
    big_button(ui, app, icon, label, id, Value::Object(Default::default()), false, checked)
}

/// Size of the drop-down marker drawn after a label or beside a split button (#659: one marker,
/// the `dropdown` icon, everywhere; no text glyph).
pub const DROPDOWN: f32 = 10.0;

/// One centred label line (top at `y`); `marker` draws the drop-down icon after the text, in the
/// text's colour, and the pair is centred together.
pub fn label_line(ui: &Ui, cx: f32, y: f32, text: &str, font: egui::FontId, color: Color32, marker: bool) {
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, color);
    let extra = if marker { DROPDOWN + 3.0 } else { 0.0 };
    let size = galley.size();
    let x = cx - (size.x + extra) / 2.0;
    ui.painter().galley(pos2(x, y), galley, color);
    if marker {
        let c = pos2(x + size.x + 3.0 + DROPDOWN / 2.0, y + size.y / 2.0);
        icons::paint(ui.painter(), Rect::from_center_size(c, vec2(DROPDOWN, DROPDOWN)), "dropdown", color, color);
    }
}

#[allow(clippy::too_many_arguments)]
fn big_button(ui: &mut Ui, app: &mut WordApp, icon: &str, label: &str, id: &str, params: Value, menu: bool, checked: bool) -> Response {
    if !kept_est(ui, id, icon, SMALL_W + 6.0, label) {
        return left_out(ui);
    }
    if compact(ui) {
        // One-line ribbon: an icon (the name is the tooltip); a side panel: icon and name.
        let name = one_line(tl!(label));
        if line(ui).is_some() {
            return small_with_width(ui, app, icon, None, &name, id, params, checked, 0.0);
        }
        return labeled_button(ui, app, icon, &name, id, (!menu).then_some(params), checked, menu, 0.0);
    }
    let label = tl!(label);
    // Tooltips, keytips and accessible names are one line: Thai phrases join with no space.
    let thai = label.chars().any(|c| ('\u{0E00}'..='\u{0E7F}').contains(&c));
    let plain = label.replace('\n', if thai { "" } else { " " });
    let t = Tokens::get(ui.ctx());
    let galley_w =
        label.split('\n').map(|l| ui.ctx().fonts_mut(|f| f.layout_no_wrap(l.to_string(), regular(11.5), t.text).size().x)).fold(0.0, f32::max);
    let w = (galley_w + 12.0).max(44.0);
    let (r, resp) = ui.allocate_exact_size(vec2(w, CONTENT_H), Sense::click());
    keytip_badge(ui, r, id, &plain);
    let on = enabled(app, id);
    ribbon_control_bg(ui, r, &resp, checked, &t);
    let ic = Rect::from_center_size(pos2(r.center().x, r.min.y + BIG_ICON_Y), vec2(BIG_ICON, BIG_ICON));
    let (c, a) = if on { (t.icon, t.accent) } else { (t.text_disabled, t.text_disabled) };
    icons::paint(ui.painter(), ic, icon, c, a);
    let mut y = r.min.y + BIG_LABEL_Y;
    let lines: Vec<&str> = label.split('\n').collect();
    for (i, l) in lines.iter().enumerate() {
        label_line(ui, r.center().x, y, l, regular(11.5), if on { t.text } else { t.text_disabled }, menu && i + 1 == lines.len());
        y += LABEL_PITCH;
    }
    let resp = tooltip(app, resp, &plain, id);
    resp.widget_info(|| {
        let accessible_label = plain.clone();
        if id == "view.navigationPane" {
            egui::WidgetInfo::selected(egui::WidgetType::Checkbox, on && ui.is_enabled(), checked, accessible_label)
        } else {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, on && ui.is_enabled(), accessible_label)
        }
    });
    command_menu(&resp, app, id);
    if resp.clicked() && on && !menu {
        run_from_ribbon(app, id, params);
    }
    resp
}

/// A large button's label on one line: Thai phrases join with no space.
fn one_line(label: &str) -> String {
    let thai = label.chars().any(|c| ('\u{0E00}'..='\u{0E7F}').contains(&c));
    label.replace('\n', if thai { "" } else { " " })
}

/// A small button: icon only; `checked` draws the toggled state. `label` is not drawn (small
/// buttons carry no text in the two-size ribbon); the name is `tip`, shown as the tooltip.
pub fn small(ui: &mut Ui, app: &mut WordApp, icon: &str, label: Option<&str>, tip: &str, id: &str, params: Value, checked: bool) -> Response {
    small_with_width(ui, app, icon, label, tip, id, params, checked, 0.0)
}

/// A small button with its name after the icon (References › Captions' Insert Table of Figures
/// and Insert Table of Tables): the icon keeps the small button's size and place, the text
/// follows on the right. `min_width` lines up buttons stacked in one column
/// ([`small_labeled_width`]).
pub fn small_labeled(ui: &mut Ui, app: &mut WordApp, icon: &str, label: &str, id: &str, params: Value, min_width: f32) -> Response {
    labeled_button(ui, app, icon, label, id, Some(params), false, false, min_width)
}

/// The button [`small_labeled`] draws. `run`: the parameters `id` runs with on a click (`None`:
/// the caller opens a menu from the response); `checked` draws the toggled state; `dropdown`
/// adds a menu marker after the text.
#[allow(clippy::too_many_arguments)]
pub fn labeled_button(
    ui: &mut Ui,
    app: &mut WordApp,
    icon: &str,
    label: &str,
    id: &str,
    run: Option<Value>,
    checked: bool,
    dropdown: bool,
    min_width: f32,
) -> Response {
    labeled_button_sized(ui, app, icon, label, id, run, checked, dropdown, min_width, false)
}

/// A side pane grid button: [`labeled_button`] exactly `width` wide (owner, 2026-11-22: pane
/// buttons in even grids). A label too long for it is set smaller, down to 9.5 pt, then cut; the
/// tooltip and the name keep it whole.
#[allow(clippy::too_many_arguments)]
pub fn pane_button(
    ui: &mut Ui,
    app: &mut WordApp,
    icon: &str,
    label: &str,
    id: &str,
    run: Option<Value>,
    checked: bool,
    dropdown: bool,
    width: f32,
) -> Response {
    labeled_button_sized(ui, app, icon, label, id, run, checked, dropdown, width, true)
}

#[allow(clippy::too_many_arguments)]
fn labeled_button_sized(
    ui: &mut Ui,
    app: &mut WordApp,
    icon: &str,
    label: &str,
    id: &str,
    run: Option<Value>,
    checked: bool,
    dropdown: bool,
    min_width: f32,
    exact: bool,
) -> Response {
    if !kept(ui, id, icon, label) {
        return left_out(ui);
    }
    let label = tl!(label);
    let t = Tokens::get(ui.ctx());
    let on = if run.is_some() { enabled(app, id) } else { menu_enabled(app, id) };
    let color = if on { t.text } else { t.text_disabled };
    let marker = if dropdown { DROPDOWN + 4.0 } else { 0.0 };
    let galley = if exact {
        let room = (min_width - SMALL_W - 6.0 - marker).max(1.0);
        let wide = ui.painter().layout_no_wrap(label.to_string(), regular(11.5), color).size().x;
        let size = if wide > room && wide > 0.0 { (11.5 * room / wide).max(9.5) } else { 11.5 };
        let job = egui::text::LayoutJob {
            wrap: egui::text::TextWrapping::truncate_at_width(room),
            ..egui::text::LayoutJob::simple_singleline(label.to_string(), regular(size), color)
        };
        ui.painter().layout_job(job)
    } else {
        ui.painter().layout_no_wrap(label.to_string(), regular(11.5), color)
    };
    let w = if exact { min_width.max(SMALL_W) } else { (SMALL_W + galley.size().x + 8.0 + marker).max(min_width) };
    let (r, resp) = ui.allocate_exact_size(vec2(w, SMALL_H), Sense::click());
    keytip_badge(ui, r, id, label);
    ribbon_control_bg(ui, r, &resp, checked, &t);
    let ic = Rect::from_center_size(pos2(r.min.x + SMALL_W / 2.0, r.center().y), vec2(SMALL_ICON, SMALL_ICON));
    let (c, a) = if on { (t.icon, t.accent) } else { (t.text_disabled, t.text_disabled) };
    icons::paint(ui.painter(), ic, icon, c, a);
    let text_x = r.min.x + SMALL_W;
    let text_w = galley.size().x;
    ui.painter().galley(pos2(text_x, r.center().y - galley.size().y / 2.0), galley, color);
    if dropdown {
        let mc = pos2(text_x + text_w + 3.0 + DROPDOWN / 2.0, r.center().y);
        icons::paint(ui.painter(), Rect::from_center_size(mc, vec2(DROPDOWN, DROPDOWN)), "dropdown", c, c);
    }
    let resp = tooltip(app, resp, label, id);
    command_menu(&resp, app, id);
    if let Some(params) = run
        && resp.clicked()
        && on
    {
        run_from_ribbon(app, id, params);
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, on && ui.is_enabled(), label));
    resp
}

/// A side pane choice `w` wide: `label` centred on the ribbon's face, drawn on while `on` (one of
/// a set, like the Table pane's Apply to).
pub fn pane_choice(ui: &mut Ui, label: &str, on: bool, w: f32) -> Response {
    let t = Tokens::get(ui.ctx());
    let (r, resp) = ui.allocate_exact_size(vec2(w, SMALL_H), Sense::click());
    ribbon_control_bg(ui, r, &resp, on, &t);
    let color = if ui.is_enabled() { t.text } else { t.text_disabled };
    let job = egui::text::LayoutJob {
        wrap: egui::text::TextWrapping::truncate_at_width((w - 8.0).max(1.0)),
        ..egui::text::LayoutJob::simple_singleline(label.to_string(), regular(11.5), color)
    };
    let galley = ui.painter().layout_job(job);
    ui.painter().galley(r.center() - galley.size() / 2.0, galley, color);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, ui.is_enabled(), on, label));
    resp
}

/// A side pane icon button `w` wide with the ribbon's face (an even row of actions, like the
/// Styles pane's): `tip` is its tooltip and name. `toggle`: `Some(on)` makes it a toggle (a
/// checkbox to assistive technology), drawn pressed while on.
pub fn pane_icon(ui: &mut Ui, icon: &str, tip: &str, toggle: Option<bool>, w: f32) -> Response {
    let on = toggle.unwrap_or(false);
    let t = Tokens::get(ui.ctx());
    let (r, resp) = ui.allocate_exact_size(vec2(w.max(SMALL_W), SMALL_H), Sense::click());
    ribbon_control_bg(ui, r, &resp, on, &t);
    let (c, a) = if ui.is_enabled() { (t.icon, t.accent) } else { (t.text_disabled, t.text_disabled) };
    icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(SMALL_ICON, SMALL_ICON)), icon, c, a);
    resp.widget_info(|| match toggle {
        Some(on) => egui::WidgetInfo::selected(egui::WidgetType::Checkbox, ui.is_enabled(), on, tip),
        None => egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), tip),
    });
    resp.on_hover_text(tip)
}

/// Height of a side pane tile ([`pane_tile`]).
pub const TILE_H: f32 = 48.0;

/// A side pane tile (owner, 2026-11-22: panes set their buttons in even grids): the icon over
/// one centred label line, exactly `width` wide, with the ribbon's face. A label too long for the
/// tile is set smaller, down to 9.5 pt, then cut. `run`, `checked` and `dropdown` as in
/// [`labeled_button`].
#[allow(clippy::too_many_arguments)]
pub fn pane_tile(
    ui: &mut Ui,
    app: &mut WordApp,
    icon: &str,
    label: &str,
    id: &str,
    run: Option<Value>,
    checked: bool,
    dropdown: bool,
    width: f32,
) -> Response {
    let label_en = label;
    let label = tl!(label);
    let t = Tokens::get(ui.ctx());
    let on = if run.is_some() { enabled(app, id) } else { menu_enabled(app, id) };
    // The drawn line may be worded shorter for the tile; the tooltip and the name keep `label`.
    let shown = crate::i18n::tc("pane tile", label_en);
    let color = if on { t.text } else { t.text_disabled };
    let (r, resp) = ui.allocate_exact_size(vec2(width.max(SMALL_W), TILE_H), Sense::click());
    keytip_badge(ui, r, id, label);
    ribbon_control_bg(ui, r, &resp, checked, &t);
    let ic = Rect::from_center_size(pos2(r.center().x, r.top() + 16.0), vec2(SMALL_ICON, SMALL_ICON));
    let (c, a) = if on { (t.icon, t.accent) } else { (t.text_disabled, t.text_disabled) };
    icons::paint(ui.painter(), ic, icon, c, a);
    let marker = if dropdown { DROPDOWN + 3.0 } else { 0.0 };
    let room = (r.width() - 8.0 - marker).max(1.0);
    let wide = ui.painter().layout_no_wrap(shown.to_string(), regular(11.5), color).size().x;
    let size = if wide > room && wide > 0.0 { (11.5 * room / wide).max(9.5) } else { 11.5 };
    let job = egui::text::LayoutJob {
        wrap: egui::text::TextWrapping::truncate_at_width(room),
        ..egui::text::LayoutJob::simple_singleline(shown.to_string(), regular(size), color)
    };
    let galley = ui.painter().layout_job(job);
    let gs = galley.size();
    let x = r.center().x - (gs.x + marker) / 2.0;
    let y = r.top() + 30.0;
    ui.painter().galley(pos2(x, y), galley, color);
    if dropdown {
        let mc = pos2(x + gs.x + 3.0 + DROPDOWN / 2.0, y + gs.y / 2.0);
        icons::paint(ui.painter(), Rect::from_center_size(mc, vec2(DROPDOWN, DROPDOWN)), "dropdown", c, c);
    }
    let resp = tooltip(app, resp, label, id);
    command_menu(&resp, app, id);
    if let Some(params) = run
        && resp.clicked()
        && on
    {
        run_from_ribbon(app, id, params);
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, on && ui.is_enabled(), label));
    resp
}

/// A side panel's tab (UI experiment, owner 2026-11-23): an icon over one centred label line,
/// exactly `width` wide, in the face of [`pane_tile`]; `on` draws it chosen.
pub fn pane_tab(ui: &mut Ui, icon: &str, label: &str, on: bool, width: f32) -> Response {
    let t = Tokens::get(ui.ctx());
    let (r, resp) = ui.allocate_exact_size(vec2(width.max(SMALL_W), TILE_H), Sense::click());
    ribbon_control_bg(ui, r, &resp, on, &t);
    let ic = Rect::from_center_size(pos2(r.center().x, r.top() + 16.0), vec2(SMALL_ICON, SMALL_ICON));
    icons::paint(ui.painter(), ic, icon, t.icon, t.accent);
    let room = (r.width() - 8.0).max(1.0);
    let wide = ui.painter().layout_no_wrap(label.to_string(), regular(11.5), t.text).size().x;
    let size = if wide > room && wide > 0.0 { (11.5 * room / wide).max(9.5) } else { 11.5 };
    let job = egui::text::LayoutJob {
        wrap: egui::text::TextWrapping::truncate_at_width(room),
        ..egui::text::LayoutJob::simple_singleline(label.to_string(), regular(size), t.text)
    };
    let galley = ui.painter().layout_job(job);
    let gs = galley.size();
    ui.painter().galley(pos2(r.center().x - gs.x / 2.0, r.top() + 30.0), galley, t.text);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, on, label));
    resp
}

/// The width of the widest of these [`small_labeled`] buttons.
pub fn small_labeled_width(ui: &Ui, labels: &[&str]) -> f32 {
    let t = Tokens::get(ui.ctx());
    labels.iter().map(|l| ui.painter().layout_no_wrap(tl!(l).to_string(), regular(11.5), t.text).size().x).fold(0.0, f32::max) + SMALL_W + 8.0
}

/// A small control that can expand to fill its share of an aligned row.
pub fn small_with_width(
    ui: &mut Ui,
    app: &mut WordApp,
    icon: &str,
    label: Option<&str>,
    tip: &str,
    id: &str,
    params: Value,
    checked: bool,
    min_width: f32,
) -> Response {
    let _ = label;
    if !kept_est(ui, id, icon, SMALL_W + 6.0, tip) {
        return left_out(ui);
    }
    let tip = tl!(tip);
    let t = Tokens::get(ui.ctx());
    let (sw, sh, si) = small_size(ui);
    if !room(ui, sw.max(min_width)) {
        return left_out(ui);
    }
    let (r, resp) = ui.allocate_exact_size(vec2(sw.max(min_width), sh), Sense::click());
    keytip_badge(ui, r, id, tip);
    let on = enabled(app, id);
    ribbon_control_bg(ui, r, &resp, checked, &t);
    let ic = Rect::from_center_size(r.center(), vec2(si, si));
    let (c, a) = if on { (t.icon, t.accent) } else { (t.text_disabled, t.text_disabled) };
    icons::paint(ui.painter(), ic, icon, c, a);
    let resp = tooltip(app, resp, tip, id);
    command_menu(&resp, app, id);
    if resp.clicked() && on {
        run_from_ribbon(app, id, params);
    }
    resp.widget_info(|| {
        if matches!(id, "view.ruler" | "view.gridlines" | "view.navigationPane" | "view.hideWhiteSpace" | "view.textBoundaries") {
            egui::WidgetInfo::selected(egui::WidgetType::Checkbox, on && ui.is_enabled(), checked, tip)
        } else {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, on && ui.is_enabled(), tip)
        }
    });
    resp
}

/// A split button: the left part runs `id`, the arrow opens a menu filled by `menu`.
pub fn split(
    ui: &mut Ui,
    app: &mut WordApp,
    icon: &str,
    tip: &str,
    id: &str,
    params: Value,
    checked: bool,
    swatch: Option<Color32>,
    menu: impl FnOnce(&mut Ui, &mut WordApp),
) {
    split_labeled(ui, app, icon, None, tip, id, params, checked, swatch, menu);
}

/// A split button with an optional label after its icon (Table Design's Shading). The button
/// and its arrow stay on one row, also in a column of small buttons.
pub fn split_labeled(
    ui: &mut Ui,
    app: &mut WordApp,
    icon: &str,
    label: Option<&str>,
    tip: &str,
    id: &str,
    params: Value,
    checked: bool,
    swatch: Option<Color32>,
    menu: impl FnOnce(&mut Ui, &mut WordApp),
) {
    if !kept_est(ui, id, icon, SMALL_W + 18.0, tip) {
        return;
    }
    let tip = tl!(tip);
    // Small buttons carry no text in the two-size ribbon: the label is the tooltip's business.
    let _ = label;
    let t = Tokens::get(ui.ctx());
    let text_w = 0.0;
    let (sw, sh, si) = small_size(ui);
    if !room(ui, sw + 12.0 + ui.spacing().item_spacing.x) {
        return;
    }
    let gap = ui.spacing().item_spacing.x;
    // A row exactly the button's size (`ui.horizontal` would make it a little taller).
    ui.allocate_ui_with_layout(vec2(sw + text_w + gap + 11.0, sh), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        let (r, resp) = ui.allocate_exact_size(vec2(sw + text_w, sh), Sense::click());
        keytip_badge(ui, r, id, tip);
        let (ar, aresp) = ui.allocate_exact_size(vec2(11.0, sh), Sense::click());
        ribbon_control_bg(ui, r, &resp, checked, &t);
        ribbon_control_bg(ui, ar, &aresp, false, &t);
        let ir = Rect::from_min_size(r.min, vec2(sw, sh));
        let ic = Rect::from_center_size(ir.center(), vec2(si, si));
        icons::paint(ui.painter(), ic, icon, t.icon, t.accent);
        if let Some(sw) = swatch {
            // Over the icon's own colour bar, outlined so a pale colour still shows.
            let bar = Rect::from_min_max(pos2(ic.min.x + 2.0, ic.min.y + 16.5), pos2(ic.max.x - 2.0, ic.min.y + 19.0));
            ui.painter().rect_filled(bar, 0.0, sw);
            ui.painter().rect_stroke(bar, 0.0, Stroke::new(0.6, t.border_strong), egui::StrokeKind::Inside);
        }
        icons::paint(ui.painter(), Rect::from_center_size(ar.center(), vec2(DROPDOWN, DROPDOWN)), "dropdown", t.icon, t.accent);
        // Named as the large split button's two parts are ("Paste", "Paste options").
        let on = enabled(app, id) && ui.is_enabled();
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, on, tip));
        aresp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), format!("{tip} options")));
        let resp = tooltip(app, resp, tip, id);
        command_menu(&resp, app, id);
        if resp.clicked() {
            run_from_ribbon(app, id, params);
        }
        egui::Popup::menu(&aresp).show(|ui| {
            ui.set_min_width(180.0);
            menu(ui, app);
        });
    });
}

/// Whether a menu button whose menu is about command `id` is on ("" = always).
pub fn menu_enabled(app: &WordApp, id: &str) -> bool {
    id.is_empty() || enabled(app, id)
}

/// A button that only opens a menu (icon + label + drop-down marker).
pub fn menu_button(
    ui: &mut Ui,
    app: &mut WordApp,
    icon: &str,
    label: Option<&str>,
    tip: &str,
    big_btn: bool,
    id: &str,
    menu: impl FnOnce(&mut Ui, &mut WordApp),
) {
    if !kept_est(ui, id, icon, SMALL_W + 16.0, tip) {
        return;
    }
    let (label, tip) = (label.map(|l| tl!(l)), tl!(tip));
    let t = Tokens::get(ui.ctx());
    // One-line ribbon: a small menu button; a side panel: icon, name and marker.
    let big_btn = big_btn && line(ui).is_none();
    if big_btn && compact(ui) {
        let resp = labeled_button(ui, app, icon, &one_line(label.unwrap_or(tip)), id, None, false, true, 0.0);
        if menu_enabled(app, id) {
            egui::Popup::menu(&resp).show(|ui| {
                ui.set_min_width(200.0);
                menu(ui, app);
            });
        }
        return;
    }
    // `id` names the command the menu is about (Header for the Header menu…); while it is
    // disabled the button greys out and doesn't open, like the other ribbon buttons. "" = always on.
    let on = menu_enabled(app, id);
    let (c, a, text) = if on { (t.icon, t.accent, t.text) } else { (t.text_disabled, t.text_disabled, t.text_disabled) };
    let resp = if big_btn {
        let galley_w = label
            .unwrap_or("")
            .split('\n')
            .map(|l| ui.ctx().fonts_mut(|f| f.layout_no_wrap(l.to_string(), regular(11.5), t.text).size().x))
            .fold(0.0, f32::max);
        let w = (galley_w + 22.0).max(44.0);
        let (r, resp) = ui.allocate_exact_size(vec2(w, CONTENT_H), Sense::click());
        keytip_badge(ui, r, "menu", tip);
        ribbon_control_bg(ui, r, &resp, false, &t);
        icons::paint(ui.painter(), Rect::from_center_size(pos2(r.center().x, r.min.y + BIG_ICON_Y), vec2(BIG_ICON, BIG_ICON)), icon, c, a);
        let lines: Vec<&str> = label.unwrap_or("").split('\n').collect();
        let mut y = r.min.y + BIG_LABEL_Y;
        for (i, l) in lines.iter().enumerate() {
            label_line(ui, r.center().x, y, l, regular(11.5), text, i + 1 == lines.len());
            y += LABEL_PITCH;
        }
        resp
    } else {
        // Small: icon and drop-down marker only; the name is the tooltip.
        let (sw, sh, si) = small_size(ui);
        if !room(ui, sw + 10.0) {
            return;
        }
        let (r, resp) = ui.allocate_exact_size(vec2(sw + 10.0, sh), Sense::click());
        keytip_badge(ui, r, "menu", tip);
        ribbon_control_bg(ui, r, &resp, false, &t);
        icons::paint(ui.painter(), Rect::from_center_size(pos2(r.min.x + sw / 2.0, r.center().y), vec2(si, si)), icon, c, a);
        icons::paint(ui.painter(), Rect::from_center_size(pos2(r.max.x - 6.0, r.center().y), vec2(DROPDOWN, DROPDOWN)), "dropdown", c, c);
        resp
    };
    let resp = resp.on_hover_text(tip);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, on, tip));
    if !on {
        return;
    }
    egui::Popup::menu(&resp).show(|ui| {
        ui.set_min_width(200.0);
        menu(ui, app);
    });
}

/// Width of the dropdown target at the right end of a large split button's label row. It is
/// reserved beside the label, so no visible text opens the menu (the KrubOffice split button,
/// shared with KhitKrub and PhutKrub).
pub const SPLIT_ARROW_W: f32 = 18.0;

/// A large split button (Home › Paste): the icon and the label text run `id`; only the
/// drop-down strip at the right end of the label row opens the menu filled by `menu`. The two
/// parts are named "<label>" and "<label> options" for screen readers and UI tests.
pub fn big_split(
    ui: &mut Ui,
    app: &mut WordApp,
    icon: &str,
    label: &str,
    tip: &str,
    id: &str,
    params: Value,
    menu: impl FnOnce(&mut Ui, &mut WordApp),
) {
    if compact(ui) {
        let _ = label;
        return split(ui, app, icon, tip, id, params, false, None, menu);
    }
    let (label, tip) = (tl!(label), tl!(tip));
    let t = Tokens::get(ui.ctx());
    let on = enabled(app, id);
    let (c, a, text) = if on { (t.icon, t.accent, t.text) } else { (t.text_disabled, t.text_disabled, t.text_disabled) };
    let galley_w =
        label.split('\n').map(|l| ui.ctx().fonts_mut(|f| f.layout_no_wrap(l.to_string(), regular(11.5), t.text).size().x)).fold(0.0, f32::max);
    let w = (galley_w + 12.0 + SPLIT_ARROW_W).max(44.0);
    let (r, resp) = ui.allocate_exact_size(vec2(w, CONTENT_H), if on { Sense::click() } else { Sense::hover() });
    let ar = Rect::from_min_max(pos2(r.max.x - SPLIT_ARROW_W, r.min.y + BIG_LABEL_Y - 2.0), r.max);
    // Added after the main part, so it wins the pointer inside its strip. The menu stays
    // reachable while the command is off (its other items have their own state).
    let aresp = ui.interact(ar, resp.id.with("split-arrow"), Sense::click());
    keytip_badge(ui, r, id, tip);
    ribbon_control_bg(ui, r, &resp, false, &t);
    if aresp.hovered() || aresp.is_pointer_button_down_on() {
        bg(ui, ar, &aresp, false, &t);
    }
    icons::paint(ui.painter(), Rect::from_center_size(pos2(r.center().x, r.min.y + BIG_ICON_Y), vec2(BIG_ICON, BIG_ICON)), icon, c, a);
    let lines: Vec<&str> = label.split('\n').collect();
    let label_cx = (r.min.x + ar.min.x) / 2.0;
    let mut y = r.min.y + BIG_LABEL_Y;
    for l in &lines {
        label_line(ui, label_cx, y, l, regular(11.5), text, false);
        y += LABEL_PITCH;
    }
    let last_y = r.min.y + BIG_LABEL_Y + LABEL_PITCH * lines.len().saturating_sub(1) as f32;
    icons::paint(ui.painter(), Rect::from_center_size(pos2(ar.center().x, last_y + 7.0), vec2(DROPDOWN, DROPDOWN)), "dropdown", text, text);
    let name = label.replace('\n', " ");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, on, &name));
    aresp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{name} options")));
    let resp = tooltip(app, resp, tip, id);
    let aresp = aresp.on_hover_text(tip);
    command_menu(&resp, app, id);
    if on && resp.clicked() {
        run_from_ribbon(app, id, params);
    }
    egui::Popup::menu(&aresp).show(|ui| {
        ui.set_min_width(200.0);
        menu(ui, app);
    });
}

#[cfg(test)]
thread_local! {
    /// Groups drawn taller than [`CONTENT_H`] (title and height): their content runs into the
    /// group label below, as View › Show did with four check boxes in one column.
    pub(crate) static TALL_GROUPS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A ribbon group: content, a centred label below and a divider on the right.
pub fn group(ui: &mut Ui, title: &str, app: &mut WordApp, add: impl FnOnce(&mut Ui, &mut WordApp)) {
    // The English title keys the group (tests, custom groups); the drawn title is translated.
    group_titled(ui, title, tl!(title), app, add);
}

/// A ribbon group whose title is shown as is (a custom group's name, Customize Ribbon).
pub fn group_titled(ui: &mut Ui, id_title: &str, title: &str, app: &mut WordApp, add: impl FnOnce(&mut Ui, &mut WordApp)) {
    let t = Tokens::get(ui.ctx());
    if compact(ui) {
        // One-line ribbon: no name; a divider after a group that kept anything (unless the line
        // draws its own, between buttons it orders itself).
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new(GROUP_ID), id_title.to_string()));
        let no_dividers = ui.ctx().data(|d| d.get_temp::<bool>(egui::Id::new(NO_DIVIDERS_ID))).unwrap_or(false);
        let start = ui.cursor().min;
        let h = line_button().0;
        // Drawn in a child first: a group with nothing on the line takes no room and no spacing,
        // so the line can draw its buttons one at a time.
        let max = Rect::from_min_size(start, vec2(ui.available_width().max(0.0), h));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(max).layout(egui::Layout::left_to_right(egui::Align::Center)));
        child.spacing_mut().item_spacing = vec2(1.0, 0.0);
        add(&mut child, app);
        let used = child.min_rect();
        let used_w = if used.width() > 0.5 { used.max.x - start.x } else { 0.0 };
        if used_w > 0.0 {
            ui.allocate_rect(Rect::from_min_size(start, vec2(used_w, h)), Sense::hover());
        }
        let _ = (id_title, title);
        if !no_dividers && used_w >= SMALL_W / 2.0 {
            ui.add_space(2.0);
            let x = ui.cursor().min.x;
            ui.painter().line_segment([pos2(x, start.y + 5.0), pos2(x, start.y + h - 5.0)], Stroke::new(1.0, t.border));
            ui.add_space(3.0);
        }
        return;
    }
    // Groups show no names beneath them (owner, 2026-11-29: the Show ribbon group names option
    // is gone) and have no launchers (owner, 2026-11-13, as in OnlyOffice and the simplified
    // Office ribbon): their dialogs open from the end of a related menu, the right-click menu, a
    // shortcut and command search. The title still keys the group.
    let _ = title;
    let start = ui.cursor().min;
    let inner = ui.vertical(|ui| {
        ui.set_min_width(10.0);
        let content = ui.allocate_ui_with_layout(vec2(ui.available_width(), CONTENT_H), egui::Layout::left_to_right(egui::Align::Min), |ui| {
            ui.spacing_mut().item_spacing = vec2(1.0, 1.0);
            add(ui, app);
        });
        #[cfg(test)]
        if content.response.rect.height() > CONTENT_H + 0.5 {
            TALL_GROUPS.with(|g| g.borrow_mut().push(format!("{id_title}: {:.1}", content.response.rect.height())));
        }
        #[cfg(not(test))]
        let _ = (content, id_title);
    });
    let _ = inner;
    ui.add_space(5.0);
    let x = ui.cursor().min.x;
    ui.painter().line_segment([pos2(x, start.y + 4.0), pos2(x, start.y + CONTENT_H - 4.0)], Stroke::new(1.0, t.border));
    ui.add_space(6.0);
}

pub fn command_icon(id: &str) -> &str {
    const ICONS: &[(&str, &str)] = &[
        ("arrange.wrap", "wrapText"),
        ("draw.highlighter", "highlight"),
        ("format.border", "charborder"),
        ("format.color", "fontcolor"),
        ("format.growFont", "grow"),
        ("format.shrinkFont", "shrink"),
        ("format.strikethrough", "strike"),
        ("format.highlight", "highlight"),
        ("insert.signatureLine", "signature"),
        ("mailings.envelopes", "envelope"),
        ("mailings.insertField", "mergeField"),
        ("para.ltr", "textLtr"),
        ("para.rtl", "textRtl"),
        ("para.bullets", "bullets"),
        ("para.numbering", "numbering"),
        ("table.insertRowAbove", "insertAbove"),
        ("view.commentsPane", "showComments"),
        ("view.marks", "pilcrow"),
        ("edit.repeat", "redo"),
        ("file.new", "blankPage"),
        ("tools.customizeRibbon", "more"),
    ];
    ICONS.iter().find(|(c, _)| *c == id).map_or_else(|| id.rsplit('.').next().unwrap_or(id), |(_, icon)| *icon)
}

/// Right-click on a command's button: put it on (or take it off) the Quick Access Toolbar, or
/// open Customize Ribbon (#379).
pub fn command_menu(resp: &Response, app: &mut WordApp, id: &str) {
    resp.context_menu(|ui| {
        let known = app.session.registry.get(id).is_some();
        let on_qat = app.session.ribbon.qat().contains(&id);
        if known && !on_qat && ui.button(tl!("Add to Quick Access Toolbar")).clicked() {
            let _ = app.run("tools.customizeRibbon", serde_json::json!({"qatAdd": id}));
            ui.close();
        }
        if on_qat && ui.button(tl!("Remove from Quick Access Toolbar")).clicked() {
            let _ = app.run("tools.customizeRibbon", serde_json::json!({"qatRemove": id}));
            ui.close();
        }
        if known {
            ui.separator();
        }
        customize_menu_items(ui, app);
    });
}

/// "Customize the Ribbon…" and "Customize Quick Access Toolbar…" (context menus).
pub fn customize_menu_items(ui: &mut Ui, app: &mut WordApp) {
    if ui.button(tl!("Customize the Ribbon…")).clicked() {
        crate::dialogs_ribbon::open(app, crate::dialogs_ribbon::Page::Ribbon);
        ui.close();
    }
    if ui.button(tl!("Customize Quick Access Toolbar…")).clicked() {
        crate::dialogs_ribbon::open(app, crate::dialogs_ribbon::Page::QuickAccess);
        ui.close();
    }
}

/// `ui.horizontal` for the ribbon's tabs: in the one-line ribbon the items go straight into the
/// line, on its centre (UI experiment).
pub fn hrow(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    if compact(ui) {
        return add(ui);
    }
    ui.horizontal(add);
}

/// A row of small buttons (used inside a vertical stack).
pub fn row(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    if compact(ui) {
        // One line: the row's buttons go straight into the line, on its centre.
        return add(ui);
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = vec2(1.0, 0.0);
        add(ui);
    });
}

/// Word's standard colour grid (theme colours + tints, standard colours). Returns a picked hex.
pub fn color_grid(ui: &mut Ui, theme: &[wordcraft_doc::Rgb]) -> Option<String> {
    let mut picked = None;
    ui.label(egui::RichText::new(tl!("Theme Colors")).small().weak());
    let base: Vec<wordcraft_doc::Rgb> = theme.iter().take(10).copied().collect();
    let tint = |c: wordcraft_doc::Rgb, k: f32| {
        let f = |v: u8| if k >= 0.0 { (v as f32 + (255.0 - v as f32) * k) as u8 } else { (v as f32 * (1.0 + k)) as u8 };
        wordcraft_doc::Rgb(f(c.0), f(c.1), f(c.2))
    };
    let order = [1usize, 0, 3, 2, 4, 5, 6, 7, 8, 9];
    for k in [0.0f32, 0.8, 0.6, 0.4, -0.25, -0.5] {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(3.0, if k == 0.0 { 6.0 } else { 0.0 });
            for i in order {
                let Some(c) = base.get(i).copied() else { continue };
                let c = tint(c, k);
                if swatch(ui, c) {
                    picked = Some(c.hex());
                }
            }
        });
    }
    ui.add_space(4.0);
    ui.label(egui::RichText::new(tl!("Standard Colors")).small().weak());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = vec2(3.0, 0.0);
        for hex in ["C00000", "FF0000", "FFC000", "FFFF00", "92D050", "00B050", "00B0F0", "0070C0", "002060", "7030A0"] {
            if let Some(c) = wordcraft_doc::Rgb::parse(hex)
                && swatch(ui, c)
            {
                picked = Some(hex.to_string());
            }
        }
    });
    picked
}

pub(crate) fn swatch(ui: &mut Ui, c: wordcraft_doc::Rgb) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(15.0, 15.0), Sense::click());
    ui.painter().rect_filled(r, 0.0, Color32::from_rgb(c.0, c.1, c.2));
    let t = Tokens::get(ui.ctx());
    ui.painter().rect_stroke(
        r,
        0.0,
        Stroke::new(if resp.hovered() { 1.5 } else { 0.5 }, if resp.hovered() { t.accent } else { t.border_strong }),
        egui::StrokeKind::Inside,
    );
    resp.on_hover_text(format!("#{}", c.hex())).clicked()
}

/// A ribbon-style text field with a dropdown list. Returns a chosen/typed value; Enter commits
/// the typed text as is (the font size box relies on that: "1" must not become "10").
pub fn combo(
    ui: &mut Ui,
    id: &str,
    width: f32,
    current: &str,
    items: &[String],
    preview: Option<&dyn Fn(&mut Ui, &str) -> Response>,
) -> Option<String> {
    combo_impl(ui, id, width, current, items, preview, false, None)
}

/// What [`font_combo`] returns when its list's last entry, Add Font…, is chosen (#582): the
/// caller runs `font.add`, which shows a file picker. Not a family name anyone can type.
pub const ADD_FONT: &str = "\u{1}font.add";

/// What [`font_combo`] returns when "Load System Installed Fonts…" is chosen on web: the
/// caller runs `font.loadSystem`.
pub const LOAD_SYSTEM_FONTS: &str = "\u{1}font.loadSystem";

/// The font box: a [`combo`] where typing lists the matching families under the field (#359).
/// Its list ends with Add Font… ([`ADD_FONT`]).
/// Up/Down move the highlight, Enter or a click applies the highlighted family ("arial" applies
/// "Arial"), Escape restores the current font. Text matching no family is applied as typed, as
/// Word allows fonts that are not installed.
pub fn font_combo(
    ui: &mut Ui,
    id: &str,
    width: f32,
    current: &str,
    items: &[String],
    preview: Option<&dyn Fn(&mut Ui, &str) -> Response>,
) -> Option<String> {
    combo_impl(ui, id, width, current, items, preview, true, None)
}

/// [`font_combo`] for a `current` font that may not be installed: with `shown_as` (the families
/// its text is drawn in instead) the box carries a warning mark, and its hover note says so (from
/// WordCraft #4770).
pub fn font_combo_warned(
    ui: &mut Ui,
    id: &str,
    width: f32,
    current: &str,
    items: &[String],
    preview: Option<&dyn Fn(&mut Ui, &str) -> Response>,
    shown_as: Option<&str>,
) -> Option<String> {
    combo_impl(ui, id, width, current, items, preview, true, shown_as)
}

/// The hover note for a font that isn't installed, `shown_as` drawn instead.
pub fn missing_font_tip(font: &str, shown_as: &str) -> String {
    crate::i18n::fmt(
        tl!(
            "{font} isn't installed on this computer, so its text is shown in {shown}. Line breaks and page count can differ from where the document was made. If you have the font file, add it with Add Font… at the end of this list."
        ),
        &[("font", font), ("shown", shown_as)],
    )
}

/// The missing-font mark: an amber warning triangle with a white bar and dot, drawn in `r`
/// (original artwork in code).
pub fn paint_font_warning(p: &egui::Painter, r: Rect) {
    let s = r.width().min(r.height()) / 20.0;
    let at = |x: f32, y: f32| pos2(r.center().x + (x - 10.0) * s, r.center().y + (y - 10.0) * s);
    p.add(egui::Shape::convex_polygon(vec![at(10.0, 2.5), at(18.5, 17.5), at(1.5, 17.5)], Color32::from_rgb(0xE0, 0x7B, 0x1F), Stroke::NONE));
    p.line_segment([at(10.0, 7.5), at(10.0, 12.5)], Stroke::new((1.6 * s).max(1.0), Color32::WHITE));
    p.circle_filled(at(10.0, 15.0), (1.0 * s).max(0.8), Color32::WHITE);
}

/// Indices of the `items` matching `query`, ignoring case: exact matches, then the names starting
/// with it, then those containing it, each group in list order. A blank query matches everything.
pub fn font_matches(query: &str, items: &[String]) -> Vec<usize> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return (0..items.len()).collect();
    }
    let (mut exact, mut prefix, mut inner) = (Vec::new(), Vec::new(), Vec::new());
    for (i, it) in items.iter().enumerate() {
        let name = it.to_lowercase();
        if name == q {
            exact.push(i);
        } else if name.starts_with(&q) {
            prefix.push(i);
        } else if name.contains(&q) {
            inner.push(i);
        }
    }
    exact.extend(prefix);
    exact.extend(inner);
    exact
}

/// Width of a combo arrow's border, the field's own (the theme's input border is 1 pt).
const ARROW_BORDER: f32 = 1.0;

/// A searching combo's state between frames.
#[derive(Clone, Default)]
struct ComboSearch {
    /// The match list is showing (the user typed since focusing the field).
    open: bool,
    /// The query `matches` were computed for, and the list length then.
    query: String,
    items_len: usize,
    matches: std::sync::Arc<Vec<usize>>,
    /// Index into `matches`.
    highlight: usize,
    /// Where the list was drawn last frame, its scroll offset and visible height.
    popup: Option<Rect>,
    offset: f32,
    view_h: f32,
}

/// The English name of a ribbon box (font, size, style), for the line's census.
fn combo_name(id: &str) -> &'static str {
    match id {
        "font" => "Font",
        "size" => "Font Size",
        "para_style_box" => "Style",
        "outlineLevel" => "Outline Level",
        "outlineShowLevel" => "Show Level",
        _ => "",
    }
}

/// `name` laid out for a combo field `room` points wide, ending in "…": `None` when it fits whole.
fn elided_name(ui: &Ui, name: &str, room: f32) -> Option<std::sync::Arc<egui::Galley>> {
    let color = ui.visuals().text_color();
    let whole = ui.painter().layout_no_wrap(name.to_string(), regular(12.0), color);
    if whole.size().x <= room {
        return None;
    }
    let job = egui::text::LayoutJob {
        wrap: egui::text::TextWrapping::truncate_at_width(room.max(1.0)),
        ..egui::text::LayoutJob::simple_singleline(name.to_string(), regular(12.0), color)
    };
    Some(ui.painter().layout_job(job))
}

fn combo_impl(
    ui: &mut Ui,
    id: &str,
    width: f32,
    current: &str,
    items: &[String],
    preview: Option<&dyn Fn(&mut Ui, &str) -> Response>,
    search: bool,
    shown_as: Option<&str>,
) -> Option<String> {
    if !kept_est(ui, id, id, width + 20.0, combo_name(id)) || !room(ui, width + 24.0) {
        return None;
    }
    let mut out = None;
    let edit_id = ui.id().with(("combo_text", id));
    let te_id = ui.id().with(("combo_edit", id));
    let search_id = ui.id().with(("combo_search", id));
    let mut text = ui.data_mut(|d| d.get_temp::<String>(edit_id)).unwrap_or_else(|| current.to_string());
    let mut s: ComboSearch = if search { ui.data_mut(|d| d.get_temp(search_id)).unwrap_or_default() } else { ComboSearch::default() };
    let mut focused = false;
    let t = Tokens::get(ui.ctx());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        // The field and its arrow share one outline: rounded on the outside, square where they
        // meet. The field's frame takes the widget visuals' radius in every state.
        let r = ui.visuals().widgets.inactive.corner_radius;
        let w = &mut ui.visuals_mut().widgets;
        for v in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
            v.corner_radius.ne = 0;
            v.corner_radius.se = 0;
        }
        // Up/Down move the list's highlight: take them before the text field moves its cursor.
        let mut step = 0i32;
        if s.open && ui.memory(|m| m.has_focus(te_id)) {
            ui.input_mut(|i| {
                if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown) {
                    step += 1;
                }
                if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp) {
                    step -= 1;
                }
            });
        }
        // A font that isn't installed: room at the field's right end for the warning mark.
        let mark = shown_as.filter(|_| !current.is_empty());
        let right = if mark.is_some() { 18 } else { 4 };
        // While nobody types in it, a name too long for the field ends in "…" (owner, 2026-11-25,
        // `ui-experiments/font-box-ellipsis-2026-11-25/`) instead of being cut at the edge; the
        // field keeps the full text, so a click edits it as before.
        let room = width - 16.0 - 4.0 - f32::from(right);
        let shorten = !ui.memory(|m| m.has_focus(te_id)) && elided_name(ui, &text, room).is_some();
        let mut te = egui::TextEdit::singleline(&mut text).id(te_id).desired_width(width - 16.0).font(regular(12.0)).margin(egui::Margin {
            left: 4,
            right,
            top: 3,
            bottom: 3,
        });
        if shorten {
            te = te.text_color(egui::Color32::TRANSPARENT);
        }
        // The arrow's box is painted here, under the field, once its size is known.
        let arrow_bg = ui.painter().add(egui::Shape::Noop);
        let resp = ui.add(te);
        let resp = if shorten && let Some(galley) = elided_name(ui, &text, room) {
            let color = if ui.is_enabled() { t.text } else { t.text_disabled };
            ui.painter().galley(pos2(resp.rect.left() + 4.0, resp.rect.center().y - galley.size().y / 2.0), galley, color);
            // The full name when the pointer rests on it (a missing font's note names it too).
            if mark.is_none() { resp.on_hover_text(text.clone()) } else { resp }
        } else {
            resp
        };
        let resp = match mark {
            Some(shown) => {
                paint_font_warning(ui.painter(), Rect::from_center_size(pos2(resp.rect.right() - 9.0, resp.rect.center().y), vec2(12.0, 12.0)));
                let note = missing_font_tip(current, shown);
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, note.as_str()));
                resp.on_hover_text(note)
            }
            None => resp,
        };
        keytip_badge(ui, resp.rect, "combo", id);
        focused = resp.has_focus();
        let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let mut reveal = step != 0;
        if search && resp.changed() {
            s.open = true;
            s.highlight = 0;
            reveal = true;
        }
        let mut regain_focus = false;
        if s.open {
            if s.query != text || s.items_len != items.len() {
                s.matches = std::sync::Arc::new(font_matches(&text, items));
                s.query = text.clone();
                s.items_len = items.len();
            }
            let last = s.matches.len().saturating_sub(1);
            s.highlight = match step {
                1.. => s.highlight.saturating_add(1),
                0 => s.highlight,
                _ => s.highlight.saturating_sub(1),
            }
            .min(last);
            if enter {
                let picked = s.matches.get(s.highlight).and_then(|&i| items.get(i));
                out = Some(match picked {
                    Some(name) if !text.trim().is_empty() => name.clone(),
                    _ => text.clone(),
                });
                s.open = false;
            } else if ui.input(|i| i.key_pressed(egui::Key::Escape) || i.key_pressed(egui::Key::Tab)) {
                s.open = false;
            } else if !focused {
                // A click in the list takes focus from the field: keep the list, give focus back.
                let over = ui.input(|i| i.pointer.latest_pos()).is_some_and(|p| s.popup.is_some_and(|r| r.contains(p)));
                if over {
                    regain_focus = true;
                } else {
                    s.open = false;
                }
            }
        } else if enter {
            out = Some(text.clone());
        }
        let (ar, aresp) = ui.allocate_exact_size(vec2(16.0, resp.rect.height()), Sense::click());
        note_kept_end(ui, ar.max.x);
        // It reaches one border width under the field, so the field's right border is the only line
        // between them: two borders side by side read as a double-width divider.
        let ar_radius = CornerRadius { nw: 0, sw: 0, ne: r.ne, se: r.se };
        let under = Rect::from_min_max(pos2(ar.min.x - ARROW_BORDER, ar.min.y), ar.max);
        let fill = if aresp.hovered() { t.hover } else { t.input };
        let arrow_box = egui::epaint::RectShape::new(under, ar_radius, fill, Stroke::new(ARROW_BORDER, t.input_border), egui::StrokeKind::Inside);
        ui.painter().set(arrow_bg, arrow_box);
        icons::paint(ui.painter(), Rect::from_center_size(ar.center(), vec2(DROPDOWN, DROPDOWN)), "dropdown", t.icon, t.accent);
        // The list drops from the box's left edge, as in Word, not from the arrow (#535).
        // A font list stays open while fonts are pinned in it; a pick closes it.
        let close = if search { egui::PopupCloseBehavior::CloseOnClickOutside } else { egui::PopupCloseBehavior::CloseOnClick };
        egui::Popup::menu(&aresp).anchor(resp.rect.union(ar)).close_behavior(close).show(|ui| {
            let picked = if search { font_list(ui, width, current, items, preview) } else { combo_list(ui, width, current, items, preview) };
            if let Some(v) = picked {
                out = Some(v);
                ui.close();
            }
            if search {
                ui.separator();
                if ui.button(tl!("Add Font…")).clicked() {
                    out = Some(ADD_FONT.to_string());
                    ui.close();
                }
                #[cfg(target_arch = "wasm32")]
                if ui.button(tl!("Load System Installed Fonts…")).clicked() {
                    out = Some(LOAD_SYSTEM_FONTS.to_string());
                    ui.close();
                }
            }
        });
        if s.open && !s.matches.is_empty() {
            let matches = s.matches.clone();
            let scroll = reveal.then_some((s.offset, s.view_h));
            let shown = egui::Area::new(search_id.with("list")).order(egui::Order::Tooltip).fixed_pos(resp.rect.left_bottom()).show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style())
                    .show(ui, |ui| {
                        let item = |k: usize| matches.get(k).and_then(|&i| items.get(i));
                        list_rows(ui, width, current, matches.len(), &item, Some(s.highlight), scroll, preview)
                    })
                    .inner
            });
            s.popup = Some(shown.response.rect);
            let (picked, offset, view_h) = shown.inner;
            (s.offset, s.view_h) = (offset, view_h);
            if let Some(v) = picked {
                out = Some(v);
                s.open = false;
                regain_focus = false;
                ui.memory_mut(|m| m.surrender_focus(te_id));
            }
        } else {
            s.popup = None;
        }
        if regain_focus && s.open {
            ui.memory_mut(|m| m.request_focus(te_id));
        }
    });
    let keep = (focused || s.open) && out.is_none();
    ui.data_mut(|d| {
        if keep {
            d.insert_temp(edit_id, text);
        } else {
            d.remove::<String>(edit_id);
        }
        if search {
            d.insert_temp(search_id, s);
        }
    });
    out
}

/// Height of a row drawn by a combo's preview closure (`Previews::font_preview_fn`'s entries).
pub const COMBO_PREVIEW_ROW_H: f32 = 24.0;

/// A combo's scrolling list. Only the rows in view are built: the font menu lists every installed
/// family and each preview loads that font, so building all rows loaded every font on the system
/// (gigabytes on large font collections) and froze the app (#121).
pub fn combo_list(ui: &mut Ui, width: f32, current: &str, items: &[String], preview: Option<&dyn Fn(&mut Ui, &str) -> Response>) -> Option<String> {
    list_rows(ui, width, current, items.len(), &|k| items.get(k), None, None, preview).0
}

/// The look of the pins in a font list.
pub fn pin_style(ui: &Ui) -> krub_icons::fonts::PinStyle {
    let t = Tokens::get(ui.ctx());
    krub_icons::fonts::PinStyle {
        ink: t.icon,
        hover: t.hover,
        pin: tl!("Pin to Top").to_string(),
        unpin: tl!("Unpin").to_string(),
        announce: |resp, label| resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label)),
    }
}

/// A font box's list ([`combo_list`] for fonts): the pinned fonts under Pinned Fonts, then every
/// font under All Fonts, each row with a pin at its right end that pins or unpins the font
/// ([`krub_icons::fonts`]). Virtualised like [`combo_list`].
pub fn font_list(ui: &mut Ui, width: f32, current: &str, items: &[String], preview: Option<&dyn Fn(&mut Ui, &str) -> Response>) -> Option<String> {
    use krub_icons::fonts::Row;
    let pins = krub_icons::fonts::pinned(ui.ctx());
    let rows = krub_icons::fonts::rows(items, &pins);
    let style = pin_style(ui);
    let t = Tokens::get(ui.ctx());
    let row_h = if preview.is_some() { COMBO_PREVIEW_ROW_H } else { ui.spacing().interact_size.y };
    let list_id = ui.id().with("font_list");
    // Room for the pin after each name, clear of the scroll bar.
    let pin_room = krub_icons::fonts::BUTTON + 6.0 + ui.spacing().scroll.bar_width;
    let mut out = None;
    egui::ScrollArea::vertical().max_height(420.0).show_rows(ui, row_h, rows.len(), |ui, range| {
        ui.set_min_width(width + 60.0);
        let mut drawn = Vec::new();
        for k in range {
            match rows.get(k) {
                Some(Row::Heading(h)) => {
                    krub_icons::fonts::heading(ui, width + 60.0, row_h, crate::i18n::t(h), t.text_dim, crate::theme::semibold(11.0));
                }
                Some(&Row::Font { index, pinned }) => {
                    let Some(it) = items.get(index) else { continue };
                    let resp = ui
                        .horizontal(|ui| {
                            let resp = match preview {
                                Some(p) => p(ui, it),
                                None => ui.steady_label(it == current, it.as_str()),
                            };
                            ui.add_space(pin_room);
                            resp
                        })
                        .inner;
                    drawn.push((k, it, pinned, resp));
                }
                None => {}
            }
        }
        // The pins line up at the end of the widest row drawn (the list is as wide as that), so
        // they are placed once every row is.
        let right = ui.min_rect().right() - ui.spacing().scroll.bar_width;
        for (k, it, pinned, resp) in drawn {
            let row = Rect::from_min_max(resp.rect.min, pos2(right.max(resp.rect.right() + krub_icons::fonts::BUTTON), resp.rect.bottom()));
            let pin_clicked = krub_icons::fonts::pin_button(ui, list_id.with(k), row, it, pinned, &style);
            if resp.clicked() && !pin_clicked {
                out = Some(it.clone());
            }
        }
    });
    out
}

/// The rows of [`combo_list`], virtualised, for `n` items fetched by index. With a `highlight`
/// that row is marked instead of `current`; `scroll` (last frame's offset and visible height)
/// scrolls the highlight into view. Returns the clicked item, the scroll offset and the height.
fn list_rows<'a>(
    ui: &mut Ui,
    width: f32,
    current: &str,
    n: usize,
    item: &dyn Fn(usize) -> Option<&'a String>,
    highlight: Option<usize>,
    scroll: Option<(f32, f32)>,
    preview: Option<&dyn Fn(&mut Ui, &str) -> Response>,
) -> (Option<String>, f32, f32) {
    let mut out = None;
    let row_h = if preview.is_some() { COMBO_PREVIEW_ROW_H } else { ui.spacing().interact_size.y };
    let mut area = egui::ScrollArea::vertical().max_height(420.0);
    if let (Some(h), Some((offset, view_h))) = (highlight, scroll) {
        let top = h as f32 * (row_h + ui.spacing().item_spacing.y);
        let bottom = top + row_h;
        let offset = if top < offset || view_h <= 0.0 {
            top
        } else if bottom > offset + view_h {
            bottom - view_h
        } else {
            offset
        };
        area = area.vertical_scroll_offset(offset.max(0.0));
    }
    let fill = Tokens::get(ui.ctx()).checked;
    let shown = area.show_rows(ui, row_h, n, |ui, range| {
        ui.set_min_width(width + 60.0);
        for k in range {
            let Some(it) = item(k) else { continue };
            let lit = highlight == Some(k);
            let clicked = match preview {
                Some(p) => {
                    if lit {
                        let r = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), row_h));
                        ui.painter().rect_filled(r, 3.0, fill);
                    }
                    p(ui, it).clicked()
                }
                None => ui.steady_label(if highlight.is_some() { lit } else { it == current }, it.as_str()).clicked(),
            };
            if clicked {
                out = Some(it.clone());
            }
        }
    });
    (out, shown.state.offset.y, shown.inner_rect.height())
}

/// How a drawn button looks this frame. Hover fades in over egui's animation time and the
/// pressed state blends in while the pointer is down, as on egui's own buttons. Framed buttons
/// take egui's widget visuals (fill, stroke, text colour, expansion) so they match `ui.button`;
/// frameless ones take the ribbon's hover/pressed tokens, like [`small`] and [`big`]. With
/// animation effects off (egui's animation time is zero) both states show at once.
pub struct DrawnState {
    pub fill: Color32,
    pub stroke: Stroke,
    pub text: Color32,
    pub expansion: f32,
}

pub fn drawn_state(ui: &Ui, resp: &Response, framed: bool) -> DrawnState {
    let pressed = resp.is_pointer_button_down_on();
    let h = ui.ctx().animate_bool_responsive(resp.id.with("hover"), resp.hovered() || pressed);
    let p = ui.ctx().animate_bool_with_time(resp.id.with("press"), pressed, ui.style().animation_time.min(0.06));
    if framed {
        let w = &ui.visuals().widgets;
        let mix = |a: Color32, b: Color32, c: Color32| a.lerp_to_gamma(b, h).lerp_to_gamma(c, p);
        let num = |a: f32, b: f32, c: f32| egui::lerp(egui::lerp(a..=b, h)..=c, p);
        DrawnState {
            fill: mix(w.inactive.weak_bg_fill, w.hovered.weak_bg_fill, w.active.weak_bg_fill),
            stroke: Stroke::new(
                num(w.inactive.bg_stroke.width, w.hovered.bg_stroke.width, w.active.bg_stroke.width),
                mix(w.inactive.bg_stroke.color, w.hovered.bg_stroke.color, w.active.bg_stroke.color),
            ),
            text: mix(w.inactive.fg_stroke.color, w.hovered.fg_stroke.color, w.active.fg_stroke.color),
            expansion: num(w.inactive.expansion, w.hovered.expansion, w.active.expansion),
        }
    } else {
        let t = Tokens::get(ui.ctx());
        DrawnState {
            fill: Color32::TRANSPARENT.lerp_to_gamma(t.hover, h).lerp_to_gamma(t.pressed, p),
            stroke: Stroke::NONE,
            text: t.text,
            expansion: 0.0,
        }
    }
}

/// A dialog's primary button (OK, Save, Close): the accent fill with `on_accent` text, per theme.
pub fn primary_button(ui: &Ui, text: impl Into<String>) -> egui::Button<'static> {
    let t = Tokens::get(ui.ctx());
    egui::Button::new(egui::RichText::new(text.into()).color(t.on_accent)).fill(t.accent)
}

/// A frameless 22 px icon button (pane close buttons): ribbon-style hover and press feedback.
pub fn icon_button(ui: &mut Ui, icon: &str, tip: &str) -> Response {
    let t = Tokens::get(ui.ctx());
    let (r, resp) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
    let st = drawn_state(ui, &resp, false);
    ui.painter().rect_filled(r, CornerRadius::same(4), st.fill);
    icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(14.0, 14.0)), icon, t.icon, t.accent);
    // Named by its tooltip, so assistive technology can tell what the icon does.
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), tip));
    resp.on_hover_text(tip)
}

/// A text button with a drawn icon in front. Symbols such as ✎ or 💬 aren't in the interface
/// fonts and would draw as empty boxes, so icons are painted (`icons.rs`) rather than typed.
/// It looks and reacts like `ui.button` (see [`drawn_state`]).
pub fn icon_text_button(ui: &mut Ui, icon: &str, text: &str, font: egui::FontId) -> Response {
    icon_text_button_with(ui, icon, text, font, false, None)
}

/// A framed icon-and-text toggle with an accessible checked state.
pub fn icon_text_toggle_button(ui: &mut Ui, icon: &str, text: &str, font: egui::FontId, checked: bool) -> Response {
    icon_text_button_with(ui, icon, text, font, false, Some(checked))
}

/// A framed icon-only button: `text` is its accessible name and tooltip. `checked` makes it a
/// toggle (with an accessible checked state), drawn pressed while on.
pub fn icon_only_button(ui: &mut Ui, icon: &str, text: &str, checked: Option<bool>) -> Response {
    let t = Tokens::of(ui);
    let (r, resp) = ui.allocate_exact_size(vec2(26.0, 24.0), Sense::click());
    resp.widget_info(|| match checked {
        Some(value) => egui::WidgetInfo::selected(egui::WidgetType::Checkbox, ui.is_enabled(), value, text),
        None => egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), text),
    });
    let st = drawn_state(ui, &resp, true);
    let r = r.expand(st.expansion);
    let (fill, stroke) = if checked == Some(true) { (t.checked, Stroke::new(1.0, t.accent)) } else { (st.fill, st.stroke) };
    ui.painter().rect(r, ui.visuals().widgets.inactive.corner_radius, fill, stroke, egui::StrokeKind::Inside);
    icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(16.0, 16.0)), icon, t.icon, t.accent);
    resp.on_hover_text(text)
}

/// [`icon_text_button`] that opens a menu: the drop-down marker follows the text.
pub fn icon_text_menu_button(ui: &mut Ui, icon: &str, text: &str, font: egui::FontId) -> Response {
    icon_text_button_with(ui, icon, text, font, true, None)
}

fn icon_text_button_with(ui: &mut Ui, icon: &str, text: &str, font: egui::FontId, marker: bool, checked: Option<bool>) -> Response {
    let t = Tokens::of(ui);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, Color32::PLACEHOLDER);
    let pad = ui.spacing().button_padding;
    let icon_w = 16.0;
    let marker_w = if marker { DROPDOWN + 4.0 } else { 0.0 };
    let size = vec2(pad.x + icon_w + 4.0 + galley.size().x + marker_w + pad.x, galley.size().y.max(icon_w) + 2.0 * pad.y);
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    resp.widget_info(|| match checked {
        Some(value) => egui::WidgetInfo::selected(egui::WidgetType::Checkbox, ui.is_enabled(), value, text),
        None => egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), text),
    });
    let st = drawn_state(ui, &resp, true);
    let r = r.expand(st.expansion);
    let (fill, stroke) = if checked == Some(true) { (t.checked, Stroke::new(1.0, t.accent)) } else { (st.fill, st.stroke) };
    ui.painter().rect(r, ui.visuals().widgets.inactive.corner_radius, fill, stroke, egui::StrokeKind::Inside);
    icons::paint(
        ui.painter(),
        Rect::from_center_size(pos2(r.min.x + pad.x + icon_w / 2.0, r.center().y), vec2(icon_w, icon_w)),
        icon,
        t.icon,
        t.accent,
    );
    let text_x = r.min.x + pad.x + icon_w + 4.0;
    let text_w = galley.size().x;
    ui.painter().galley(pos2(text_x, r.center().y - galley.size().y / 2.0), galley, st.text);
    if marker {
        let c = pos2(text_x + text_w + 4.0 + DROPDOWN / 2.0, r.center().y);
        icons::paint(ui.painter(), Rect::from_center_size(c, vec2(DROPDOWN, DROPDOWN)), "dropdown", st.text, st.text);
    }
    resp
}

/// Selectable labels (tabs, list entries) that keep their size under the pointer.
///
/// egui draws a selectable label without a frame at rest and with one on hover. It sizes the resting
/// label with the frame's border taken out of its padding but never draws that border, so a hovered
/// label came out 2 px wider (and taller) and everything next to it jumped. With no border at rest
/// the sizes agree. The look is egui's own.
pub trait SteadyUi {
    /// Runs `add` (which should add one `Button::selectable`) so that, when it is not `selected`, it
    /// keeps its size under the pointer.
    fn steady_scope<R>(&mut self, selected: bool, add: impl FnOnce(&mut egui::Ui) -> R) -> R;
    /// Like [`egui::Ui::selectable_label`].
    fn steady_label<'a>(&mut self, checked: bool, text: impl egui::IntoAtoms<'a>) -> egui::Response;
    /// Like [`egui::Ui::selectable_value`].
    fn steady_value<'a, Value: PartialEq>(&mut self, current: &mut Value, selected: Value, text: impl egui::IntoAtoms<'a>) -> egui::Response;
    /// Like [`egui::Ui::toggle_value`].
    fn steady_toggle<'a>(&mut self, selected: &mut bool, text: impl egui::IntoAtoms<'a>) -> egui::Response;
}

impl SteadyUi for egui::Ui {
    fn steady_label<'a>(&mut self, checked: bool, text: impl egui::IntoAtoms<'a>) -> egui::Response {
        if checked {
            // Drawn with its frame at rest, so its size doesn't depend on the border.
            return self.add(egui::Button::selectable(true, text));
        }
        self.steady_scope(false, |ui| ui.add(egui::Button::selectable(false, text)))
    }

    fn steady_scope<R>(&mut self, selected: bool, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
        if selected {
            return add(self);
        }
        self.scope(|ui| {
            ui.style_mut().visuals.widgets.inactive.bg_stroke = egui::Stroke::NONE;
            add(ui)
        })
        .inner
    }

    fn steady_value<'a, Value: PartialEq>(&mut self, current: &mut Value, selected: Value, text: impl egui::IntoAtoms<'a>) -> egui::Response {
        let mut response = self.steady_label(*current == selected, text);
        if response.clicked() && *current != selected {
            *current = selected;
            response.mark_changed();
        }
        response
    }

    fn steady_toggle<'a>(&mut self, selected: &mut bool, text: impl egui::IntoAtoms<'a>) -> egui::Response {
        let mut response = self.steady_label(*selected, text);
        if response.clicked() {
            *selected = !*selected;
            response.mark_changed();
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The font list's pins: a click pins a font (it then heads the list), a second click on
    /// either of its rows unpins it, and a click on the name still picks the font.
    #[test]
    fn fonts_pin_from_the_font_list() {
        use egui_kittest::kittest::Queryable;
        let items: Vec<String> = ["Arial", "Sarabun", "Tahoma"].iter().map(|s| s.to_string()).collect();
        let mut h = egui_kittest::Harness::builder().with_size(vec2(400.0, 400.0)).build_ui_state(
            |ui, (pins, picked): &mut (Vec<String>, Option<String>)| {
                // The app's fonts (the headings are semibold) take effect from the next frame.
                if !ui.ctx().data(|d| d.get_temp::<bool>(egui::Id::new("fonts_set")).unwrap_or(false)) {
                    ui.ctx().set_fonts(crate::theme::font_definitions(false, false));
                    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("fonts_set"), true));
                    return;
                }
                krub_icons::fonts::sync(ui.ctx(), pins);
                if let Some(f) = font_list(ui, 150.0, "Arial", &items, None) {
                    *picked = Some(f);
                }
            },
            (Vec::new(), None),
        );
        h.run();
        h.get_by_label("Pin to Top: Tahoma").click();
        h.run();
        assert_eq!(h.state().0, vec!["Tahoma".to_string()]);
        // Pinned: two rows for Tahoma, both offering Unpin.
        assert_eq!(h.get_all_by_label("Unpin: Tahoma").count(), 2);
        assert_eq!(h.get_all_by_label("Tahoma").count(), 2);
        h.get_all_by_label("Unpin: Tahoma").last().unwrap().click();
        h.run();
        assert!(h.state().0.is_empty());
        h.get_by_label("Sarabun").click();
        h.run();
        assert_eq!(h.state().1.as_deref(), Some("Sarabun"));
        assert!(h.state().0.is_empty(), "picking a font doesn't pin it");
    }

    /// The pins line up at the list's right end, past the longest name, however wide the list
    /// grows (installed fonts can have long names).
    #[test]
    fn the_pins_sit_at_the_end_of_a_wide_font_list() {
        use egui_kittest::kittest::Queryable;
        let long = "A Font Family With A Rather Long Name Indeed";
        let items: Vec<String> = ["Arial", long, "Tahoma"].iter().map(|s| s.to_string()).collect();
        let mut h = egui_kittest::Harness::builder().with_size(vec2(900.0, 400.0)).build_ui_state(
            |ui, pins: &mut Vec<String>| {
                if !ui.ctx().data(|d| d.get_temp::<bool>(egui::Id::new("fonts_set")).unwrap_or(false)) {
                    ui.ctx().set_fonts(crate::theme::font_definitions(false, false));
                    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("fonts_set"), true));
                    return;
                }
                krub_icons::fonts::sync(ui.ctx(), pins);
                // Sized to its content, as the font box's popup is.
                egui::Area::new(egui::Id::new("list")).fixed_pos(pos2(10.0, 10.0)).show(ui.ctx(), |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| font_list(ui, 150.0, "Arial", &items, None));
                });
            },
            vec!["Tahoma".to_string()],
        );
        h.run();
        let width_once = h.get_by_label("Pin to Top: Arial").rect().right();
        for _ in 0..20 {
            h.step();
        }
        let name_end = h.get_by_label(long).rect().right();
        assert_eq!(h.get_by_label("Pin to Top: Arial").rect().right(), width_once, "the list doesn't keep growing");
        assert!(width_once <= name_end + 60.0, "the list is no wider than its longest row and a pin");
        let pins: Vec<Rect> = ["Arial", long].iter().map(|f| h.get_by_label(&format!("Pin to Top: {f}")).rect()).collect();
        for p in &pins {
            assert!(p.left() >= name_end - 1.0, "pin {p:?} overlaps the longest name ending at {name_end}");
            assert!((p.right() - pins[0].right()).abs() < 0.5, "the pins line up");
        }
    }

    /// #653: a large button's label line is no taller than `LABEL_LINE_H` in the interface font, so
    /// two lines (checked at compile time) end above the group title row.
    #[test]
    fn big_button_label_lines_fit_their_slot() {
        let ctx = egui::Context::default();
        ctx.set_fonts(crate::theme::font_definitions(false, false));
        ctx.run_ui(egui::RawInput::default(), |_| {}).drop_without_applying_deltas();
        let h = ctx.fonts_mut(|f| f.layout_no_wrap("Page Number Mail Merge gjpqy".into(), crate::theme::regular(11.5), Color32::WHITE).size().y);
        assert!(h <= LABEL_LINE_H, "label line is {h} px tall");
    }

    /// Owner, 2026-11-25: a font name too long for its field ends in "…" while nobody types in
    /// it; a name that fits is left alone.
    #[test]
    fn a_long_font_name_ends_in_an_ellipsis() {
        let ctx = egui::Context::default();
        ctx.set_fonts(crate::theme::font_definitions(false, false));
        ctx.run_ui(egui::RawInput::default(), |ui| {
            assert!(elided_name(ui, "Aptos", 120.0).is_none(), "a short name fits");
            let g = elided_name(ui, "Noto Sans Thai Looped UI Condensed", 120.0).expect("a long name is shortened");
            assert!(g.elided, "cut with an ellipsis");
            assert!(g.size().x <= 120.5, "{}", g.size().x);
        })
        .drop_without_applying_deltas();
    }

    #[test]
    fn drawn_buttons_fade_in_on_hover_and_darken_while_pressed() {
        // #305's drawn replacements for ✕, 💬, ✎ and ➕ must react like egui's buttons.
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx, crate::theme::Appearance::Light);
        let clock = std::cell::Cell::new(0u32);
        let seen = std::cell::Cell::new((Rect::NOTHING, Rect::NOTHING, Color32::PLACEHOLDER, Color32::PLACEHOLDER));
        // One 60 fps frame; returns both buttons' rects and fills (framed, frameless).
        let frame = |events: Vec<egui::Event>| {
            clock.set(clock.get() + 1);
            let input = egui::RawInput { time: Some(f64::from(clock.get()) / 60.0), predicted_dt: 1.0 / 60.0, events, ..Default::default() };
            ctx.run_ui(input, |ui| {
                let framed = icon_text_button(ui, "comment", "Comments", regular(12.0));
                let frameless = icon_button(ui, "close", "Close");
                let (a, b) = (drawn_state(ui, &framed, true).fill, drawn_state(ui, &frameless, false).fill);
                seen.set((framed.rect, frameless.rect, a, b));
            })
            .drop_without_applying_deltas();
            seen.get()
        };
        // Half a second of frames, so animations finish; returns the last one.
        let settle = || {
            for _ in 0..29 {
                frame(vec![]);
            }
            frame(vec![])
        };
        let press = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        let w = ctx.global_style().visuals.widgets.clone();
        let t = Tokens::light();

        let (framed, frameless, idle, idle_bare) = settle();
        assert_eq!(idle, w.inactive.weak_bg_fill);
        assert_eq!(idle_bare, Color32::TRANSPARENT);

        // Hover fades in over a few frames rather than jumping, then settles on egui's hovered fill.
        let first = frame(vec![egui::Event::PointerMoved(framed.center())]).2;
        // Measured on the channel that changes most (the gold hover keeps red near white's).
        let between = |c: Color32, a: Color32, b: Color32| {
            let ch = |x: Color32| [x.r(), x.g(), x.b()];
            let (c, a, b) = (ch(c), ch(a), ch(b));
            let i = (0..3).max_by_key(|&i| a[i].abs_diff(b[i])).unwrap_or(0);
            a[i].min(b[i]) < c[i] && c[i] < a[i].max(b[i])
        };
        assert!(between(first, idle, w.hovered.weak_bg_fill), "hover should animate: {idle:?} → {first:?} → {:?}", w.hovered.weak_bg_fill);
        assert_eq!(settle().2, w.hovered.weak_bg_fill);
        // Held down: blends to the pressed (active) fill.
        frame(vec![press(framed.center(), true)]);
        assert_eq!(settle().2, w.active.weak_bg_fill);
        frame(vec![press(framed.center(), false)]);

        // The frameless close button uses the ribbon's hover and pressed tokens; the other fades out.
        frame(vec![egui::Event::PointerMoved(frameless.center())]);
        let after = settle();
        assert_eq!(after.3, t.hover);
        assert_eq!(after.2, w.inactive.weak_bg_fill);
        frame(vec![press(frameless.center(), true)]);
        assert_eq!(settle().3, t.pressed);
    }

    #[test]
    fn font_matches_puts_exact_and_prefix_before_substring() {
        let items: Vec<String> = ["Arial Black", "Arial", "Courier New", "Times New Roman", "Roman Serif"].map(String::from).to_vec();
        // Case-insensitive; the exact name first, then prefixes, then other substrings.
        assert_eq!(font_matches("ARIAL", &items), vec![1, 0]);
        assert_eq!(font_matches("roman", &items), vec![4, 3]);
        assert_eq!(font_matches(" new ", &items), vec![2, 3]);
        assert!(font_matches("zapfino", &items).is_empty());
        assert_eq!(font_matches("", &items), vec![0, 1, 2, 3, 4]);
    }

    /// Focuses a fresh combo, types `typed`, presses `keys` (one per frame) and returns its value.
    fn type_into_combo(search: bool, items: &[String], typed: &str, keys: &[egui::Key]) -> Option<String> {
        let ctx = egui::Context::default();
        let key = |k| egui::Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
        let mut frames = vec![vec![], vec![egui::Event::Text(typed.into())]];
        frames.extend(keys.iter().map(|&k| vec![key(k)]));
        let mut out = None;
        for (n, events) in frames.into_iter().enumerate() {
            ctx.run_ui(egui::RawInput { events, ..Default::default() }, |ui| {
                if n == 0 {
                    ui.memory_mut(|m| m.request_focus(ui.id().with(("combo_edit", "f"))));
                }
                let v = if search { font_combo(ui, "f", 150.0, "", items, None) } else { combo(ui, "f", 150.0, "", items, None) };
                out = out.take().or(v);
            })
            .drop_without_applying_deltas();
        }
        out
    }

    #[test]
    fn typing_in_the_font_box_finds_the_family() {
        // #359: typing "arial" or "roman" picks the installed family; the size box stays literal.
        use egui::Key::{ArrowDown, Enter, Escape};
        let fonts: Vec<String> = ["Arial", "Arial Black", "Courier New", "Times New Roman"].map(String::from).to_vec();
        assert_eq!(type_into_combo(true, &fonts, "arial", &[Enter]).as_deref(), Some("Arial"));
        assert_eq!(type_into_combo(true, &fonts, "roman", &[Enter]).as_deref(), Some("Times New Roman"));
        assert_eq!(type_into_combo(true, &fonts, "arial", &[ArrowDown, Enter]).as_deref(), Some("Arial Black"));
        // Not installed: applied as typed, as Word allows.
        assert_eq!(type_into_combo(true, &fonts, "Zapfino", &[Enter]).as_deref(), Some("Zapfino"));
        assert_eq!(type_into_combo(true, &fonts, "arial", &[Escape]), None);
        let sizes: Vec<String> = ["10", "11", "12"].map(String::from).to_vec();
        assert_eq!(type_into_combo(false, &sizes, "1", &[Enter]).as_deref(), Some("1"));
    }

    /// The field was rounded on all four corners and the arrow on none, so the two looked apart,
    /// and their borders stood side by side as a double-width divider. The field is rounded only
    /// on the left, the arrow only on the right, and the arrow's box lies under the field by one
    /// border width, so a single line divides them; focused or not.
    #[test]
    fn combo_field_and_arrow_share_one_outline() {
        let sizes: Vec<String> = ["10", "11", "12"].map(String::from).to_vec();
        let ctx = egui::Context::default();
        let cases = [crate::theme::Appearance::Light, crate::theme::Appearance::Dark].into_iter().flat_map(|a| [(a, false), (a, true)]);
        for (appearance, focused) in cases {
            crate::theme::apply(&ctx, appearance);
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                if focused {
                    ui.memory_mut(|m| m.request_focus(ui.id().with(("combo_edit", "f"))));
                }
                combo(ui, "f", 150.0, "12", &sizes, None);
            });
            // Painted boxes in paint order: (order, rect, corners, border width).
            let boxes: Vec<(usize, Rect, CornerRadius, f32)> = std::mem::take(&mut out.shapes)
                .into_iter()
                .filter_map(|c| match c.shape {
                    egui::Shape::Rect(r) => Some((r.rect, r.corner_radius, r.stroke.width)),
                    _ => None,
                })
                .enumerate()
                .map(|(i, (rect, c, w))| (i, rect, c, w))
                .collect();
            out.drop_without_applying_deltas();
            let corners: Vec<CornerRadius> = boxes.iter().map(|b| b.2).collect();
            let field = boxes.iter().find(|b| b.2.nw > 0 && b.2.sw == b.2.nw && b.2.ne == 0 && b.2.se == 0);
            let field = field.unwrap_or_else(|| panic!("focused {focused}: no field rounded on the left only in {corners:?}"));
            let arrow_corners = CornerRadius { nw: 0, sw: 0, ne: field.2.nw, se: field.2.sw };
            let arrow = boxes.iter().find(|b| b.2 == arrow_corners);
            let arrow = arrow.unwrap_or_else(|| panic!("focused {focused}: no arrow rounded on the right only in {corners:?}"));
            assert!(!corners.iter().any(|c| c.nw > 0 && c.ne > 0), "focused {focused}: a part is still rounded all round: {corners:?}");
            // One divider as wide as the other borders: the arrow's left border lies exactly under
            // the field's right border, and the field is painted over it.
            assert!(field.3 > 0.0 && arrow.3 == field.3, "focused {focused}: borders {} and {} differ", field.3, arrow.3);
            assert!(
                (arrow.1.min.x - (field.1.max.x - field.3)).abs() < 0.01,
                "focused {focused}: arrow {:?} and field {:?} borders stand apart",
                arrow.1,
                field.1
            );
            assert!(arrow.0 < field.0, "focused {focused}: the arrow's box must be painted under the field");
            assert!(
                (arrow.1.min.y - field.1.min.y).abs() < 0.01 && (arrow.1.max.y - field.1.max.y).abs() < 0.01,
                "focused {focused}: the outlines' tops and bottoms differ"
            );
        }
    }

    #[test]
    fn a_long_combo_list_builds_only_the_rows_in_view() {
        // #121: the font menu built (and so loaded the font of) every installed family.
        let items: Vec<String> = (0..5000).map(|i| format!("Family {i}")).collect();
        let ctx = egui::Context::default();
        let built = std::cell::RefCell::new(Vec::new());
        let row = |ui: &mut Ui, name: &str| {
            built.borrow_mut().push(name.to_string());
            ui.allocate_exact_size(vec2(260.0, COMBO_PREVIEW_ROW_H), Sense::click()).1
        };
        for _ in 0..3 {
            built.borrow_mut().clear();
            ctx.run_ui(egui::RawInput::default(), |ui| {
                assert_eq!(combo_list(ui, 150.0, "", &items, Some(&row)), None);
            })
            .drop_without_applying_deltas();
            let b = built.borrow();
            assert!(!b.is_empty() && b.len() <= 420 / COMBO_PREVIEW_ROW_H as usize + 2, "built {} rows", b.len());
            assert_eq!(b[0], "Family 0");
        }
        // Without previews too.
        ctx.run_ui(egui::RawInput::default(), |ui| {
            assert_eq!(combo_list(ui, 52.0, "8", &items, None), None);
        })
        .drop_without_applying_deltas();
    }
}
