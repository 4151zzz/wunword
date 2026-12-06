//! File › Print (#641): the print settings and a preview of the pages.
//!
//! Page range and parity shape the PDF. Native printer settings and copy collation go to
//! the shared spooler; browser printing and saved print PDFs retain copies in the PDF.

use crate::widgets::SteadyUi;
use std::sync::Arc;

use egui::{Align2, Rect, ScrollArea, Sense, Stroke, TextureHandle, Ui, pos2, vec2};
use serde_json::{Value, json};
use wordcraft_layout::DocLayout;

use crate::theme::{Tokens, medium, regular, semibold};
use crate::{WordApp, icons};

/// The Print page's settings. Not saved with the document or the UI state.
#[derive(Clone, Debug, PartialEq)]
pub struct PrintSettings {
    /// `all`, `current`, `selection` or `custom`.
    pub range: String,
    /// The custom range text, like `1-3, 5`.
    pub pages: String,
    /// `all`, `odd` or `even`.
    pub parity: String,
    pub copies: u32,
    pub collate: bool,
    /// The page shown in the preview (0-based).
    pub preview: usize,
    /// `auto`, `portrait` or `landscape`.
    pub orientation: String,
    /// The preview's zoom (1.0 is the page's real size), or `None` to fit the whole page.
    pub zoom: Option<f32>,
    /// Dedicated preview state, kept separate from document settings.
    pub preview_zoom: Option<f32>,
    pub preview_effective_zoom: f32,
    pub preview_fit_width: bool,
    pub preview_columns: usize,
    pub preview_rows: usize,
    pub preview_arrangement: PreviewArrangement,
    pub preview_return_to_print: bool,
    /// Scroll through every page continuously (rows of pages, one after another), not one
    /// screenful of pages at a time.
    pub preview_continuous: bool,
    /// A page to scroll to on the next frame (continuous view).
    pub preview_scroll_to: Option<usize>,
    /// What the continuous view's scroll position was last matched to: zoom, arrangement and
    /// columns. When it changes the view keeps the current page in place.
    pub preview_key: Option<(u32, PreviewArrangement, usize)>,
    /// The File page showing before the preview opened; closing the preview restores it, so the
    /// File tab doesn't reopen the preview. Empty when none.
    pub preview_prev_page: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PreviewArrangement {
    #[default]
    Grid,
    Facing,
    FacingWithCover,
}

impl Default for PrintSettings {
    fn default() -> Self {
        PrintSettings {
            range: "all".into(),
            pages: String::new(),
            parity: "all".into(),
            copies: 1,
            collate: true,
            preview: 0,
            zoom: None,
            preview_zoom: None,
            preview_effective_zoom: 1.0,
            preview_fit_width: false,
            preview_columns: 1,
            preview_rows: 1,
            preview_arrangement: PreviewArrangement::Grid,
            preview_return_to_print: false,
            preview_continuous: true,
            preview_scroll_to: None,
            preview_key: None,
            preview_prev_page: String::new(),
            orientation: "auto".into(),
        }
    }
}

impl PrintSettings {
    /// The params of `ui.print` and `file.printPdf` for these settings.
    pub fn params(&self) -> Value {
        let mut v = json!({
            "range": self.range,
            "parity": self.parity,
            "copies": self.copies,
            "collate": self.collate,
            "orientation": self.orientation,
        });
        if self.range == "custom" {
            v["pages"] = json!(self.pages);
        }
        v
    }
}

const RANGES: [(&str, &str); 4] = [("all", "All pages"), ("current", "Current page"), ("selection", "Selected pages"), ("custom", "Custom range")];
const PARITIES: [(&str, &str); 3] = [("all", "All pages in the range"), ("odd", "Odd pages only"), ("even", "Even pages only")];
const ORIENTATIONS: [(&str, &str); 3] = [("auto", "Auto orientation"), ("portrait", "Portrait"), ("landscape", "Landscape")];

/// A choice list over `(id, label)` pairs; true when the choice changed.
fn choice(ui: &mut Ui, salt: &str, current: &mut String, items: &[(&str, &str)], width: f32) -> bool {
    let shown = items.iter().find(|(id, _)| *id == current.as_str()).map_or("", |(_, l)| *l);
    let mut changed = false;
    egui::ComboBox::from_id_salt(salt).width(width).selected_text(tl!(shown)).show_ui(ui, |ui| {
        for (id, label) in items {
            if ui.steady_label(current == id, tl!(label)).clicked() && current != id {
                *current = (*id).to_string();
                changed = true;
            }
        }
    });
    changed
}

/// The output layout, kept while the document is unchanged (laying out every frame would be slow).
fn layout_of(app: &WordApp, ctx: &egui::Context) -> Arc<DocLayout> {
    let id = egui::Id::new("print_page_layout");
    let rev = app.session.rev();
    if let Some((r, l)) = ctx.data(|d| d.get_temp::<(u64, Arc<DocLayout>)>(id))
        && r == rev
    {
        return l;
    }
    let l = app.session.export_layout();
    ctx.data_mut(|d| d.insert_temp(id, (rev, l.clone())));
    l
}

/// The texture of one page, re-rendered only when the document, page or size changes.
fn page_texture(app: &WordApp, ctx: &egui::Context, lay: &DocLayout, page: usize, width: f32, cache: &str) -> Option<TextureHandle> {
    // Bound the cache even for documents with many pages; the preview and the thumbnails keep their own.
    let id = egui::Id::new((cache, page % 16));
    let key = (app.session.rev(), page, width as u32, (ctx.pixels_per_point() * 100.0) as u32);
    if let Some((k, t)) = ctx.data(|d| d.get_temp::<((u64, usize, u32, u32), TextureHandle)>(id))
        && k == key
    {
        return Some(t);
    }
    let pg = lay.pages.get(page)?;
    // Zoomed in, the texture stays within what the GPU takes and is stretched beyond that.
    let max_side = ctx.input(|i| i.max_texture_side) as f32 / pg.w.max(pg.h).max(1.0);
    let scale = (width / pg.w.max(1.0) * ctx.pixels_per_point()).clamp(0.05, 4.0).min(max_side);
    let img = wordcraft_render::render_page(&app.session.doc, pg, scale, &Default::default());
    let color = egui::ColorImage::from_rgba_unmultiplied([img.width as usize, img.height as usize], &img.to_straight());
    let tex = ctx.load_texture("print_page_preview", color, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, (key, tex.clone())));
    Some(tex)
}

/// The settings panel's width on the right of the Print page.
const PANEL_W: f32 = 320.0;
/// The page thumbnails' column on the left of the preview.
const THUMBS_W: f32 = 96.0;
/// The gap between the thumbnails, the preview and the settings panel.
const GAP: f32 = 20.0;
/// The height of the panel's footer, which points to File › Export for other file types.
const FOOTER_H: f32 = 52.0;

/// The Print page (#641, redesigned): page thumbnails on the left, the preview in the middle and
/// the settings in a panel on the right, with Print and PDF at its top. Print is for paper (and a
/// PDF of the same pages); other file types are on File › Export, linked from the panel's foot.
pub fn show(app: &mut WordApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let lay = layout_of(app, &ctx);
    let total = lay.pages.len();
    app.ui.print.preview = app.ui.print.preview.min(total.saturating_sub(1));

    let full = ui.available_rect_before_wrap();
    // A narrow window drops the thumbnails before the preview gets too small.
    let panel_w = PANEL_W.min(full.width() * 0.6).max(220.0);
    let thumbs = full.width() >= panel_w + THUMBS_W + 2.0 * GAP + 320.0;
    let panel = Rect::from_min_max(pos2(full.max.x - panel_w, full.min.y), full.max);
    let mut left = full.min.x;
    if thumbs {
        let r = Rect::from_min_max(pos2(left, full.min.y), pos2(left + THUMBS_W, full.max.y));
        ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| thumbnails(app, ui, &lay, total));
        left += THUMBS_W + GAP;
    }
    let pv = Rect::from_min_max(pos2(left, full.min.y), pos2((panel.min.x - GAP).max(left + 60.0), full.max.y));
    ui.scope_builder(egui::UiBuilder::new().max_rect(pv), |ui| ui.vertical(|ui| preview(app, ui, &lay, total)));
    settings_panel(app, ui, panel, &lay, total);
    ui.allocate_rect(full, Sense::hover());
}

/// Every page as a small picture; a click shows it in the preview.
fn thumbnails(app: &mut WordApp, ui: &mut Ui, lay: &DocLayout, total: usize) {
    let t = Tokens::get(ui.ctx());
    let ctx = ui.ctx().clone();
    let w = THUMBS_W - 24.0;
    let row_h = lay.pages.first().map_or(w * 1.3, |p| w * p.h.max(1.0) / p.w.max(1.0)) + 26.0;
    egui::ScrollArea::vertical().id_salt("print_thumbs").auto_shrink(false).show_rows(ui, row_h, total, |ui, rows| {
        for i in rows {
            let (pw, ph) = lay.pages.get(i).map_or((612.0, 792.0), |p| (p.w.max(1.0), p.h.max(1.0)));
            let h = (w * ph / pw).min(row_h - 26.0);
            let (cell, resp) = ui.allocate_exact_size(vec2(THUMBS_W - 8.0, row_h), Sense::click());
            let label = crate::i18n::fmt(tl!("Page {page} of {pages}"), &[("page", &(i + 1).to_string()), ("pages", &total.to_string())]);
            resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, i == app.ui.print.preview, &label));
            let r = Rect::from_min_size(pos2(cell.center().x - w / 2.0, cell.min.y + 6.0), vec2(w, h));
            ui.painter().rect_filled(r.translate(vec2(1.0, 2.0)), 0.0, t.page_shadow);
            ui.painter().rect(r, 0.0, egui::Color32::WHITE, Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
            if let Some(tex) = page_texture(app, &ctx, lay, i, w, "print_thumb") {
                ui.painter().image(tex.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), egui::Color32::WHITE);
            }
            if i == app.ui.print.preview {
                ui.painter().rect_stroke(r.expand(3.0), 2.0, Stroke::new(2.0, t.accent), egui::StrokeKind::Outside);
            } else if resp.hovered() {
                ui.painter().rect_stroke(r.expand(3.0), 2.0, Stroke::new(1.0, t.border_strong), egui::StrokeKind::Outside);
            }
            ui.painter().text(pos2(cell.center().x, r.max.y + 12.0), Align2::CENTER_CENTER, (i + 1).to_string(), regular(12.0), t.text_dim);
            if resp.clicked() {
                app.ui.print.preview = i;
            }
        }
    });
}

/// The width of a settings row's choice list.
const CHOICE_W: f32 = 168.0;

/// One settings row: the label on the left, the control on the right.
fn row(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.set_min_height(30.0);
        ui.label(egui::RichText::new(tl!(label)).font(regular(13.5)));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), add);
    });
    ui.add_space(2.0);
}

/// An on/off switch, read by screen readers as a checkbox named `label`; true when it flipped.
fn switch(ui: &mut Ui, on: &mut bool, label: &str) -> egui::Response {
    let t = Tokens::get(ui.ctx());
    let (r, mut resp) = ui.allocate_exact_size(vec2(34.0, 19.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let value = *on;
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, value, label));
    let k = ui.ctx().animate_bool_responsive(resp.id, value);
    let track = if value { t.accent } else { t.border_strong };
    ui.painter().rect_filled(r, r.height() / 2.0, track);
    let x = egui::lerp(r.min.x + r.height() / 2.0..=r.max.x - r.height() / 2.0, k);
    ui.painter().circle_filled(pos2(x, r.center().y), r.height() / 2.0 - 2.5, egui::Color32::WHITE);
    resp
}

/// The settings panel on the right of the Print page.
fn settings_panel(app: &mut WordApp, ui: &mut Ui, panel: Rect, lay: &DocLayout, total: usize) {
    let t = Tokens::get(ui.ctx());
    let current = app.session.current_pages(lay);
    ui.painter().rect(panel, 8.0, t.panel, Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
    let inner = panel.shrink2(vec2(18.0, 16.0));
    let footer = Rect::from_min_max(pos2(inner.min.x, inner.max.y - FOOTER_H + 16.0), inner.max);
    let body = Rect::from_min_max(inner.min, pos2(inner.max.x, footer.min.y - 12.0));
    let w = inner.width();
    let native = app.services.print_native.is_some();
    let hook = native || app.services.print.is_some();

    ui.scope_builder(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
        ui.label(egui::RichText::new(tl!("Print")).font(semibold(22.0)));
        ui.add_space(8.0);
        // The main actions: Print (when the host can print) and a PDF of the same pages.
        ui.horizontal(|ui| {
            let pdf_w = if hook { 92.0 } else { w };
            if hook {
                let size = vec2(w - pdf_w - ui.spacing().item_spacing.x, 38.0);
                if action_button(ui, size, true, Icon::App("print"), tl!("Print"), !native || app.printing.ready()).clicked() {
                    let params = app.ui.print.params();
                    let _ = app.run("ui.print", params);
                }
            }
            let label = if hook { tl!("PDF…") } else { tl!("Save these pages as PDF…") };
            if action_button(ui, vec2(pdf_w, 38.0), !hook, Icon::File("pdf"), label, true).on_hover_text(tl!("Save these pages as PDF…")).clicked() {
                app.print_pdf_dialog();
            }
        });
        ui.add_space(4.0);
        match wordcraft_engine::print::plan(&app.ui.print.params(), total, current) {
            Ok(plan) => {
                let msg = crate::i18n::fmt(
                    tl!("{count} of {total} pages will print"),
                    &[("count", &plan.chosen.to_string()), ("total", &total.to_string())],
                );
                ui.label(egui::RichText::new(msg).font(regular(12.5)).color(t.text_dim));
            }
            Err(e) => {
                ui.label(egui::RichText::new(e.to_string()).font(regular(12.5)).color(t.red));
            }
        }
        if hook && !native {
            ui.label(egui::RichText::new(tl!("The printer and two-sided printing are chosen in the system print dialog.")).font(regular(12.5)).color(t.text_dim));
        } else if !hook {
            ui.label(egui::RichText::new(tl!("Print the PDF from any viewer.")).font(regular(12.5)).color(t.text_dim));
        }
        if ui.link(tl!("Open Print Preview")).clicked() {
            let _ = app.run("ui.printPreview", json!({"value": true, "returnToPrint": true}));
        }
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(4.0);

        // The settings scroll on their own when the window is short.
        ScrollArea::vertical().id_salt("print_settings").auto_shrink([false, true]).show(ui, |ui| {
            ui.set_width(w);
            ui.spacing_mut().item_spacing.y = 6.0;
            if native {
                if let Some(discover) = &app.services.printers {
                    crate::printing::show(&mut app.printing, ui, discover, |label| crate::i18n::t(label).to_owned());
                }
                app.ui.print.copies = app.printing.settings.copies;
                if app.ui.print.copies > 1 {
                    ui.add_enabled(!app.printing.busy(), egui::Checkbox::new(&mut app.ui.print.collate, tl!("Collate copies")));
                }
                ui.add_space(4.0);
            } else {
                row(ui, "Copies", |ui| {
                    let mut n = app.ui.print.copies;
                    ui.add(crate::numfield::NumField::new(&mut n).range(1..=wordcraft_engine::print::MAX_COPIES).speed(0.2));
                    app.ui.print.copies = n.clamp(1, wordcraft_engine::print::MAX_COPIES);
                });
                if app.ui.print.copies > 1 {
                    row(ui, "Collate copies", |ui| {
                        switch(ui, &mut app.ui.print.collate, tl!("Collate copies"));
                    });
                }
            }
            row(ui, "Pages", |ui| {
                if choice(ui, "print_range", &mut app.ui.print.range, &RANGES, CHOICE_W) {
                    // Show the first page that will print.
                    app.ui.print.preview = if app.ui.print.range == "all" { 0 } else { current.0.min(total.saturating_sub(1)) };
                }
            });
            if app.ui.print.range == "custom" {
                ui.add(
                    egui::TextEdit::singleline(&mut app.ui.print.pages)
                        .hint_text(tl!("Pages like 1-3, 5"))
                        .desired_width(w)
                        .char_limit(wordcraft_engine::print::MAX_SPEC_CHARS),
                );
            }
            row(ui, "Odd and even", |ui| {
                choice(ui, "print_parity", &mut app.ui.print.parity, &PARITIES, CHOICE_W);
            });
            row(ui, "Orientation", |ui| {
                choice(ui, "print_orientation", &mut app.ui.print.orientation, &ORIENTATIONS, CHOICE_W);
            });
            // Print Markup (a print setting, as in Word): the comments beside each page.
            row(ui, "Print Markup", |ui| {
                let mut markup = app.session.prefs.print_markup;
                if switch(ui, &mut markup, tl!("Print Markup"))
                    .on_hover_text(tl!(
                        "Comments beside each page and tracked changes in PDFs, prints and images; a comment list at the end of web pages, Markdown and text."
                    ))
                    .changed()
                {
                    let _ = app.run("file.printMarkup", json!({"value": markup}));
                }
            });
        });
    });

    // The footer: other file types are on File › Export (EXPORT.1).
    ui.painter().hline(panel.x_range().shrink(1.0), footer.min.y - 8.0, Stroke::new(1.0, t.border));
    ui.scope_builder(egui::UiBuilder::new().max_rect(footer).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(tl!("Need another file type?")).font(regular(12.5)).color(t.text_dim));
            if ui.link(tl!("Go to Export")).clicked() {
                app.ui.backstage_page = "export".into();
            }
        });
    });
}

/// One "save a copy" format.
pub(crate) struct Format {
    /// The accessible label of the format's row on the Export page, like `Word document (*.docx)`.
    pub label: &'static str,
    /// The name on the format's row on the Export page, like `Word document`.
    pub name: &'static str,
    /// The file name suffix shown beside the name.
    pub suffix: &'static str,
    /// The format id passed to `export_dialog`.
    pub ext: &'static str,
    /// The short tag on the icon and its colour.
    pub tag: &'static str,
    pub color: (u8, u8, u8),
    /// Formats of one group sit together under one heading on the Export page.
    pub group: u8,
}

const fn fmt(
    label: &'static str,
    name: &'static str,
    suffix: &'static str,
    ext: &'static str,
    tag: &'static str,
    color: (u8, u8, u8),
    group: u8,
) -> Format {
    Format { label, name, suffix, ext, tag, color, group }
}

/// Every "save a copy" format, in the order shown.
pub(crate) const FORMATS: [Format; 12] = [
    fmt("PDF document (*.pdf)", "PDF document", ".pdf", "pdf", "PDF", (0xdc, 0x26, 0x26), 0),
    fmt("Word document (*.docx)", "Word document", ".docx", "docx", "DOC", (0x2b, 0x57, 0x9a), 0),
    fmt("Word template (*.dotx)", "Word template", ".dotx", "dotx", "DOT", (0x3b, 0x6f, 0xc4), 0),
    fmt("Word XML Document (*.xml)", "Word XML Document", ".xml", "xml", "XML", (0x4f, 0x7a, 0xc7), 0),
    fmt("Word 2003 XML Document (*.xml)", "Word 2003 XML Document", ".xml", EXPORT_WORD_2003, "XML", (0x6b, 0x8f, 0xd1), 0),
    fmt("OpenDocument Text (*.odt)", "OpenDocument Text", ".odt", "odt", "ODT", (0x0e, 0xa5, 0xe9), 1),
    fmt("Rich Text Format (*.rtf)", "Rich Text Format", ".rtf", "rtf", "RTF", (0x7c, 0x3a, 0xed), 1),
    fmt("Web page (*.html)", "Web page", ".html", "html", "HTM", (0xea, 0x58, 0x0c), 2),
    fmt("Markdown (*.md)", "Markdown", ".md", "md", "MD", (0x33, 0x41, 0x55), 2),
    fmt("LaTeX (*.tex)", "LaTeX", ".tex", "tex", "TEX", (0x05, 0x96, 0x69), 2),
    fmt("Plain text (*.txt)", "Plain text", ".txt", "txt", "TXT", (0x64, 0x74, 0x8b), 2),
    fmt("Page image (*.png)", "Page image", ".png", "png", "PNG", (0xdb, 0x27, 0x77), 3),
];

/// A file-type icon drawn in code: a page with a folded corner in the format's colour and its tag.
pub(crate) fn paint_file_icon(p: &egui::Painter, r: Rect, f: &Format) {
    let fill = egui::Color32::from_rgb(f.color.0, f.color.1, f.color.2);
    let fold = r.width() * 0.32;
    let pts = vec![r.left_top(), pos2(r.max.x - fold, r.min.y), pos2(r.max.x, r.min.y + fold), r.right_bottom(), r.left_bottom()];
    p.add(egui::Shape::convex_polygon(pts, fill, Stroke::NONE));
    let corner = vec![pos2(r.max.x - fold, r.min.y), pos2(r.max.x - fold, r.min.y + fold), pos2(r.max.x, r.min.y + fold)];
    p.add(egui::Shape::convex_polygon(corner, egui::Color32::from_white_alpha(110), Stroke::NONE));
    let size = (r.width() * 0.36).clamp(5.0, 9.0);
    p.text(pos2(r.center().x, r.max.y - size * 0.75), Align2::CENTER_CENTER, f.tag, medium(size), egui::Color32::WHITE);
}

/// The icon on an action button.
enum Icon {
    /// One of the app's icons (`icons::paint`).
    App(&'static str),
    /// A format's file icon, by format id.
    File(&'static str),
}

/// A Print-page action button: an icon and a label, filled with the accent when `primary`.
fn action_button(ui: &mut Ui, size: egui::Vec2, primary: bool, icon: Icon, label: &str, enabled: bool) -> egui::Response {
    let t = Tokens::get(ui.ctx());
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (r, resp) = ui.allocate_exact_size(size, sense);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
    let (fill, ink, border) = match (primary, enabled) {
        (true, true) => (if resp.is_pointer_button_down_on() { t.accent_text } else { t.accent }, t.on_accent, Stroke::NONE),
        (false, true) => (if resp.hovered() { t.hover } else { t.input }, t.text, Stroke::new(1.0, t.input_border)),
        (_, false) => (t.input, t.text_disabled, Stroke::new(1.0, t.border)),
    };
    ui.painter().rect(r, 7.0, fill, border, egui::StrokeKind::Inside);
    if primary && enabled && resp.hovered() {
        ui.painter().rect_filled(r, 7.0, egui::Color32::from_white_alpha(18));
    }
    let galley = ui.painter().layout_no_wrap(label.to_owned(), medium(14.0), ink);
    let icon_w = 18.0;
    let total = (icon_w + 8.0 + galley.size().x).min(r.width() - 12.0);
    let x0 = r.center().x - total / 2.0;
    let ic = Rect::from_min_size(pos2(x0, r.center().y - 9.0), vec2(icon_w, 18.0));
    match icon {
        Icon::App(name) => icons::paint(ui.painter(), ic, name, ink, ink),
        Icon::File(ext) => {
            if let Some(f) = FORMATS.iter().find(|f| f.ext == ext) {
                paint_file_icon(ui.painter(), Rect::from_center_size(ic.center(), vec2(14.0, 18.0)), f);
            }
        }
    }
    let text_pos = pos2(ic.max.x + 8.0, r.center().y - galley.size().y / 2.0);
    ui.painter().with_clip_rect(r.shrink(4.0)).galley(text_pos, galley, ink);
    resp
}

/// Room around the page inside the preview pane.
const PREVIEW_MARGIN: f32 = 10.0;
/// The preview's bottom bar: the page indicator on the left, the zoom on the right.
const PREVIEW_BAR: f32 = 34.0;

/// Page indices in the current spread. `None` is the empty left side before a cover.
fn preview_slots(total: usize, page: usize, columns: usize, rows: usize, arrangement: PreviewArrangement) -> Vec<Option<usize>> {
    if total == 0 {
        return Vec::new();
    }
    let page = page.min(total - 1);
    let count = if arrangement == PreviewArrangement::Grid { columns.clamp(1, 4) * rows.clamp(1, 4) } else { 2 };
    let start = match arrangement {
        PreviewArrangement::Grid | PreviewArrangement::Facing => page / count * count,
        PreviewArrangement::FacingWithCover if page == 0 => return vec![None, Some(0)],
        PreviewArrangement::FacingWithCover => 1 + (page - 1) / 2 * 2,
    };
    (0..count).map(|offset| start.checked_add(offset).filter(|index| *index < total)).collect()
}

/// Every page of the document in the arrangement's rows, for the continuous view, and the number
/// of pages per row. Single pages are a grid of one column; the cover stands alone on the right.
fn continuous_slots(total: usize, columns: usize, arrangement: PreviewArrangement) -> (Vec<Option<usize>>, usize) {
    match arrangement {
        PreviewArrangement::Grid => {
            let columns = columns.clamp(1, 4);
            ((0..total).map(Some).collect(), columns)
        }
        PreviewArrangement::Facing => ((0..total).map(Some).collect(), 2),
        PreviewArrangement::FacingWithCover => {
            let mut slots = Vec::with_capacity(total + 1);
            if total > 0 {
                slots.push(None);
            }
            slots.extend((0..total).map(Some));
            (slots, 2)
        }
    }
}

/// Full-window, read-only print preview. Page arrangement only affects this view.
pub fn show_full_preview(app: &mut WordApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let t = Tokens::get(&ctx);
    let lay = layout_of(app, &ctx);
    let total = lay.pages.len();
    app.ui.print.preview = app.ui.print.preview.min(total.saturating_sub(1));
    // macOS (no title bar): the toolbar is the window's top band, so it starts after the traffic
    // lights, as the title bar does, and its empty part drags the window.
    let mac = app.integrated_titlebar;
    let bar = app.mac_titlebar;
    let mut toolbar = egui::Panel::top("full_print_preview_toolbar");
    if mac {
        let left = bar.content_left as i8;
        // The buttons' row is centred on the traffic lights, which the app moves to the one bar's
        // middle (`chrome::MAC_LIGHTS_CENTRE_Y`).
        let style = ctx.global_style();
        let centre = crate::chrome::MAC_LIGHTS_CENTRE_Y;
        let top = (centre - style.spacing.interact_size.y / 2.0).clamp(3.0, f32::from(i8::MAX)) as i8;
        toolbar = toolbar.min_size(bar.height.max(2.0 * centre)).frame(egui::Frame::side_top_panel(&style).inner_margin(egui::Margin {
            left,
            right: 8,
            top,
            bottom: 3,
        }));
    }
    toolbar.show(ui, |ui| {
        if mac {
            let drag = ui.interact(ui.max_rect(), ui.id().with("preview_window_drag"), Sense::click_and_drag());
            if drag.drag_started() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button(tl!("Close Preview")).clicked() {
                let _ = app.run("ui.printPreview", json!({"value": false}));
            }
            if ui.button(tl!("Print")).clicked() {
                app.ui.backstage_page = "print".into();
            }
            ui.separator();
            ui.label(tl!("Layout"));
            egui::ComboBox::from_id_salt("preview_arrangement")
                .selected_text(tl!(match app.ui.print.preview_arrangement {
                    PreviewArrangement::Grid => "Page grid",
                    PreviewArrangement::Facing => "Facing pages",
                    PreviewArrangement::FacingWithCover => "Facing pages with cover",
                }))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut app.ui.print.preview_arrangement, PreviewArrangement::Grid, tl!("Page grid"));
                    ui.selectable_value(&mut app.ui.print.preview_arrangement, PreviewArrangement::Facing, tl!("Facing pages"));
                    ui.selectable_value(&mut app.ui.print.preview_arrangement, PreviewArrangement::FacingWithCover, tl!("Facing pages with cover"));
                });
            if app.ui.print.preview_arrangement == PreviewArrangement::Grid {
                ui.label(tl!("Columns"));
                ui.add(egui::DragValue::new(&mut app.ui.print.preview_columns).range(1..=4));
                if !app.ui.print.preview_continuous {
                    ui.label(tl!("Rows"));
                    ui.add(egui::DragValue::new(&mut app.ui.print.preview_rows).range(1..=4));
                }
            }
            ui.checkbox(&mut app.ui.print.preview_continuous, tl!("Continuous scroll"));
            ui.separator();
            let slots = if app.ui.print.preview_continuous {
                // The row of pages the view is on.
                let (all, columns) = continuous_slots(total, app.ui.print.preview_columns, app.ui.print.preview_arrangement);
                let at = all.iter().position(|slot| *slot == Some(app.ui.print.preview)).unwrap_or(0);
                all.chunks(columns).nth(at / columns).map(<[_]>::to_vec).unwrap_or_default()
            } else {
                preview_slots(total, app.ui.print.preview, app.ui.print.preview_columns, app.ui.print.preview_rows, app.ui.print.preview_arrangement)
            };
            let first = slots.iter().flatten().next().copied().unwrap_or(0);
            let last = slots.iter().flatten().last().copied().unwrap_or(0);
            if ui.add_enabled(first > 0, egui::Button::new("‹")).on_hover_text(tl!("Previous Page")).clicked() {
                // A row back: the pages the row above shows.
                let row_back = if app.ui.print.preview_continuous {
                    let (all, columns) = continuous_slots(total, app.ui.print.preview_columns, app.ui.print.preview_arrangement);
                    let at = all.iter().position(|slot| *slot == Some(first)).unwrap_or(0);
                    all.chunks(columns).nth((at / columns).saturating_sub(1)).and_then(|row| row.iter().flatten().next().copied())
                } else {
                    None
                };
                app.ui.print.preview = row_back.unwrap_or_else(|| first.saturating_sub(1));
                app.ui.print.preview_scroll_to = Some(app.ui.print.preview);
            }
            ui.label(crate::i18n::fmt(
                tl!("Page {page} of {pages}"),
                &[("page", &(first + usize::from(total > 0)).to_string()), ("pages", &total.to_string())],
            ));
            if ui.add_enabled(last + 1 < total, egui::Button::new("›")).on_hover_text(tl!("Next Page")).clicked() {
                app.ui.print.preview = last + 1;
                app.ui.print.preview_scroll_to = Some(last + 1);
            }
            ui.separator();
            if ui.button("−").on_hover_text(tl!("Zoom Out")).clicked() {
                app.ui.print.preview_fit_width = false;
                app.ui.print.preview_zoom = Some(zoom_step(app.ui.print.preview_effective_zoom, false));
            }
            let zoom_label = if app.ui.print.preview_fit_width {
                tl!("Page Width").to_owned()
            } else {
                app.ui.print.preview_zoom.map_or_else(|| tl!("Fit pages").to_owned(), |z| format!("{}%", (z * 100.0).round()))
            };
            egui::ComboBox::from_id_salt("full_preview_zoom").selected_text(zoom_label).show_ui(ui, |ui| {
                if ui.selectable_label(app.ui.print.preview_zoom.is_none() && !app.ui.print.preview_fit_width, tl!("Fit pages")).clicked() {
                    app.ui.print.preview_zoom = None;
                    app.ui.print.preview_fit_width = false;
                }
                if ui.selectable_label(app.ui.print.preview_fit_width, tl!("Page Width")).clicked() {
                    app.ui.print.preview_zoom = None;
                    app.ui.print.preview_fit_width = true;
                }
                for pct in [25, 50, 75, 100, 150, 200] {
                    if ui.button(format!("{pct}%")).clicked() {
                        app.ui.print.preview_fit_width = false;
                        app.ui.print.preview_zoom = Some(pct as f32 / 100.0);
                    }
                }
            });
            if ui.button("+").on_hover_text(tl!("Zoom In")).clicked() {
                app.ui.print.preview_fit_width = false;
                app.ui.print.preview_zoom = Some(zoom_step(app.ui.print.preview_effective_zoom, true));
            }
        });
    });
    egui::CentralPanel::default().frame(egui::Frame::NONE.fill(t.canvas)).show(ui, |ui| {
        let continuous = app.ui.print.preview_continuous;
        let (slots, columns) = if continuous {
            continuous_slots(total, app.ui.print.preview_columns, app.ui.print.preview_arrangement)
        } else {
            let slots =
                preview_slots(total, app.ui.print.preview, app.ui.print.preview_columns, app.ui.print.preview_rows, app.ui.print.preview_arrangement);
            let columns = if app.ui.print.preview_arrangement == PreviewArrangement::Grid { app.ui.print.preview_columns.clamp(1, 4) } else { 2 };
            (slots, columns)
        };
        let rows = slots.len().div_ceil(columns).max(1);
        // The zoom to fit is by the largest page in the document, so it stays put as you scroll.
        let sizing: Vec<usize> = if continuous { (0..total).collect() } else { slots.iter().flatten().copied().collect() };
        let (pw, ph) = sizing.iter().filter_map(|i| lay.pages.get(*i)).fold((1.0_f32, 1.0_f32), |(w, h), page| (w.max(page.w), h.max(page.h)));
        let gap = 12.0;
        let available = ui.available_size();
        let fit_rows = if continuous { 1 } else { rows };
        let fit_width = ((available.x - gap * (columns + 1) as f32) / (pw * columns as f32)).max(0.01);
        let fit = if app.ui.print.preview_fit_width {
            fit_width
        } else {
            fit_width.min((available.y - gap * (fit_rows + 1) as f32) / (ph * fit_rows as f32)).max(0.01)
        };
        let scale = app.ui.print.preview_zoom.map_or(fit, |z| z.clamp(0.1, 5.0) * crate::canvas::PX_PER_PT);
        app.ui.print.preview_effective_zoom = scale / crate::canvas::PX_PER_PT;
        // Each row is as tall as its tallest page; `tops[r]` is where row `r` starts below the area's top.
        let row_heights: Vec<f32> = slots
            .chunks(columns)
            .map(|row| row.iter().flatten().filter_map(|i| lay.pages.get(*i)).fold(0.0_f32, |h, page| h.max(page.h)) * scale)
            .collect();
        let mut tops = Vec::with_capacity(row_heights.len());
        let mut y = gap;
        for h in &row_heights {
            tops.push(y);
            y += h + gap;
        }
        let grid = vec2(columns as f32 * pw * scale + (columns + 1) as f32 * gap, y.max(2.0 * gap));
        // When the zoom or arrangement changes, stay on the current page.
        let key = (scale.to_bits(), app.ui.print.preview_arrangement, columns);
        let moved = app.ui.print.preview_key.is_none_or(|old| old != key);
        app.ui.print.preview_key = Some(key);
        let row_of = |page: usize| slots.iter().position(|slot| *slot == Some(page)).map(|at| at / columns);
        let mut scroll = ScrollArea::both().id_salt("full_print_preview").auto_shrink(false);
        let jump = if continuous { app.ui.print.preview_scroll_to.take().or(moved.then_some(app.ui.print.preview)) } else { None };
        if !continuous {
            app.ui.print.preview_scroll_to = None;
        }
        if let Some(top) = jump.and_then(&row_of).and_then(|row| tops.get(row)) {
            scroll = scroll.vertical_scroll_offset((top - gap).max(0.0));
        }
        let out = scroll.show(ui, |ui| {
            let room = grid.max(ui.available_size());
            let (area, _) = ui.allocate_exact_size(room, Sense::hover());
            // Centered across, and down too while the pages are shorter than the pane.
            let origin = pos2(area.center().x - grid.x / 2.0 + gap, area.top() + ((room.y - grid.y) / 2.0).max(0.0));
            for (slot, page) in slots.iter().enumerate() {
                let Some(index) = *page else { continue };
                let Some(pg) = lay.pages.get(index) else { continue };
                let cell = pos2(origin.x + (slot % columns) as f32 * (pw * scale + gap), origin.y + tops[slot / columns] - gap);
                // A page narrower than its column stands in the middle of it.
                let cell = cell + vec2((pw - pg.w) * scale / 2.0, 0.0);
                let rect = Rect::from_min_size(cell, vec2(pg.w * scale, pg.h * scale));
                if !ui.is_rect_visible(rect) {
                    continue;
                }
                let label = crate::i18n::fmt(tl!("Page {page} of {pages}"), &[("page", &(index + 1).to_string()), ("pages", &total.to_string())]);
                ui.interact(rect, ui.id().with(("preview page", index)), Sense::hover())
                    .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Image, true, &label));
                ui.painter().rect_filled(rect.translate(vec2(2.0, 3.0)), 0.0, t.page_shadow);
                ui.painter().rect(rect, 0.0, egui::Color32::WHITE, Stroke::new(1.0, t.border_strong), egui::StrokeKind::Inside);
                if let Some(texture) = page_texture(app, &ctx, &lay, index, rect.width(), "print_page_texture") {
                    ui.painter().image(texture.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), egui::Color32::WHITE);
                }
            }
        });
        // The page indicator follows the scroll: the first row still on screen, unless a jump
        // is under way (the offset this frame is not yet where it is going).
        if continuous && jump.is_none() {
            let top = out.state.offset.y + out.inner_rect.height() * 0.25;
            let row = tops.iter().rposition(|t0| *t0 <= top).unwrap_or(0);
            let current = row_of(app.ui.print.preview);
            if current != Some(row)
                && let Some(page) = slots.chunks(columns).nth(row).and_then(|r| r.iter().flatten().next().copied())
            {
                app.ui.print.preview = page;
            }
        } else if jump.is_some() {
            ui.ctx().request_repaint();
        }
    });
}

/// The next preview zoom one step (10%) in or out, from 10% to 500% as in the status bar.
fn zoom_step(z: f32, up: bool) -> f32 {
    let z = (z * 10.0).round() / 10.0;
    (if up { z + 0.1 } else { z - 0.1 }).clamp(0.1, 5.0)
}

/// The preview (#1156): the page fills the pane, a bar below pages through the document and
/// zooms; zoomed in, the page scrolls both ways.
fn preview(app: &mut WordApp, ui: &mut Ui, lay: &DocLayout, total: usize) {
    let t = Tokens::get(ui.ctx());
    let ctx = ui.ctx().clone();
    let page = app.ui.print.preview;
    let (pw, ph) = lay.pages.get(page).map_or((612.0, 792.0), |p| (p.w.max(1.0), p.h.max(1.0)));
    let pane = vec2(ui.available_width().max(120.0), (ui.available_height() - PREVIEW_BAR).max(120.0));
    // Screen points per page point.
    let fit = ((pane.x - 2.0 * PREVIEW_MARGIN) / pw).min((pane.y - 2.0 * PREVIEW_MARGIN) / ph).max(0.01);
    let scale = app.ui.print.zoom.map_or(fit, |z| z * crate::canvas::PX_PER_PT);
    let size = vec2(pw * scale, ph * scale);
    let label = crate::i18n::fmt(tl!("Page {page} of {pages}"), &[("page", &(page + 1).to_string()), ("pages", &total.to_string())]);
    egui::ScrollArea::both().id_salt("print_preview").auto_shrink(false).max_width(pane.x).max_height(pane.y).show(ui, |ui| {
        let room = vec2((size.x + 2.0 * PREVIEW_MARGIN).max(ui.available_width()), (size.y + 2.0 * PREVIEW_MARGIN).max(ui.available_height()));
        let (area, _) = ui.allocate_exact_size(room, Sense::hover());
        let r = Rect::from_center_size(area.center(), size);
        let resp = ui.interact(r, ui.id().with("print_preview_page"), Sense::hover());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Image, true, &label));
        ui.painter().rect_filled(r.translate(vec2(2.0, 3.0)), 0.0, t.page_shadow);
        ui.painter().rect(r, 0.0, egui::Color32::WHITE, Stroke::new(1.0, t.border_strong), egui::StrokeKind::Inside);
        if let Some(tex) = page_texture(app, &ctx, lay, page, size.x, "print_page_texture") {
            ui.painter().image(tex.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), egui::Color32::WHITE);
        }
    });
    ui.horizontal(|ui| {
        ui.set_height(PREVIEW_BAR);
        let nav = |ui: &mut Ui, icon: &str, tip: &str, enabled: bool| {
            let (r, resp) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, tip));
            let col = if enabled { t.icon } else { t.text_disabled };
            if enabled && resp.hovered() {
                ui.painter().rect_filled(r, 3.0, t.hover);
            }
            icons::paint(ui.painter(), r.shrink(4.0), icon, col, col);
            enabled && resp.on_hover_text(tip).clicked()
        };
        if nav(ui, "chevronLeft", tl!("Previous Page"), page > 0) {
            app.ui.print.preview = page - 1;
        }
        ui.label(egui::RichText::new(&label).font(regular(13.0)));
        if nav(ui, "chevronRight", tl!("Next Page"), page + 1 < total) {
            app.ui.print.preview = page + 1;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let z = scale / crate::canvas::PX_PER_PT;
            if nav(ui, "onePage", tl!("One Page"), true) {
                app.ui.print.zoom = None;
            }
            ui.label(egui::RichText::new(format!("{}%", (z * 100.0).round())).font(regular(13.0)));
            if nav(ui, "plus", tl!("Zoom In"), z < 5.0) {
                app.ui.print.zoom = Some(zoom_step(z, true));
            }
            // A narrow window shortens the slider, then drops it, before it covers the page indicator.
            let room = ui.available_width() - 26.0 - 2.0 * ui.spacing().item_spacing.x - 12.0;
            if room >= 40.0 {
                let mut v = z;
                ui.spacing_mut().slider_width = room.min(110.0);
                if ui.add(egui::Slider::new(&mut v, 0.1..=5.0).logarithmic(true).show_value(false)).on_hover_text(tl!("Zoom")).changed() {
                    app.ui.print.zoom = Some(v.clamp(0.1, 5.0));
                }
            }
            if nav(ui, "minus", tl!("Zoom Out"), z > 0.1) {
                app.ui.print.zoom = Some(zoom_step(z, false));
            }
        });
    });
}

/// The export "format" of a Word 2003 XML Document: an `.xml` file saved with `format: "wordml2003"`.
pub(crate) const EXPORT_WORD_2003: &str = "wordml2003";

/// The Export page's cards' width: the PDF card, and each column of file types.
const EXPORT_CARD_W: f32 = 330.0;
/// The space between the Export page's cards.
const EXPORT_GAP: f32 = 14.0;
/// The Export page's "Change file type" groups, in order, each with the formats' `group`.
const EXPORT_GROUPS: [(&str, u8); 4] = [("Microsoft Word", 0), ("Open formats", 1), ("Picture", 3), ("Web and text", 2)];

/// File › Export (EXPORT.1): files only (paper is on File › Print). A "Create PDF document" card and
/// a "Change file type" card listing every other format with its coloured file icon; one click on a
/// format asks where to save the copy.
pub fn export_formats(app: &mut WordApp, ui: &mut Ui) {
    let avail = ui.available_width();
    // Wide: the PDF card beside the file types in two columns; narrower: the PDF card above them,
    // in two columns while they fit, else one.
    let types_inner_two = 2.0 * EXPORT_CARD_W + EXPORT_GAP;
    let side_by_side = avail >= EXPORT_CARD_W + EXPORT_GAP + types_inner_two + 4.0 * 16.0 + 4.0;
    let two_columns = side_by_side || avail >= types_inner_two + 2.0 * 16.0 + 2.0;
    if side_by_side {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = EXPORT_GAP;
            pdf_card(app, ui);
            file_types_card(app, ui, true);
        });
    } else {
        ui.spacing_mut().item_spacing.y = EXPORT_GAP;
        pdf_card(app, ui);
        file_types_card(app, ui, two_columns);
    }
}

/// A card on the Export page, framed like the place cards on Save As.
fn export_card<R>(ui: &mut Ui, width: f32, body: impl FnOnce(&mut Ui) -> R) -> R {
    let t = Tokens::get(ui.ctx());
    egui::Frame::new()
        .stroke(Stroke::new(1.0, t.border_strong))
        .corner_radius(10.0)
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(width);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                body(ui)
            })
            .inner
        })
        .inner
}

/// The "Create PDF document" card: the PDF icon, what a PDF is good for, Print Markup and the
/// button that saves the PDF.
fn pdf_card(app: &mut WordApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    export_card(ui, EXPORT_CARD_W, |ui| {
        let (tile, _) = ui.allocate_exact_size(vec2(38.0, 38.0), Sense::hover());
        if let Some(pdf) = FORMATS.iter().find(|f| f.ext == "pdf") {
            paint_file_icon(ui.painter(), Rect::from_center_size(tile.center(), vec2(30.0, 38.0)), pdf);
        }
        ui.label(egui::RichText::new(tl!("Create PDF document")).font(semibold(16.0)));
        ui.label(egui::RichText::new(tl!("Looks the same as when printed; good for sharing or submitting.")).font(regular(13.0)).color(t.text_dim));
        // The same setting as Print Markup on the Print page.
        let mut markup = app.session.prefs.print_markup;
        if ui.checkbox(&mut markup, tl!("Include comments and tracked changes")).changed() {
            let _ = app.run("file.printMarkup", json!({"value": markup}));
        }
        ui.add_space(4.0);
        if action_button(ui, vec2(170.0, 36.0), true, Icon::File("pdf"), tl!("Create PDF…"), true).clicked() {
            app.export_dialog("pdf");
        }
    });
}

/// The "Change file type" card: every format but PDF, under group headings, one click each.
fn file_types_card(app: &mut WordApp, ui: &mut Ui, two_columns: bool) {
    let t = Tokens::get(ui.ctx());
    let col_w = if two_columns { EXPORT_CARD_W } else { (ui.available_width() - 32.0).clamp(220.0, EXPORT_CARD_W) };
    let width = if two_columns { 2.0 * col_w + EXPORT_GAP } else { col_w };
    export_card(ui, width, |ui| {
        let (tile, _) = ui.allocate_exact_size(vec2(38.0, 38.0), Sense::hover());
        ui.painter().rect_filled(tile, 8.0, t.accent.linear_multiply(0.22));
        icons::paint(ui.painter(), tile.shrink(8.0), "share", t.icon, t.accent);
        ui.label(egui::RichText::new(tl!("Change file type")).font(semibold(16.0)));
        let column = |app: &mut WordApp, ui: &mut Ui, groups: &[(&str, u8)]| {
            ui.vertical(|ui| {
                ui.set_width(col_w);
                ui.spacing_mut().item_spacing.y = 2.0;
                for (i, (title, group)) in groups.iter().enumerate() {
                    if i > 0 {
                        ui.add_space(8.0);
                    }
                    ui.label(egui::RichText::new(tl!(title)).font(medium(12.5)).color(t.text_dim));
                    for f in FORMATS.iter().filter(|f| f.group == *group && f.ext != "pdf") {
                        if format_row(ui, f, col_w).clicked() {
                            app.export_dialog(f.ext);
                        }
                    }
                }
            });
        };
        let (first, second) = EXPORT_GROUPS.split_at(2);
        if two_columns {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = EXPORT_GAP;
                column(app, ui, first);
                column(app, ui, second);
            });
        } else {
            column(app, ui, &EXPORT_GROUPS);
        }
    });
}

/// One format on the Export page: its coloured file icon, its name and its suffix; its accessible
/// label is the format's full label, like `Word document (*.docx)`.
fn format_row(ui: &mut Ui, f: &Format, width: f32) -> egui::Response {
    let t = Tokens::get(ui.ctx());
    let (row, resp) = ui.allocate_exact_size(vec2(width, 34.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tl!(f.label)));
    if resp.hovered() {
        ui.painter().rect_filled(row, 6.0, if resp.is_pointer_button_down_on() { t.accent.gamma_multiply(0.18) } else { t.hover });
    }
    paint_file_icon(ui.painter(), Rect::from_min_size(pos2(row.min.x + 8.0, row.center().y - 10.0), vec2(16.0, 20.0)), f);
    let suffix = ui.painter().layout_no_wrap(f.suffix.to_owned(), regular(12.0), t.text_dim);
    let suffix_x = row.max.x - 10.0 - suffix.size().x;
    let name_rect = Rect::from_min_max(pos2(row.min.x + 34.0, row.min.y), pos2(suffix_x - 8.0, row.max.y));
    let name = ui.painter().layout_no_wrap(tl!(f.name).to_owned(), regular(13.5), t.text);
    ui.painter().with_clip_rect(name_rect).galley(pos2(name_rect.min.x, row.center().y - name.size().y / 2.0), name, t.text);
    ui.painter().galley(pos2(suffix_x, row.center().y - suffix.size().y / 2.0), suffix, t.text_dim);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[cfg(test)]
mod full_preview_tests {
    use super::*;
    use egui_kittest::kittest::Queryable;

    #[test]
    fn grids_and_facing_pages_group_every_page_once() {
        assert_eq!(preview_slots(0, 0, 2, 2, PreviewArrangement::Grid), vec![]);
        assert_eq!(preview_slots(5, 3, 2, 2, PreviewArrangement::Grid), vec![Some(0), Some(1), Some(2), Some(3)]);
        assert_eq!(preview_slots(5, 4, 2, 2, PreviewArrangement::Grid), vec![Some(4), None, None, None]);
        assert_eq!(preview_slots(5, 1, 4, 4, PreviewArrangement::Facing), vec![Some(0), Some(1)]);
        assert_eq!(preview_slots(5, 0, 4, 4, PreviewArrangement::FacingWithCover), vec![None, Some(0)]);
        assert_eq!(preview_slots(5, 2, 4, 4, PreviewArrangement::FacingWithCover), vec![Some(1), Some(2)]);
        assert_eq!(preview_slots(5, usize::MAX, 4, 4, PreviewArrangement::FacingWithCover), vec![Some(3), Some(4)]);
    }

    #[test]
    fn continuous_view_lists_every_page_in_rows() {
        assert_eq!(continuous_slots(3, 1, PreviewArrangement::Grid), (vec![Some(0), Some(1), Some(2)], 1));
        assert_eq!(continuous_slots(3, 9, PreviewArrangement::Grid).1, 4);
        assert_eq!(continuous_slots(3, 1, PreviewArrangement::Facing), (vec![Some(0), Some(1), Some(2)], 2));
        assert_eq!(continuous_slots(3, 1, PreviewArrangement::FacingWithCover), (vec![None, Some(0), Some(1), Some(2)], 2));
        assert_eq!(continuous_slots(0, 1, PreviewArrangement::FacingWithCover), (vec![], 2));
    }

    #[test]
    fn opening_and_closing_preserves_document_and_returns_to_origin() {
        let mut app = WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::new()), crate::Services::default());
        let before = app.session.doc.clone();
        app.run("ui.printPreview", json!({"value": true})).unwrap();
        assert!(app.ui.backstage && app.ui.backstage_page == "printPreview");
        app.run("ui.printPreview", json!({"value": false})).unwrap();
        assert!(!app.ui.backstage);
        assert_ne!(app.ui.backstage_page, "printPreview", "the File tab must not reopen the preview");
        app.run("ui.printPreview", json!({"value": true, "returnToPrint": true})).unwrap();
        app.run("ui.printPreview", json!({"value": false})).unwrap();
        assert!(app.ui.backstage && app.ui.backstage_page == "print");
        assert_eq!(serde_json::to_value(&app.session.doc).unwrap(), serde_json::to_value(&before).unwrap());
    }

    #[test]
    fn preview_draws_and_close_returns_to_document() {
        let mut app = WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::new()), crate::Services::default());
        app.run("ui.printPreview", json!({"value": true})).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(vec2(1100.0, 800.0)).build_ui_state(
            |ui, app: &mut WordApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
        h.run_steps(5);
        assert!(h.query_by_label("Close Preview").is_some());
        h.get_by_label("Close Preview").click();
        h.run_steps(2);
        assert!(!h.state().ui.backstage);
    }

    /// Owner, 2026-11-21: Escape leaves the print preview for the document, also when the
    /// preview was opened from File › Print.
    #[test]
    fn escape_leaves_the_preview_for_the_document() {
        let mut app = WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::new()), crate::Services::default());
        app.run("ui.printPreview", json!({"value": true, "returnToPrint": true})).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(vec2(1100.0, 800.0)).build_ui_state(
            |ui, app: &mut WordApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
        h.run_steps(5);
        h.key_press(egui::Key::Escape);
        h.run_steps(2);
        assert!(!h.state().ui.backstage, "back in the document");
        assert_ne!(h.state().ui.backstage_page, "printPreview");
    }

    /// macOS, no title bar: the preview's toolbar is the window's top band, so its first button
    /// starts after the traffic lights (they covered Close Preview), as the title bar's content does.
    #[test]
    fn the_preview_toolbar_clears_the_macos_window_buttons() {
        for mac in [true, false] {
            let mut app = WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::new()), crate::Services::default());
            app.integrated_titlebar = mac;
            app.run("ui.printPreview", json!({"value": true})).unwrap();
            let left = app.mac_titlebar.content_left;
            let mut h = egui_kittest::Harness::builder().with_size(vec2(1100.0, 800.0)).build_ui_state(
                |ui, app: &mut WordApp| {
                    app.logic(ui.ctx());
                    app.ui(ui);
                },
                app,
            );
            h.run_steps(5);
            let close = h.get_by_label("Close Preview").rect();
            let x = close.min.x;
            if mac {
                assert!(x >= left, "Close Preview at {x}, the traffic lights end before {left}");
                // The harness draws inside an 8 pt margin; the window has none.
                let y = close.center().y - 8.0;
                assert!((y - crate::chrome::MAC_LIGHTS_CENTRE_Y).abs() <= 1.0, "Close Preview's centre at {y}, in line with the traffic lights");
            } else {
                assert!(x < left, "no inset without the macOS title bar: {x}");
            }
        }
    }
}
