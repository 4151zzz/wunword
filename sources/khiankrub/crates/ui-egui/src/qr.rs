//! Insert › QR Code (QR.1, owner 2026-12-01): the shared dialog (`krub_icons::qr_dialog`) in
//! KhianKrub. It opens prefilled with the hyperlink at the caret, else the selected text, else a
//! web link on the clipboard; Insert runs `insert.qrCode` (one undo step: the picture in a centred
//! paragraph and the link in a centred line under it), Save as File downloads (web) or asks where
//! (desktop), Copy Picture puts the PNG on the clipboard.

use serde_json::{Value, json};

use crate::WordApp;
use crate::dialogs::Dialog;
use crate::file_dialogs::{AfterPick, Asked, FileDialogRequest};
use krub_icons::qr_dialog::{QrAction, QrForm, QrLook};

/// The dialog title (English; translated where shown).
pub const TITLE: &str = "Make a QR Code from a Link";
/// The ribbon button's description in its tooltip.
pub const TIP: &str = "Make a QR code from a link, then insert it in the document or save it as a file";

/// What the dialog opens with: the web or mail link at the caret or in the selection, else the
/// selected text (when it can be a code), else a web link on the clipboard, else nothing.
pub fn prefill(app: &WordApp) -> String {
    if let Some(link) = link_at_caret(app) {
        return link;
    }
    let sel = app.session.selected_text();
    let sel = sel.trim();
    if !sel.is_empty() && krub_qr::matrix(sel).is_ok() {
        return sel.to_string();
    }
    app.services.clipboard_text.as_ref().and_then(|f| f()).filter(|t| krub_qr::looks_like_link(t)).map(|t| t.trim().to_string()).unwrap_or_default()
}

/// The web or mail hyperlink on the character at (or just before) the selection's start.
pub fn link_at_caret(app: &WordApp) -> Option<String> {
    let (a, _) = app.session.sel.ordered();
    let para = app.session.doc.para_at(&a)?;
    [a.off, para.prev_boundary(a.off)]
        .into_iter()
        .filter(|off| *off < para.len())
        .find_map(|off| para.props_of_char(off).link.clone().filter(|l| wordcraft_doc::link::is_web_or_mail_link(l)))
}

/// The dialog, opened by `ui.qrCode` (the ribbon, the link's right-click menu) or `ui.dialog`
/// `qrCode`.
pub fn open(app: &WordApp) -> Dialog {
    Dialog::QrCode { form: Box::new(QrForm::new(&prefill(app))) }
}

fn tr(s: &str) -> String {
    tl!(s).to_string()
}

/// Draw the dialog's content and do what was asked; true closes it.
pub fn body(app: &mut WordApp, ui: &mut egui::Ui, form: &mut QrForm) -> bool {
    let look = QrLook { tr: &tr, inches: crate::options::unit() == wordcraft_geom::Unit::Inches, can_copy: true };
    let Some(action) = krub_icons::qr_dialog::body(ui, form, &look) else { return false };
    match action {
        QrAction::Cancel => true,
        QrAction::Insert => {
            let r = app.run("insert.qrCode", insert_params(form));
            if let Err(e) = &r {
                app.status(e.clone());
            }
            r.is_ok()
        }
        QrAction::Copy => {
            if form.copy(ui.ctx()) {
                app.status(tl!("Copied the QR code"));
            }
            false
        }
        QrAction::SavePng => {
            if let Some(bytes) = form.png() {
                let _ = save(app, form.file_name("png"), bytes);
            }
            true
        }
        QrAction::SaveSvg => {
            if let Some(svg) = form.svg() {
                let _ = save(app, form.file_name("svg"), svg.into_bytes());
            }
            true
        }
    }
}

/// `insert.qrCode`'s params for what the form holds.
pub fn insert_params(form: &QrForm) -> Value {
    json!({"text": form.content(), "size": form.size_pt(), "color": form.hex(), "caption": form.caption})
}

/// Hand `bytes` to the browser as a download (web), or write them where the person picks
/// (desktop).
pub fn save(app: &mut WordApp, name: String, bytes: Vec<u8>) -> Result<Value, String> {
    if let Some(d) = &app.services.download {
        return match d(&name, &bytes) {
            Ok(()) => Ok(json!({"downloaded": name, "bytes": bytes.len()})),
            Err(e) => {
                let msg = crate::i18n::fmt(tl!("Couldn't download {name}: {error}"), &[("name", &name), ("error", &e)]);
                app.status(msg.clone());
                Err(msg)
            }
        };
    }
    match app.ask_file(FileDialogRequest::Save { name }, AfterPick::SaveBytes { bytes }) {
        Asked::Done(r) => r,
        Asked::Pending => Ok(json!({"pending": "saveQrCode"})),
        Asked::Busy => Ok(json!({"done": false})),
    }
}

/// Write a saved code to the picked path.
pub fn write(path: &str, bytes: &[u8]) -> Result<Value, String> {
    wordcraft_engine::io::write_file(path, bytes)?;
    Ok(json!({"saved": path, "bytes": bytes.len()}))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> WordApp {
        WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::new()), Default::default())
    }

    #[test]
    fn the_ribbon_opens_the_dialog_prefilled_with_the_link_at_the_caret() {
        let mut a = app();
        a.run("insert.link", json!({"url": "https://khiankrub.pages.dev", "text": "KhianKrub"})).unwrap();
        a.run("caret.left", json!({})).unwrap();
        let r = a.run("ui.qrCode", json!({})).unwrap();
        assert_eq!(r["dialog"], "qrCode");
        let Some(Dialog::QrCode { form }) = &a.dialog else { panic!("no QR dialog") };
        assert_eq!(form.content(), "https://khiankrub.pages.dev");
        // The ribbon's Insert tab has the button.
        assert!(crate::ribbon::line_keys("Insert").contains(&"ui.qrCode"));
    }

    #[test]
    fn insert_adds_one_picture_in_one_undo_step() {
        let mut a = app();
        let form = QrForm::new("https://example.com");
        a.run("insert.qrCode", insert_params(&form)).unwrap();
        assert_eq!(a.session.doc.media.len(), 1);
        assert_eq!(a.session.doc.plain_text(wordcraft_doc::StoryRef::Body).matches("https://example.com").count(), 1);
        a.run("edit.undo", json!({})).unwrap();
        assert!(a.session.doc.media.values().count() <= 1);
        assert_eq!(a.session.doc.plain_text(wordcraft_doc::StoryRef::Body).trim_matches(['\u{FFFC}', '\n']), "");
    }

    #[test]
    fn every_dialog_string_is_in_thai() {
        for s in krub_icons::qr_dialog::STRINGS.iter().chain(&[TITLE, TIP, "QR\nCode", "Make QR Code", "Copied the QR code"]) {
            assert!(crate::i18n::has(crate::i18n::Lang::from_pref("th"), s), "no Thai for {s:?}");
        }
    }
}
