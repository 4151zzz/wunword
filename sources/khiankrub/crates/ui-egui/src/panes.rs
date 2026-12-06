//! Side panes: Navigation (headings, pages, search results), Clipboard, Styles, Style Inspector,
//! Accessibility and Alt Text (see `a11y_pane`), Restrict Editing ([`crate::dialogs_review`]), Comments,
//! and the SmartArt Text Pane.

use crate::widgets::SteadyUi;
use egui::{Stroke, Ui, vec2};
use serde_json::{Value, json};
use wordcraft_doc::{Pos, StoryRef};

use crate::WordApp;
use crate::theme::{Tokens, regular, semibold};

pub fn show(app: &mut WordApp, ui: &mut Ui) {
    // UI experiment: the navigation panel on the left and the right panel come first, so both
    // run the full height under the bar.
    left_panel(app, ui);
    right_dock(app, ui);
    // Clipboard and the SmartArt Text Pane sit beside Navigation, on its side.
    let nav_right = app.ui.panels_swapped;
    // SmartArt Design › Text Pane, while a SmartArt graphic WordCraft can edit is selected.
    if app.session.view.smart_art_pane && wordcraft_engine::cmd::smart_art::selected_smart_art(&app.session).is_some() {
        side_pane(ui, "smart_art_pane", nav_right, |ui| {
            if header(ui, "Text Pane") {
                let _ = app.run("smartArt.textPane", json!({"value": false}));
                return;
            }
            crate::dialogs_smart_art::text_pane(app, ui);
        });
    }
    if app.session.view.clipboard_pane {
        side_pane(ui, "clipboard_pane", nav_right, |ui| clipboard(app, ui));
    }
}

/// The right panel's panes: id, icon, name (UI experiment, branch `ui-pages-layout`,
/// 2026-11-23). `text` and `page` are always there; the object panes while their object is
/// selected; the tools while turned on.
const RIGHT: [(&str, &str, &str); 15] = [
    ("text", "fontcolor", "Text"),
    ("page", "margins", "Page"),
    ("headerFooter", "header", "Header & Footer"),
    ("table", "table", "Table"),
    ("picture", "picture", "Picture"),
    ("smartArt", "smartArt", "Diagram"),
    ("shape", "shapes", "Shape"),
    ("chart", "chart", "Chart"),
    ("styles", "stylesPane", "Styles"),
    ("lists", "toc", "Table of Contents"),
    ("inspector", "styles", "Style Inspector"),
    ("accessibility", "accessibility", "Accessibility"),
    ("altText", "altText", "Alt Text"),
    ("restrict", "restrict", "Restrict Editing"),
    ("comments", "comment", "Comments"),
];

/// The tools: they open in the right panel from their command or the title menu, with ×.
const TOOLS: [&str; 6] = ["lists", "inspector", "accessibility", "altText", "restrict", "comments"];

/// The right-hand panes open now, in [`RIGHT`]'s order. Every object pane's `wanted` runs each
/// frame (they remember whether they were showing).
fn right_open(app: &WordApp, ctx: &egui::Context) -> Vec<&'static str> {
    let v = &app.session.view;
    let on = [
        true,
        true,
        crate::hf_pane::wanted(app, ctx),
        crate::table_pane::wanted(app, ctx),
        crate::object_pane::picture_wanted(app, ctx),
        crate::object_pane::smart_art_wanted(app, ctx),
        crate::object_pane::shape_wanted(app, ctx),
        crate::object_pane::chart_wanted(app, ctx),
        v.styles_pane,
        app.lists_pane.open,
        v.style_inspector,
        v.accessibility_pane,
        v.alt_text_pane,
        app.restrict.open,
        v.comments_pane,
    ];
    RIGHT.iter().zip(on).filter(|(_, on)| *on).map(|((id, _, _), _)| *id).collect()
}

/// The pane the right panel shows.
pub fn right_active(ctx: &egui::Context) -> Option<&'static str> {
    ctx.data(|d| d.get_temp::<Option<&'static str>>(egui::Id::new("right_dock_active"))).flatten()
}

/// Whether the right panel is hidden. At launch File › Options › Show at start sets it (SIDE.2).
const COLLAPSED: &str = "krub_side_dock_collapsed";

/// The object panes, which open by themselves while their object is selected.
const OBJECT_PANES: [&str; 6] = ["headerFooter", "table", "picture", "smartArt", "shape", "chart"];

/// Whether the right panel is hidden: as last chosen (at launch, as Show at start says), or until then shown (owner, 2026-11-29:
/// the right panel appears by default), except on a narrow window (a phone, a small browser
/// tab) where it would cover the page and the status bar.
pub fn right_collapsed(ctx: &egui::Context) -> bool {
    ctx.data_mut(|d| d.get_persisted::<bool>(egui::Id::new(COLLAPSED))).unwrap_or_else(|| ctx.content_rect().width() < 900.0)
}

/// Hide (`true`) or show the right panel.
pub fn set_right_collapsed(ctx: &egui::Context, collapsed: bool) {
    ctx.data_mut(|d| d.insert_persisted(egui::Id::new(COLLAPSED), collapsed));
}

/// Set the side panels as File › Options › General › Show at start says (SIDE.2): at launch, and
/// when the setting changes. At launch a window under 900 pt wide starts with neither, so the
/// page and the status bar have the room.
pub(crate) fn show_at_start(app: &mut WordApp, ctx: &egui::Context) {
    let narrow = ctx.content_rect().width() < 900.0;
    show_panels(app, ctx, app.ui.startup_panels, narrow);
}

/// Show Navigation and the side panel as `which` says (neither on a `narrow` window).
pub(crate) fn show_panels(app: &mut WordApp, ctx: &egui::Context, which: crate::StartupPanels, narrow: bool) {
    let (nav, side) = which.shows();
    app.session.view.nav_pane = nav && !narrow;
    set_right_collapsed(ctx, !side || narrow);
}

/// Whether the left navigation panel shows: View › Navigation Pane. It starts closed (owner,
/// 2026-11-29) and then follows the user's choice.
pub fn left_shown(app: &mut WordApp, _ctx: &egui::Context) -> bool {
    app.session.view.nav_pane
}

/// Show or hide the left navigation panel as the user would.
#[cfg(test)]
pub(crate) fn set_left_shown(app: &mut WordApp, _ctx: &egui::Context, shown: bool) {
    app.session.view.nav_pane = shown;
}

/// The width of the document column's side panels now shown: (left, right) on the screen.
pub fn panel_widths(app: &WordApp, ctx: &egui::Context) -> (f32, f32) {
    let nav = if app.session.view.nav_pane { PANE_W } else { 0.0 };
    let dock = if right_collapsed(ctx) { 0.0 } else { PANE_W };
    if app.ui.panels_swapped { (dock, nav) } else { (nav, dock) }
}

/// Whether the panel on the screen's `right` side is the side panel (the dock), not Navigation:
/// File › Options › General › Side panels (SIDE.1).
fn dock_on(app: &WordApp, right: bool) -> bool {
    right != app.ui.panels_swapped
}

/// Whether the panel on the screen's `right` (or left) side shows.
fn side_shown(app: &WordApp, ctx: &egui::Context, right: bool) -> bool {
    if dock_on(app, right) { !right_collapsed(ctx) } else { app.session.view.nav_pane }
}

/// Show or hide the panel on the screen's `right` (or left) side, as its bar button does.
pub(crate) fn toggle_side(app: &mut WordApp, ctx: &egui::Context, right: bool) {
    if dock_on(app, right) {
        set_right_collapsed(ctx, !right_collapsed(ctx));
    } else {
        app.session.view.nav_pane = !app.session.view.nav_pane;
    }
}

/// The left navigation panel (UI experiment): the full height under the bar, the shared width.
fn left_panel(app: &mut WordApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    if !left_shown(app, &ctx) {
        return;
    }
    // Accent colours (owner, 2026-11-24: style A, side panels batch 1).
    side_pane(ui, "left_nav", app.ui.panels_swapped, |ui| krub_icons::tabler_colour::with_colour(&ctx, true, || nav(app, ui)));
}

/// The pane the right panel picks by itself: Page on Design and Layout, otherwise the selected
/// object's pane, otherwise Text.
fn auto_pane(app: &WordApp, open: &[&'static str]) -> &'static str {
    if matches!(app.ui.tab.as_str(), "Design" | "Layout") {
        return "page";
    }
    OBJECT_PANES.iter().copied().find(|id| open.contains(id)).unwrap_or("text")
}

/// The right panel (UI experiment, branch `ui-pages-layout`, 2026-11-23): the full height under
/// the bar, one pane at a time at the shared width. It picks its pane by itself
/// ([`auto_pane`]); its title is a menu to pick another (the selection's, Page, or a tool); a
/// tool that is turned on (Comments, Accessibility…) comes to the front and × closes it.
fn right_dock(app: &mut WordApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let id_of = |k: &str| egui::Id::new(("right_panel", k));
    let open = right_open(app, &ctx);
    let prev_open: Vec<&'static str> = ctx.data(|d| d.get_temp(id_of("open"))).unwrap_or_default();
    let auto = auto_pane(app, &open);
    let prev_auto: Option<&'static str> = ctx.data(|d| d.get_temp(id_of("auto")));
    let mut active: &'static str = right_active(&ctx).unwrap_or(auto);
    if prev_auto != Some(auto) {
        active = auto;
    }
    // A tool turned on (its command, the title menu) comes to the front; Styles opens Text's
    // Styles tab.
    for id in open.iter().copied().filter(|id| !prev_open.contains(id)) {
        if TOOLS.contains(&id) {
            active = id;
        } else if id == "styles" {
            active = "text";
            ctx.data_mut(|d| d.insert_temp(id_of("sub_text"), "styles"));
            set_right_collapsed(&ctx, false);
        }
    }
    if !open.contains(&active) || (OBJECT_PANES.contains(&active) && active != auto && !matches!(auto, "page")) {
        active = auto;
    }
    ctx.data_mut(|d| {
        d.insert_temp(id_of("open"), open.clone());
        d.insert_temp(id_of("auto"), auto);
        d.insert_temp(egui::Id::new("right_dock_active"), Some(active));
    });
    // The Styles pane's flag means "Styles was asked for": read once above, then let go.
    app.session.view.styles_pane = false;
    if right_collapsed(&ctx) {
        return;
    }
    // Accent colours (owner, 2026-11-24/25: style A, side panels batches 1–3): everything the
    // right panel draws, its title row and menu included.
    side_pane(ui, "right_dock", !app.ui.panels_swapped, |ui| {
        krub_icons::tabler_colour::with_colour(&ctx, true, || {
            title_row(app, ui, active, auto, &open);
            ui.data_mut(|d| d.insert_temp(egui::Id::new(IN_PANEL), true));
            match active {
                "text" | "page" => {
                    let tabs: &[(&str, &str, &str)] = if active == "text" {
                        &[("styles", "stylesPane", "Styles"), ("text", "fontcolor", "Text"), ("paragraph", "pilcrow", "Paragraph")]
                    } else {
                        &[("page", "margins", "Page"), ("design", "palette", "Design")]
                    };
                    let key = id_of(if active == "text" { "sub_text" } else { "sub_page" });
                    let mut sub: &'static str = ui.data(|d| d.get_temp(key)).unwrap_or(tabs[0].0);
                    let w = crate::table_pane::col_w(ui, tabs.len() as u8);
                    crate::table_pane::grid(ui, |ui| {
                        for (k, icon, l) in tabs {
                            if crate::widgets::pane_tab(ui, icon, tl!(l), sub == *k, w).clicked() {
                                sub = k;
                            }
                        }
                    });
                    ui.data_mut(|d| d.insert_temp(key, sub));
                    ui.add_space(6.0);
                    crate::widgets::set_compact(ui.ctx(), true);
                    match sub {
                        "styles" => styles(app, ui),
                        "text" => crate::format_panes::text(app, ui),
                        "paragraph" => crate::format_panes::paragraph(app, ui),
                        "design" => crate::format_panes::design(app, ui),
                        _ => crate::format_panes::page(app, ui),
                    }
                    crate::widgets::set_compact(ui.ctx(), false);
                }
                "headerFooter" => crate::hf_pane::show(app, ui),
                "table" => crate::table_pane::show(app, ui),
                "picture" => crate::object_pane::show_picture(app, ui),
                "smartArt" => crate::object_pane::show_smart_art(app, ui),
                "shape" => crate::object_pane::show_shape(app, ui),
                "chart" => crate::object_pane::show_chart(app, ui),
                "lists" => crate::lists_pane::show(app, ui),
                "inspector" => inspector(app, ui),
                "accessibility" => crate::a11y_pane::accessibility(app, ui),
                "altText" => crate::a11y_pane::alt_text(app, ui),
                "restrict" => {
                    if header(ui, "Restrict Editing") {
                        app.restrict.open = false;
                        return;
                    }
                    crate::dialogs_review::restrict_pane(app, ui);
                }
                _ => comments(app, ui),
            }
            ui.data_mut(|d| d.insert_temp(egui::Id::new(IN_PANEL), false));
        })
    });
}

/// Set while the right panel draws a pane: [`header`] draws nothing there (the panel's title row
/// names the pane and closes a tool).
const IN_PANEL: &str = "krub_in_right_panel";
/// Set by the title row's ×: the pane's own [`header`] reports the close.
const CLOSE: &str = "krub_right_panel_close";

/// The right panel's title row: the pane's name as a menu of the panes there are to show, and
/// × for a tool.
fn title_row(app: &mut WordApp, ui: &mut Ui, active: &'static str, auto: &'static str, open: &[&'static str]) {
    let t = Tokens::get(ui.ctx());
    let entry = |id: &str| RIGHT.iter().find(|(k, _, _)| *k == id).copied();
    let (_, icon, name) = entry(active).unwrap_or(("text", "fontcolor", "Text"));
    let selection = if auto == "page" { OBJECT_PANES.iter().copied().find(|id| open.contains(id)).unwrap_or("text") } else { auto };
    let mut pick: Option<&'static str> = None;
    ui.horizontal(|ui| {
        let label = tl!(name);
        let galley = ui.painter().layout_no_wrap(label.to_string(), semibold(15.0), t.text);
        let w = galley.size().x + 20.0 + 8.0 + crate::widgets::DROPDOWN + 10.0;
        let (r, resp) = ui.allocate_exact_size(vec2(w, 28.0), egui::Sense::click());
        if resp.hovered() || egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp)) {
            ui.painter().rect_filled(r, 5.0, t.hover);
        }
        crate::icons::paint(
            ui.painter(),
            egui::Rect::from_center_size(egui::pos2(r.min.x + 13.0, r.center().y), vec2(18.0, 18.0)),
            icon,
            t.icon,
            t.accent,
        );
        let gs = galley.size();
        ui.painter().galley(egui::pos2(r.min.x + 26.0, r.center().y - gs.y / 2.0), galley, t.text);
        let d = crate::widgets::DROPDOWN;
        crate::icons::paint(
            ui.painter(),
            egui::Rect::from_center_size(egui::pos2(r.max.x - 5.0 - d / 2.0, r.center().y), vec2(d, d)),
            "dropdown",
            t.icon,
            t.icon,
        );
        let resp = resp.on_hover_text(tl!("Choose what this panel shows"));
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{label}, {}", tl!("panel menu"))));
        egui::Popup::menu(&resp).show(|ui| {
            ui.set_min_width(230.0);
            let item = |ui: &mut Ui, id: &'static str, pick: &mut Option<&'static str>| {
                let Some((_, icon, name)) = entry(id) else { return };
                if crate::ribbon::menu_icon_button(ui, icon, tl!(name), "", true, id == active).clicked() {
                    *pick = Some(id);
                    ui.close();
                }
            };
            let heading = |ui: &mut Ui, text: &str| {
                ui.label(egui::RichText::new(tl!(text)).small().color(t.text_dim));
            };
            heading(ui, "This selection");
            item(ui, selection, &mut pick);
            ui.separator();
            heading(ui, "The whole document");
            item(ui, "page", &mut pick);
            ui.separator();
            heading(ui, "Tools");
            for id in ["comments", "accessibility", "inspector", "lists", "restrict"] {
                item(ui, id, &mut pick);
            }
        });
        if TOOLS.contains(&active) {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if crate::widgets::icon_button(ui, "close", tl!("Close")).clicked() {
                    ui.data_mut(|d| d.insert_temp(egui::Id::new(CLOSE), true));
                }
            });
        }
    });
    ui.add_space(6.0);
    if let Some(id) = pick {
        match id {
            "comments" => app.session.view.comments_pane = true,
            "accessibility" => app.session.view.accessibility_pane = true,
            "inspector" => app.session.view.style_inspector = true,
            "lists" => app.lists_pane.open = true,
            "restrict" => app.restrict.open = true,
            _ => {}
        }
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("right_dock_active"), Some(id)));
    }
}

/// The show/hide button for the panel on the screen's left or `right` side, for the bar
/// (original artwork): a window with that side's panel marked off, filled while the panel shows.
/// Its label names the panel there (Navigation or the side panel, as File › Options › General ›
/// Side panels puts them). Returns whether it was clicked; [`toggle_side`] acts on it.
pub(crate) fn panel_toggle(ui: &mut Ui, app: &WordApp, right: bool) -> bool {
    let t = Tokens::get(ui.ctx()).band();
    let shown = side_shown(app, ui.ctx(), right);
    let (r, resp) = ui.allocate_exact_size(vec2(28.0, 28.0), egui::Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(r, 5.0, t.hover);
    }
    let ink = t.text;
    let s = 20.0 / 24.0;
    let o = r.center() - vec2(10.0, 10.0);
    let at = |x: f32, y: f32| o + vec2(x * s, y * s);
    let stroke = Stroke::new(1.5, ink);
    let window = egui::Rect::from_min_max(at(3.0, 5.0), at(21.0, 19.0));
    let (x0, x1) = if right { (15.0, 21.0) } else { (3.0, 9.0) };
    if shown {
        ui.painter().rect_filled(egui::Rect::from_min_max(at(x0, 5.0), at(x1, 19.0)), 1.5, ink.gamma_multiply(0.55));
    }
    ui.painter().rect_stroke(window, 2.0, stroke, egui::StrokeKind::Middle);
    let edge = if right { 15.0 } else { 9.0 };
    ui.painter().line_segment([at(edge, 5.0), at(edge, 19.0)], stroke);
    let label = match (dock_on(app, right), shown) {
        (false, true) => tl!("Hide Navigation Panel"),
        (false, false) => tl!("Show Navigation Panel"),
        (true, true) => tl!("Hide Side Panel"),
        (true, false) => tl!("Show Side Panel"),
    };
    let resp = resp.on_hover_text(label);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, shown, label));
    resp.clicked()
}

/// Every side panel's width (owner, 2026-11-15): one width for all of them, so switching panes
/// never changes it. UI experiment (2026-11-23): fixed, no drag handle.
pub const PANE_W: f32 = 280.0;

/// The shared pane width.
pub fn pane_width(_ctx: &egui::Context) -> f32 {
    PANE_W
}

/// A side pane `id` on the left or `right`, at the shared width ([`PANE_W`]).
pub(crate) fn side_pane(ui: &mut Ui, id: &'static str, right: bool, add: impl FnOnce(&mut Ui)) {
    let t = Tokens::get(ui.ctx());
    let panel = if right { egui::Panel::right(id) } else { egui::Panel::left(id) };
    panel
        .exact_size(PANE_W)
        .resizable(false)
        .frame(egui::Frame::NONE.fill(t.panel).inner_margin(10).stroke(Stroke::new(1.0, t.border)))
        .show(ui, |ui| crate::table_pane::faces(ui, add));
}

pub(crate) fn header(ui: &mut Ui, title: &str) -> bool {
    if ui.data(|d| d.get_temp::<bool>(egui::Id::new(IN_PANEL))).unwrap_or(false) {
        // In the right panel: its title row names the pane; its × closes a tool.
        return ui.data_mut(|d| d.remove_temp::<bool>(egui::Id::new(CLOSE))).unwrap_or(false);
    }
    let mut close = false;
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(tl!(title)).font(semibold(15.0)));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // Drawn, not the "✕" character: the interface fonts have no glyph for it.
            if crate::widgets::icon_button(ui, "close", tl!("Close")).clicked() {
                close = true;
            }
        });
    });
    ui.add_space(4.0);
    close
}

fn nav(app: &mut WordApp, ui: &mut Ui) {
    // No ×: the navigation panel hides from the bar's button and View › Navigation Pane.
    ui.label(egui::RichText::new(tl!("Navigation")).font(semibold(15.0)));
    ui.add_space(4.0);
    let qid = egui::Id::new("nav_query");
    let mut q = ui.data(|d| d.get_temp::<String>(qid)).unwrap_or_default();
    // Ctrl+F with text selected searches for it, as Word does (a selection within one line).
    let focus = std::mem::take(&mut app.nav_search_focus);
    let picked = focus.then(|| app.session.selected_text()).filter(|t| !t.is_empty() && !t.contains(['\n', '\r']) && t.chars().count() <= 255);
    if let Some(t) = &picked {
        q = t.clone();
    }
    let mut out = egui::TextEdit::singleline(&mut q).hint_text(tl!("Search document")).desired_width(f32::INFINITY).show(ui);
    let r = out.response.clone();
    if focus {
        // Focused with its text selected, so typing replaces it.
        r.request_focus();
        let all = egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(q.chars().count()));
        out.state.cursor.set_char_range(Some(all));
        out.state.store(ui.ctx(), r.id);
    }
    if r.changed() || picked.is_some() {
        ui.data_mut(|d| d.insert_temp(qid, q.clone()));
        if !q.is_empty() {
            let _ = app.session.run("edit.find", &json!({"text": q}));
        } else {
            app.session.find.results.clear();
        }
    }
    ui.add_space(4.0);
    // The five views as one even row of choices.
    let w = crate::table_pane::col_w(ui, 5);
    crate::table_pane::grid(ui, |ui| {
        for (k, icon, l) in [
            ("headings", "chartTitle", "Headings"),
            ("thesis", "toc", "เล่มวิจัย"),
            ("pages", "onePage", "Pages"),
            ("objects", "shapes", "Objects"),
            ("results", "find", "Results"),
        ] {
            if crate::widgets::pane_tab(ui, icon, tl!(l), app.ui.nav_tab == k, w).clicked() {
                app.ui.nav_tab = k.into();
            }
        }
    });
    ui.separator();
    if app.ui.nav_tab == "pages" {
        pages_columns_toggle(app, ui);
    }
    egui::ScrollArea::vertical().show(ui, |ui| match app.ui.nav_tab.as_str() {
        "thesis" => thesis_nav(app, ui),
        "pages" => page_thumbnails(app, ui),
        "objects" => navigation_objects(app, ui),
        "results" => {
            let results = app.session.find.results.clone();
            ui.label(egui::RichText::new(format!("{} results", results.len())).small().weak());
            for (a, b) in results.iter().take(500) {
                let Some(p) = app.session.doc.para_at(a) else { continue };
                let from = p.clamp(a.off.saturating_sub(30));
                let to = p.clamp((b.off + 40).min(p.len()));
                let pre = p.text.get(from..a.off).unwrap_or("");
                let hit = p.text.get(a.off..b.off).unwrap_or("");
                let post = p.text.get(b.off..to).unwrap_or("");
                let mut job = egui::text::LayoutJob::default();
                let fmt = |c| egui::TextFormat { font_id: regular(12.0), color: c, ..Default::default() };
                job.append(pre, 0.0, fmt(ui.visuals().text_color()));
                // The match is marked the way Find marks it on the page, per theme (#656).
                let mark = Tokens::get(ui.ctx()).find_highlight;
                job.append(hit, 0.0, egui::TextFormat { font_id: semibold(12.0), background: mark, color: ui.visuals().text_color(), ..Default::default() });
                job.append(post, 0.0, fmt(ui.visuals().text_color()));
                job.wrap.max_width = ui.available_width();
                if ui.add(egui::Button::new(job).frame(false)).clicked() {
                    let _ = app.run("select.range", json!({"anchor": a, "focus": b}));
                }
                ui.separator();
            }
        }
        _ => {
            let caret = app.session.sel.focus.clone();
            let mut current: Option<usize> = None;
            let mut items = Vec::new();
            // Each heading's list number as the page shows it (`1.1.`), from the layout.
            let numbers: std::collections::HashMap<wordcraft_doc::Path, String> = app
                .session
                .layout()
                .pages
                .iter()
                .flat_map(|pg| &pg.items)
                .filter_map(|it| match it {
                    wordcraft_layout::Placed::Lines { story: StoryRef::Body, path, para, l0: 0, .. } => {
                        para.label.as_ref().map(|l| (path.clone(), l.text.trim().to_string())).filter(|(_, t)| !t.is_empty())
                    }
                    _ => None,
                })
                .collect();
            for path in app.session.doc.para_paths(StoryRef::Body) {
                let Some(p) = app.session.doc.para(StoryRef::Body, &path) else { continue };
                let rp = app.session.doc.styles.resolve_para(&p.props);
                if let Some(lv) = rp.outline_level {
                    let txt = p.plain_text().trim().to_string();
                    if txt.is_empty() || rp.style.starts_with("TOC") {
                        continue;
                    }
                    if path <= caret.path {
                        current = Some(items.len());
                    }
                    // Numbered headings show their number, as on the page.
                    let txt = match numbers.get(&path) {
                        Some(n) => format!("{n} {txt}"),
                        None => txt,
                    };
                    items.push((path, lv, txt));
                }
            }
            if items.is_empty() {
                ui.label(egui::RichText::new(tl!("Create an interactive outline of your document.\n\nIt's a great way to keep track of where you are or quickly move your content around.\n\nTo get started, go to the Home tab and apply Heading styles to the headings in your document.")).weak());
            }
            for (i, (path, lv, txt)) in items.into_iter().enumerate() {
                if nav_heading(ui, lv, &txt, current == Some(i)).clicked() {
                    let _ = app.run("caret.set", json!({"pos": Pos { story: StoryRef::Body, path, off: 0 }}));
                    // Align the chosen heading's page immediately against this pane, rather
                    // than the indeterminate minimum movement from scroll_to_rect.
                    app.canvas.nav_to_caret = true;
                    app.canvas.scroll_to_caret = false;
                    app.canvas.want_focus = true;
                }
            }
        }
    });
}

/// Unified WunWord Wizard state stored in egui temp data inside the editor.
#[derive(Clone, Debug)]
struct EditorThesisWizard {
    open: bool,
    profile_id: String,
    title_th: String,
    title_en: String,
    author_th: String,
    student_id: String,
    advisor_th: String,
    program_th: String,
    faculty_th: String,
    university_th: String,
    academic_year_th: String,
    markdown_path: String,
    bib_path: String,
    status: Option<String>,
}

impl Default for EditorThesisWizard {
    fn default() -> Self {
        Self {
            open: false,
            profile_id: "standard-th".to_string(),
            title_th: String::new(),
            title_en: String::new(),
            author_th: String::new(),
            student_id: String::new(),
            advisor_th: String::new(),
            program_th: String::new(),
            faculty_th: String::new(),
            university_th: String::new(),
            academic_year_th: "2569".to_string(),
            markdown_path: String::new(),
            bib_path: String::new(),
            status: None,
        }
    }
}

/// Phase 8 + Unified WunWord: Thesis 5-chapter navigation, wizard, format checker & bibliography.
fn thesis_nav(app: &mut WordApp, ui: &mut Ui) {
    ui.label(egui::RichText::new("WunWord · เล่มวิจัย 5 บท").font(semibold(13.5)));
    ui.add_space(4.0);
    let wiz_id = egui::Id::new("wunword_editor_wizard");
    let mut wiz = ui.data(|d| d.get_temp::<EditorThesisWizard>(wiz_id)).unwrap_or_default();

    ui.horizontal_wrapped(|ui| {
        if ui.button("ตัวช่วยสร้างเล่ม (Wizard)…").clicked() {
            wiz.open = true;
        }
        if ui.button("สร้างโครง 5 บท").clicked() {
            let _ = app.run("thesis.newTemplate", json!({}));
        }
        if ui.button("อัปเดตสารบัญ").clicked() {
            let _ = app.run("thesis.updateAll", json!({}));
        }
        if ui.button("ตรวจรูปแบบ").clicked() {
            let report = wordcraft_engine::thesis::check_thesis_format(&app.session.doc, &wordcraft_engine::thesis::ThesisProfile::default());
            ui.data_mut(|d| d.insert_temp(egui::Id::new("thesis_format_report"), report));
        }
        if ui.button("แก้อัตโนมัติ").clicked() {
            let _ = app.run("thesis.autoFix", json!({}));
            let report = wordcraft_engine::thesis::check_thesis_format(&app.session.doc, &wordcraft_engine::thesis::ThesisProfile::default());
            ui.data_mut(|d| d.insert_temp(egui::Id::new("thesis_format_report"), report));
        }
        if ui.button("สร้างบรรณานุกรม").clicked() {
            let _ = app.run("thesis.rebuildBibliography", json!({"style": "apa7"}));
        }
        if ui.button("ตรวจอ้างอิง").clicked() {
            let audit = wordcraft_engine::thesis::audit_thesis_citations(&app.session.doc);
            ui.data_mut(|d| d.insert_temp(egui::Id::new("thesis_citation_audit"), audit));
        }
    });

    if wiz.open {
        let mut open = wiz.open;
        egui::Window::new("WunWord · สร้างเล่มวิจัย 5 บทอัตโนมัติ")
            .open(&mut open)
            .resizable(false)
            .default_width(480.0)
            .show(ui.ctx(), |ui| {
                let profiles = [
                    ("standard-th", "มาตรฐานทั่วไป (TH Sarabun New 16 pt, ก ข ค)"),
                    ("roman-front", "มาตรฐานสากล (เลขหน้าส่วนต้น i, ii, iii)"),
                    ("compact-1in", "ขอบ 1 นิ้วรอบด้าน (ระยะบรรทัด 1.0)"),
                ];
                let current_label = profiles.iter().find(|(id, _)| *id == wiz.profile_id).map(|(_, l)| *l).unwrap_or(profiles[0].1);
                ui.horizontal(|ui| {
                    ui.label("โปรไฟล์:");
                    egui::ComboBox::from_id_salt("wunword-wiz-profile").width(320.0).selected_text(current_label).show_ui(ui, |ui| {
                        for (id, label) in profiles {
                            ui.selectable_value(&mut wiz.profile_id, id.to_string(), label);
                        }
                    });
                });
                egui::Grid::new("wunword-wiz-grid").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                    let mut row = |label: &str, buf: &mut String, hint: &str| {
                        ui.label(label);
                        ui.add(egui::TextEdit::singleline(buf).hint_text(hint).desired_width(310.0));
                        ui.end_row();
                    };
                    row("ชื่อเรื่อง (ไทย):", &mut wiz.title_th, "เช่น ระบบจัดหน้าเล่มวิจัยอัตโนมัติ");
                    row("ชื่อเรื่อง (EN):", &mut wiz.title_en, "Automated Thesis Layout System");
                    row("ชื่อผู้วิจัย:", &mut wiz.author_th, "เช่น นายสมชาย ใจดี");
                    row("รหัสนักศึกษา:", &mut wiz.student_id, "เช่น 65010001");
                    row("อาจารย์ที่ปรึกษา:", &mut wiz.advisor_th, "เช่น รศ.ดร.วิชัย เก่งมาก");
                    row("สาขาวิชา:", &mut wiz.program_th, "เช่น วิทยาการคอมพิวเตอร์");
                    row("คณะ:", &mut wiz.faculty_th, "เช่น คณะวิทยาศาสตร์");
                    row("สถาบัน:", &mut wiz.university_th, "เช่น มหาวิทยาลัย...");
                    row("ปีการศึกษา:", &mut wiz.academic_year_th, "2569");
                    row("ไฟล์ .md (ถ้ามี):", &mut wiz.markdown_path, "เช่น examples/sample-thesis.md");
                    row("ไฟล์ .bib/.ris:", &mut wiz.bib_path, "เช่น refs.bib (ไม่บังคับ)");
                });
                if let Some(msg) = &wiz.status {
                    ui.label(egui::RichText::new(msg).small());
                }
                ui.add_space(6.0);
                if ui.button("สร้างเล่มในตัวแก้ไขทันที").clicked() {
                    let mut meta = serde_json::Map::new();
                    let put = |m: &mut serde_json::Map<String, Value>, k: &str, val: &str| {
                        if !val.trim().is_empty() {
                            m.insert(k.to_string(), Value::String(val.trim().to_string()));
                        }
                    };
                    put(&mut meta, "titleTh", &wiz.title_th);
                    put(&mut meta, "titleEn", &wiz.title_en);
                    put(&mut meta, "authorTh", &wiz.author_th);
                    put(&mut meta, "studentId", &wiz.student_id);
                    put(&mut meta, "advisorTh", &wiz.advisor_th);
                    put(&mut meta, "programTh", &wiz.program_th);
                    put(&mut meta, "facultyTh", &wiz.faculty_th);
                    put(&mut meta, "universityTh", &wiz.university_th);
                    put(&mut meta, "academicYearTh", &wiz.academic_year_th);

                    let md_trimmed = wiz.markdown_path.trim();
                    let res = if !md_trimmed.is_empty() {
                        match std::fs::read_to_string(md_trimmed) {
                            Ok(md) => app.run("thesis.importMarkdown", json!({"markdown": md, "profile": wiz.profile_id, "meta": meta})),
                            Err(e) => Err(e.to_string()),
                        }
                    } else {
                        app.run("thesis.newTemplate", json!({"profile": wiz.profile_id, "meta": meta}))
                    };
                    match res {
                        Ok(_) => {
                            let bib_trimmed = wiz.bib_path.trim();
                            if !bib_trimmed.is_empty()
                                && let Ok(bib_txt) = std::fs::read_to_string(bib_trimmed)
                            {
                                let _ = app.run("thesis.importBib", json!({"text": bib_txt}));
                                let _ = app.run("thesis.rebuildBibliography", json!({"style": "apa7"}));
                            }
                            wiz.status = Some("สร้างเล่มวิจัย 5 บทในตัวแก้ไขเรียบร้อยแล้ว".to_string());
                            wiz.open = false;
                        }
                        Err(e) => {
                            wiz.status = Some(format!("เกิดข้อผิดพลาด: {e}"));
                        }
                    }
                }
            });
        if !open {
            wiz.open = false;
        }
    }
    ui.data_mut(|d| d.insert_temp(wiz_id, wiz));
    ui.separator();

    let paths = app.session.doc.para_paths(StoryRef::Body);
    let find_section = |needles: &[&str]| -> Option<wordcraft_doc::Path> {
        for path in &paths {
            let Some(p) = app.session.doc.para(StoryRef::Body, path) else { continue };
            let txt = p.plain_text();
            let trimmed = txt.trim();
            if needles.iter().any(|n| trimmed.starts_with(n) || trimmed.eq_ignore_ascii_case(n)) {
                return Some(path.clone());
            }
        }
        None
    };

    let targets: [(&str, &[&str]); 11] = [
        ("หน้าอนุมัติ / ปก", &["หน้าอนุมัติ"]),
        ("บทคัดย่อ (ไทย)", &["บทคัดย่อ"]),
        ("Abstract (EN)", &["Abstract"]),
        ("กิตติกรรมประกาศ", &["กิตติกรรมประกาศ"]),
        ("สารบัญ", &["สารบัญ"]),
        ("บทที่ 1 บทนำ", &["บทที่ 1"]),
        ("บทที่ 2 เอกสารที่เกี่ยวข้อง", &["บทที่ 2"]),
        ("บทที่ 3 วิธีดำเนินการวิจัย", &["บทที่ 3"]),
        ("บทที่ 4 ผลการวิจัย", &["บทที่ 4"]),
        ("บทที่ 5 สรุปและข้อเสนอแนะ", &["บทที่ 5"]),
        ("บรรณานุกรม", &["บรรณานุกรม", "เอกสารอ้างอิง"]),
    ];

    let mut done_count = 0usize;
    let mut jump_to: Option<wordcraft_doc::Path> = None;
    for (label, needles) in targets {
        let found = find_section(needles);
        let mark = if found.is_some() {
            done_count += 1;
            "✓"
        } else {
            "○"
        };
        let text = format!("{mark} {label}");
        let btn = ui.add(egui::Button::new(egui::RichText::new(text).size(12.5)).frame(false));
        if btn.clicked()
            && let Some(path) = found
        {
            jump_to = Some(path);
        }
    }
    ui.add_space(6.0);
    ui.label(egui::RichText::new(format!("ครบ {done_count} / {} ส่วน", targets.len())).small().weak());

    if let Some(report) = ui.data(|d| d.get_temp::<wordcraft_engine::thesis::FormatReport>(egui::Id::new("thesis_format_report"))) {
        ui.separator();
        ui.label(egui::RichText::new(format!("ผลตรวจรูปแบบ: {} จุด (แก้ได้อัตโนมัติ {})", report.issue_count, report.fixable_count)).font(semibold(12.5)));
        for issue in report.issues.iter().take(50) {
            let icon = match issue.severity {
                wordcraft_engine::thesis::IssueSeverity::Error => "✖",
                wordcraft_engine::thesis::IssueSeverity::Warning => "⚠",
            };
            let btn = ui.add(egui::Button::new(egui::RichText::new(format!("{icon} {}", issue.message)).size(11.5)).frame(false));
            if btn.clicked()
                && let Some(path) = &issue.path
            {
                jump_to = Some(path.clone());
            }
        }
    }

    if let Some(audit) = ui.data(|d| d.get_temp::<wordcraft_engine::thesis::CitationAudit>(egui::Id::new("thesis_citation_audit"))) {
        ui.separator();
        ui.label(egui::RichText::new(format!("อ้างอิง: {} แหล่ง, {} จุด", audit.total_sources, audit.total_citations)).font(semibold(12.5)));
        if !audit.cited_but_missing_source.is_empty() {
            ui.label(egui::RichText::new(format!("✖ อ้างแต่ไม่มีในแหล่งข้อมูล: {}", audit.cited_but_missing_source.join(", "))).size(11.5));
        }
        if !audit.in_sources_but_uncited.is_empty() {
            ui.label(egui::RichText::new(format!("⚠ มีในแหล่งข้อมูลแต่ไม่ได้อ้าง: {}", audit.in_sources_but_uncited.join(", "))).size(11.5));
        }
    }

    if let Some(path) = jump_to {
        let _ = app.run("caret.set", json!({"pos": Pos { story: StoryRef::Body, path, off: 0 }}));
        app.canvas.nav_to_caret = true;
        app.canvas.scroll_to_caret = false;
        app.canvas.want_focus = true;
    }
}

/// Navigate to body tables, pictures, drawings and bookmarks using their document positions.
fn navigation_objects(app: &mut WordApp, ui: &mut Ui) {
    let mut tables = Vec::new();
    let mut figures = Vec::new();
    let mut drawings = Vec::new();
    let mut seen_tables = std::collections::HashSet::new();
    for path in app.session.doc.para_paths(StoryRef::Body) {
        for len in (1..path.0.len()).step_by(3) {
            let Some(prefix) = path.0.get(..len) else { continue };
            let table = wordcraft_doc::Path(prefix.to_vec());
            if app.session.doc.table(StoryRef::Body, &table).is_some() && seen_tables.insert(table) {
                tables.push((format!("{} {}", tl!("Table"), tables.len() + 1), Pos { story: StoryRef::Body, path: path.clone(), off: 0 }));
            }
        }
        let Some(p) = app.session.doc.para(StoryRef::Body, &path) else { continue };
        for off in p.object_offsets() {
            let (items, label, alt) = match p.object_at(off) {
                Some(wordcraft_doc::InlineObject::Image { alt, .. }) => (&mut figures, "Image", Some(alt.as_str())),
                Some(wordcraft_doc::InlineObject::Graphic { alt, .. }) => (&mut drawings, "Drawing", Some(alt.as_str())),
                Some(wordcraft_doc::InlineObject::Shape { .. } | wordcraft_doc::InlineObject::Group { .. }) => (&mut drawings, "Drawing", None),
                _ => continue,
            };
            let name = alt.filter(|s| !s.trim().is_empty()).map(str::to_string).unwrap_or_else(|| format!("{} {}", tl!(label), items.len() + 1));
            items.push((name, Pos { story: StoryRef::Body, path: path.clone(), off }));
        }
    }
    let bookmarks = app.session.doc.bookmarks();
    for (label, items) in [("Tables", tables), ("Images", figures), ("Drawing Objects", drawings), ("Bookmarks", bookmarks)] {
        egui::CollapsingHeader::new(format!("{} ({})", tl!(label), items.len())).default_open(true).show(ui, |ui| {
            for (name, pos) in items {
                if ui.add(egui::Button::new(name).truncate()).clicked() {
                    let _ = app.run("caret.set", json!({"pos": pos}));
                    app.canvas.nav_to_caret = true;
                    app.canvas.scroll_to_caret = false;
                    app.canvas.want_focus = true;
                }
            }
        });
    }
}

/// Most page thumbnails rendered in one frame; the rest follow on the next frames, so a long
/// document or an edit that changes many pages never stalls typing.
const THUMBS_PER_FRAME: usize = 2;

/// Rendered page thumbnails, by page index: the page's content key and the texture.
type ThumbCache = std::collections::HashMap<usize, (u64, egui::TextureHandle)>;

/// Navigation › Pages: a small picture of each page with its number, the current page outlined,
/// as in Word. Clicking one goes to that page. Thumbnails are rendered only once scrolled into
/// view and again only when that page's content changes. In two columns ([`two_columns`]) they
/// are shown in spreads, as the pages of a bound report face each other: the first page alone
/// on the right, then each even page on the left of the odd page after it, each numbered at its
/// outer corner.
fn page_thumbnails(app: &mut WordApp, ui: &mut Ui) {
    let l = app.session.layout();
    let cache_id = egui::Id::new("nav_page_thumbs");
    let mut cache: ThumbCache = ui.ctx().data_mut(|d| d.get_temp(cache_id)).unwrap_or_default();
    cache.retain(|i, _| *i < l.pages.len());
    let mut budget = THUMBS_PER_FRAME;
    let mut go = None;
    // Each page's number as its footer shows it (`ก`, `ii`, `1` after a restart).
    let formats: Vec<wordcraft_doc::section::NumFormat> = app.session.doc.sections().iter().map(|(_, s)| s.page_num_format).collect();
    let number = |page: &wordcraft_layout::Page| {
        let text = formats.get(page.section).copied().unwrap_or_default().format(page.number);
        if text.trim().is_empty() { page.number.to_string() } else { text }
    };
    if two_columns(app, ui.ctx()) {
        const GAP: f32 = 8.0;
        let width = ((ui.available_width() - 24.0 - GAP) / 2.0).clamp(40.0, 160.0);
        let indent = ((ui.available_width() - 2.0 * width - GAP) / 2.0).max(0.0);
        for row in spread_rows(l.pages.len()) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space(indent);
                for (k, slot) in row.into_iter().enumerate() {
                    if k == 1 {
                        ui.add_space(GAP);
                    }
                    let Some(page) = slot.and_then(|i| l.pages.get(i).map(|p| (i, p))) else {
                        ui.add_space(width);
                        continue;
                    };
                    // A landscape page fits its column's width, so it is shorter, not wider.
                    let size = vec2(width, width * page.1.h / page.1.w.max(1.0) + 30.0);
                    let corner = if k == 0 { egui::Align::Min } else { egui::Align::Max };
                    ui.allocate_ui_with_layout(size, egui::Layout::top_down(corner), |ui| {
                        if thumbnail(app, ui, page, width, &number(page.1), Some(corner), &mut cache, &mut budget).is_some_and(|r| r.clicked()) {
                            go = Some(page.0);
                        }
                    });
                }
            });
        }
    } else {
        let width = (ui.available_width() - 40.0).clamp(60.0, 150.0);
        for page in l.pages.iter().enumerate() {
            ui.vertical_centered(|ui| {
                if thumbnail(app, ui, page, width, &number(page.1), None, &mut cache, &mut budget).is_some_and(|r| r.clicked()) {
                    go = Some(page.0);
                }
            });
        }
    }
    if let Some(i) = go {
        let _ = app.run("edit.goto", json!({"page": i + 1}));
    }
    ui.add_space(6.0);
    ui.ctx().data_mut(|d| d.insert_temp(cache_id, cache));
}

/// Where the person's choice of one or two thumbnail columns is remembered.
const TWO_COLUMNS: &str = "krub_nav_pages_two_columns";

/// Whether the page thumbnails are shown in two columns, as facing pages: the person's choice
/// ([`set_two_columns`]), or until they choose, whether the document has mirror margins.
pub(crate) fn two_columns(app: &WordApp, ctx: &egui::Context) -> bool {
    ctx.data_mut(|d| d.get_persisted::<bool>(egui::Id::new(TWO_COLUMNS))).unwrap_or(app.session.doc.settings.mirror_margins)
}

/// Remembers the person's choice of one or two thumbnail columns.
pub(crate) fn set_two_columns(ctx: &egui::Context, two: bool) {
    ctx.data_mut(|d| d.insert_persisted(egui::Id::new(TWO_COLUMNS), two));
}

/// The Pages tab's choice between single pages in one column and facing pages in two, at the
/// right above the thumbnails.
fn pages_columns_toggle(app: &WordApp, ui: &mut Ui) {
    let two = two_columns(app, ui.ctx());
    let row = vec2(ui.available_width(), 24.0);
    ui.allocate_ui_with_layout(row, egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        if crate::widgets::icon_only_button(ui, "multiplePages", tl!("Facing pages"), Some(two)).clicked() {
            set_two_columns(ui.ctx(), true);
        }
        if crate::widgets::icon_only_button(ui, "onePage", tl!("Single pages"), Some(!two)).clicked() {
            set_two_columns(ui.ctx(), false);
        }
    });
    ui.add_space(2.0);
}

/// The rows of a spread view of `n` pages, by page index, left then right: the first page alone
/// on the right, then the pages in pairs.
fn spread_rows(n: usize) -> Vec<[Option<usize>; 2]> {
    let mut rows = Vec::new();
    if n > 0 {
        rows.push([None, Some(0)]);
    }
    let mut i = 1;
    while i < n {
        rows.push([Some(i), (i + 1 < n).then_some(i + 1)]);
        i += 2;
    }
    rows
}

/// One page's thumbnail, `width` points wide, with its `number` below: centred as "Page 3" in
/// one column, or the bare number at the page's outer `corner` (left or right) in a spread.
/// `None` for a page with no size.
#[allow(clippy::too_many_arguments)]
fn thumbnail(
    app: &WordApp,
    ui: &mut Ui,
    (i, page): (usize, &wordcraft_layout::Page),
    width: f32,
    number: &str,
    corner: Option<egui::Align>,
    cache: &mut ThumbCache,
    budget: &mut usize,
) -> Option<egui::Response> {
    use std::hash::{Hash, Hasher};
    if page.w <= 0.0 || page.h <= 0.0 {
        return None;
    }
    let t = Tokens::get(ui.ctx());
    let ppp = ui.ctx().pixels_per_point();
    let size = vec2(width, width * page.h / page.w);
    let current = app.session.page_hint == i;
    ui.add_space(6.0);
    let (r, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    if ui.is_rect_visible(r) {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (crate::canvas::page_content_key(page), width.to_bits(), ppp.to_bits()).hash(&mut h);
        let key = h.finish();
        let fresh = cache.get(&i).is_some_and(|(k, _)| *k == key);
        if !fresh && *budget > 0 {
            *budget -= 1;
            let img = wordcraft_render::render_page(&app.session.doc, page, width / page.w * ppp, &crate::canvas::screen_render_options());
            let tex = ui.ctx().load_texture(
                format!("nav page {i}"),
                egui::ColorImage::from_rgba_premultiplied([img.width as usize, img.height as usize], &img.pixels),
                egui::TextureOptions::LINEAR,
            );
            cache.insert(i, (key, tex));
        } else if !fresh {
            ui.ctx().request_repaint();
        }
        ui.painter().rect_filled(r, 0.0, egui::Color32::WHITE);
        // A stale picture stays until its new one is ready, rather than a blank page.
        if let Some((_, tex)) = cache.get(&i) {
            let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            ui.painter().image(tex.id(), r, uv, egui::Color32::WHITE);
        }
        let (w, c) = if current {
            (3.0, t.accent)
        } else if resp.hovered() {
            (2.0, t.accent.linear_multiply(0.6))
        } else {
            (1.0, t.border_strong)
        };
        ui.painter().rect_stroke(r.expand(if current { 2.0 } else { 0.0 }), 2.0, Stroke::new(w, c), egui::StrokeKind::Outside);
    }
    let label = crate::i18n::fmt(tl!("Page {page}"), &[("page", number)]);
    ui.add_space(if current { 5.0 } else { 3.0 });
    let font = if current { semibold(11.5) } else { regular(11.5) };
    let shown = if corner.is_some() { number } else { label.as_str() };
    ui.add(egui::Label::new(egui::RichText::new(shown).font(font).color(if current { t.accent_text } else { t.text_dim })).truncate());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, current, &label));
    Some(resp)
}

/// Constrain each heading to the available pane width so long document text cannot
/// enlarge the panel. The full heading stays accessible on hover.
fn nav_heading(ui: &mut Ui, level: u8, text: &str, selected: bool) -> egui::Response {
    ui.horizontal(|ui| {
        ui.add_space(level as f32 * 14.0);
        let label = egui::RichText::new(text).font(if level == 0 { semibold(12.5) } else { regular(12.5) });
        ui.steady_scope(selected, |ui| {
            ui.add_sized(
                vec2(ui.available_width(), ui.spacing().interact_size.y),
                // The trailing grow atom takes the spare width, so the text starts flush left
                // under its parent instead of centred, as in Word (#1199).
                egui::Button::selectable(selected, (label, egui::Atom::grow())).truncate(),
            )
        })
        .on_hover_text(text)
    })
    .inner
}

/// Items collected by Copy and Cut, newest first; clicking one pastes it at the caret.
fn clipboard(app: &mut WordApp, ui: &mut Ui) {
    if header(ui, "Clipboard") {
        let _ = app.run("edit.clipboardPane", json!({"value": false}));
        return;
    }
    let items: Vec<String> = app.session.clip_history.items().iter().map(|i| i.preview()).collect();
    ui.horizontal(|ui| {
        if ui.add_enabled(!items.is_empty(), egui::Button::new(tl!("Paste All"))).clicked() {
            let _ = app.run("edit.pasteAllClipboard", json!({}));
            app.canvas.want_focus = true;
        }
        if ui.add_enabled(!items.is_empty(), egui::Button::new(tl!("Clear All"))).clicked() {
            let _ = app.run("edit.clearClipboard", json!({}));
        }
    });
    ui.add_space(4.0);
    let hint = if items.is_empty() { "Nothing collected yet. Items you copy or cut appear here." } else { "Click an item to paste it." };
    ui.label(egui::RichText::new(tl!(hint)).small().weak());
    ui.separator();
    let t = Tokens::get(ui.ctx());
    egui::ScrollArea::vertical().show(ui, |ui| {
        for (i, preview) in items.iter().enumerate() {
            egui::Frame::NONE.fill(t.input).stroke(Stroke::new(1.0, t.border)).corner_radius(6).inner_margin(8).show(ui, |ui| {
                ui.set_width(ui.available_width());
                let text = if preview.is_empty() { tl!("(picture or object)").to_string() } else { preview.clone() };
                let mut job =
                    egui::text::LayoutJob::single_section(text, egui::TextFormat { font_id: regular(12.5), color: t.text, ..Default::default() });
                job.wrap.max_width = ui.available_width();
                job.wrap.max_rows = 3;
                if ui.add(egui::Button::new(job).frame(false)).on_hover_text(tl!("Paste")).clicked() {
                    let _ = app.run("edit.pasteClipboardItem", json!({"index": i}));
                    app.canvas.want_focus = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                    if ui.small_button(tl!("Delete")).clicked() {
                        let _ = app.run("edit.deleteClipboardItem", json!({"index": i}));
                    }
                });
            });
            ui.add_space(6.0);
        }
    });
}

fn styles(app: &mut WordApp, ui: &mut Ui) {
    if header(ui, "Styles") {
        let _ = app.run("view.stylesPane", json!({"value": false}));
        return;
    }
    let st = app.session.run("format.state", &json!({})).unwrap_or_default();
    let cur = st.get("style").and_then(Value::as_str).unwrap_or("Normal").to_string();
    let current_name = app
        .session
        .doc
        .styles
        .get(&cur)
        .map(crate::i18n::style_name)
        .unwrap_or_else(|| st.get("styleName").and_then(Value::as_str).unwrap_or("").to_string());
    // The current style and the Hierarchical toggle share a line; New Style… and the four
    // other actions share the next, as icons with tooltips.
    let hierarchy_id = egui::Id::new("styles_hierarchical");
    let mut hierarchical = ui.data(|d| d.get_temp::<bool>(hierarchy_id)).unwrap_or(false);
    // The current style on its own line, then the six actions in one even row of icons with
    // tooltips, Hierarchical last (owner, 2026-11-23: one line).
    ui.add(egui::Label::new(egui::RichText::new(crate::i18n::fmt(tl!("Current style: {style}"), &[("style", &current_name)])).small()).truncate());
    let w = crate::table_pane::col_w(ui, 6);
    crate::table_pane::grid(ui, |ui| {
        if crate::widgets::pane_icon(ui, "styles", tl!("New Style…"), None, w).clicked() {
            app.dialog = crate::dialogs::Dialog::open("newStyle", app);
        }
        if crate::widgets::pane_icon(ui, "update", tl!("Update to Match"), None, w).clicked() {
            let _ = app.run("styles.updateToMatch", json!({}));
        }
        if crate::widgets::pane_icon(ui, "clear", tl!("Clear"), None, w).clicked() {
            let _ = app.run("format.clear", json!({}));
        }
        if crate::widgets::pane_icon(ui, "options", tl!("Manage Styles…"), None, w).clicked() {
            let _ = app.run("styles.manage", json!({}));
        }
        if crate::widgets::pane_icon(ui, "find", tl!("Style Inspector"), Some(app.session.view.style_inspector), w).clicked() {
            let _ = app.run("styles.inspector", json!({}));
        }
        if crate::widgets::pane_icon(ui, "outline", tl!("Hierarchical"), Some(hierarchical), w).clicked() {
            hierarchical = !hierarchical;
            ui.data_mut(|d| d.insert_temp(hierarchy_id, hierarchical));
        }
    });
    ui.separator();
    let mut list: Vec<(String, String, bool, Option<String>)> = app
        .session
        .doc
        .styles
        .styles
        .iter()
        .filter(|s| !s.hidden && s.kind != wordcraft_doc::StyleKind::Table)
        .map(|s| (s.id.clone(), crate::i18n::style_name(s), s.kind == wordcraft_doc::StyleKind::Character, s.based_on.clone()))
        .collect();
    list.sort_by_key(|s| s.1.to_lowercase());
    let list = if hierarchical { style_hierarchy(list) } else { list.into_iter().map(|s| (s, 0)).collect() };
    egui::ScrollArea::vertical().show(ui, |ui| {
        for ((id, name, is_char, _), depth) in list {
            ui.horizontal(|ui| {
                ui.add_space(depth as f32 * 14.0);
                let r = ui.steady_label(id == cur, &name);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(egui::RichText::new(if is_char { "a" } else { "¶" }).weak());
                });
                if r.clicked() {
                    let _ = app.run("para.style", json!({"style": id}));
                    app.canvas.want_focus = true;
                }
                r.context_menu(|ui| {
                    if ui.button(tl!("Modify…")).clicked() {
                        app.dialog = crate::dialogs::Dialog::modify_style(app, &id);
                        ui.close();
                    }
                    if ui.button(tl!("Update to Match Selection")).clicked() {
                        let _ = app.run("styles.updateToMatch", json!({"style": id}));
                        ui.close();
                    }
                    if ui.button(tl!("Delete")).clicked() {
                        let _ = app.run("styles.delete", json!({"style": id}));
                        ui.close();
                    }
                });
            });
        }
    });
}

/// Order styles by their actual inheritance, tolerating missing parents and malformed cycles.
fn style_hierarchy(list: Vec<(String, String, bool, Option<String>)>) -> Vec<((String, String, bool, Option<String>), usize)> {
    let mut result = Vec::new();
    let mut visited = std::collections::HashSet::new();
    fn visit(
        index: usize,
        depth: usize,
        list: &[(String, String, bool, Option<String>)],
        visited: &mut std::collections::HashSet<usize>,
        out: &mut Vec<((String, String, bool, Option<String>), usize)>,
    ) {
        if !visited.insert(index) {
            return;
        }
        let Some(style) = list.get(index) else { return };
        out.push((style.clone(), depth));
        for (child, item) in list.iter().enumerate() {
            if item.3.as_deref() == Some(style.0.as_str()) && item.2 == style.2 {
                visit(child, depth.saturating_add(1).min(20), list, visited, out);
            }
        }
    }
    for (i, item) in list.iter().enumerate() {
        if !list.iter().any(|parent| Some(parent.0.as_str()) == item.3.as_deref() && parent.2 == item.2) {
            visit(i, 0, &list, &mut visited, &mut result);
        }
    }
    for i in 0..list.len() {
        visit(i, 0, &list, &mut visited, &mut result);
    }
    result
}

#[cfg(test)]
#[test]
fn hierarchy_orders_children_and_survives_invalid_cycles() {
    let style = |id: &str, parent: Option<&str>| (id.to_string(), id.to_string(), false, parent.map(str::to_string));
    let list = vec![style("child", Some("root")), style("root", None), style("loop-a", Some("loop-b")), style("loop-b", Some("loop-a"))];
    let ordered = style_hierarchy(list);
    assert_eq!(ordered.len(), 4);
    assert_eq!(ordered[0].0.0, "root");
    assert_eq!(ordered[1].0.0, "child");
    assert_eq!(ordered[1].1, 1);
}

fn comments(app: &mut WordApp, ui: &mut Ui) {
    if header(ui, "Comments") {
        let _ = app.run("view.commentsPane", json!({"value": false}));
        return;
    }
    if crate::widgets::icon_text_button(ui, "newComment", tl!("New Comment"), regular(12.5)).clicked() {
        let _ = app.run("review.newComment", json!({"text": ""}));
    }
    ui.separator();
    let list = app.session.run("review.comments", &json!({})).unwrap_or_default();
    let t = Tokens::get(ui.ctx());
    egui::ScrollArea::vertical().show(ui, |ui| {
        for c in list.as_array().cloned().unwrap_or_default() {
            let id = c.get("id").and_then(Value::as_u64).unwrap_or(0);
            let reply = c.get("parent").is_some_and(|p| !p.is_null());
            egui::Frame::NONE.fill(t.input).stroke(Stroke::new(1.0, t.border)).corner_radius(6).inner_margin(8).show(ui, |ui| {
                ui.set_width(ui.available_width());
                if reply {
                    ui.add_space(0.0);
                }
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(c.get("author").and_then(Value::as_str).unwrap_or("")).font(semibold(12.0)));
                    ui.label(egui::RichText::new(comment_stamp(c.get("date").and_then(Value::as_str).unwrap_or(""))).small().weak());
                    if c.get("resolved").and_then(Value::as_bool).unwrap_or(false) {
                        ui.label(egui::RichText::new(tl!("Resolved")).small().color(t.green));
                    }
                });
                // Editable comment text (one undo step per edit, like the balloons).
                comment_editor(app, ui, id as u32, None, false);
                let open_key = egui::Id::new(("comment_reply_open", id));
                let mut replying = ui.data(|d| d.get_temp::<bool>(open_key)).unwrap_or(false);
                ui.horizontal(|ui| {
                    if ui.small_button(tl!("Go to")).clicked()
                        && let Some(a) = c.get("anchor").filter(|a| !a.is_null())
                    {
                        let _ = app.run("caret.set", json!({"pos": a}));
                    }
                    if ui.small_button(tl!("Reply")).clicked() {
                        replying = true;
                        ui.data_mut(|d| d.insert_temp(open_key, true));
                        ui.data_mut(|d| d.insert_temp(egui::Id::new(("comment_reply_focus", id)), true));
                    }
                    let resolved = c.get("resolved").and_then(Value::as_bool).unwrap_or(false);
                    if ui.small_button(if resolved { tl!("Reopen") } else { tl!("Resolve") }).clicked() {
                        let _ = app.run("review.resolveComment", json!({"id": id}));
                    }
                    if ui.small_button(tl!("Delete")).clicked() {
                        let _ = app.run("review.deleteComment", json!({"id": id}));
                    }
                });
                if replying {
                    let focus = ui.data_mut(|d| d.remove_temp::<bool>(egui::Id::new(("comment_reply_focus", id)))).unwrap_or(false);
                    if reply_editor(app, ui, id as u32, None, focus) {
                        ui.data_mut(|d| d.remove::<bool>(open_key));
                    }
                }
            });
            ui.add_space(6.0);
        }
    });
}

fn edit_key(id: u32) -> egui::Id {
    egui::Id::new(("comment_edit", id))
}

fn reply_key(id: u32) -> egui::Id {
    egui::Id::new(("comment_reply", id))
}

/// A comment's text, editable in place (the Comments pane and the balloons). Typing stays in a
/// draft until the field loses focus; then [`commit_comment`] writes it back with one
/// `review.editComment`, so each editing session is one undo step.
pub(crate) fn comment_editor(app: &mut WordApp, ui: &mut Ui, id: u32, font: Option<egui::FontId>, focus: bool) {
    let Some(part) = app.session.doc.comments.get(&id).map(|c| c.part) else { return };
    let key = edit_key(id);
    let mut text = ui.data(|d| d.get_temp::<String>(key)).unwrap_or_else(|| app.session.doc.plain_text(StoryRef::Part(part)));
    let mut edit = egui::TextEdit::multiline(&mut text).desired_rows(1).desired_width(f32::INFINITY).hint_text(tl!("Add a comment"));
    if let Some(f) = font {
        edit = edit.font(f);
    }
    let r = ui.add(edit);
    if focus {
        r.request_focus();
    }
    if r.changed() {
        ui.data_mut(|d| d.insert_temp(key, text));
    }
    if r.lost_focus() {
        commit_comment(app, ui.ctx(), id);
    }
}

/// Write a comment's draft text back, when it has one that differs from the comment.
pub(crate) fn commit_comment(app: &mut WordApp, ctx: &egui::Context, id: u32) {
    let Some(text) = ctx.data_mut(|d| d.remove_temp::<String>(edit_key(id))) else { return };
    let Some(part) = app.session.doc.comments.get(&id).map(|c| c.part) else { return };
    if text != app.session.doc.plain_text(StoryRef::Part(part)) {
        let _ = app.run("review.editComment", json!({"id": id, "text": text}));
    }
}

/// The comment a reply to `id` answers: replies to a reply join its thread.
fn thread_root(app: &WordApp, id: u32) -> u32 {
    match app.session.doc.comments.get(&id).and_then(|c| c.parent) {
        Some(p) if app.session.doc.comments.contains_key(&p) => p,
        _ => id,
    }
}

/// A field for replying to a comment. When it loses focus a non-empty reply is posted with
/// `review.reply`; returns true when the field is done (posted or left empty).
pub(crate) fn reply_editor(app: &mut WordApp, ui: &mut Ui, id: u32, font: Option<egui::FontId>, focus: bool) -> bool {
    let key = reply_key(id);
    let mut text = ui.data(|d| d.get_temp::<String>(key)).unwrap_or_default();
    let mut edit = egui::TextEdit::multiline(&mut text).desired_rows(1).desired_width(f32::INFINITY).hint_text(tl!("Write a reply"));
    if let Some(f) = font {
        edit = edit.font(f);
    }
    let r = ui.add(edit);
    if focus {
        r.request_focus();
    }
    if r.changed() {
        ui.data_mut(|d| d.insert_temp(key, text));
    }
    if r.lost_focus() {
        commit_reply(app, ui.ctx(), id);
        return true;
    }
    false
}

/// Post a pending reply draft to comment `id` (nothing when there is none or it is blank).
pub(crate) fn commit_reply(app: &mut WordApp, ctx: &egui::Context, id: u32) {
    let Some(text) = ctx.data_mut(|d| d.remove_temp::<String>(reply_key(id))) else { return };
    if !text.trim().is_empty() {
        let root = thread_root(app, id);
        let _ = app.run("review.reply", json!({"id": root, "text": text.trim_end()}));
    }
}

/// Style Inspector: the paragraph and character levels at the caret, each with its style and the
/// direct formatting on top, and a button to clear each level.
fn inspector(app: &mut WordApp, ui: &mut Ui) {
    if header(ui, "Style Inspector") {
        let _ = app.run("styles.inspector", json!({"value": false}));
        return;
    }
    // Read-only, so call it directly: running the command every frame would pay for the command
    // machinery and consume per-command state (a pending `join_next_undo`) just to draw the pane.
    let r = wordcraft_engine::cmd::inspector::inspect(&app.session);
    let t = Tokens::get(ui.ctx());
    let none = tl!("None").to_string();
    let para = &r["paragraph"];
    let chr = &r["character"];
    let pstyle = para["styleName"].as_str().unwrap_or("Normal").to_string();
    let cstyle = chr["styleName"].as_str().map(str::to_string);
    // Built-in style names show in the interface language; the document keeps the English ones.
    let shown = |id: &Value, name: &str| {
        id.as_str().and_then(|id| app.session.doc.styles.get(id)).map(crate::i18n::style_name).unwrap_or_else(|| name.to_string())
    };
    let pstyle_shown = shown(&para["style"], &pstyle);
    let cstyle_shown = cstyle.as_deref().map(|n| shown(&chr["style"], n));
    let pdirect = direct_list(&para["direct"]);
    let cdirect = direct_list(&chr["direct"]);
    let mut clear: Option<&str> = None;
    egui::ScrollArea::vertical().show(ui, |ui| {
        section(ui, &t, "Paragraph", |ui| {
            if level_row(ui, &t, "Style", &pstyle_shown, false, "Reset to Normal", pstyle == "Normal" && para["style"] == "Normal") {
                clear = Some("paragraphStyle");
            }
            let (txt, empty) = if pdirect.is_empty() { (none.clone(), true) } else { (pdirect.join(", "), false) };
            if level_row(ui, &t, "Direct formatting", &txt, empty, "Clear Paragraph Formatting", empty) {
                clear = Some("paragraphFormatting");
            }
        });
        ui.add_space(8.0);
        section(ui, &t, "Characters", |ui| {
            let (txt, empty) = match &cstyle_shown {
                Some(n) => (n.clone(), false),
                None => (none.clone(), true),
            };
            if level_row(ui, &t, "Style", &txt, empty, "Clear Character Style", empty) {
                clear = Some("characterStyle");
            }
            let (txt, empty) = if cdirect.is_empty() { (none.clone(), true) } else { (cdirect.join(", "), false) };
            if level_row(ui, &t, "Direct formatting", &txt, empty, "Clear Character Formatting", empty) {
                clear = Some("characterFormatting");
            }
        });
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if ui.button(tl!("Clear All")).on_hover_text(tl!("Clear All Formatting")).clicked() {
                let _ = app.run("format.clear", json!({}));
                app.canvas.want_focus = true;
            }
            if ui.button(tl!("Styles Pane")).clicked() {
                let _ = app.run("view.stylesPane", json!({"value": true}));
            }
        });
    });
    if let Some(level) = clear {
        let _ = app.run("styles.inspectorClear", json!({"level": level}));
        app.canvas.want_focus = true;
    }
}

/// A titled, bordered group in the inspector.
fn section(ui: &mut Ui, t: &Tokens, title: &str, body: impl FnOnce(&mut Ui)) {
    ui.label(egui::RichText::new(tl!(title)).font(semibold(12.5)).color(t.text));
    ui.add_space(2.0);
    egui::Frame::NONE.fill(t.input).stroke(Stroke::new(1.0, t.border)).corner_radius(4).inner_margin(8).show(ui, |ui| {
        ui.set_width(ui.available_width());
        body(ui);
    });
}

/// One level: a caption, its value, and a clear button (disabled when there's nothing to clear).
/// Returns true when the button was clicked.
fn level_row(ui: &mut Ui, t: &Tokens, caption: &str, value: &str, dim: bool, tip: &str, disabled: bool) -> bool {
    ui.label(egui::RichText::new(tl!(caption)).font(regular(11.0)).color(t.text_dim));
    let mut clicked = false;
    ui.horizontal(|ui| {
        let w = (ui.available_width() - 26.0).max(40.0);
        ui.allocate_ui(vec2(w, 18.0), |ui| {
            ui.set_width(w);
            let text = egui::RichText::new(value).font(regular(12.5)).color(if dim { t.text_disabled } else { t.text });
            ui.add(egui::Label::new(text).wrap());
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            let (r, resp) = ui.allocate_exact_size(vec2(22.0, 20.0), egui::Sense::click());
            let enabled = !disabled;
            if enabled && resp.hovered() {
                ui.painter().rect_filled(r, 3.0, t.hover);
            }
            let c = if enabled { t.icon } else { t.text_disabled };
            crate::icons::paint(
                ui.painter(),
                egui::Rect::from_center_size(r.center(), vec2(16.0, 16.0)),
                "clear",
                c,
                if enabled { t.accent } else { c },
            );
            let resp = resp.on_hover_text(tl!(tip));
            clicked = enabled && resp.clicked();
        });
    });
    ui.add_space(4.0);
    clicked
}

/// Readable descriptions of the inspector's `direct` entries (`[{"prop", "value"}]`).
fn direct_list(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().take(64).map(|d| describe(d["prop"].as_str().unwrap_or(""), &d["value"])).collect()).unwrap_or_default()
}

/// Each `{"prop", "value"}` of a list (the Style Inspector's, or a formatting change's) as text.
pub(crate) fn describe_props(list: &[Value]) -> Vec<String> {
    list.iter().take(64).map(|d| describe(d["prop"].as_str().unwrap_or(""), &d["value"])).collect()
}

/// "Bold", "Not Italic", "Font: Arial", "Size: 14 pt"…
fn describe(prop: &str, v: &Value) -> String {
    let label = match prop {
        "font" => "Font",
        "size" => "Size",
        "bold" => "Bold",
        "italic" => "Italic",
        "underline" => "Underline",
        "underlineColor" => "Underline color",
        "strike" => "Strikethrough",
        "doubleStrike" => "Double strikethrough",
        "color" => "Font color",
        "highlight" => "Highlight",
        "shading" => "Shading",
        "vertAlign" => "Position",
        "caps" => "All caps",
        "smallCaps" => "Small caps",
        "hidden" => "Hidden",
        "spacing" => "Character spacing",
        "scale" => "Scale",
        "position" => "Raised/lowered",
        "outline" => "Outline",
        "shadow" => "Shadow",
        "emboss" => "Emboss",
        "engrave" => "Engrave",
        "align" => "Alignment",
        "indentLeft" => "Left indent",
        "indentRight" => "Right indent",
        "indentFirst" => "First line",
        "spaceBefore" => "Space before",
        "spaceAfter" => "Space after",
        "lineSpacing" => "Line spacing",
        "contextualSpacing" => "Don't add space between paragraphs of the same style",
        "mirrorIndents" => "Mirror indents",
        "keepNext" => "Keep with next",
        "keepLines" => "Keep lines together",
        "pageBreakBefore" => "Page break before",
        "widowControl" => "Widow/Orphan control",
        "outlineLevel" => "Outline level",
        "tabs" => "Tabs",
        "borders" => "Borders",
        "suppressHyphens" => "Don't hyphenate",
        "suppressLineNumbers" => "Suppress line numbers",
        "bidi" => "Right-to-left",
        "dropCap" => "Drop cap",
        "style" => "Style",
        "numbering" => "Numbering",
        "lang" => "Language",
        other => other,
    };
    let label = tl!(label);
    let pt = |x: f64| crate::i18n::fmt(tl!("{n} pt"), &[("n", &trim_num(x))]);
    let hex = |c: &Value| -> Option<String> {
        let a = c.as_array()?;
        let ch = |i: usize| a.get(i).and_then(Value::as_u64).unwrap_or(0).min(255);
        Some(format!("#{:02X}{:02X}{:02X}", ch(0), ch(1), ch(2)))
    };
    let value = match (prop, v) {
        (_, Value::Bool(true)) => return label.to_string(),
        (_, Value::Bool(false)) => return crate::i18n::fmt(tl!("Not {name}"), &[("name", label)]),
        ("scale", Value::Number(n)) => format!("{}%", trim_num(n.as_f64().unwrap_or(100.0))),
        ("outlineLevel", Value::Number(n)) => match n.as_u64().unwrap_or(9) {
            l @ 0..=8 => crate::i18n::fmt(tl!("Level {n}"), &[("n", &(l + 1).to_string())]),
            _ => tl!("Body Text").to_string(),
        },
        ("dropCap", Value::Number(n)) => crate::i18n::fmt(tl!("{n} lines"), &[("n", &n.to_string())]),
        (_, Value::Number(n)) => pt(n.as_f64().unwrap_or(0.0)),
        ("align", Value::String(s)) => tl!(match s.as_str() {
            "center" => "Centered",
            "right" => "Right",
            "justify" => "Justified",
            "distribute" => "Distributed",
            "thaiDistribute" => "Thai Distribution",
            _ => "Left",
        })
        .to_string(),
        ("color", Value::String(_)) => tl!("Automatic").to_string(),
        ("color", Value::Object(o)) => o.get("Rgb").and_then(hex).unwrap_or_default(),
        (_, Value::Array(_)) if prop != "tabs" => hex(v).unwrap_or_default(),
        ("lineSpacing", Value::Object(o)) => {
            let x = o.get("value").and_then(Value::as_f64).unwrap_or(1.0);
            match o.get("rule").and_then(Value::as_str) {
                Some("atLeast") => crate::i18n::fmt(tl!("At least {n}"), &[("n", &pt(x))]),
                Some("exactly") => crate::i18n::fmt(tl!("Exactly {n}"), &[("n", &pt(x))]),
                _ => crate::i18n::fmt(tl!("{n} lines"), &[("n", &trim_num(x))]),
            }
        }
        (_, Value::String(s)) => tl!(&camel_words(s)).to_string(),
        _ => return label.to_string(),
    };
    format!("{label}: {value}")
}

/// `1.50` → `1.5`, `12.0` → `12`.
fn trim_num(x: f64) -> String {
    let s = format!("{:.2}", if x.is_finite() { x } else { 0.0 });
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// `2026-10-12T04:44:00Z` → `2026-10-12 04:44` (date and time, no seconds) for comment cards.
fn comment_stamp(iso: &str) -> String {
    iso.chars().take(16).map(|c| if c == 'T' { ' ' } else { c }).collect()
}

/// `dotDash` → `Dot dash` (enum values from the document model).
fn camel_words(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 4);
    for (i, c) in s.chars().take(64).enumerate() {
        if i == 0 {
            out.extend(c.to_uppercase());
        } else if c.is_uppercase() {
            out.push(' ');
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::comment_stamp;

    #[test]
    fn style_controls_wrap_and_hierarchy_and_inspector_toggle() {
        use egui::accesskit::Role;
        use egui_kittest::kittest::Queryable;
        let mut app = crate::WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::new()), Default::default());
        app.session.view.styles_pane = true;
        let hierarchy = std::rc::Rc::new(std::cell::Cell::new(false));
        let observed = hierarchy.clone();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1440.0, 900.0)).build_ui_state(
            move |ui, app: &mut crate::WordApp| {
                app.logic(ui.ctx());
                app.ui(ui);
                observed.set(ui.ctx().data(|d| d.get_temp::<bool>(egui::Id::new("styles_hierarchical"))).unwrap_or(false));
            },
            app,
        );
        h.run_steps(4);
        for label in ["New Style…", "Update to Match", "Clear", "Manage Styles…", "Style Inspector", "Hierarchical"] {
            assert!(h.get_by_label(label).rect().max.x <= 1440.0, "{label} escapes the pane");
        }
        // One even row of five (owner, 2026-11-22).
        let row: Vec<egui::Rect> =
            ["New Style…", "Update to Match", "Clear", "Manage Styles…", "Style Inspector"].iter().map(|l| h.get_by_label(l).rect()).collect();
        for r in &row {
            assert!((r.width() - row[0].width()).abs() < 0.5 && (r.top() - row[0].top()).abs() < 0.5, "the actions are one even row");
        }
        h.get_by_role_and_label(Role::CheckBox, "Hierarchical").click();
        h.run_steps(3);
        assert!(hierarchy.get());
        h.get_by_role_and_label(Role::CheckBox, "Hierarchical").click();
        h.run_steps(3);
        assert!(!hierarchy.get());
        h.get_by_role_and_label(Role::CheckBox, "Style Inspector").click();
        h.run_steps(3);
        assert!(h.state().session.view.style_inspector);
    }

    #[test]
    fn browser_mac_control_click_on_a_style_opens_modify() {
        use egui_kittest::kittest::Queryable;
        let mut app = crate::WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::new()), Default::default());
        app.session.view.styles_pane = true;
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1440.0, 900.0)).build_ui_state(
            |ui, app: &mut crate::WordApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
        h.run_steps(4);
        let at = h.query_all_by_label("Heading 1").map(|n| n.rect().center()).max_by(|a, b| a.x.total_cmp(&b.x)).unwrap();
        h.event(egui::Event::PointerMoved(at));
        h.step();
        for pressed in [true, false] {
            let mut raw = egui::RawInput {
                events: vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::CTRL }],
                ..Default::default()
            };
            h.state_mut().raw_input_hook_for_os(&mut raw, egui::os::OperatingSystem::Mac);
            for event in raw.events {
                h.event(event);
            }
            h.step();
        }
        h.run_steps(2);
        h.get_by_label("Update to Match Selection");
        h.get_by_label("Modify…").click();
        h.run_steps(2);
        assert!(matches!(h.state().dialog, Some(crate::dialogs::Dialog::ModifyStyle { .. })));
    }

    #[test]
    fn comment_stamp_keeps_date_and_time() {
        assert_eq!(comment_stamp("2026-10-12T04:44:31Z"), "2026-10-12 04:44");
        assert_eq!(comment_stamp("2026-10-12"), "2026-10-12");
        assert_eq!(comment_stamp(""), "");
    }
}

#[cfg(test)]
mod navigation_tests {
    use super::*;

    #[test]
    fn objects_navigation_jumps_to_table_and_bookmark() {
        use egui_kittest::kittest::Queryable;
        let mut app =
            crate::WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::from_text("Introduction")), crate::Services::default());
        app.run("insert.bookmark", json!({"name": "Start"})).unwrap();
        app.run("insert.table", json!({"rows": 1, "cols": 1})).unwrap();
        app.run("view.navigationPane", json!({"value": true})).unwrap();
        app.ui.nav_tab = "objects".into();
        let mut h = egui_kittest::Harness::builder().with_size(vec2(1200.0, 800.0)).build_ui_state(
            |ui, app: &mut crate::WordApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            app,
        );
        h.run_steps(4);
        h.get_by_label("Table 1").click();
        h.run_steps(3);
        assert!(h.state().session.sel.focus.path.cell().is_some());
        h.get_by_label("Start").click();
        h.run_steps(3);
        assert_eq!(h.state().session.sel.focus.path.depth(), 0);
    }

    #[test]
    fn long_headings_truncate_without_stretching_navigation() {
        let text = "An extremely long heading with words that must stay inside the navigation pane ".repeat(20);
        for (width, level) in [(260.0, 0), (180.0, 5)] {
            let ctx = egui::Context::default();
            crate::theme::install_fonts(&ctx);
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(900.0, 600.0));
            let mut panel_rect = egui::Rect::NOTHING;
            let mut heading_rect = egui::Rect::NOTHING;
            let output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
                let result = egui::Panel::left("navigation_test")
                    .default_size(width)
                    .resizable(true)
                    .show(ui, |ui| egui::ScrollArea::vertical().show(ui, |ui| nav_heading(ui, level, &text, true)).inner);
                panel_rect = result.response.rect;
                heading_rect = result.inner.rect;
            });

            assert!(panel_rect.width() < width + 20.0, "long heading expanded the {width}px pane to {panel_rect:?}");
            assert!(heading_rect.max.x <= panel_rect.max.x, "heading escaped pane: {heading_rect:?} / {panel_rect:?}");
            assert!(
                output.shapes.iter().any(|s| match &s.shape {
                    egui::Shape::Text(t) => {
                        t.galley.elided && t.galley.rows.last().is_some_and(|r| r.row.glyphs.last().is_some_and(|g| g.chr == '…'))
                    }
                    _ => false,
                }),
                "long heading must render a trailing ellipsis at {width}px"
            );
            output.drop_without_applying_deltas();
        }
    }

    /// Numbered headings show their number in Navigation › Headings, as on the page.
    #[test]
    fn numbered_headings_show_their_number() {
        use egui_kittest::kittest::Queryable;
        let mut a =
            crate::WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::from_text("Intro\nBody")), crate::Services::default());
        a.run("select.text", json!({"text": "Intro"})).unwrap();
        a.run("list.define", json!({"levels": [{"format": "decimal", "text": "%1.", "style": "Heading1"}]})).unwrap();
        a.run("view.navigationPane", json!({"value": true})).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(vec2(1200.0, 800.0)).build_ui_state(
            |ui, app: &mut crate::WordApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            a,
        );
        h.run_steps(4);
        // Navigation opens on the page thumbnails (owner, 2026-11-23); its Headings tab lists them.
        h.get_by_label("Headings").click();
        h.run_steps(4);
        assert!(h.query_by_label("1. Intro").is_some(), "the heading is listed with its number");
    }

    /// Word lists headings flush left, each level indented under its parent (#1199).
    #[test]
    fn headings_align_left_and_indent_by_level() {
        let text_left = |level: u8| {
            let ctx = egui::Context::default();
            crate::theme::install_fonts(&ctx);
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(900.0, 600.0));
            let mut panel_left = 0.0;
            let output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
                let result = egui::Panel::left("navigation_test").default_size(260.0).show(ui, |ui| nav_heading(ui, level, "Kilns", false));
                panel_left = result.response.rect.min.x;
            });
            let x = output
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == "Kilns" => Some(t.pos.x + t.galley.rect.min.x),
                    _ => None,
                })
                .unwrap();
            output.drop_without_applying_deltas();
            x - panel_left
        };
        let (top, second) = (text_left(0), text_left(1));
        assert!(top < 30.0, "a top-level heading starts at the pane's left edge, not centred: {top}px in");
        assert!((second - top - 14.0).abs() < 0.5, "a level-2 heading is indented 14px under its parent: {top} / {second}");
    }

    /// Thai headings drew as `?`: the interface fonts had no Thai. With a Thai font installed, the
    /// interface families now have glyphs for it.
    #[test]
    fn thai_heading_text_has_glyphs() {
        if wordcraft_fonts::FontDb::global().fallback_for('ก', u32::MAX).is_none() {
            return; // No Thai font on this machine: nothing to fall back to.
        }
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        ctx.run_ui(egui::RawInput::default(), |_| {}).drop_without_applying_deltas();
        for font in [regular(12.5), semibold(12.5), crate::theme::medium(12.5)] {
            assert!(ctx.fonts_mut(|f| f.has_glyphs(&font, "ชื่อเต็มของกรุงเทพมหานคร")), "{font:?} draws Thai");
        }
    }

    /// With mirror margins the thumbnails face each other as printed pages do: page 1 alone on the
    /// right, then 2 beside 3 and 4 beside 5; without them, one column.
    #[test]
    fn mirror_margins_show_the_thumbnails_in_spreads() {
        assert_eq!(spread_rows(0), Vec::<[Option<usize>; 2]>::new());
        assert_eq!(spread_rows(4), vec![[None, Some(0)], [Some(1), Some(2)], [Some(3), None]]);
        let mut a = WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::new()), Default::default());
        for k in 1..=5 {
            if k > 1 {
                a.run("insert.pageBreak", json!({})).unwrap();
            }
            a.run("text.insert", json!({"text": format!("Page {k}")})).unwrap();
        }
        a.run("layout.margins", json!({"preset": "mirrored"})).unwrap();
        a.run("ui.navTab", json!({"tab": "pages"})).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(vec2(1200.0, 900.0)).build_ui_state(
            |ui, app: &mut WordApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            a,
        );
        h.run_steps(8);
        let at = |h: &egui_kittest::Harness<'_, WordApp>, n: u32| {
            egui_kittest::kittest::Queryable::get_by_role_and_label(h, egui::accesskit::Role::Button, &format!("Page {n}")).rect()
        };
        let (p1, p2, p3, p4, p5) = (at(&h, 1), at(&h, 2), at(&h, 3), at(&h, 4), at(&h, 5));
        assert!((p2.min.y - p3.min.y).abs() < 1.0 && (p4.min.y - p5.min.y).abs() < 1.0, "2 faces 3 and 4 faces 5");
        assert!(p2.max.x < p3.min.x && p1.min.x > p2.max.x, "even pages on the left, odd on the right");
        assert!((p1.min.x - p3.min.x).abs() < 1.0 && p1.max.y < p2.min.y, "page 1 alone, on the right");
        h.state_mut().run("layout.margins", json!({"preset": "normal"})).unwrap();
        h.run_steps(4);
        let (p2, p3) = (at(&h, 2), at(&h, 3));
        assert!((p2.min.x - p3.min.x).abs() < 1.0 && p2.max.y < p3.min.y, "one column again");
    }

    /// The Pages tab's Facing pages button shows any document (no mirror margins here) as a bound
    /// report's spreads, remembered: the front page (numbered `i`) alone on the right, then 1 beside
    /// 2 and the landscape page 3 beside 4, within its column. Each page is named by the number it
    /// shows; clicking one still goes to it, and Single pages goes back to one column.
    #[test]
    fn facing_pages_button_shows_spreads() {
        let mut a = WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::new()), Default::default());
        a.run("text.insert", json!({"text": "Cover"})).unwrap();
        a.session.doc.section_mut(0).page_num_format = wordcraft_doc::section::NumFormat::LowerRoman;
        a.run("layout.break", json!({"kind": "nextPage"})).unwrap();
        a.run("text.insert", json!({"text": "Chapter 1"})).unwrap();
        let at = a.session.sel.focus.path.last();
        a.session.doc.section_mut(at).page_num_start = Some(1);
        a.session.doc.section_mut(at).page_num_format = wordcraft_doc::section::NumFormat::Decimal;
        a.run("insert.pageBreak", json!({})).unwrap();
        a.run("text.insert", json!({"text": "Two"})).unwrap();
        a.run("layout.break", json!({"kind": "nextPage"})).unwrap();
        a.run("layout.orientation", json!({"value": "landscape"})).unwrap();
        a.run("text.insert", json!({"text": "Wide table"})).unwrap();
        a.run("layout.break", json!({"kind": "nextPage"})).unwrap();
        a.run("layout.orientation", json!({"value": "portrait"})).unwrap();
        a.run("text.insert", json!({"text": "Four"})).unwrap();
        a.run("ui.navTab", json!({"tab": "pages"})).unwrap();
        assert!(!a.session.doc.settings.mirror_margins);
        let mut h = egui_kittest::Harness::builder().with_size(vec2(1440.0, 900.0)).build_ui_state(
            |ui, app: &mut WordApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            a,
        );
        h.run_steps(8);
        let at = |h: &egui_kittest::Harness<'_, WordApp>, n: &str| {
            egui_kittest::kittest::Queryable::get_by_role_and_label(h, egui::accesskit::Role::Button, &format!("Page {n}")).rect()
        };
        let (i, p1) = (at(&h, "i"), at(&h, "1"));
        assert!((i.min.x - p1.min.x).abs() < 1.0 && i.max.y < p1.min.y, "one column by default");
        egui_kittest::kittest::Queryable::get_by_label(&h, "Facing pages").click();
        h.run_steps(8);
        assert!(two_columns(h.state(), &h.ctx), "the choice is remembered");
        let (i, p1, p2, p3, p4) = (at(&h, "i"), at(&h, "1"), at(&h, "2"), at(&h, "3"), at(&h, "4"));
        assert!((p1.min.y - p2.min.y).abs() < 1.0 && p1.max.x < p2.min.x, "1 on the left faces 2 on the right");
        assert!((i.min.x - p2.min.x).abs() < 1.0 && i.max.y < p1.min.y, "the front page alone, on the right");
        assert!((p3.min.y - p4.min.y).abs() < 1.0 && p3.max.x < p4.min.x, "the landscape page faces 4");
        assert!(p3.width() <= p1.width() + 0.5 && p3.height() < p3.width(), "the landscape page fits its column");
        egui_kittest::kittest::Queryable::get_by_role_and_label(&h, egui::accesskit::Role::Button, "Page 3").click();
        h.run_steps(3);
        assert_eq!(h.state().session.page_hint, 3, "clicking a spread's page goes to it");
        egui_kittest::kittest::Queryable::get_by_label(&h, "Single pages").click();
        h.run_steps(4);
        let (p1, p2) = (at(&h, "1"), at(&h, "2"));
        assert!((p1.min.x - p2.min.x).abs() < 1.0 && p1.max.y < p2.min.y, "one column again");
    }

    /// Navigation › Pages shows a thumbnail of every page, labelled with its number, and clicking
    /// one goes to that page.
    #[test]
    fn pages_tab_shows_a_thumbnail_per_page() {
        let mut a = WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::new()), Default::default());
        a.run("text.insert", json!({"text": "First"})).unwrap();
        a.run("insert.pageBreak", json!({})).unwrap();
        a.run("text.insert", json!({"text": "Second"})).unwrap();
        a.run("ui.navTab", json!({"tab": "pages"})).unwrap();
        assert!(a.run("ui.navTab", json!({"tab": "thumbnails"})).is_err(), "an unknown tab is refused");
        let mut h = egui_kittest::Harness::builder().with_size(vec2(1200.0, 900.0)).build_ui_state(
            |ui, app: &mut WordApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            a,
        );
        for _ in 0..8 {
            h.step();
        }
        let cache: ThumbCache = h.ctx.data_mut(|d| d.get_temp(egui::Id::new("nav_page_thumbs"))).unwrap_or_default();
        assert_eq!(cache.len(), 2, "both pages have a thumbnail");
        egui_kittest::kittest::Queryable::get_by_role_and_label(&h, egui::accesskit::Role::Button, "Page 2").click();
        for _ in 0..3 {
            h.step();
        }
        assert_eq!(h.state().session.page_hint, 1, "clicking the second thumbnail goes to page 2");
    }
}
