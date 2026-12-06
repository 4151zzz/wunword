//! File › Options (#485): a list of panes on the left (General, Display, Proofing, Save,
//! Language, Accessibility, Advanced, Agents), the chosen pane's settings on the right. Only
//! settings WordCraft carries out are shown. Each pane is one function below, so a new setting
//! goes into its pane's function. Settings agents can change too go through `file.options`; the
//! rest live in [`crate::UiState`] (saved in `ui.json`).

use crate::widgets::SteadyUi;
use std::cell::Cell;

use egui::{RichText, Ui, vec2};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};
use wordcraft_engine::cmd::options::{MAX_WORD_CHARS, PANES};
use wordcraft_geom::Unit;

use crate::WordApp;
use crate::theme::{Tokens, semibold};

thread_local! {
    // The unit dialogs and the ribbon show lengths in: File › Options › Advanced, copied from the
    // session each frame so dialog code without the app can read it.
    static UNIT: Cell<Unit> = const { Cell::new(Unit::Centimeters) };
    // The region's decimal separator (#838).
    static DECIMAL: Cell<char> = const { Cell::new('.') };
}

/// The unit lengths are shown in (File › Options › Advanced › Measurement units, else
/// centimetres).
pub fn unit() -> Unit {
    UNIT.get()
}

/// The decimal separator lengths are written with (the region's: `,` in Poland).
pub fn decimal() -> char {
    DECIMAL.get()
}

/// `pt` in [`unit`], written the region's way (`2,54 cm`).
pub fn length(pt: f32) -> String {
    unit().format_with(pt, decimal())
}

/// Copy the session's settings the UI reads without the app.
pub(crate) fn sync(app: &WordApp) {
    UNIT.set(app.session.units());
    DECIMAL.set(app.session.region().decimal());
}

/// A length field: the unit's suffix, and numbers written and read with the region's decimal
/// separator (`2,54 cm`). Typing either separator works, and so does another unit (`1 in` in a
/// centimetre field).
pub trait MeasureExt {
    fn measure(self, unit: Unit) -> Self;
    /// The same field showing nothing, not even the unit, until a length is typed in: a value
    /// the selected paragraphs differ in.
    fn measure_blank(self, unit: Unit) -> Self;
}

impl MeasureExt for crate::numfield::NumField<'_> {
    fn measure(self, unit: Unit) -> Self {
        let sep = decimal();
        self.suffix(unit.suffix())
            .custom_formatter(move |n, decimals| {
                let s = egui::emath::format_with_decimals_in_range(n, decimals);
                if sep == '.' { s } else { s.replace('.', &sep.to_string()) }
            })
            .custom_parser(move |text| parse_length(text, unit))
    }
    fn measure_blank(self, unit: Unit) -> Self {
        self.custom_formatter(|_, _| String::new()).custom_parser(move |text| parse_length(text, unit))
    }
}

/// A length typed in a field, in `unit`s.
fn parse_length(text: &str, unit: Unit) -> Option<f64> {
    let text: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    wordcraft_geom::parse_measure(&text, unit).map(|pt| f64::from(pt / unit.pt_per_unit()))
}

/// Regions offered in File › Options › Advanced › Region (any locale tag works through
/// `file.options`): Letter and A4 countries, decimal point and decimal comma.
const REGIONS: [&str; 16] =
    ["en-US", "en-CA", "en-GB", "en-AU", "en-IN", "es-MX", "es-ES", "pt-BR", "fr-FR", "de-DE", "it-IT", "pl-PL", "ru-RU", "ja-JP", "zh-CN", "ko-KR"];

/// The units offered, with their names.
pub const UNITS: [(Unit, &str); 5] = [
    (Unit::Inches, "Inches"),
    (Unit::Centimeters, "Centimeters"),
    (Unit::Millimeters, "Millimeters"),
    (Unit::Points, "Points"),
    (Unit::Picas, "Picas"),
];

/// The Options page: the shared KrubOffice layout (`krub_icons::options`), categories on the
/// left and the chosen one's settings on the right.
pub fn page(app: &mut WordApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    ui.label(RichText::new(tl!("Options")).font(semibold(26.0)));
    ui.add_space(16.0);
    let style = krub_icons::options::Style {
        text: t.text,
        icon: t.icon,
        selected: t.checked,
        hover: t.hover,
        border: t.border,
        regular: crate::theme::regular(14.0),
        semibold: semibold(14.0),
        announce: |resp, active, label| resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, active, label)),
    };
    // Agents is reachable by command only (`file.options` with the pane), not from the list.
    if app.ui.options_pane == "agents" {
        agents(ui);
        return;
    }
    let mut current = app.ui.options_pane.clone();
    krub_icons::options::page(
        ui,
        &style,
        &PANES,
        |name| tl!(name).to_string(),
        &mut current,
        |ui, id| match id {
            "display" => display(app, ui),
            "proofing" => proofing(app, ui),
            "save" => save(app, ui),
            "language" => language(app, ui),
            "accessibility" => accessibility(app, ui),
            "advanced" => advanced(app, ui),
            _ => general(app, ui),
        },
    );
    app.ui.options_pane = current;
}

fn section(ui: &mut Ui, title: &str) {
    ui.add_space(6.0);
    ui.label(RichText::new(tl!(title)).font(semibold(15.0)));
    ui.add_space(2.0);
}

fn note(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(tl!(text)).small().weak());
}

/// Change settings through `file.options` (the command agents use).
fn set(app: &mut WordApp, params: Value) {
    if let Err(e) = app.run("file.options", params) {
        app.status(e);
    }
}

/// A checkbox for a `file.options` on/off setting.
fn flag(app: &mut WordApp, ui: &mut Ui, label: &str, key: &str, value: bool) {
    let mut v = value;
    if ui.checkbox(&mut v, tl!(label)).changed() {
        set(app, json!({ key: v }));
    }
}

fn general(app: &mut WordApp, ui: &mut Ui) {
    section(ui, "Interface");
    theme_picker(app, ui);
    band_pickers(app, ui);
    interface_size_picker(app, ui);
    pointer_picker(app, ui);
    side_panels_picker(app, ui);
    if let Some(load) = &app.services.load_system_ui_fonts {
        if ui.button(tl!("Use system interface fonts")).clicked() {
            load();
        }
        ui.label(tl!("Your browser may ask for access to local fonts. Font files stay on this computer."));
    }
    #[cfg(target_arch = "wasm32")]
    if app.services.load_system_ui_fonts.is_none() {
        ui.label(tl!("This browser cannot load system interface fonts. Bundled interface fonts are used."));
    }
    ui.checkbox(&mut app.ui.show_ribbon_tab_numbers, tl!("Show numbers on ribbon tabs"));
    ui.checkbox(&mut app.ui.ribbon_tabs_centered, tl!("Center the ribbon tabs (off: start at the left, as in Word)"));
    ui.checkbox(&mut app.ui.mini_toolbar, tl!("Show the mini toolbar when text is selected"));
    // The same setting as View › Text Boundaries, kept between runs.
    let mut boundaries = app.session.view.text_boundaries;
    if ui.checkbox(&mut boundaries, tl!("Always show text boundaries")).changed() {
        let _ = app.run("view.textBoundaries", json!({"value": boundaries}));
    }
    ui.checkbox(&mut app.ui.font_download_notice, tl!("Tell me where to get a document's missing fonts"));
    let mut dark_page = app.session.view.dark_mode;
    if ui
        .checkbox(&mut dark_page, tl!("Dark page (white text on black)"))
        .on_hover_text(tl!("Show documents with their colours inverted, like View › Switch Modes. Saving, printing and PDFs are unchanged."))
        .changed()
    {
        let _ = app.run("view.darkMode", json!({"value": dark_page}));
    }
    default_app_button(app, ui);
    if app.services.browser_recovery.is_some() {
        ui.add_space(8.0);
        section(ui, "Recovery on this device");
        let mut enabled = app.ui.local_recovery;
        if ui.checkbox(&mut enabled, tl!("Keep recovery drafts on this device")).changed() {
            let _ = app.run("ui.localRecovery", json!({"value": enabled}));
        }
        ui.label(tl!("Drafts stay in this browser. Clearing site data can remove them. On shared devices, discard drafts when finished."));
        ui.label(tl!("Turning recovery off stops new snapshots; existing drafts remain until discarded."));
        if ui.button(tl!("Manage recovery drafts")).clicked() {
            let _ = app.run("ui.recoveryDrafts", json!({}));
        }
    }
    ui.add_space(8.0);
    section(ui, "Start-up");
    let mut start = app.ui.start_screen;
    if ui
        .checkbox(&mut start, tl!("Show the Start screen when KhianKrub starts"))
        .on_hover_text(tl!(
            "On: KhianKrub opens on File › Home, with a blank document, the templates and your recent documents. Off: it opens a blank document."
        ))
        .changed()
    {
        let _ = app.run("ui.startScreen", json!({"value": start}));
    }
    // Only builds that can ask (the desktop app) offer the update check.
    if app.services.latest_release.is_some() {
        let mut check = app.ui.check_updates;
        if ui
            .checkbox(&mut check, tl!("Check for updates when KhianKrub starts"))
            .on_hover_text(tl!("Once a day, KhianKrub asks GitHub whether a newer version has been released, and offers the download. Nothing is sent but the request itself."))
            .changed()
        {
            let _ = app.run("ui.checkUpdates", json!({"value": check}));
        }
    }
    ui.add_space(8.0);
    section(ui, "Personalize");
    egui::Grid::new("options_user").num_columns(2).spacing(vec2(8.0, 6.0)).show(ui, |ui| {
        ui.label(tl!("User name:"));
        let mut n = app.session.author.clone();
        if ui.add(egui::TextEdit::singleline(&mut n).desired_width(260.0)).changed() {
            app.session.author = n;
        }
        ui.end_row();
        ui.label(tl!("Initials:"));
        let mut i = app.session.initials.clone();
        let hint = app.session.user_initials();
        if ui
            .add(
                egui::TextEdit::singleline(&mut i).desired_width(80.0).char_limit(wordcraft_engine::cmd::options::MAX_INITIALS_CHARS).hint_text(hint),
            )
            .changed()
        {
            set(app, json!({"initials": i}));
        }
        ui.end_row();
    });
    note(ui, "New comments and tracked changes are recorded under this name and these initials.");
    ui.add_space(8.0);
    section(ui, "When creating new documents");
    new_document_font(app, ui);
}

/// The sizes the default font size box offers.
const DEFAULT_FONT_SIZES: [f32; 17] = [8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 15.0, 16.0, 18.0, 20.0, 22.0, 24.0, 26.0, 28.0, 36.0, 48.0, 72.0];

/// The font and body text size new blank documents start in (`file.options` `defaultFont`,
/// `defaultFontSize`; Design › Set as Default sets them from a document). Open documents, files
/// and templates keep their own fonts.
fn new_document_font(app: &mut WordApp, ui: &mut Ui) {
    let (font, size) = wordcraft_engine::cmd::options::new_document_font(&app.session);
    let chosen = {
        let (f, z) = app.session.prefs.user_default_font();
        f.is_some() || z.is_some()
    };
    let families = app.previews.families();
    egui::Grid::new("options_new_document_font").num_columns(2).spacing(vec2(8.0, 6.0)).show(ui, |ui| {
        ui.label(tl!("Default font:"));
        egui::ComboBox::from_id_salt("options_default_font").selected_text(font.as_str()).width(220.0).height(320.0).show_ui(ui, |ui| {
            for f in &families {
                if ui.selectable_label(f.eq_ignore_ascii_case(&font), f.as_str()).clicked() {
                    set(app, json!({"defaultFont": f}));
                }
            }
        });
        ui.end_row();
        ui.label(tl!("Font size:"));
        let shown = |v: f32| if v.fract() == 0.0 { format!("{}", v as i32) } else { format!("{v}") };
        egui::ComboBox::from_id_salt("options_default_font_size").selected_text(shown(size)).width(80.0).show_ui(ui, |ui| {
            for v in DEFAULT_FONT_SIZES {
                if ui.selectable_label(v == size, shown(v)).clicked() {
                    set(app, json!({"defaultFontSize": v}));
                }
            }
        });
        ui.end_row();
    });
    if chosen && ui.button(tl!("Use KhianKrub's default font")).clicked() {
        set(app, json!({"defaultFont": "auto", "defaultFontSize": "auto"}));
    }
    note(ui, "Applies to new blank documents. Open documents, files and templates keep their own fonts.");
    note(ui, "A computer without this font shows a similar one in its place.");
}

fn display(app: &mut WordApp, ui: &mut Ui) {
    section(ui, "Formatting marks");
    note(ui, "These marks show even when Show/Hide ¶ is off.");
    let m = app.session.prefs.marks;
    for (label, key, on) in [
        ("Tab characters", "tabs", m.tabs),
        ("Spaces", "spaces", m.spaces),
        ("Paragraph marks", "paragraphs", m.paragraphs),
        ("Hidden text", "hidden", m.hidden),
    ] {
        let mut v = on;
        if ui.checkbox(&mut v, tl!(label)).changed() {
            set(app, json!({"marks": { key: v }}));
        }
    }
    let mut marks = app.session.view.marks;
    if ui.checkbox(&mut marks, tl!("Show all formatting marks")).changed() {
        let _ = app.run("view.marks", json!({"value": marks}));
    }
    ui.add_space(8.0);
    section(ui, "Page display");
    let mut ruler = app.session.view.ruler;
    if ui.checkbox(&mut ruler, tl!("Show rulers")).changed() {
        let _ = app.run("view.ruler", json!({"value": ruler}));
    }
    numeral_picker(app, ui);
    ui.add_space(8.0);
    section(ui, "Printing");
    ui.checkbox(&mut app.ui.print_backgrounds, tl!("Print the page color"));
    ui.checkbox(&mut app.ui.update_fields_before_print, tl!("Update fields before printing"));
}

fn proofing(app: &mut WordApp, ui: &mut Ui) {
    // #476 (AutoCorrect Options…) goes here, at the top.
    section(ui, "Spelling");
    let pr = app.session.prefs.clone();
    flag(app, ui, "Ignore words in capitals", "ignoreUppercase", pr.ignore_uppercase);
    flag(app, ui, "Ignore words with numbers", "ignoreNumbers", pr.ignore_numbers);
    flag(app, ui, "Ignore web and file addresses", "ignoreInternet", pr.ignore_internet);
    ui.add_space(8.0);
    section(ui, "As you type");
    let spelling = app.session.view.proofing;
    flag(app, ui, "Check spelling as you type", "checkSpelling", spelling);
    ui.add_enabled_ui(app.session.view.proofing, |ui| flag(app, ui, "Mark grammar errors as you type", "markGrammar", pr.mark_grammar));
    ui.add_space(8.0);
    section(ui, "Custom dictionary");
    custom_dictionary(app, ui);
    ui.add_space(8.0);
    section(ui, "Dictionaries");
    dictionaries(app, ui);
}

/// Where the spelling dictionaries come from (#1063): a folder searched before the system's
/// usual places, saved with the settings, and the dictionary each language found. An app started
/// from Finder or the Dock doesn't see `WORDCRAFT_DICTIONARIES`, so this is how it finds a
/// dictionary kept in a folder of the user's own.
fn dictionaries(app: &mut WordApp, ui: &mut Ui) {
    let saved = app.session.prefs.dictionaries_folder.clone().unwrap_or_default();
    let id = egui::Id::new("options_dictionaries_folder");
    let mut folder = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| saved.clone());
    ui.label(tl!("Dictionaries folder:"));
    ui.horizontal(|ui| {
        let r = ui.add(egui::TextEdit::singleline(&mut folder).desired_width(320.0).hint_text(tl!("Not set: the system's usual places")));
        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let changed = folder.trim() != saved;
        if ui.add_enabled(changed, egui::Button::new(tl!("Apply"))).clicked() || (enter && changed) {
            let value = if folder.trim().is_empty() { "auto" } else { folder.trim() };
            match app.run("file.options", json!({"dictionariesFolder": value})) {
                // Shown as saved (`~/` expanded).
                Ok(_) => folder = app.session.prefs.dictionaries_folder.clone().unwrap_or_default(),
                Err(e) => app.status(e),
            }
        }
        if ui.add_enabled(!saved.is_empty(), egui::Button::new(tl!("Clear"))).clicked()
            && app.run("file.options", json!({"dictionariesFolder": "auto"})).is_ok()
        {
            folder.clear();
        }
    });
    ui.data_mut(|d| d.insert_temp(id, folder));
    note(ui, "Hunspell .aff and .dic files here (pl_PL, pt_BR, it_IT, hr_HR, tr_TR) are used before the system's.");
    // The dictionary each language found, looked up again after the folder changes.
    let found_id = egui::Id::new("options_dictionaries_found");
    let generation = wordcraft_engine::proof::dictionary_generation();
    let cached = ui.data(|d| d.get_temp::<(u64, Vec<(String, Option<String>)>)>(found_id)).filter(|(g, _)| *g == generation);
    let found = match cached {
        Some((_, f)) => f,
        None => {
            let f: Vec<(String, Option<String>)> = wordcraft_engine::proof::installed_dictionaries()
                .into_iter()
                .map(|(lang, dic)| (language_name(lang).to_string(), dic.map(|d| d.to_string_lossy().into_owned())))
                .collect();
            ui.data_mut(|d| d.insert_temp(found_id, (generation, f.clone())));
            f
        }
    };
    for (language, file) in found {
        let line = match file {
            Some(f) => crate::i18n::fmt(tl!("{language}: {file}"), &[("language", &language), ("file", &f)]),
            None => crate::i18n::fmt(tl!("{language}: no dictionary found"), &[("language", &language)]),
        };
        ui.add(egui::Label::new(RichText::new(line).small()).truncate());
    }
}

/// The interface name of a language with a Hunspell dictionary.
fn language_name(lang: wordcraft_engine::proof::ProofLang) -> &'static str {
    use wordcraft_engine::proof::ProofLang;
    match lang {
        ProofLang::Pl => tl!("Polish"),
        ProofLang::Pt => tl!("Portuguese (Brazil)"),
        ProofLang::It => tl!("Italian"),
        ProofLang::Hr => tl!("Croatian"),
        ProofLang::Tr => tl!("Turkish"),
        ProofLang::Ru => tl!("Russian"),
        ProofLang::Cs => tl!("Czech"),
        // English uses its bundled word list; Bulgarian has no dictionary yet.
        ProofLang::En | ProofLang::Bg | ProofLang::Other => "",
    }
}

/// The custom dictionary: the words Add to Dictionary kept, each with a Remove button, and a
/// field to add one.
fn custom_dictionary(app: &mut WordApp, ui: &mut Ui) {
    let words = wordcraft_engine::proof::user_dictionary();
    if words.is_empty() {
        note(ui, "No words yet. Add to Dictionary on a misspelled word puts it here.");
    }
    egui::ScrollArea::vertical().id_salt("options_dictionary").max_height(180.0).show(ui, |ui| {
        for w in &words {
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(vec2(220.0, 20.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.set_min_width(220.0);
                    ui.add(egui::Label::new(w.as_str()).truncate());
                });
                if ui.small_button(tl!("Remove")).clicked() {
                    set(app, json!({"removeWords": [w]}));
                }
            });
        }
    });
    let id = egui::Id::new("options_dictionary_new");
    let mut word = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_default();
    ui.horizontal(|ui| {
        let r = ui.add(egui::TextEdit::singleline(&mut word).desired_width(220.0).char_limit(MAX_WORD_CHARS).hint_text(tl!("New word")));
        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let w = word.trim().to_string();
        let ok = !w.is_empty() && !w.chars().any(char::is_whitespace);
        if (ui.add_enabled(ok, egui::Button::new(tl!("Add"))).clicked() || (enter && ok)) && app.run("file.options", json!({"addWords": [w]})).is_ok()
        {
            word.clear();
        }
    });
    ui.data_mut(|d| d.insert_temp(id, word));
}

fn save(app: &mut WordApp, ui: &mut Ui) {
    section(ui, "Save documents");
    // The browser can't write to the user's files, so AutoSave can't be turned on there (#176).
    let browser = app.autosave_block() == Some(crate::AutoSaveBlock::Browser);
    let mut autosave = app.autosave && !browser;
    let r = ui.add_enabled(!browser, egui::Checkbox::new(&mut autosave, tl!("AutoSave documents you have saved in KhianKrub")));
    if browser {
        r.on_disabled_hover_text(crate::AutoSaveBlock::Browser.reason());
    } else if r.changed() {
        app.autosave = autosave;
        app.session.autosave = autosave;
    }
    note(ui, "AutoSave writes your changes to the file a moment after you stop typing.");
    ui.add_space(8.0);
    // The open document's `file.privacyOptions` (#1062): saved with it, honoured when it is saved.
    section(ui, "Privacy for this document");
    let settings = &app.session.doc.settings;
    let rows = [
        ("Remove my name from comments, changes and file properties when saving", "removePersonalInfo", settings.remove_personal_info),
        ("Leave out the date and time of comments and tracked changes when saving", "removeDateTime", settings.remove_date_time),
    ];
    for (label, key, value) in rows {
        let mut v = value;
        if ui.checkbox(&mut v, tl!(label)).changed()
            && let Err(e) = app.run("file.privacyOptions", json!({ key: v }))
        {
            app.status(e);
        }
    }
    note(ui, "The document you are editing keeps the names and dates; only the saved file leaves them out.");
    ui.add_space(8.0);
    // The open document's `file.embedFonts`: saved with it, honoured when it is saved as .docx.
    section(ui, "Preserve fidelity when sharing this document");
    let settings = &app.session.doc.settings;
    let (embed, subset, system) = (settings.embed_fonts, settings.embed_subset, settings.embed_system_fonts);
    let mut v = embed;
    if ui.checkbox(&mut v, tl!("Embed fonts in the file")).changed()
        && let Err(e) = app.run("file.embedFonts", json!({"embed": v}))
    {
        app.status(e);
    }
    ui.indent("embed_fonts_options", |ui| {
        let mut v = subset;
        if ui
            .add_enabled(embed, egui::Checkbox::new(&mut v, tl!("Embed only the characters used in the document (best for reducing file size)")))
            .changed()
            && let Err(e) = app.run("file.embedFonts", json!({"subset": v}))
        {
            app.status(e);
        }
        // Shown the way Word asks it: checked leaves the common system fonts out.
        let mut leave_out = !system;
        if ui.add_enabled(embed, egui::Checkbox::new(&mut leave_out, tl!("Do not embed common system fonts"))).changed()
            && let Err(e) = app.run("file.embedFonts", json!({"systemFonts": !leave_out}))
        {
            app.status(e);
        }
    });
    note(
        ui,
        "People who open the document see its text in the fonts you used, even without them installed. A font whose licence doesn't allow embedding is left out.",
    );
    if cfg!(target_arch = "wasm32") {
        note(ui, "In the browser, only the fonts that come with KhianKrub and fonts embedded in documents you opened can be embedded.");
    }
}

fn language(app: &mut WordApp, ui: &mut Ui) {
    section(ui, "Interface language");
    language_picker(app, ui);
    // #414 (detect the document's language) goes here.
    ui.add_space(8.0);
    section(ui, "Proofing language");
    note(ui, "Spelling and grammar are checked in English (United States).");
}

fn accessibility(app: &mut WordApp, ui: &mut Ui) {
    use wordcraft_engine::speech::{MAX_RATE, MIN_RATE};
    section(ui, "Visual effects");
    animations_picker(app, ui);
    ui.add_space(8.0);
    section(ui, "Read Aloud");
    let mut rate = app.session.read_aloud.rate();
    ui.horizontal(|ui| {
        ui.label(tl!("Speed"));
        let r = ui.add(egui::Slider::new(&mut rate, MIN_RATE..=MAX_RATE).step_by(0.05).custom_formatter(|v, _| format!("{v:.2}×")));
        if r.changed() {
            let _ = app.run("readAloud.speed", json!({"value": rate}));
        }
    });
    let mut skip = app.session.read_aloud.skip_citations;
    if ui.checkbox(&mut skip, tl!("Skip citations & bibliography")).changed() {
        let _ = app.run("readAloud.skipCitations", json!({"value": skip}));
    }
}

fn advanced(app: &mut WordApp, ui: &mut Ui) {
    section(ui, "Editing");
    let pr = app.session.prefs.clone();
    flag(app, ui, "Typing replaces selected text", "typingReplacesSelection", pr.typing_replaces_selection);
    flag(app, ui, "Use the Insert key to switch overtype on and off", "insertKeyOvertype", pr.insert_key_overtype);
    flag(app, ui, "Overtype (typing replaces the characters after the caret)", "overtype", pr.overtype);
    let mut guides = app.ui.alignment_guides;
    if ui
        .checkbox(&mut guides, tl!("Show alignment guides when moving pictures and shapes"))
        .on_hover_text(tl!("Moved objects snap to the page's edges and centre, the margins and other objects. Hold Alt to move freely."))
        .changed()
    {
        let _ = app.run("ui.alignmentGuides", json!({"value": guides}));
    }
    ui.add_space(8.0);
    section(ui, "Display");
    let mut remember = app.ui.remember_recent;
    if ui
        .checkbox(&mut remember, tl!("Remember recently opened documents"))
        .on_hover_text(tl!("Off, File › Home and Open list no documents, and the list is cleared."))
        .changed()
    {
        let _ = app.run("ui.rememberRecent", json!({"value": remember}));
    }
    egui::Grid::new("options_display").num_columns(2).spacing(vec2(8.0, 6.0)).show(ui, |ui| {
        ui.label(tl!("Recent documents to show:"));
        let mut n = app.ui.recent_shown();
        if ui.add(crate::numfield::NumField::new(&mut n).range(0..=crate::MAX_RECENT).speed(0.2)).changed() {
            app.ui.recent_count = n;
        }
        ui.end_row();
        ui.label(tl!("Measurement units:"));
        // The user's choice, else centimetres (UNITS.1): Automatic shows "Automatic (Centimeters)".
        let units = app.session.units();
        let auto = app.session.prefs.units.is_none();
        let name = UNITS.iter().find(|(u, _)| *u == units).map_or("Inches", |(_, n)| n);
        let shown = if auto { format!("{} ({})", tl!("Automatic"), tl!(name)) } else { tl!(name).to_string() };
        egui::ComboBox::from_id_salt("options_units").selected_text(shown).width(200.0).show_ui(ui, |ui| {
            if ui.steady_label(auto, tl!("Automatic")).clicked() {
                set(app, json!({"units": "auto"}));
            }
            for (u, label) in UNITS {
                if ui.steady_label(!auto && units == u, tl!(label)).clicked() {
                    set(app, json!({"units": u}));
                }
            }
        });
        ui.end_row();
        // The region new documents' paper and the decimal separator follow; Automatic is the
        // system's (#838). Units no longer follow it (UNITS.1).
        ui.label(tl!("Region:"));
        let chosen = app.session.prefs.region.clone();
        let system = &app.session.system_region;
        let system_tag = if system.territory.is_empty() { system.language.clone() } else { format!("{}-{}", system.language, system.territory) };
        let automatic = crate::i18n::fmt(tl!("Automatic ({region})"), &[("region", system_tag.as_str())]);
        let shown = chosen.clone().unwrap_or_else(|| automatic.clone());
        egui::ComboBox::from_id_salt("options_region").selected_text(shown).width(200.0).show_ui(ui, |ui| {
            if ui.steady_label(chosen.is_none(), automatic.as_str()).clicked() {
                set(app, json!({"region": "auto"}));
            }
            for tag in REGIONS {
                if ui.steady_label(chosen.as_deref() == Some(tag), tag).clicked() {
                    set(app, json!({"region": tag}));
                }
            }
        });
        ui.end_row();
    });
    let mut keytips = app.ui.keytips_enabled;
    if ui.checkbox(&mut keytips, tl!("Show KeyTips (Alt or F10)")).changed() {
        let _ = app.run("ui.keytips", json!({"value": keytips}));
    }
    ui.add_space(8.0);
    section(ui, "Animation");
    let mut caret = app.ui.caret_animation;
    if ui
        .checkbox(&mut caret, tl!("Animate the caret (it glides and fades)"))
        .on_hover_text(tl!(
            "On: the caret glides to its new place when you type or use the arrow keys, and its blink fades. Off: it jumps and blinks on and off."
        ))
        .changed()
    {
        let _ = app.run("ui.caretAnimation", json!({"value": caret}));
    }
    ui.add_space(8.0);
    section(ui, "Customize");
    ui.horizontal(|ui| {
        ui.label(tl!("Keyboard shortcuts:"));
        if ui.button(tl!("Customize…")).clicked() {
            let _ = app.run("tools.customizeKeyboard", json!({}));
        }
    });
    ui.horizontal(|ui| {
        ui.label(tl!("Ribbon and Quick Access Toolbar:"));
        if ui.button(tl!("Customize…")).clicked() {
            let _ = app.run("tools.customizeRibbon", json!({}));
        }
    });
}

fn agents(ui: &mut Ui) {
    section(ui, "Agents");
    ui.label(tl!("Every command is available to scripts and AI agents: run `wordcraft-cli mcp` for an MCP server, or start the app with `--control <port>` for the JSON control channel."));
}

/// Interface theme: Light, Dark, or follow the system's appearance (#115).
fn theme_picker(app: &mut WordApp, ui: &mut Ui) {
    use crate::theme::Appearance;
    ui.horizontal(|ui| {
        ui.label(tl!("Interface theme:"));
        egui::ComboBox::from_id_salt("interface_theme").selected_text(tl!(app.ui.theme.label())).width(220.0).show_ui(ui, |ui| {
            for a in Appearance::ALL {
                if ui.steady_label(app.ui.theme == a, tl!(a.label())).clicked() {
                    let _ = app.run("ui.theme", json!({"value": a.code()}));
                }
            }
        });
    });
}

/// The band at the top: its colour and a faint Thai motif, each item shown with a sample.
fn band_pickers(app: &mut WordApp, ui: &mut Ui) {
    use crate::theme::{BandColor, BandMotif};
    let dark = crate::theme::Tokens::get(ui.ctx()).dark;
    let color = app.ui.band_color;
    let shade = |c: BandColor| if dark { c.dark() } else { c.light() };
    // A small band-coloured tile before a picker item's name, with the motif on it.
    let sample = |ui: &mut Ui, c: BandColor, m: BandMotif| {
        let (r, _) = ui.allocate_exact_size(vec2(44.0, 18.0), egui::Sense::hover());
        ui.painter().rect_filled(r, 3.0, shade(c));
        crate::band_motifs::paint_sample(&ui.painter().with_clip_rect(r), r, m);
    };
    ui.horizontal(|ui| {
        ui.label(tl!("Top band colour:"));
        egui::ComboBox::from_id_salt("band_color").selected_text(tl!(color.label())).width(220.0).show_ui(ui, |ui| {
            for c in BandColor::ALL {
                let resp = ui
                    .horizontal(|ui| {
                        sample(ui, c, BandMotif::None);
                        ui.steady_label(color == c, tl!(c.label()))
                    })
                    .inner;
                if resp.clicked() {
                    let _ = app.run("ui.bandColor", json!({"value": c.code()}));
                }
            }
        });
    });
    let motif = app.ui.band_motif;
    ui.horizontal(|ui| {
        ui.label(tl!("Background:"));
        egui::ComboBox::from_id_salt("band_motif").selected_text(tl!(motif.label())).width(220.0).show_ui(ui, |ui| {
            for m in BandMotif::ALL {
                let resp = ui
                    .horizontal(|ui| {
                        sample(ui, color, m);
                        ui.steady_label(motif == m, tl!(m.label()))
                    })
                    .inner;
                if resp.clicked() {
                    let _ = app.run("ui.bandMotif", json!({"value": m.code()}));
                }
            }
        });
    });
}

/// Interface size (#475, #822): Auto, which keeps the system's display scale and shows the size it
/// draws at, or an absolute size, so "100%" means one screen pixel per point.
fn interface_size_picker(app: &mut WordApp, ui: &mut Ui) {
    use crate::theme::InterfaceSize;
    let size = app.ui.interface_size;
    let native = ui.ctx().native_pixels_per_point().unwrap_or(1.0);
    let auto = crate::i18n::fmt(tl!("Auto ({percent}%)"), &[("percent", &InterfaceSize::AUTO.drawn_percent(native).to_string())]);
    let selected = size.percent().map_or_else(|| auto.clone(), |pct| format!("{pct}%"));
    ui.horizontal(|ui| {
        ui.label(tl!("Interface size:"));
        egui::ComboBox::from_id_salt("interface_size").selected_text(selected).width(220.0).show_ui(ui, |ui| {
            if ui.steady_label(size.is_auto(), auto).clicked() {
                let _ = app.run("ui.interfaceSize", json!({"value": "auto"}));
            }
            for pct in InterfaceSize::PRESETS {
                if ui.steady_label(size.percent() == Some(pct), format!("{pct}%")).clicked() {
                    let _ = app.run("ui.interfaceSize", json!({"percent": pct}));
                }
            }
        });
    });
    ui.label(
        RichText::new(tl!(
            "Makes the ribbon, menus and dialogs larger or smaller. Auto follows your system's display scaling; 100% is one screen pixel per point. Document zoom is separate."
        ))
        .small()
        .weak(),
    );
}

/// Which side Navigation and the side panel sit on (owner, 2026-11-30: SIDE.1).
fn side_panels_picker(app: &mut WordApp, ui: &mut Ui) {
    const CHOICES: [(bool, &str); 2] = [(false, "Navigation left, side panel right"), (true, "Side panel left, Navigation right")];
    let swapped = app.ui.panels_swapped;
    let selected = tl!(CHOICES[usize::from(swapped)].1);
    ui.horizontal(|ui| {
        ui.label(tl!("Side panels:"));
        egui::ComboBox::from_id_salt("side_panels").selected_text(selected).width(260.0).show_ui(ui, |ui| {
            for (value, label) in CHOICES {
                if ui.steady_label(swapped == value, tl!(label)).clicked() {
                    app.ui.panels_swapped = value;
                }
            }
        });
    });
    ui.label(RichText::new(tl!("The side panel shows Text, Page, the selected object and tools such as Comments.")).small().weak());
    startup_panels_picker(app, ui);
}

/// Which side panels show when the app starts (owner, 2026-11-30: SIDE.2). A change shows its
/// effect at once.
fn startup_panels_picker(app: &mut WordApp, ui: &mut Ui) {
    use crate::StartupPanels;
    let current = app.ui.startup_panels;
    ui.horizontal(|ui| {
        ui.label(tl!("Show at start:"));
        egui::ComboBox::from_id_salt("startup_panels").selected_text(tl!(current.label())).width(260.0).show_ui(ui, |ui| {
            for value in StartupPanels::ALL {
                if ui.steady_label(current == value, tl!(value.label())).clicked() && value != current {
                    app.ui.startup_panels = value;
                    crate::panes::show_panels(app, ui.ctx(), value, false);
                }
            }
        });
    });
    note(ui, "You can still show or hide each panel with the buttons at the top.");
}

/// The mouse pointer's arrow: the system's or one of KrubOffice's eight pictures, each shown
/// beside its name.
fn pointer_picker(app: &mut WordApp, ui: &mut Ui) {
    use crate::pointer::Pointer;
    let current = app.ui.pointer;
    ui.horizontal(|ui| {
        ui.label(tl!("Mouse pointer:"));
        current.preview(ui, 20.0);
        let width = crate::pointer::picker_width(ui, 20.0, Pointer::ALL.map(|p| tl!(p.label())));
        egui::ComboBox::from_id_salt("mouse_pointer").selected_text(tl!(current.label())).width(width).show_ui(ui, |ui| {
            ui.set_min_width(ui.available_width());
            for p in Pointer::ALL {
                let row = ui.horizontal(|ui| {
                    p.preview(ui, 20.0);
                    ui.steady_label(current == p, tl!(p.label()))
                });
                if row.inner.clicked() {
                    let _ = app.run("ui.pointer", json!({"value": p.code()}));
                }
            }
        });
    });
    note(ui, "Changes only the arrow. The pointers for typing text, links and resizing stay the system's.");
}

/// Animation effects: on, off, or follow the system's setting (the default). Under "Use system
/// setting" a line says what the system reports, so it is plain what the choice comes to here.
fn animations_picker(app: &mut WordApp, ui: &mut Ui) {
    use crate::theme::Animations;
    ui.horizontal(|ui| {
        ui.label(tl!("Animation effects:"));
        egui::ComboBox::from_id_salt("animation_effects").selected_text(tl!(app.ui.animations.label())).width(220.0).show_ui(ui, |ui| {
            for a in Animations::ALL {
                if ui.steady_label(app.ui.animations == a, tl!(a.label())).clicked() {
                    let _ = app.run("ui.animations", json!({"value": a.code()}));
                }
            }
        });
    });
    note(ui, "Smooth scrolling and zooming, and menus and buttons that fade in. Off shows every change at once.");
    if app.ui.animations == Animations::System {
        let reported = match app.system_animations() {
            Some(true) => "Your system has animation effects turned on.",
            Some(false) => "Your system has animation effects turned off.",
            None => "Your system doesn't report an animation setting, so animation effects stay on.",
        };
        note(ui, reported);
    }
}

/// Interface language: follow the system (the default) or pick one (#8).
fn language_picker(app: &mut WordApp, ui: &mut Ui) {
    use crate::i18n::{AUTO, Lang};
    let system = crate::i18n::system_lang();
    let auto_label = crate::i18n::fmt(tl!("Automatic ({language})"), &[("language", system.name())]);
    let current = if app.ui.language == AUTO { auto_label.clone() } else { Lang::from_pref(&app.ui.language).name().to_string() };
    ui.horizontal(|ui| {
        ui.label(tl!("Interface language:"));
        egui::ComboBox::from_id_salt("interface_language").selected_text(current).width(220.0).show_ui(ui, |ui| {
            if ui.selectable_label(app.ui.language == AUTO, auto_label.as_str()).clicked() {
                let _ = app.run("ui.language", json!({"value": AUTO}));
            }
            for lang in Lang::all() {
                if ui.selectable_label(app.ui.language == lang.code(), lang.name()).clicked() {
                    let _ = app.run("ui.language", json!({"value": lang.code()}));
                }
            }
        });
    });
    ui.label(RichText::new(tl!("Automatic follows your system's language. Menus and commands change; your documents don't.")).small().weak());
}

/// Deserialize `input` over `T`'s defaults one setting at a time: a value of the wrong type is
/// dropped (its default stays) instead of failing the whole read. Objects nest (`editing`).
pub fn lenient<T: Serialize + DeserializeOwned + Default>(input: &Value) -> T {
    let mut base = serde_json::to_value(T::default()).unwrap_or(Value::Null);
    if base.is_object() {
        overlay::<T>(&mut base, &mut Vec::new(), input, 0);
    }
    serde_json::from_value(base).unwrap_or_default()
}

/// The object at `path` inside `root`.
fn object_at<'a>(root: &'a mut Value, path: &[String]) -> Option<&'a mut Map<String, Value>> {
    let mut v = root;
    for k in path {
        v = v.as_object_mut()?.get_mut(k)?;
    }
    v.as_object_mut()
}

fn overlay<T: DeserializeOwned>(root: &mut Value, path: &mut Vec<String>, input: &Value, depth: usize) {
    let Some(map) = input.as_object() else { return };
    for (k, v) in map {
        let Some(parent) = object_at(root, path) else { return };
        let old = parent.get(k).cloned();
        if depth < 4 && v.is_object() && old.as_ref().is_some_and(Value::is_object) {
            path.push(k.clone());
            overlay::<T>(root, path, v, depth + 1);
            path.pop();
            continue;
        }
        parent.insert(k.clone(), v.clone());
        if serde_json::from_value::<T>(root.clone()).is_err()
            && let Some(parent) = object_at(root, path)
        {
            match old {
                Some(o) => parent.insert(k.clone(), o),
                None => parent.remove(k),
            };
        }
    }
}

/// File ▸ Options ▸ General: make WordCraft the default app for Word documents (#295). Only where
/// the host can (`Services::make_default_app`: Windows opens Default apps, Linux and BSD use
/// `xdg-mime`); macOS shows how to do it in Finder, the web shows nothing.
fn default_app_button(app: &mut WordApp, ui: &mut Ui) {
    if app.services.make_default_app.is_some() {
        let hint = if cfg!(target_os = "windows") {
            tl!("Opens Settings › Default apps, where you choose KhianKrub for .docx and the other document types.")
        } else {
            tl!("Opens .docx, .doc, .rtf and .odt files and Word templates with KhianKrub from now on.")
        };
        if ui.button(tl!("Make KhianKrub the default for Word documents…")).on_hover_text(hint).clicked() {
            // Straight to the hook, not through `run`: only a click may change system defaults.
            let _ = app.make_default_app();
        }
    } else if cfg!(target_os = "macos") {
        ui.label(
            egui::RichText::new(tl!("To open Word documents with KhianKrub by default: select one in Finder, choose File › Get Info, pick KhianKrub under Open with, then click Change All."))
                .small()
                .weak(),
        );
    }
}

/// File ▸ Options ▸ Numerals: how digits look on screen (display only, like Word's
/// File › Options › Advanced › Numeral).
fn numeral_picker(app: &mut WordApp, ui: &mut Ui) {
    use wordcraft_layout::NumeralMode;
    ui.horizontal(|ui| {
        ui.label(tl!("Numerals:"));
        let mut sel = app.session.view.numeral;
        egui::ComboBox::from_id_salt("numerals").selected_text(tl!(sel.label())).width(220.0).show_ui(ui, |ui| {
            for m in [NumeralMode::Arabic, NumeralMode::Hindi, NumeralMode::Context, NumeralMode::System] {
                ui.steady_value(&mut sel, m, tl!(m.label()));
            }
        });
        if sel != app.session.view.numeral {
            let _ = app.run("view.numeral", json!({ "value": sel }));
        }
    });
}

#[cfg(test)]
mod tests {
    use egui_kittest::kittest::Queryable;
    use serde_json::json;
    use wordcraft_geom::Unit;

    use super::{decimal, length, unit};

    use crate::theme::Appearance;
    use crate::{Services, UiState, WordApp};

    fn app() -> WordApp {
        WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::new()), Services::default())
    }

    /// The Language page offers the interface language (English or Thai) above the proofing language.
    #[test]
    fn language_page_offers_the_interface_language() {
        let mut a = app();
        a.run("ui.backstage", json!({"value": true, "page": "options"})).unwrap();
        a.ui.options_pane = "language".into();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1440.0, 900.0)).build_ui_state(
            |ui, app: &mut WordApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            a,
        );
        h.run_steps(4);
        assert!(h.query_by_label("Proofing language").is_some(), "the Language page is showing");
        assert!(h.query_by_label("Interface language").is_some());
    }

    /// File › Options settings come back after a restart, and a `ui.json` with a wrong value in
    /// one setting keeps every other setting (#485).
    #[test]
    fn options_survive_a_restart_and_junk_in_ui_json() {
        let mut a = app();
        a.run(
            "file.options",
            json!({"initials": "VK", "units": "centimeters", "typingReplacesSelection": false, "marks": {"tabs": true}, "ignoreNumbers": false, "addWords": ["zqxoptionsword"]}),
        )
        .unwrap();
        a.ui.recent_count = 30;
        a.ui.print_backgrounds = true;
        assert!(a.ui.show_ribbon_tab_numbers);
        a.ui.show_ribbon_tab_numbers = false;
        assert!(a.ui.ribbon_tabs_centered, "centred by default");
        a.ui.ribbon_tabs_centered = false;
        assert!(!a.ui.panels_swapped, "Navigation on the left by default");
        a.ui.panels_swapped = true;
        assert_eq!(a.ui.startup_panels, crate::StartupPanels::SidePanelOnly, "side panel only by default");
        a.ui.startup_panels = crate::StartupPanels::NavigationOnly;
        let saved = serde_json::to_vec(&a.prefs()).unwrap();
        assert!(String::from_utf8_lossy(&saved).contains(r#""startupPanels":"navigationOnly""#));
        let mut b = app();
        b.apply_prefs(UiState::from_json(&saved).unwrap());
        assert_eq!(b.session.prefs, a.session.prefs);
        assert_eq!(b.session.prefs.units, Some(Unit::Centimeters));
        assert_eq!(b.session.initials, "VK");
        assert_eq!((b.ui.recent_count, b.ui.print_backgrounds), (30, true));
        assert!(!b.ui.show_ribbon_tab_numbers);
        assert!(!b.ui.ribbon_tabs_centered);
        assert!(b.ui.panels_swapped);
        assert_eq!(b.ui.startup_panels, crate::StartupPanels::NavigationOnly);
        assert!(wordcraft_engine::proof::user_dictionary().contains(&"zqxoptionsword".to_string()));

        let junk = br#"{"theme": "dark", "recentCount": "lots", "printBackgrounds": 7, "optionsPane": ["x"], "dark": true,
            "editing": {"measurementUnits": "furlongs", "typingReplacesSelection": false, "marks": {"tabs": "yes", "spaces": true}}}"#;
        let ui = UiState::from_json(junk).unwrap();
        assert_eq!(ui.theme, Appearance::Dark);
        assert_eq!((ui.recent_count, ui.print_backgrounds, ui.options_pane.as_str()), (12, false, "general"));
        assert_eq!(ui.legacy_dark, Some(true));
        assert!(ui.show_ribbon_tab_numbers, "old settings keep the default");
        assert!(ui.ribbon_tabs_centered, "old settings keep the tabs centred");
        assert!(!ui.panels_swapped, "old settings keep Navigation on the left");
        assert_eq!(ui.startup_panels, crate::StartupPanels::SidePanelOnly, "old settings start with the side panel only");
        let odd = UiState::from_json(br#"{"startupPanels": "everything", "panelsSwapped": true}"#).unwrap();
        assert_eq!((odd.startup_panels, odd.panels_swapped), (crate::StartupPanels::SidePanelOnly, true), "an unknown value is dropped");
        assert_eq!(ui.editing.units, None);
        assert!(!ui.editing.typing_replaces_selection);
        assert!(ui.editing.marks.spaces && !ui.editing.marks.tabs);
        assert!(UiState::from_json(b"[1, 2]").is_none() && UiState::from_json(b"not json").is_none());
    }

    /// The dictionaries folder (#1063) is saved with the settings and searched again after a
    /// restart, before any document is checked.
    #[test]
    fn the_dictionaries_folder_survives_a_restart() {
        let dir = std::env::temp_dir().join(format!("wc-ui-dictionaries-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut a = app();
        a.run("file.options", json!({"dictionariesFolder": dir.to_string_lossy()})).unwrap();
        let saved = serde_json::to_vec(&a.prefs()).unwrap();
        wordcraft_engine::proof::hunspell::set_dictionary_dir(None);
        let mut b = app();
        b.apply_prefs(UiState::from_json(&saved).unwrap());
        assert_eq!(b.session.prefs.dictionaries_folder.as_deref(), Some(dir.to_string_lossy().as_ref()));
        assert_eq!(wordcraft_engine::proof::hunspell::search_dirs(None).first(), Some(&dir), "searched first");
    }

    /// Settings saved before #838 kept the unit under `editing.units` (default inches): a unit
    /// the user chose carries over to `measurementUnits`; inches, junk or a newer value don't.
    #[test]
    fn a_unit_chosen_before_regions_survives_the_rename() {
        let editing = |json: &str| UiState::from_json(format!(r#"{{"editing": {json}}}"#).as_bytes()).unwrap().editing.units;
        assert_eq!(editing(r#"{"units": "centimeters"}"#), Some(Unit::Centimeters));
        assert_eq!(editing(r#"{"units": "picas", "overtype": true}"#), Some(Unit::Picas));
        assert_eq!(editing(r#"{"units": "inches"}"#), None);
        assert_eq!(editing(r#"{"units": "furlongs"}"#), None);
        assert_eq!(editing(r#"{"units": 7}"#), None);
        assert_eq!(editing(r#"{"units": "millimeters", "measurementUnits": "points"}"#), Some(Unit::Points));
        assert_eq!(editing(r#"{"units": "millimeters", "measurementUnits": null}"#), None);
        assert_eq!(editing("{}"), None);
        let mut a = app();
        a.apply_prefs(UiState::from_json(br#"{"editing": {"units": "millimeters"}}"#).unwrap());
        assert_eq!(a.session.units(), Unit::Millimeters);
        // Saved again, it's under the new key.
        let saved = serde_json::to_value(a.prefs()).unwrap();
        assert_eq!(saved["editing"]["measurementUnits"], "millimeters");
    }

    /// `file.options` opens the page at a pane; the pane list switches panes, and their
    /// checkboxes change the settings (#485).
    #[test]
    fn options_panes_open_and_change_settings() {
        let mut a = app();
        a.run("file.options", json!({"pane": "display"})).unwrap();
        assert!(a.ui.backstage);
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1440.0, 900.0)).build_ui_state(
            |ui, app: &mut WordApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            a,
        );
        h.run_steps(4);
        h.get_by_label("Spaces").click();
        h.run_steps(2);
        assert!(h.state().session.prefs.marks.spaces, "Display › Spaces");
        h.get_by_label("Proofing").click();
        h.run_steps(4);
        assert_eq!(h.state().ui.options_pane, "proofing");
        h.get_by_label("Ignore words in capitals").click();
        h.run_steps(2);
        assert!(!h.state().session.prefs.ignore_uppercase);
        // #1063: the dictionaries folder and the dictionary each language found.
        assert!(h.query_by_label("Dictionaries folder:").is_some());
        assert!(h.query_by_label_contains("Polish: ").is_some(), "the Polish dictionary's line");
        h.get_by_label("Advanced").click();
        h.run_steps(4);
        h.get_by_label("Typing replaces selected text").click();
        h.run_steps(2);
        assert!(!h.state().session.prefs.typing_replaces_selection);
        assert!(h.query_by_label("Measurement units:").is_some());
    }

    /// File › Options › General › Show at start (SIDE.2): picking a choice saves it and shows the
    /// panels it names at once.
    #[test]
    fn show_at_start_applies_at_once() {
        let mut a = app();
        a.run("file.options", json!({"pane": "general"})).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1440.0, 900.0)).build_ui_state(
            |ui, app: &mut WordApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            a,
        );
        h.run_steps(4);
        assert!(h.query_by_label("Show at start:").is_some());
        let combo = |h: &egui_kittest::Harness<'_, WordApp>, value: &str| {
            h.get_by(|n| n.role() == egui::accesskit::Role::ComboBox && n.value().as_deref() == Some(value)).click();
        };
        combo(&h, "Side panel only (default)");
        h.run_steps(3);
        h.get_by_label("Navigation and side panel").click();
        h.run_steps(3);
        assert_eq!(h.state().ui.startup_panels, crate::StartupPanels::Both);
        assert!(h.state().session.view.nav_pane && !crate::panes::right_collapsed(&h.ctx), "both show now");
        combo(&h, "Navigation and side panel");
        h.run_steps(3);
        h.get_by_label("No panels").click();
        h.run_steps(3);
        assert_eq!(h.state().ui.startup_panels, crate::StartupPanels::None);
        assert!(!h.state().session.view.nav_pane && crate::panes::right_collapsed(&h.ctx), "neither shows now");
    }

    /// File › Options › Save › Privacy (#1062): the checkboxes are the document's
    /// `file.privacyOptions` settings, and an undoable change like any other.
    #[test]
    fn save_privacy_checkboxes_set_the_privacy_options() {
        let mut a = app();
        a.run("file.options", json!({"pane": "save"})).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1440.0, 900.0)).build_ui_state(
            |ui, app: &mut WordApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            a,
        );
        h.run_steps(4);
        assert!(h.query_by_label("Privacy for this document").is_some(), "the section is there");
        h.get_by_label("Remove my name from comments, changes and file properties when saving").click();
        h.run_steps(4);
        assert!(h.state().session.doc.settings.remove_personal_info);
        assert!(!h.state().session.doc.settings.remove_date_time);
        h.get_by_label("Leave out the date and time of comments and tracked changes when saving").click();
        h.run_steps(4);
        let privacy = h.state_mut().session.run("file.privacy", &json!({})).unwrap();
        assert_eq!(privacy, json!({"removePersonalInfo": true, "removeDateTime": true}));
        h.get_by_label("Remove my name from comments, changes and file properties when saving").click();
        h.run_steps(4);
        assert!(!h.state().session.doc.settings.remove_personal_info, "and off again");
    }

    /// File › Options › Accessibility › Animation effects: Use system setting (the default), On
    /// or Off, with a line saying what the system's own setting is while it is followed.
    #[test]
    fn animation_effects_is_an_accessibility_option() {
        use crate::theme::Animations;
        let services = Services { animations_enabled: Some(Box::new(|| Some(false))), ..Default::default() };
        let mut a = WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::new()), services);
        a.run("file.options", json!({"pane": "accessibility"})).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1440.0, 900.0)).build_ui_state(
            |ui, app: &mut WordApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            a,
        );
        h.run_steps(4);
        assert_eq!(h.state().ui.animations, Animations::System);
        assert!(h.query_by_label("Animation effects:").is_some());
        assert!(h.query_by_label("Your system has animation effects turned off.").is_some());
        assert!(!h.state().animations_on());
        h.get_by_role(egui::accesskit::Role::ComboBox).click();
        h.run_steps(4);
        h.get_by_label("On").click();
        h.run_steps(4);
        assert_eq!(h.state().ui.animations, Animations::On);
        assert!(h.state().animations_on());
        assert!(h.query_by_label("Your system has animation effects turned off.").is_none(), "only said while the system is followed");
    }

    /// File › Options › General › Start-up (#766): the checkbox is the `ui.startScreen` setting.
    #[test]
    fn general_start_up_turns_the_start_screen_off_and_on() {
        let mut a = app();
        a.run("file.options", json!({"pane": "general"})).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1440.0, 900.0)).build_ui_state(
            |ui, app: &mut WordApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            a,
        );
        h.run_steps(4);
        assert!(h.query_by_label("Start-up").is_some(), "the section is there");
        h.get_by_label("Show the Start screen when KhianKrub starts").click();
        h.run_steps(4);
        assert!(!h.state().ui.start_screen, "the checkbox turns it off");
        h.get_by_label("Show the Start screen when KhianKrub starts").click();
        h.run_steps(4);
        assert!(h.state().ui.start_screen, "and on again");
    }

    /// File › Options › Advanced › Editing: the alignment guides checkbox is the
    /// `ui.alignmentGuides` setting.
    #[test]
    fn advanced_alignment_guides_checkbox_turns_snapping_off_and_on() {
        let mut a = app();
        a.run("file.options", json!({"pane": "advanced"})).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1440.0, 900.0)).build_ui_state(
            |ui, app: &mut WordApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            a,
        );
        h.run_steps(4);
        let label = "Show alignment guides when moving pictures and shapes";
        h.get_by_label(label).click();
        h.run_steps(4);
        assert!(!h.state().ui.alignment_guides, "the checkbox turns them off");
        h.get_by_label(label).click();
        h.run_steps(4);
        assert!(h.state().ui.alignment_guides, "and on again");
    }

    /// #838: in a Polish region the Page Setup margins read `2,54 cm` (the region's unit and
    /// decimal comma), a typed `3,5` or `1 in` is understood, and the Options page shows the
    /// region's unit until the user picks another.
    #[test]
    fn length_fields_follow_the_region() {
        let mut a = app();
        a.run("file.options", json!({"region": "pl-PL"})).unwrap();
        a.run("file.new", json!({})).unwrap();
        assert_eq!(wordcraft_geom::paper_name(a.session.doc.last_section.page_w, a.session.doc.last_section.page_h), Some("A4"));
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1440.0, 900.0)).build_ui_state(
            |ui, app: &mut WordApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            a,
        );
        h.run_steps(2);
        // The dialog reads the unit when it opens, after a frame has picked up the region.
        h.state_mut().run("ui.dialog", json!({"name": "pageSetup"})).unwrap();
        h.run_steps(4);
        assert_eq!((unit(), decimal()), (Unit::Centimeters, ','));
        assert_eq!(length(72.0), "2,54 cm");
        // A text box shows its value on the box and on the text inside it: count the boxes.
        let boxes =
            h.query_all_by_value("2,54 cm").filter(|n| egui_kittest::kittest::NodeT::accesskit_node(n).role() == egui::accesskit::Role::TextInput);
        assert_eq!(boxes.count(), 4, "four margins in centimetres with a decimal comma");

        h.state_mut().run("file.options", json!({"units": "inches"})).unwrap();
        h.run_steps(4);
        assert_eq!(length(108.0), "1,5\"", "the user's unit, still the region's decimal comma");
        h.state_mut().run("file.options", json!({"units": "auto", "region": "en-US"})).unwrap();
        h.run_steps(4);
        assert_eq!(length(72.0), "2.54 cm", "Automatic is centimetres, in the US too (UNITS.1)");
    }
}
