//! The gold frame around inserted, generated text (owner, 2026-12-01): while the caret is in the
//! table of contents, a table of figures or of tables, or a caption, a faint frame in the brand
//! gold marks where it starts and ends, with a tab that updates it in one click and a menu for
//! the rest (page numbers only, settings, remove…). It tells the user this is not ordinary text.
//! On screen only: never printed, exported or saved.

use egui::{Align2, Color32, Rect, Sense, Stroke, Ui, pos2, vec2};
use serde_json::{Value, json};
use wordcraft_doc::StoryRef;
use wordcraft_layout::{Page, Placed};

use crate::WordApp;
use crate::theme::{BAND_GOLD, regular, semibold};

/// The frame's line: the gold, softened so it marks the table without competing with the text.
const LINE: Color32 = Color32::from_rgba_premultiplied(0xB5, 0x89, 0x04, 0xBF);
/// The tab's ground and its text: a pale gold, and a dark gold that reads on it (and on the
/// full gold of a hovered button).
const TAB_FILL: Color32 = Color32::from_rgb(0xFF, 0xF8, 0xDC);
const TAB_INK: Color32 = Color32::from_rgb(0x5C, 0x46, 0x00);
const TAB_HEIGHT: f32 = 22.0;

/// What a frame is around.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Contents,
    Figures,
    Tables,
    /// A table of other captions (equations, a custom label).
    Captions,
    FigureCaption,
    TableCaption,
    /// A caption with another label.
    Caption,
}

impl Kind {
    /// A caption's tab hangs below it: a figure's caption sits right under the picture, which a
    /// tab on top would cover (owner chose this, draft A, 2026-12-01).
    pub fn tab_below(self) -> bool {
        matches!(self, Kind::FigureCaption | Kind::TableCaption | Kind::Caption)
    }
}

/// The table or caption the frame shows around: the caret is in it, in the body, outside Read
/// Mode. Its first and last body blocks, and its kind.
pub fn shown_range(app: &WordApp) -> Option<(usize, usize, Kind)> {
    use wordcraft_engine::cmd::{citations, references};
    let s = &app.session;
    if s.view.read_mode || s.in_header_footer() {
        return None;
    }
    if references::caret_in_toc(s) {
        return references::toc_range(s).map(|(a, b)| (a, b, Kind::Contents));
    }
    if let Some((a, b, field)) = citations::caption_list_at_caret(s) {
        let kind = match citations::caption_list_kind(&field) {
            "figure" => Kind::Figures,
            "table" => Kind::Tables,
            _ => Kind::Captions,
        };
        return Some((a, b, kind));
    }
    let (i, label) = references::caption_at_caret(s)?;
    let kind = match citations::caption_list_kind(&format!("TOC \\c \"{label}\"")) {
        "figure" => Kind::FigureCaption,
        "table" => Kind::TableCaption,
        _ => Kind::Caption,
    };
    Some((i, i, kind))
}

/// A menu row: icon, label, a dim second line, command and its parameters.
type Item = (&'static str, &'static str, Option<&'static str>, &'static str, Value);

/// The tab's words and one-click command, and the menu (`None`: a separator), for each kind.
struct Words {
    label: &'static str,
    icon: &'static str,
    update: &'static str,
    command: (&'static str, Value),
    menu: Vec<Option<Item>>,
}

fn words(kind: Kind) -> Words {
    let pages = "Keeps text typed into the table";
    let list = |label, icon, update, custom, remove| Words {
        label,
        icon,
        update,
        command: ("references.updateListHere", json!({})),
        menu: vec![
            Some(("page-number", "Update Page Numbers Only", Some(pages), "references.updateListHere", json!({"pagesOnly": true}))),
            Some(("updateTable", "Update Entire Table", Some("Builds the table again from the captions"), "references.updateListHere", json!({}))),
            None,
            Some(("format", custom, None, "ui.listsPane", json!({}))),
            Some(("delete", remove, None, "references.removeListHere", json!({}))),
        ],
    };
    let caption = |label| Words {
        label,
        icon: "caption",
        update: "Update Numbering",
        command: ("references.updateCaptionNumbers", json!({})),
        menu: vec![
            Some((
                "updateTable",
                "Update Numbering",
                Some("Numbers every caption again, and the cross-references to them"),
                "references.updateCaptionNumbers",
                json!({}),
            )),
            Some(("crossRef", "Insert Cross-reference…", None, "ui.dialog", json!({"name": "crossReference"}))),
            None,
            Some(("delete", "Remove Caption", None, "references.removeCaption", json!({}))),
        ],
    };
    match kind {
        Kind::Contents => Words {
            label: "Table of Contents",
            icon: "toc",
            update: "Update Contents",
            command: ("references.updateToc", json!({})),
            menu: vec![
                Some(("page-number", "Update Page Numbers Only", Some(pages), "references.updateTocPages", json!({}))),
                Some(("updateTable", "Update Entire Table", Some("Builds the table again from the headings"), "references.updateToc", json!({}))),
                None,
                Some(("format", "Custom Table of Contents…", None, "ui.dialog", json!({"name": "toc"}))),
                Some(("delete", "Remove Table of Contents", None, "references.removeToc", json!({}))),
            ],
        },
        Kind::Figures => {
            list("Table of Figures", "tableOfFigures", "Update Table of Figures", "Table of Figures Settings…", "Remove Table of Figures")
        }
        Kind::Tables => list("Table of Tables", "tableOfTables", "Update Table of Tables", "Table of Tables Settings…", "Remove Table of Tables"),
        Kind::Captions => {
            list("Table of Captions", "tableOfFigures", "Update Table of Captions", "Table of Captions Settings…", "Remove Table of Captions")
        }
        Kind::FigureCaption => caption("Figure Caption"),
        Kind::TableCaption => caption("Table Caption"),
        Kind::Caption => caption("Caption"),
    }
}

/// The frame on `page` in page points: the text area's width, from the top of the first line on
/// the page to the bottom of the last. `None` when none of it is on the page.
pub fn page_frame(page: &Page, (start, end, _): (usize, usize, Kind)) -> Option<wordcraft_geom::Rect> {
    let mut span: Option<(f32, f32)> = None;
    for it in &page.items {
        let Placed::Lines { story: StoryRef::Body, path, para, l0, l1, y, .. } = it else { continue };
        if path.depth() != 0 || !(start..=end).contains(&path.last()) {
            continue;
        }
        let (Some(first), Some(last)) = (para.lines.get(*l0), l1.checked_sub(1).and_then(|l| para.lines.get(l))) else { continue };
        let bottom = y + (last.top + last.height - first.top).max(0.0);
        span = Some(span.map_or((*y, bottom), |(a, b)| (a.min(*y), b.max(bottom))));
    }
    let (top, bottom) = span?;
    let pad = 3.0;
    Some(wordcraft_geom::Rect::new(page.body.x - pad, top - pad, page.body.w + 2.0 * pad, bottom - top + 2.0 * pad))
}

/// Draw the frame `r` (screen points).
pub fn paint_frame(painter: &egui::Painter, r: Rect) {
    painter.rect_filled(r, 2.0, BAND_GOLD.gamma_multiply(0.05));
    painter.rect_stroke(r, 2.0, Stroke::new(1.0, LINE), egui::StrokeKind::Middle);
}

/// A Tabler icon by its KrubOffice alias (`tabler::tabler_name`), straight from the Tabler set:
/// the ribbon's own line drawings share some of these names.
fn icon(ui: &Ui, r: Rect, name: &str, ink: Color32) {
    krub_icons::tabler::paint(ui.painter(), r, name, ink, false);
}

/// The tab of the frames `frames` (screen points, in page order), with its buttons: on top of
/// the first frame, or under the last for a caption. Returns the tab's rect, which presses on
/// the page must leave alone.
pub fn tab(app: &mut WordApp, ui: &mut Ui, frames: &[Rect], kind: Kind) -> Option<Rect> {
    let below = kind.tab_below();
    let corner = if below { frames.last().map(|r| r.left_bottom()) } else { frames.first().map(|r| r.left_top()) }?;
    let w = words(kind);
    let painter = ui.painter().clone();
    let lg = painter.layout_no_wrap(tl!(w.label).to_string(), semibold(12.5), TAB_INK);
    let ug = painter.layout_no_wrap(tl!(w.update).to_string(), regular(12.5), TAB_INK);
    let (ic, gap, padx) = (14.0, 5.0, 8.0);
    let w_label = padx + ic + gap + lg.size().x + padx;
    let w_update = padx + ic + gap + ug.size().x + padx;
    let w_menu = 20.0;
    let top = if below { corner.y } else { corner.y - TAB_HEIGHT };
    let whole = Rect::from_min_size(pos2(corner.x, top), vec2(w_label + w_update + w_menu, TAB_HEIGHT));
    let r_label = Rect::from_min_size(whole.min, vec2(w_label, TAB_HEIGHT));
    let r_update = Rect::from_min_size(pos2(r_label.max.x, top), vec2(w_update, TAB_HEIGHT));
    let r_menu = Rect::from_min_size(pos2(r_update.max.x, top), vec2(w_menu, TAB_HEIGHT));
    let (rounding, menu_round) = if below {
        (egui::CornerRadius { sw: 5, se: 5, ..Default::default() }, egui::CornerRadius { se: 5, ..Default::default() })
    } else {
        (egui::CornerRadius { nw: 5, ne: 5, ..Default::default() }, egui::CornerRadius { ne: 5, ..Default::default() })
    };
    painter.rect_filled(whole, rounding, TAB_FILL);
    let id = egui::Id::new("krub_toc_tab");
    let up = ui.interact(r_update, id.with("update"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    let menu = ui.interact(r_menu, id.with("menu"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    let menu_open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&menu));
    if up.hovered() {
        painter.rect_filled(r_update, 0.0, BAND_GOLD);
    }
    if menu.hovered() || menu_open {
        painter.rect_filled(r_menu, menu_round, BAND_GOLD);
    }
    painter.rect_stroke(whole, rounding, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
    for x in [r_update.min.x, r_menu.min.x] {
        painter.line_segment([pos2(x, top), pos2(x, whole.max.y)], Stroke::new(1.0, LINE));
    }
    let mid = whole.center().y;
    icon(ui, Rect::from_center_size(pos2(r_label.min.x + padx + ic / 2.0, mid), vec2(ic, ic)), w.icon, TAB_INK);
    painter.galley(pos2(r_label.min.x + padx + ic + gap, mid - lg.size().y / 2.0), lg, TAB_INK);
    icon(ui, Rect::from_center_size(pos2(r_update.min.x + padx + ic / 2.0, mid), vec2(ic, ic)), "updateTable", TAB_INK);
    painter.galley(pos2(r_update.min.x + padx + ic + gap, mid - ug.size().y / 2.0), ug, TAB_INK);
    painter.text(r_menu.center(), Align2::CENTER_CENTER, "▾", regular(12.0), TAB_INK);
    up.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, w.update));
    menu.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{} options", w.label)));
    if up.clicked() {
        let (cmd, params) = w.command.clone();
        let _ = app.run(cmd, params);
    }
    egui::Popup::menu(&menu).align(egui::RectAlign::BOTTOM_START).show(|ui| {
        krub_icons::tabler_colour::with_colour(&ui.ctx().clone(), true, || menu_items(app, ui, w.menu));
    });
    Some(whole)
}

fn menu_items(app: &mut WordApp, ui: &mut Ui, items: Vec<Option<Item>>) {
    ui.set_min_width(230.0);
    let t = crate::theme::Tokens::get(ui.ctx());
    for item in items {
        let Some((icon_name, label, hint, id, params)) = item else {
            ui.separator();
            continue;
        };
        let atom = ui.id().with(("frame menu icon", label));
        let text = match hint {
            Some(h) => {
                let mut job = egui::text::LayoutJob::default();
                job.append(tl!(label), 0.0, egui::TextFormat::simple(regular(13.5), t.text));
                job.append(&format!("\n{}", tl!(h)), 0.0, egui::TextFormat::simple(regular(11.5), t.text_dim));
                egui::WidgetText::from(job)
            }
            None => egui::WidgetText::from(tl!(label)),
        };
        let response = egui::Button::new((egui::Atom::custom(atom, vec2(18.0, 18.0)), text)).atom_ui(ui);
        if let Some(rect) = response.rect(atom) {
            icon(ui, rect, icon_name, t.icon);
        }
        if response.response.clicked() {
            let _ = app.run(id, params);
            ui.close();
        }
    }
}
