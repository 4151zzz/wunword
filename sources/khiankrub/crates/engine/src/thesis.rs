//! Thai 5-chapter thesis & research document formatting engine (MVP).
//!
//! Implements:
//! - Phase 1: Institution profile (`ThesisProfile`), thesis styles (`ChapterTitle`/Heading1..3,
//!   Body, Caption, Equation, TOCHeading), and a 5-chapter blank template generator.
//! - Phase 2: Automatic section layout & page numbering (no page number on cover/approval pages,
//!   Thai letters `ก ข ค` or lower Roman `i ii iii` in front matter, decimal `1 2 3` starting at 1
//!   in body chapters with automatic first-page number hiding per chapter).
//! - Phase 4: Table of Contents (`สารบัญ`), List of Tables (`สารบัญตาราง`), List of Figures
//!   (`สารบัญภาพ`), chapter-based table/figure captions (`ตารางที่ X.Y`, `ภาพที่ X.Y`),
//!   multi-page table header repetition (`header = true`, `cant_split = true`), and centered
//!   equations with right-aligned `(X.Y)` numbering.
//! - Phase 7: Markdown -> 5-chapter thesis importer and DOCX / PDF export helpers.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::json;
use wordcraft_doc::math::{Math, MathJc};
use wordcraft_doc::math_latex::parse_latex;
use wordcraft_doc::para::InlineObject;
use wordcraft_doc::props::{Align, CharProps, LineSpacing, ParaProps, TabAlign, TabLeader, TabStop, TextColor};
use wordcraft_doc::section::{NumFormat, SectionProps, SectionStart};
use wordcraft_doc::styles::{Style, StyleKind, THAI_FONT};
use wordcraft_doc::{Block, Blocks, Document, Paragraph, PartKind, Path, Pos, StoryRef, para_block};

use crate::{CmdError, Session, io};

/// Page numbering format for front matter (abstract, acknowledgements, TOC).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum FrontNumFormat {
    #[default]
    ThaiLetters,
    LowerRoman,
}

impl FrontNumFormat {
    pub fn to_doc(self) -> NumFormat {
        match self {
            FrontNumFormat::ThaiLetters => NumFormat::ThaiLetters,
            FrontNumFormat::LowerRoman => NumFormat::LowerRoman,
        }
    }
}

/// Where the page number appears on normal pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum PageNumPosition {
    /// Standard Thai thesis layout: top-right corner of header.
    #[default]
    TopRight,
    /// Bottom-center of footer.
    BottomCenter,
}

/// Configurable institution/university thesis formatting profile.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ThesisProfile {
    pub id: String,
    pub name: String,
    /// Paper width in points (A4 = 595.28 pt).
    pub paper_width_pt: f32,
    /// Paper height in points (A4 = 841.89 pt).
    pub paper_height_pt: f32,
    /// Top margin in points (1 in = 72 pt).
    pub margin_top_pt: f32,
    /// Bottom margin in points (1 in = 72 pt).
    pub margin_bottom_pt: f32,
    /// Left margin in points (1.5 in = 108 pt).
    pub margin_left_pt: f32,
    /// Right margin in points (1 in = 72 pt).
    pub margin_right_pt: f32,
    /// Default Thai/Latin font family.
    pub font_family: String,
    pub body_size_pt: f32,
    pub chapter_size_pt: f32,
    pub heading1_size_pt: f32,
    pub heading2_size_pt: f32,
    pub heading3_size_pt: f32,
    pub caption_size_pt: f32,
    /// First-line paragraph indent in points (0.5 in = 36 pt).
    pub first_line_indent_pt: f32,
    /// Line spacing multiplier (e.g. 1.0 or 1.15).
    pub line_spacing: f32,
    pub front_num_format: FrontNumFormat,
    pub page_num_position: PageNumPosition,
    /// Hide the page number on the first page of every chapter.
    pub hide_chapter_first_page_number: bool,
    /// Use Thai academic report TOC/LOF layout ("หน้า" over page numbers and "(ต่อ)" headers).
    pub thai_report_lists: bool,
}

impl Default for ThesisProfile {
    fn default() -> Self {
        Self {
            id: "standard-th".to_string(),
            name: "มาตรฐานทั่วไป (TH Sarabun New 16 pt)".to_string(),
            paper_width_pt: 595.28,
            paper_height_pt: 841.89,
            margin_top_pt: 72.0,
            margin_bottom_pt: 72.0,
            margin_left_pt: 108.0,
            margin_right_pt: 72.0,
            font_family: THAI_FONT.to_string(),
            body_size_pt: 16.0,
            chapter_size_pt: 18.0,
            heading1_size_pt: 18.0,
            heading2_size_pt: 16.0,
            heading3_size_pt: 16.0,
            caption_size_pt: 16.0,
            first_line_indent_pt: 36.0,
            line_spacing: 1.15,
            front_num_format: FrontNumFormat::ThaiLetters,
            page_num_position: PageNumPosition::TopRight,
            hide_chapter_first_page_number: true,
            thai_report_lists: true,
        }
    }
}

impl ThesisProfile {
    /// Content width inside left/right margins, in points.
    pub fn content_width_pt(&self) -> f32 {
        (self.paper_width_pt - self.margin_left_pt - self.margin_right_pt).max(72.0)
    }

    pub fn from_json(json_str: &str) -> Result<Self, CmdError> {
        serde_json::from_str(json_str).map_err(|e| CmdError::Params(format!("invalid thesis profile JSON: {e}")))
    }

    pub fn to_json(&self) -> Result<String, CmdError> {
        serde_json::to_string_pretty(self).map_err(|e| CmdError::Failed(format!("failed to serialize thesis profile: {e}")))
    }

    /// Built-in preset profiles.
    pub fn presets() -> Vec<Self> {
        let standard = Self::default();
        let roman = Self {
            id: "roman-front".to_string(),
            name: "มาตรฐานสากล (เลขหน้าส่วนต้น i, ii, iii)".to_string(),
            front_num_format: FrontNumFormat::LowerRoman,
            ..Self::default()
        };
        let compact = Self {
            id: "compact-1in".to_string(),
            name: "ขอบ 1 นิ้วรอบด้าน (ระยะบรรทัด 1.0)".to_string(),
            margin_left_pt: 72.0,
            line_spacing: 1.0,
            ..Self::default()
        };
        vec![standard, roman, compact]
    }

    pub fn by_id(id: &str) -> Option<Self> {
        Self::presets().into_iter().find(|p| p.id.eq_ignore_ascii_case(id.trim()))
    }
}

/// Cover template layout style (Phase 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum CoverStyle {
    /// Standard Thai graduate thesis / independent study cover.
    #[default]
    StandardThai,
    /// Undergraduate senior project / capstone report cover.
    ProjectReport,
}

/// Committee member entry on the approval page (Phase 3).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CommitteeMember {
    pub name: String,
    pub role: String,
}

impl Default for CommitteeMember {
    fn default() -> Self {
        Self { name: "[ชื่อกรรมการ]".to_string(), role: "กรรมการ".to_string() }
    }
}

/// Thesis metadata used to generate cover, inner title, approval page, abstracts, and
/// acknowledgements (Phase 3).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ThesisMetadata {
    pub title_th: String,
    pub title_en: String,
    pub degree_th: String,
    pub degree_en: String,
    pub program_th: String,
    pub faculty_th: String,
    pub university_th: String,
    pub university_en: String,
    pub author_th: String,
    pub author_en: String,
    pub student_id: String,
    pub advisor_th: String,
    pub co_advisor_th: Option<String>,
    pub committee_members: Vec<CommitteeMember>,
    pub academic_year_th: String,
    pub academic_year_en: String,
    pub abstract_th: String,
    pub abstract_en: String,
    pub keywords_th: Vec<String>,
    pub keywords_en: Vec<String>,
    pub acknowledgements_th: String,
    pub cover_style: CoverStyle,
}

impl Default for ThesisMetadata {
    fn default() -> Self {
        Self {
            title_th: "[ชื่อเรื่องงานวิจัย / โครงงานภาษาไทย]".to_string(),
            title_en: "[Research / Project Title in English]".to_string(),
            degree_th: "วิทยานิพนธ์".to_string(),
            degree_en: "A Thesis Submitted in Partial Fulfillment of the Requirements for the Degree".to_string(),
            program_th: "[สาขาวิชา]".to_string(),
            faculty_th: "[คณะ]".to_string(),
            university_th: "[มหาวิทยาลัย / สถาบัน]".to_string(),
            university_en: "[University / Institute]".to_string(),
            author_th: "[ชื่อ-นามสกุล ผู้วิจัย]".to_string(),
            author_en: "[Researcher Full Name]".to_string(),
            student_id: "[รหัสนักศึกษา]".to_string(),
            advisor_th: "[ชื่ออาจารย์ที่ปรึกษาหลัก]".to_string(),
            co_advisor_th: None,
            committee_members: vec![
                CommitteeMember { name: "[ชื่อประธานกรรมการ]".to_string(), role: "ประธานกรรมการ".to_string() },
                CommitteeMember { name: "[ชื่ออาจารย์ที่ปรึกษาหลัก]".to_string(), role: "กรรมการและอาจารย์ที่ปรึกษา".to_string() },
                CommitteeMember { name: "[ชื่อกรรมการผู้ทรงคุณวุฒิ]".to_string(), role: "กรรมการ".to_string() },
            ],
            academic_year_th: "2569".to_string(),
            academic_year_en: "2026".to_string(),
            abstract_th: "[เขียนบทคัดย่อภาษาไทย สรุปวัตถุประสงค์ วิธีวิจัย และผลการศึกษา]".to_string(),
            abstract_en: "[Write English abstract summarizing objectives, methodology, and findings.]".to_string(),
            keywords_th: vec!["[คำสำคัญ 1]".to_string(), "[คำสำคัญ 2]".to_string()],
            keywords_en: vec!["[Keyword 1]".to_string(), "[Keyword 2]".to_string()],
            acknowledgements_th: "[ข้อความขอบคุณอาจารย์ที่ปรึกษา ผู้ทรงคุณวุฒิ และผู้สนับสนุนงานวิจัย]".to_string(),
            cover_style: CoverStyle::StandardThai,
        }
    }
}

impl ThesisMetadata {
    pub fn from_json(json_str: &str) -> Result<Self, CmdError> {
        serde_json::from_str(json_str).map_err(|e| CmdError::Params(format!("invalid thesis metadata JSON: {e}")))
    }

    pub fn to_json(&self) -> Result<String, CmdError> {
        serde_json::to_string_pretty(self).map_err(|e| CmdError::Failed(format!("failed to serialize thesis metadata: {e}")))
    }
}

fn char_props(font: &str, size: f32, bold: bool) -> CharProps {
    CharProps {
        font: Some(font.to_string()),
        font_cs: Some(font.to_string()),
        size: Some(size),
        size_cs: Some(size),
        bold: Some(bold),
        bold_cs: Some(bold),
        italic: Some(false),
        italic_cs: Some(false),
        color: Some(TextColor::Auto),
        ..Default::default()
    }
}

fn apply_section_geometry(sec: &mut SectionProps, profile: &ThesisProfile) {
    sec.page_w = profile.paper_width_pt;
    sec.page_h = profile.paper_height_pt;
    sec.margin_top = profile.margin_top_pt;
    sec.margin_bottom = profile.margin_bottom_pt;
    sec.margin_left = profile.margin_left_pt;
    sec.margin_right = profile.margin_right_pt;
    sec.header = 36.0;
    sec.footer = 36.0;
}

/// Phase 1: Configure thesis styles and page geometry on `doc` from `profile`.
pub fn apply_thesis_styles(doc: &mut Document, profile: &ThesisProfile) {
    doc.apply_khiankrub_blank_defaults();
    let f = &profile.font_family;

    doc.styles.default_chr = char_props(f, profile.body_size_pt, false);
    doc.styles.default_para = ParaProps {
        align: Some(Align::ThaiDistribute),
        line_spacing: Some(LineSpacing::Multiple(profile.line_spacing)),
        space_before: Some(0.0),
        space_after: Some(0.0),
        space_before_auto: Some(false),
        space_after_auto: Some(false),
        ..Default::default()
    };

    if let Some(normal) = doc.styles.get_mut("Normal") {
        normal.chr = char_props(f, profile.body_size_pt, false);
        normal.para = ParaProps {
            align: Some(Align::ThaiDistribute),
            indent_first: Some(profile.first_line_indent_pt),
            line_spacing: Some(LineSpacing::Multiple(profile.line_spacing)),
            space_before: Some(0.0),
            space_after: Some(0.0),
            ..Default::default()
        };
    }

    // Heading1 = Chapter Title ("บทที่ N ...")
    if let Some(h1) = doc.styles.get_mut("Heading1") {
        h1.name = "Chapter Title".to_string();
        h1.chr = char_props(f, profile.chapter_size_pt, true);
        h1.para = ParaProps {
            align: Some(Align::Center),
            indent_first: Some(0.0),
            space_before: Some(0.0),
            space_after: Some(12.0),
            line_spacing: Some(LineSpacing::Multiple(profile.line_spacing)),
            keep_next: Some(true),
            outline_level: Some(0),
            ..Default::default()
        };
    }

    // Heading2 = Section Heading ("1.1 ...")
    if let Some(h2) = doc.styles.get_mut("Heading2") {
        h2.chr = char_props(f, profile.heading1_size_pt, true);
        h2.para = ParaProps {
            align: Some(Align::Left),
            indent_first: Some(0.0),
            space_before: Some(10.0),
            space_after: Some(4.0),
            line_spacing: Some(LineSpacing::Multiple(profile.line_spacing)),
            keep_next: Some(true),
            outline_level: Some(1),
            ..Default::default()
        };
    }

    // Heading3 = Subsection Heading ("1.1.1 ...")
    if let Some(h3) = doc.styles.get_mut("Heading3") {
        h3.chr = char_props(f, profile.heading2_size_pt, true);
        h3.para = ParaProps {
            align: Some(Align::Left),
            indent_first: Some(profile.first_line_indent_pt),
            space_before: Some(6.0),
            space_after: Some(2.0),
            line_spacing: Some(LineSpacing::Multiple(profile.line_spacing)),
            keep_next: Some(true),
            outline_level: Some(2),
            ..Default::default()
        };
    }

    // Caption = Table / Figure caption ("ตารางที่ 1.1 ...", "ภาพที่ 2.1 ...")
    if let Some(cap) = doc.styles.get_mut("Caption") {
        cap.chr = char_props(f, profile.caption_size_pt, true);
        cap.para = ParaProps {
            align: Some(Align::Left),
            indent_first: Some(0.0),
            space_before: Some(6.0),
            space_after: Some(6.0),
            line_spacing: Some(LineSpacing::Multiple(1.0)),
            keep_next: Some(true),
            ..Default::default()
        };
    }

    if let Some(toc_h) = doc.styles.get_mut("TOCHeading") {
        toc_h.chr = char_props(f, profile.chapter_size_pt, true);
        toc_h.para = ParaProps {
            align: Some(Align::Center),
            indent_first: Some(0.0),
            space_before: Some(0.0),
            space_after: Some(12.0),
            line_spacing: Some(LineSpacing::Multiple(1.0)),
            ..Default::default()
        };
    }

    let upsert_style = |doc: &mut Document, style: Style| {
        if let Some(existing) = doc.styles.get_mut(&style.id) {
            *existing = style;
        } else {
            doc.styles.styles.push(style);
        }
    };

    upsert_style(
        doc,
        Style {
            id: "ThesisCover".to_string(),
            name: "Thesis Cover".to_string(),
            kind: StyleKind::Paragraph,
            based_on: Some("Normal".to_string()),
            next: Some("ThesisCover".to_string()),
            chr: char_props(f, profile.chapter_size_pt, true),
            para: ParaProps {
                align: Some(Align::Center),
                indent_first: Some(0.0),
                space_before: Some(4.0),
                space_after: Some(4.0),
                line_spacing: Some(LineSpacing::Multiple(profile.line_spacing)),
                ..Default::default()
            },
            quick: true,
            ..Default::default()
        },
    );

    let cw = profile.content_width_pt();
    upsert_style(
        doc,
        Style {
            id: "ThesisEquation".to_string(),
            name: "Thesis Equation".to_string(),
            kind: StyleKind::Paragraph,
            based_on: Some("Normal".to_string()),
            next: Some("Normal".to_string()),
            chr: char_props(f, profile.body_size_pt, false),
            para: ParaProps {
                align: Some(Align::Left),
                indent_first: Some(0.0),
                space_before: Some(6.0),
                space_after: Some(6.0),
                line_spacing: Some(LineSpacing::Multiple(1.0)),
                tabs: Some(vec![
                    TabStop { pos: cw * 0.5, align: TabAlign::Center, leader: TabLeader::None },
                    TabStop { pos: cw, align: TabAlign::Right, leader: TabLeader::None },
                ]),
                ..Default::default()
            },
            quick: true,
            ..Default::default()
        },
    );

    apply_section_geometry(&mut doc.last_section, profile);
}

fn plain_para(text: &str, style: &str) -> Paragraph {
    Paragraph::with_text(text, CharProps::default()).styled(style)
}

fn para_with_page_break(text: &str, style: &str) -> Paragraph {
    let mut p = plain_para(text, style);
    p.props.page_break_before = Some(true);
    p
}

fn make_page_number_blocks(profile: &ThesisProfile) -> Blocks {
    let mut p = Paragraph::new();
    p.props.align = Some(match profile.page_num_position {
        PageNumPosition::TopRight => Align::Right,
        PageNumPosition::BottomCenter => Align::Center,
    });
    p.props.indent_first = Some(0.0);
    let chr = char_props(&profile.font_family, profile.body_size_pt, false);
    let _ = p.insert_object(
        0,
        InlineObject::Field {
            instr: "PAGE".to_string(),
            result: String::new(),
            locked: false,
            dirty: false,
            code: false,
            form: String::new(),
        },
        &chr,
    );
    p.mark = chr;
    vec![para_block(p)]
}

fn empty_hf_blocks() -> Blocks {
    vec![para_block(Paragraph::new())]
}

/// Phase 2: Assign page number parts and section numbering formats across a structured thesis.
///
/// Section roles expected in `doc`:
/// - `0`: Cover / Title / Approval pages (no page numbers)
/// - `1`: Front matter (Thai letters `ก ข ค` or lower Roman `i ii iii`, starting at 1)
/// - `2..`: Body chapters & back matter (Decimal starting at 1 on section 2, continuing thereafter,
///   with `title_page = true` to hide the page number on the first page of each chapter)
pub fn configure_thesis_sections(doc: &mut Document, profile: &ThesisProfile, front_matter_sec: Option<usize>, body_start_sec: Option<usize>) {
    let existing_sections: Vec<SectionProps> = doc.sections().into_iter().map(|(_, s)| s.clone()).collect();
    let mut section_configs: Vec<SectionProps> = Vec::with_capacity(existing_sections.len());

    for (idx, existing) in existing_sections.into_iter().enumerate() {
        let mut sec = existing;
        apply_section_geometry(&mut sec, profile);
        sec.start = SectionStart::NextPage;
        sec.headers = Default::default();
        sec.footers = Default::default();
        sec.title_page = false;
        sec.page_num_start = None;

        let is_cover = front_matter_sec.is_some_and(|fm| idx < fm);
        let is_front = front_matter_sec == Some(idx);
        let is_body_first = body_start_sec == Some(idx);
        let is_body_or_back = body_start_sec.is_some_and(|bs| idx >= bs);

        if is_cover {
            let h_id = doc.add_part(PartKind::Header, empty_hf_blocks());
            let f_id = doc.add_part(PartKind::Footer, empty_hf_blocks());
            sec.headers.default = Some(h_id);
            sec.footers.default = Some(f_id);
        } else if is_front {
            sec.page_num_format = profile.front_num_format.to_doc();
            sec.page_num_start = Some(1);
            let h_empty = doc.add_part(PartKind::Header, empty_hf_blocks());
            let f_empty = doc.add_part(PartKind::Footer, empty_hf_blocks());
            match profile.page_num_position {
                PageNumPosition::TopRight => {
                    let h_num = doc.add_part(PartKind::Header, make_page_number_blocks(profile));
                    sec.headers.default = Some(h_num);
                    sec.footers.default = Some(f_empty);
                }
                PageNumPosition::BottomCenter => {
                    let f_num = doc.add_part(PartKind::Footer, make_page_number_blocks(profile));
                    sec.headers.default = Some(h_empty);
                    sec.footers.default = Some(f_num);
                }
            }
        } else if is_body_or_back {
            sec.page_num_format = NumFormat::Decimal;
            sec.page_num_start = if is_body_first { Some(1) } else { None };
            if profile.hide_chapter_first_page_number {
                sec.title_page = true;
                let h_first = doc.add_part(PartKind::Header, empty_hf_blocks());
                let f_first = doc.add_part(PartKind::Footer, empty_hf_blocks());
                sec.headers.first = Some(h_first);
                sec.footers.first = Some(f_first);
            }
            if is_body_first {
                let h_empty = doc.add_part(PartKind::Header, empty_hf_blocks());
                let f_empty = doc.add_part(PartKind::Footer, empty_hf_blocks());
                match profile.page_num_position {
                    PageNumPosition::TopRight => {
                        let h_num = doc.add_part(PartKind::Header, make_page_number_blocks(profile));
                        sec.headers.default = Some(h_num);
                        sec.footers.default = Some(f_empty);
                    }
                    PageNumPosition::BottomCenter => {
                        let f_num = doc.add_part(PartKind::Footer, make_page_number_blocks(profile));
                        sec.headers.default = Some(h_empty);
                        sec.footers.default = Some(f_num);
                    }
                }
            }
        }

        section_configs.push(sec);
    }

    // Write back section props to the section-break paragraphs and `doc.last_section`.
    let break_indices: Vec<usize> = doc
        .body
        .iter()
        .enumerate()
        .filter_map(|(i, b)| match &**b {
            Block::Para(p) if p.section.is_some() => Some(i),
            _ => None,
        })
        .collect();

    for (sec_idx, block_idx) in break_indices.iter().enumerate() {
        if let Some(cfg) = section_configs.get(sec_idx)
            && let Some(block) = doc.body.get_mut(*block_idx)
            && let Block::Para(p) = Arc::make_mut(block)
        {
            p.section = Some(Box::new(cfg.clone()));
        }
    }
    if let Some(last_cfg) = section_configs.last() {
        doc.last_section = last_cfg.clone();
    }
}

fn push_section_break(blocks: &mut Blocks, profile: &ThesisProfile) {
    let mut p = Paragraph::new();
    let mut sec = SectionProps::default();
    apply_section_geometry(&mut sec, profile);
    sec.start = SectionStart::NextPage;
    p.section = Some(Box::new(sec));
    blocks.push(para_block(p));
}

/// Phase 4: Format all tables in `doc` so header rows repeat across pages and rows don't split.
pub fn format_thesis_tables(doc: &mut Document) {
    for block in &mut doc.body {
        if let Block::Table(_) = &**block {
            let table = Arc::make_mut(block);
            if let Block::Table(t) = table {
                for (r_idx, row) in t.rows.iter_mut().enumerate() {
                    if r_idx == 0 {
                        row.props.header = true;
                    }
                    row.props.cant_split = true;
                }
            }
        }
    }
}

/// Phase 4: Build a centered equation paragraph with right-aligned `(eq_num)`.
pub fn make_equation_paragraph(profile: &ThesisProfile, latex: &str, eq_num: &str) -> Paragraph {
    let mut p = Paragraph::new().styled("ThesisEquation");
    let chr = char_props(&profile.font_family, profile.body_size_pt, false);
    let _ = p.insert_text(0, "\t", &chr);
    let arg = parse_latex(latex);
    if !arg.is_empty() {
        let math = Math {
            nodes: arg,
            omml: String::new(),
            jc: MathJc::Center,
            ..Default::default()
        };
        let _ = p.insert_object(
            p.len(),
            InlineObject::Equation {
                linear: latex.trim().to_string(),
                display: true,
                math,
            },
            &chr,
        );
    } else {
        let _ = p.insert_text(p.len(), latex.trim(), &chr);
    }
    let _ = p.insert_text(p.len(), &format!("\t({eq_num})"), &chr);
    p
}

/// Phase 4: Build a chapter-numbered caption paragraph (`ตารางที่ 1.1 ...` or `ภาพที่ 2.1 ...`).
pub fn make_caption_paragraph(label: &str, title: &str) -> Paragraph {
    let mut p = Paragraph::new().styled("Caption");
    let field = |instr: String| InlineObject::Field {
        instr,
        result: String::new(),
        locked: false,
        dirty: false,
        code: false,
        form: String::new(),
    };
    let _ = p.insert_text(0, &format!("{label} "), &CharProps::default());
    let _ = p.insert_object(p.len(), field("STYLEREF 1 \\s".to_string()), &CharProps::default());
    let _ = p.insert_text(p.len(), ".", &CharProps::default());
    let ident = label.split_whitespace().collect::<Vec<_>>().join("_");
    let _ = p.insert_object(p.len(), field(format!("SEQ {ident} \\* ARABIC \\s 1")), &CharProps::default());
    if !title.trim().is_empty() {
        let _ = p.insert_text(p.len(), &format!(" {}", title.trim()), &CharProps::default());
    }
    p
}

/// Phase 4: Update all SEQ/STYLEREF captions, Table of Contents, List of Tables, and List of Figures.
pub fn update_all_thesis_lists(s: &mut Session) -> Result<(), CmdError> {
    crate::cmd::references::update_seq(s)?;
    crate::cmd::references::update_toc(s)?;
    crate::cmd::citations::update_generated(s)?;
    Ok(())
}

/// Insert TOC (`สารบัญ`), List of Tables (`สารบัญตาราง`), and List of Figures (`สารบัญภาพ`)
/// at the marked placeholder paragraphs in `s.doc`.
fn populate_front_matter_lists(s: &mut Session, profile: &ThesisProfile) -> Result<(), CmdError> {
    let find_marker = |doc: &Document, marker: &str| -> Option<usize> {
        doc.body.iter().position(|b| match &**b {
            Block::Para(p) => p.plain_text().trim() == marker,
            _ => false,
        })
    };

    if let Some(idx) = find_marker(&s.doc, "__THESIS_TOC__") {
        s.sel = crate::Selection::caret(Pos { story: StoryRef::Body, path: Path::top(idx), off: 0 });
        let _ = s.doc.remove_block(StoryRef::Body, &Path::top(idx));
        let params = if profile.thai_report_lists {
            json!({"levels": 3, "title": "สารบัญ", "continued": true, "pageLabel": "หน้า"})
        } else {
            json!({"levels": 3, "title": "สารบัญ", "tabLeader": "dot", "rightAlign": true})
        };
        s.run("references.toc", &params)?;
    }

    if let Some(idx) = find_marker(&s.doc, "__THESIS_LOT__") {
        s.sel = crate::Selection::caret(Pos { story: StoryRef::Body, path: Path::top(idx), off: 0 });
        let _ = s.doc.remove_block(StoryRef::Body, &Path::top(idx));
        let params = if profile.thai_report_lists {
            json!({"kind": "table", "label": "ตารางที่", "continued": true, "pageLabel": "หน้า", "title": "สารบัญตาราง"})
        } else {
            json!({"kind": "table", "label": "ตารางที่"})
        };
        s.run("references.tableOfFigures", &params)?;
    }

    if let Some(idx) = find_marker(&s.doc, "__THESIS_LOF__") {
        s.sel = crate::Selection::caret(Pos { story: StoryRef::Body, path: Path::top(idx), off: 0 });
        let _ = s.doc.remove_block(StoryRef::Body, &Path::top(idx));
        let params = if profile.thai_report_lists {
            json!({"kind": "figure", "label": "ภาพที่", "continued": true, "pageLabel": "หน้า", "title": "สารบัญภาพ"})
        } else {
            json!({"kind": "figure", "label": "ภาพที่"})
        };
        s.run("references.tableOfFigures", &params)?;
    }

    update_all_thesis_lists(s)?;
    Ok(())
}

/// Phase 3: Build outer cover, inner title page, and approval page with committee signature
/// lines (placed in Section 0 with no page numbers).
pub fn build_cover_and_approval_blocks(meta: &ThesisMetadata, profile: &ThesisProfile) -> Blocks {
    let mut b: Blocks = Vec::new();
    let kind_label = match meta.cover_style {
        CoverStyle::StandardThai => format!("{}นี้เป็นส่วนหนึ่งของการศึกษาตามหลักสูตร", meta.degree_th),
        CoverStyle::ProjectReport => format!("รายงาน{}นี้เป็นส่วนหนึ่งของการศึกษาตามหลักสูตร", meta.degree_th),
    };

    // Outer cover
    b.push(para_block(plain_para(&meta.title_th, "ThesisCover")));
    if !meta.title_en.trim().is_empty() {
        b.push(para_block(plain_para(&meta.title_en, "ThesisCover")));
    }
    b.push(para_block(plain_para("", "ThesisCover")));
    b.push(para_block(plain_para("โดย", "ThesisCover")));
    b.push(para_block(plain_para(&meta.author_th, "ThesisCover")));
    if !meta.student_id.trim().is_empty() && !meta.student_id.starts_with('[') {
        b.push(para_block(plain_para(&format!("รหัสนักศึกษา {}", meta.student_id), "ThesisCover")));
    }
    b.push(para_block(plain_para("", "ThesisCover")));
    b.push(para_block(plain_para(&kind_label, "ThesisCover")));
    b.push(para_block(plain_para(&format!("สาขาวิชา{} {}", meta.program_th, meta.faculty_th), "ThesisCover")));
    b.push(para_block(plain_para(&meta.university_th, "ThesisCover")));
    b.push(para_block(plain_para(&format!("ปีการศึกษา พ.ศ. {}", meta.academic_year_th), "ThesisCover")));

    // Inner title page
    b.push(para_block(para_with_page_break(&meta.title_th, "ThesisCover")));
    if !meta.title_en.trim().is_empty() {
        b.push(para_block(plain_para(&meta.title_en, "ThesisCover")));
    }
    b.push(para_block(plain_para("", "ThesisCover")));
    b.push(para_block(plain_para(&meta.author_th, "ThesisCover")));
    if !meta.author_en.trim().is_empty() {
        b.push(para_block(plain_para(&meta.author_en, "ThesisCover")));
    }
    b.push(para_block(plain_para("", "ThesisCover")));
    b.push(para_block(plain_para(&meta.degree_en, "ThesisCover")));
    b.push(para_block(plain_para(&meta.university_th, "ThesisCover")));
    b.push(para_block(plain_para(&format!("ปีการศึกษา พ.ศ. {} ({})", meta.academic_year_th, meta.academic_year_en), "ThesisCover")));

    // Approval page
    b.push(para_block(para_with_page_break("หน้าอนุมัติ", "ThesisCover")));
    b.push(para_block(plain_para(
        &format!(
            "{} เรื่อง \"{}\" ของ {} ได้รับการพิจารณาอนุมัติจากคณะกรรมการสอบเรียบร้อยแล้ว",
            meta.degree_th, meta.title_th, meta.author_th
        ),
        "Normal",
    )));
    b.push(para_block(plain_para(&format!("อาจารย์ที่ปรึกษาหลัก: {}", meta.advisor_th), "Normal")));
    if let Some(co) = &meta.co_advisor_th
        && !co.trim().is_empty()
    {
        b.push(para_block(plain_para(&format!("อาจารย์ที่ปรึกษาร่วม: {co}"), "Normal")));
    }

    // Committee signature table (2 columns: role/name + signature line)
    let cw = profile.content_width_pt();
    let rows = meta.committee_members.len().max(1);
    let mut sig_table = wordcraft_doc::Table::new(rows, 2, cw);
    for (r, member) in meta.committee_members.iter().enumerate() {
        if let Some(row) = sig_table.rows.get_mut(r) {
            row.props.cant_split = true;
            if let Some(c0) = row.cells.get_mut(0) {
                c0.blocks = vec![para_block(plain_para(&format!("{} ({})", member.name, member.role), "Normal"))];
            }
            if let Some(c1) = row.cells.get_mut(1) {
                let mut sig = plain_para("ลงนาม .................................................", "Normal");
                sig.props.indent_first = Some(0.0);
                sig.props.align = Some(Align::Right);
                c1.blocks = vec![para_block(sig)];
            }
        }
    }
    b.push(Arc::new(Block::Table(sig_table)));
    b
}

/// Phase 3: Build Thai Abstract, English Abstract, and Acknowledgements blocks.
pub fn build_front_matter_text_blocks(meta: &ThesisMetadata) -> Blocks {
    let mut b: Blocks = Vec::new();
    b.push(para_block(plain_para("บทคัดย่อ", "TOCHeading")));
    b.push(para_block(plain_para(&format!("หัวข้อวิจัย: {}", meta.title_th), "Normal")));
    b.push(para_block(plain_para(&format!("ผู้วิจัย: {} อาจารย์ที่ปรึกษา: {}", meta.author_th, meta.advisor_th), "Normal")));
    b.push(para_block(plain_para(&meta.abstract_th, "Normal")));
    if !meta.keywords_th.is_empty() {
        b.push(para_block(plain_para(&format!("คำสำคัญ: {}", meta.keywords_th.join(", ")), "Normal")));
    }

    b.push(para_block(para_with_page_break("Abstract", "TOCHeading")));
    b.push(para_block(plain_para(&format!("Title: {}", meta.title_en), "Normal")));
    b.push(para_block(plain_para(&format!("Author: {} Academic Year: {}", meta.author_en, meta.academic_year_en), "Normal")));
    b.push(para_block(plain_para(&meta.abstract_en, "Normal")));
    if !meta.keywords_en.is_empty() {
        b.push(para_block(plain_para(&format!("Keywords: {}", meta.keywords_en.join(", ")), "Normal")));
    }

    b.push(para_block(para_with_page_break("กิตติกรรมประกาศ", "TOCHeading")));
    b.push(para_block(plain_para(&meta.acknowledgements_th, "Normal")));
    let mut sign = plain_para(&meta.author_th, "Normal");
    sign.props.align = Some(Align::Right);
    sign.props.indent_first = Some(0.0);
    b.push(para_block(sign));
    b
}

/// Phase 1 + 2 + 3 + 4: Generate a complete 5-chapter Thai thesis template document with metadata.
pub fn create_thesis_template_with_meta(profile: &ThesisProfile, meta: &ThesisMetadata) -> Result<Session, CmdError> {
    let mut doc = Document::new();
    doc.core.title = meta.title_th.clone();
    doc.core.creator = meta.author_th.clone();
    apply_thesis_styles(&mut doc, profile);

    let mut b: Blocks = Vec::new();

    // Section 0: Cover & Inner Title & Approval (no page numbers)
    b.extend(build_cover_and_approval_blocks(meta, profile));
    push_section_break(&mut b, profile);

    // Section 1: Front Matter (Thai letters ก ข ค or Roman i ii iii)
    b.extend(build_front_matter_text_blocks(meta));
    b.push(para_block(para_with_page_break("__THESIS_TOC__", "Normal")));
    b.push(para_block(para_with_page_break("__THESIS_LOT__", "Normal")));
    b.push(para_block(para_with_page_break("__THESIS_LOF__", "Normal")));
    push_section_break(&mut b, profile);

    // Sections 2..=6: Chapters 1 to 5
    let chapters = [
        ("บทที่ 1 บทนำ", vec![
            ("1.1 ความเป็นมาและความสำคัญของปัญหา", "[อธิบายที่มาและความสำคัญของปัญหาการวิจัย]"),
            ("1.2 วัตถุประสงค์ของการวิจัย", "[ระบุวัตถุประสงค์เป็นข้อๆ]"),
            ("1.3 ขอบเขตของการวิจัย", "[ระบุขอบเขตด้านเนื้อหา ประชากร กลุ่มตัวอย่าง และระยะเวลา]"),
            ("1.4 ประโยชน์ที่คาดว่าจะได้รับ", "[ระบุประโยชน์เชิงทฤษฎีและเชิงประยุกต์]"),
        ]),
        ("บทที่ 2 เอกสารและงานวิจัยที่เกี่ยวข้อง", vec![
            ("2.1 แนวคิดและทฤษฎีที่เกี่ยวข้อง", "[สรุปทฤษฎีหลักที่ใช้ในงานวิจัย]"),
            ("2.2 งานวิจัยที่เกี่ยวข้อง", "[ทบทวนวรรณกรรมและงานวิจัยที่ผ่านมาทั้งในและต่างประเทศ]"),
            ("2.3 กรอบแนวคิดการวิจัย", "[อธิบายกรอบแนวคิดและความสัมพันธ์ของตัวแปร]"),
        ]),
        ("บทที่ 3 วิธีดำเนินการวิจัย", vec![
            ("3.1 ประชากรและกลุ่มตัวอย่าง", "[อธิบายขนาดกลุ่มตัวอย่างและวิธีการสุ่ม]"),
            ("3.2 เครื่องมือที่ใช้ในการวิจัย", "[อธิบายแบบสอบถาม/ระบบ/การตรวจสอบคุณภาพเครื่องมือ]"),
            ("3.3 การเก็บรวบรวมข้อมูลและการวิเคราะห์ข้อมูล", "[อธิบายขั้นตอนและสถิติที่ใช้]"),
        ]),
        ("บทที่ 4 ผลการวิจัย", vec![
            ("4.1 ผลการวิเคราะห์ข้อมูลทั่วไป", "[นำเสนอผลข้อมูลพื้นฐานพร้อมตารางหรือภาพประกอบ]"),
            ("4.2 ผลการทดสอบสมมติฐาน / ผลการทดลอง", "[นำเสนอผลลัพธ์หลักตามวัตถุประสงค์]"),
        ]),
        ("บทที่ 5 สรุปผล อภิปรายผล และข้อเสนอแนะ", vec![
            ("5.1 สรุปผลการวิจัย", "[สรุปผลตามวัตถุประสงค์ทุกข้อ]"),
            ("5.2 อภิปรายผล", "[เชื่อมโยงผลที่ได้กับทฤษฎีและงานวิจัยในบทที่ 2]"),
            ("5.3 ข้อเสนอแนะ", "[ข้อเสนอแนะในการนำผลไปใช้และสำหรับการวิจัยครั้งต่อไป]"),
        ]),
    ];

    for (ch_title, sections) in &chapters {
        b.push(para_block(plain_para(ch_title, "Heading1")));
        for (sec_title, placeholder) in sections {
            b.push(para_block(plain_para(sec_title, "Heading2")));
            b.push(para_block(plain_para(placeholder, "Normal")));
        }
        push_section_break(&mut b, profile);
    }

    // Section 7: Back Matter
    b.push(para_block(plain_para("บรรณานุกรม", "Heading1")));
    b.push(para_block(plain_para("[รายการเอกสารอ้างอิงตามรูปแบบที่สถาบันกำหนด]", "Normal")));
    b.push(para_block(para_with_page_break("ภาคผนวก", "Heading1")));
    b.push(para_block(plain_para("[แบบสอบถาม โค้ด หรือข้อมูลเพิ่มเติม]", "Normal")));
    b.push(para_block(para_with_page_break("ประวัติผู้วิจัย", "Heading1")));
    b.push(para_block(plain_para("[ชื่อ-นามสกุล ประวัติการศึกษา และผลงาน]", "Normal")));

    doc.body = b;
    doc.ensure_nonempty();

    configure_thesis_sections(&mut doc, profile, Some(1), Some(2));
    format_thesis_tables(&mut doc);

    let mut session = Session::new(doc);
    populate_front_matter_lists(&mut session, profile)?;
    Ok(session)
}

/// Phase 1 + 2 + 4: Generate a complete 5-chapter Thai thesis template document with default metadata.
pub fn create_thesis_template(profile: &ThesisProfile) -> Result<Session, CmdError> {
    create_thesis_template_with_meta(profile, &ThesisMetadata::default())
}

/// Phase 3: Replace Section 0 (cover, inner title, approval page) in an existing thesis document
/// with freshly generated pages from `meta`.
pub fn apply_thesis_metadata(s: &mut Session, meta: &ThesisMetadata, profile: &ThesisProfile) -> Result<(), CmdError> {
    let first_break = s.doc.body.iter().position(|b| match &**b {
        Block::Para(p) => p.section.is_some(),
        _ => false,
    });
    let mut new_cover = build_cover_and_approval_blocks(meta, profile);
    if let Some(break_idx) = first_break {
        let break_block = s.doc.body.get(break_idx).cloned();
        s.doc.body.drain(..=break_idx);
        if let Some(bb) = break_block {
            new_cover.push(bb);
        }
        new_cover.append(&mut s.doc.body);
        s.doc.body = new_cover;
    } else {
        push_section_break(&mut new_cover, profile);
        new_cover.append(&mut s.doc.body);
        s.doc.body = new_cover;
    }
    s.doc.core.title = meta.title_th.clone();
    s.doc.core.creator = meta.author_th.clone();
    s.doc.ensure_nonempty();
    s.clamp_selection();
    Ok(())
}

fn is_front_matter_heading(title: &str) -> bool {
    let t = title.trim();
    t.starts_with("บทคัดย่อ") || t.eq_ignore_ascii_case("Abstract") || t.starts_with("กิตติกรรมประกาศ")
}

fn is_back_matter_heading(title: &str) -> bool {
    let t = title.trim();
    t.starts_with("บรรณานุกรม")
        || t.starts_with("เอกสารอ้างอิง")
        || t.starts_with("ภาคผนวก")
        || t.starts_with("ประวัติผู้วิจัย")
        || t.eq_ignore_ascii_case("References")
        || t.eq_ignore_ascii_case("Appendix")
}

/// Phase 7: Import a Markdown manuscript and structure it into a formatted 5-chapter thesis.
///
/// Rules:
/// - `# ...` headings for front matter (`บทคัดย่อ`, `Abstract`, `กิตติกรรมประกาศ`) stay in Section 1.
/// - Other `# ...` headings (e.g., `# บทที่ 1 บทนำ`, `# บทที่ 2 ...`) each start a new chapter section.
/// - `# บรรณานุกรม`, `# ภาคผนวก`, `# ประวัติผู้วิจัย` start the back-matter section.
/// - `## ...` -> `Heading2`, `### ...` -> `Heading3`.
/// - `$$ ... $$` paragraphs become centered equations with `(chapter.eq)` numbering.
/// - Tables get `header = true` & `cant_split = true`, with `ตาราง:`/`Table:` paragraphs converted to chapter captions.
pub fn import_thesis_markdown(md: &str, profile: &ThesisProfile) -> Result<Session, CmdError> {
    import_thesis_markdown_with_meta(md, profile, &ThesisMetadata::default())
}

/// Phase 7 + 3: Import a Markdown manuscript with explicit cover/approval/front-matter metadata.
pub fn import_thesis_markdown_with_meta(md: &str, profile: &ThesisProfile, meta: &ThesisMetadata) -> Result<Session, CmdError> {
    let imported = wordcraft_formats::markdown::import(md);
    let mut doc = Document::new();
    doc.core.title = if meta.title_th.starts_with('[') && !imported.core.title.is_empty() {
        imported.core.title.clone()
    } else {
        meta.title_th.clone()
    };
    doc.core.creator = meta.author_th.clone();
    doc.numbering = imported.numbering.clone();
    doc.parts = imported.parts.clone();
    apply_thesis_styles(&mut doc, profile);

    let mut b: Blocks = Vec::new();
    // Section 0: Cover, Inner Title & Approval from metadata
    b.extend(build_cover_and_approval_blocks(meta, profile));
    push_section_break(&mut b, profile);

    let mut front_blocks: Blocks = Vec::new();
    let mut chapter_groups: Vec<Blocks> = Vec::new();
    let mut back_blocks: Blocks = Vec::new();

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Zone {
        Front,
        Body,
        Back,
    }
    let mut zone = Zone::Front;
    let mut current_chapter: Blocks = Vec::new();
    let mut chapter_num: u32 = 0;
    let mut eq_num_in_chapter: u32 = 0;

    for block in imported.body {
        match &*block {
            Block::Para(p) => {
                let text = p.plain_text();
                let trimmed = text.trim();
                let style = p.props.style.as_deref().unwrap_or("");

                if style == "Heading1" {
                    if is_front_matter_heading(trimmed) {
                        zone = Zone::Front;
                        if !front_blocks.is_empty() {
                            front_blocks.push(para_block(para_with_page_break(trimmed, "TOCHeading")));
                        } else {
                            front_blocks.push(para_block(plain_para(trimmed, "TOCHeading")));
                        }
                    } else if is_back_matter_heading(trimmed) {
                        if !current_chapter.is_empty() {
                            chapter_groups.push(std::mem::take(&mut current_chapter));
                        }
                        zone = Zone::Back;
                        if !back_blocks.is_empty() {
                            back_blocks.push(para_block(para_with_page_break(trimmed, "Heading1")));
                        } else {
                            back_blocks.push(para_block(plain_para(trimmed, "Heading1")));
                        }
                    } else {
                        if !current_chapter.is_empty() {
                            chapter_groups.push(std::mem::take(&mut current_chapter));
                        }
                        zone = Zone::Body;
                        chapter_num = chapter_num.saturating_add(1);
                        eq_num_in_chapter = 0;
                        current_chapter.push(para_block(plain_para(trimmed, "Heading1")));
                    }
                    continue;
                }

                let out_block = if trimmed.starts_with("$$") && trimmed.ends_with("$$") && trimmed.len() >= 4 {
                    let latex = trimmed.trim_start_matches('$').trim_end_matches('$').trim();
                    eq_num_in_chapter = eq_num_in_chapter.saturating_add(1);
                    let label = format!("{}.{eq_num_in_chapter}", chapter_num.max(1));
                    para_block(make_equation_paragraph(profile, latex, &label))
                } else if let Some(cap) = trimmed.strip_prefix("ตาราง:").or_else(|| trimmed.strip_prefix("Table:")) {
                    para_block(make_caption_paragraph("ตารางที่", cap.trim()))
                } else if let Some(cap) = trimmed.strip_prefix("ภาพ:").or_else(|| trimmed.strip_prefix("Figure:")) {
                    para_block(make_caption_paragraph("ภาพที่", cap.trim()))
                } else {
                    let mut p2 = p.clone();
                    if style != "Heading2" && style != "Heading3" && style != "ListParagraph" && style != "Quote" && style != "Code" {
                        p2.props.style = Some("Normal".to_string());
                    }
                    para_block(p2)
                };

                match zone {
                    Zone::Front => front_blocks.push(out_block),
                    Zone::Body => current_chapter.push(out_block),
                    Zone::Back => back_blocks.push(out_block),
                }
            }
            Block::Table(_) => match zone {
                Zone::Front => front_blocks.push(block),
                Zone::Body => current_chapter.push(block),
                Zone::Back => back_blocks.push(block),
            },
        }
    }
    if !current_chapter.is_empty() {
        chapter_groups.push(current_chapter);
    }

    // Section 1: Front Matter + TOC/LOT/LOF placeholders
    b.extend(front_blocks);
    b.push(para_block(para_with_page_break("__THESIS_TOC__", "Normal")));
    b.push(para_block(para_with_page_break("__THESIS_LOT__", "Normal")));
    b.push(para_block(para_with_page_break("__THESIS_LOF__", "Normal")));
    push_section_break(&mut b, profile);

    let body_start_sec = Some(2usize);
    if chapter_groups.is_empty() {
        b.push(para_block(plain_para("บทที่ 1 บทนำ", "Heading1")));
    } else {
        for ch in chapter_groups {
            b.extend(ch);
            push_section_break(&mut b, profile);
        }
    }

    if back_blocks.is_empty() {
        b.push(para_block(plain_para("บรรณานุกรม", "Heading1")));
    } else {
        b.extend(back_blocks);
    }

    doc.body = b;
    doc.ensure_nonempty();
    configure_thesis_sections(&mut doc, profile, Some(1), body_start_sec);
    format_thesis_tables(&mut doc);

    let mut session = Session::new(doc);
    populate_front_matter_lists(&mut session, profile)?;
    Ok(session)
}

/// Phase 7: Export `session` to `.docx` or `.pdf` bytes based on file extension.
pub fn export_thesis_bytes(session: &Session, path_or_ext: &str) -> Result<Vec<u8>, CmdError> {
    io::save_bytes(path_or_ext, &session.doc).map_err(|e| CmdError::Failed(format!("export failed: {e}")))
}

/// Severity of a thesis format check issue (Phase 6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum IssueSeverity {
    Error,
    Warning,
}

/// Rule identifier for a thesis format issue (Phase 6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CheckRule {
    PaperSize,
    Margins,
    FontFamily,
    FontSize,
    LineSpacing,
    FirstLineIndent,
    HeadingKeepNext,
    BlankParagraphRun,
    TableFormatting,
    MissingSection,
    Spelling,
}

/// One detected formatting or proofing issue (Phase 6).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FormatIssue {
    pub rule: CheckRule,
    pub severity: IssueSeverity,
    pub message: String,
    pub path: Option<Path>,
    pub fixable: bool,
}

/// Summary report from [`check_thesis_format`] (Phase 6).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FormatReport {
    pub profile_id: String,
    pub issue_count: usize,
    pub fixable_count: usize,
    pub issues: Vec<FormatIssue>,
}

/// Phase 6: Check `doc` against `profile` rules (paper size, margins, font family/size,
/// line spacing, first-line indent, heading keep-next, excessive blank paragraphs, table headers,
/// 5-chapter completeness, and Thai/English proofing).
pub fn check_thesis_format(doc: &Document, profile: &ThesisProfile) -> FormatReport {
    let mut issues: Vec<FormatIssue> = Vec::new();
    let tol = 2.0f32;

    for (sec_idx, (_, sec)) in doc.sections().into_iter().enumerate() {
        if (sec.page_w - profile.paper_width_pt).abs() > tol || (sec.page_h - profile.paper_height_pt).abs() > tol {
            issues.push(FormatIssue {
                rule: CheckRule::PaperSize,
                severity: IssueSeverity::Error,
                message: format!(
                    "Section {} ขนาดกระดาษ ({:.1}×{:.1} pt) ไม่ตรงกับโปรไฟล์ ({:.1}×{:.1} pt)",
                    sec_idx + 1,
                    sec.page_w,
                    sec.page_h,
                    profile.paper_width_pt,
                    profile.paper_height_pt
                ),
                path: None,
                fixable: true,
            });
        }
        if (sec.margin_top - profile.margin_top_pt).abs() > tol
            || (sec.margin_bottom - profile.margin_bottom_pt).abs() > tol
            || (sec.margin_left - profile.margin_left_pt).abs() > tol
            || (sec.margin_right - profile.margin_right_pt).abs() > tol
        {
            issues.push(FormatIssue {
                rule: CheckRule::Margins,
                severity: IssueSeverity::Error,
                message: format!(
                    "Section {} ขอบกระดาษไม่ตรงโปรไฟล์ (ซ้าย {:.0}/บน {:.0}/ล่าง {:.0}/ขวา {:.0} pt)",
                    sec_idx + 1,
                    sec.margin_left,
                    sec.margin_top,
                    sec.margin_bottom,
                    sec.margin_right
                ),
                path: None,
                fixable: true,
            });
        }
    }

    let mut blank_run = 0usize;
    for (idx, block) in doc.body.iter().enumerate() {
        let p_path = Path::top(idx);
        match &**block {
            Block::Para(p) => {
                let text = p.plain_text();
                let trimmed = text.trim();
                let style = p.props.style.as_deref().unwrap_or("Normal");

                if trimmed.is_empty() && p.section.is_none() && p.objects.is_empty() {
                    blank_run += 1;
                    if blank_run == 2 {
                        issues.push(FormatIssue {
                            rule: CheckRule::BlankParagraphRun,
                            severity: IssueSeverity::Warning,
                            message: "พบบรรทัดว่างติดกันหลายบรรทัด (อาจทำให้เกิดหน้าว่างเกิน)".to_string(),
                            path: Some(p_path.clone()),
                            fixable: true,
                        });
                    }
                    continue;
                }
                blank_run = 0;

                // Font & size overrides on runs (skip generated TOC headings/entries)
                if !style.starts_with("TOC") {
                    let expected_size = match style {
                        "Heading1" | "ThesisCover" => profile.chapter_size_pt,
                        "Heading2" => profile.heading1_size_pt,
                        "Heading3" => profile.heading2_size_pt,
                        "Caption" => profile.caption_size_pt,
                        _ => profile.body_size_pt,
                    };
                    for run in &p.runs {
                        if let Some(font) = &run.props.font
                            && !font.eq_ignore_ascii_case(&profile.font_family)
                        {
                            issues.push(FormatIssue {
                                rule: CheckRule::FontFamily,
                                severity: IssueSeverity::Warning,
                                message: format!("ฟอนต์ `{font}` ไม่ตรงกับโปรไฟล์ `{}`", profile.font_family),
                                path: Some(p_path.clone()),
                                fixable: true,
                            });
                            break;
                        }
                        if let Some(sz) = run.props.size
                            && (sz - expected_size).abs() > 0.5
                        {
                            issues.push(FormatIssue {
                                rule: CheckRule::FontSize,
                                severity: IssueSeverity::Warning,
                                message: format!("ขนาดตัวอักษร {sz:.1} pt ไม่ตรงกับค่ามาตรฐาน {expected_size:.1} pt"),
                                path: Some(p_path.clone()),
                                fixable: true,
                            });
                            break;
                        }
                    }
                }

                // Line spacing override
                if let Some(LineSpacing::Multiple(m)) = p.props.line_spacing
                    && (m - profile.line_spacing).abs() > 0.1
                {
                    issues.push(FormatIssue {
                        rule: CheckRule::LineSpacing,
                        severity: IssueSeverity::Warning,
                        message: format!("ระยะบรรทัด {m:.2} ไม่ตรงกับโปรไฟล์ {:.2}", profile.line_spacing),
                        path: Some(p_path.clone()),
                        fixable: true,
                    });
                }

                // First-line indent on Normal body paragraphs (skip centered/right-aligned lines)
                if style == "Normal"
                    && !trimmed.is_empty()
                    && !trimmed.starts_with("__THESIS_")
                    && p.props.numbering.is_none()
                    && !matches!(p.props.align, Some(Align::Center | Align::Right))
                    && let Some(ind) = p.props.indent_first
                    && (ind - profile.first_line_indent_pt).abs() > tol
                {
                    issues.push(FormatIssue {
                        rule: CheckRule::FirstLineIndent,
                        severity: IssueSeverity::Warning,
                        message: format!("ย่อหน้าแรก {ind:.1} pt ไม่ตรงกับโปรไฟล์ {:.1} pt", profile.first_line_indent_pt),
                        path: Some(p_path.clone()),
                        fixable: true,
                    });
                }

                // Heading keep_next check (orphan heading protection)
                if matches!(style, "Heading1" | "Heading2" | "Heading3") {
                    let resolved = doc.styles.resolve_para(&p.props);
                    if !resolved.keep_next {
                        issues.push(FormatIssue {
                            rule: CheckRule::HeadingKeepNext,
                            severity: IssueSeverity::Warning,
                            message: format!("หัวข้อ \"{trimmed}\" ยังไม่ตั้ง Keep with next (อาจตกอยู่ท้ายหน้า)"),
                            path: Some(p_path.clone()),
                            fixable: true,
                        });
                    }
                }

                // Proofing: double spaces, misplaced space before Thai combining marks, and English spelling
                if !trimmed.is_empty() {
                    if trimmed.contains("  ") {
                        issues.push(FormatIssue {
                            rule: CheckRule::Spelling,
                            severity: IssueSeverity::Warning,
                            message: "พบช่องว่างซ้ำ (double space) ในย่อหน้า".to_string(),
                            path: Some(p_path.clone()),
                            fixable: true,
                        });
                    }
                    let has_dangling_thai_mark = trimmed.chars().zip(trimmed.chars().skip(1)).any(|(a, b)| {
                        a == ' ' && matches!(b, '\u{0E31}' | '\u{0E34}'..='\u{0E3A}' | '\u{0E47}'..='\u{0E4E}')
                    });
                    if has_dangling_thai_mark {
                        issues.push(FormatIssue {
                            rule: CheckRule::Spelling,
                            severity: IssueSeverity::Warning,
                            message: "พบวรรณยุกต์/สระลอยหลังช่องว่าง".to_string(),
                            path: Some(p_path.clone()),
                            fixable: false,
                        });
                    }
                    let proof_issues = wordcraft_proof::check_text(
                        trimmed,
                        &[(0..trimmed.len(), wordcraft_proof::ProofLang::En)],
                    );
                    if let Some(first) = proof_issues.into_iter().find(|pi| matches!(pi.kind, wordcraft_proof::IssueKind::Spelling)) {
                        let word = trimmed.get(first.start..first.end).unwrap_or("");
                        let is_proper_noun = word.chars().next().is_some_and(char::is_uppercase);
                        if word.is_ascii() && word.len() >= 3 && !is_proper_noun {
                            issues.push(FormatIssue {
                                rule: CheckRule::Spelling,
                                severity: IssueSeverity::Warning,
                                message: format!("คำภาษาอังกฤษอาจสะกดผิด: `{word}`"),
                                path: Some(p_path.clone()),
                                fixable: false,
                            });
                        }
                    }
                }
            }
            Block::Table(t) => {
                blank_run = 0;
                // Skip signature table (2 cols with "ลงนาม")
                let is_sig = t.rows.first().is_some_and(|r| r.cells.len() == 2 && r.cells.get(1).is_some_and(|c| c.blocks.iter().any(|b| match &**b { Block::Para(p) => p.plain_text().contains("ลงนาม"), _ => false })));
                if !is_sig {
                    let missing_header = t.rows.first().is_some_and(|r| !r.props.header);
                    let missing_cant_split = t.rows.iter().any(|r| !r.props.cant_split);
                    if missing_header || missing_cant_split {
                        issues.push(FormatIssue {
                            rule: CheckRule::TableFormatting,
                            severity: IssueSeverity::Warning,
                            message: "ตารางยังไม่ตั้งค่าซ้ำหัวตาราง (header) หรือกันตัดแถวข้ามหน้า (cantSplit)".to_string(),
                            path: Some(p_path),
                            fixable: true,
                        });
                    }
                }
            }
        }
    }

    // Completeness check for 5 chapters + TOC + Bibliography
    let body_text = doc.plain_text(StoryRef::Body);
    for required in ["สารบัญ", "บทที่ 1", "บทที่ 2", "บทที่ 3", "บทที่ 4", "บทที่ 5", "บรรณานุกรม"] {
        if !body_text.contains(required) {
            issues.push(FormatIssue {
                rule: CheckRule::MissingSection,
                severity: IssueSeverity::Error,
                message: format!("ไม่พบหัวข้อสำคัญ `{required}` ในเอกสาร"),
                path: None,
                fixable: false,
            });
        }
    }

    let issue_count = issues.len();
    let fixable_count = issues.iter().filter(|i| i.fixable).count();
    FormatReport {
        profile_id: profile.id.clone(),
        issue_count,
        fixable_count,
        issues,
    }
}

/// Phase 6: Automatically fix all fixable formatting issues in `doc` according to `profile`.
/// Returns the number of adjustments made.
pub fn auto_fix_thesis_format(doc: &mut Document, profile: &ThesisProfile) -> usize {
    let mut fixed = 0usize;
    apply_thesis_styles(doc, profile);

    // Fix section geometry across all section breaks and last_section.
    for block in &mut doc.body {
        if let Block::Para(p) = &**block
            && p.section.is_some()
            && let Block::Para(pm) = Arc::make_mut(block)
            && let Some(sec) = &mut pm.section
        {
            apply_section_geometry(sec, profile);
            fixed += 1;
        }
    }
    apply_section_geometry(&mut doc.last_section, profile);

    // Collapse runs of >= 2 consecutive empty paragraphs without section/page breaks,
    // and clear conflicting per-run font/size/line-spacing overrides.
    let mut cleaned: Blocks = Vec::with_capacity(doc.body.len());
    let mut blank_run = 0usize;
    for block in doc.body.drain(..) {
        match &*block {
            Block::Para(p) => {
                let text = p.plain_text();
                let trimmed = text.trim();
                let is_plain_blank = trimmed.is_empty() && p.section.is_none() && p.objects.is_empty() && p.props.page_break_before != Some(true);
                if is_plain_blank {
                    blank_run += 1;
                    if blank_run >= 2 {
                        fixed += 1;
                        continue;
                    }
                    cleaned.push(block);
                    continue;
                }
                blank_run = 0;

                let mut p_owned = p.clone();
                let mut changed = false;
                for run in &mut p_owned.runs {
                    if run.props.font.take().is_some() {
                        changed = true;
                    }
                    if run.props.font_cs.take().is_some() {
                        changed = true;
                    }
                    if run.props.size.take().is_some() {
                        changed = true;
                    }
                    if run.props.size_cs.take().is_some() {
                        changed = true;
                    }
                }
                while let Some(pos) = p_owned.text.find("  ") {
                    if p_owned.delete(pos, pos + 1).is_err() {
                        break;
                    }
                    changed = true;
                }
                if p_owned.props.line_spacing.take().is_some() {
                    changed = true;
                }
                let style = p_owned.props.style.as_deref().unwrap_or("Normal");
                if style == "Normal" && p_owned.props.indent_first.is_some() {
                    p_owned.props.indent_first = None;
                    changed = true;
                }
                if matches!(style, "Heading1" | "Heading2" | "Heading3") && p_owned.props.keep_next != Some(true) {
                    p_owned.props.keep_next = Some(true);
                    changed = true;
                }
                if changed {
                    fixed += 1;
                    cleaned.push(para_block(p_owned));
                } else {
                    cleaned.push(block);
                }
            }
            _ => {
                blank_run = 0;
                cleaned.push(block);
            }
        }
    }
    doc.body = cleaned;
    doc.ensure_nonempty();
    format_thesis_tables(doc);
    fixed
}

/// Bibliography citation style for Thai theses (Phase 5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ThesisBibStyle {
    #[default]
    Apa7,
    Ieee,
}

impl ThesisBibStyle {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "apa" | "apa7" => Some(Self::Apa7),
            "ieee" => Some(Self::Ieee),
            _ => None,
        }
    }
}

fn clean_bib_val(raw: &str) -> String {
    let mut s = raw.trim().trim_end_matches(',').trim().to_string();
    if (s.starts_with('{') && s.ends_with('}')) || (s.starts_with('"') && s.ends_with('"')) {
        if let Some(inner) = s.get(1..s.len().saturating_sub(1)) {
            s = inner.to_string();
        }
    }
    s.replace(['{', '}'], "").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Phase 5: Parse BibTeX entries (`@article`, `@book`, `@inproceedings`, `@misc`, etc.) into
/// `wordcraft_doc::Source` items.
pub fn parse_bibtex_sources(bib: &str) -> Vec<wordcraft_doc::Source> {
    let mut out = Vec::new();
    let mut rest = bib;
    while let Some(at_pos) = rest.find('@') {
        let after_at = rest.get(at_pos + 1..).unwrap_or("");
        let Some(brace_pos) = after_at.find('{') else { break };
        let entry_type = after_at.get(..brace_pos).unwrap_or("").trim().to_ascii_lowercase();
        let body_start = after_at.get(brace_pos + 1..).unwrap_or("");

        // Find matching closing brace for this entry.
        let mut depth = 1i32;
        let mut end_byte = body_start.len();
        for (bi, ch) in body_start.char_indices() {
            match ch {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        end_byte = bi;
                        break;
                    }
                }
                _ => {}
            }
        }
        let entry_body = body_start.get(..end_byte).unwrap_or("");
        rest = body_start.get(end_byte..).unwrap_or("");

        let Some(first_comma) = entry_body.find(',') else { continue };
        let tag = entry_body.get(..first_comma).unwrap_or("").trim().to_string();
        if tag.is_empty() {
            continue;
        }
        let mut src = wordcraft_doc::Source {
            tag,
            kind: match entry_type.as_str() {
                "article" => "article".to_string(),
                "inproceedings" | "conference" => "conference".to_string(),
                "inbook" | "incollection" => "bookSection".to_string(),
                "phdthesis" | "mastersthesis" | "techreport" => "report".to_string(),
                "online" | "webpage" => "website".to_string(),
                _ => "book".to_string(),
            },
            ..Default::default()
        };

        let fields_str = entry_body.get(first_comma + 1..).unwrap_or("");
        for line in fields_str.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let Some(eq) = trimmed.find('=') else { continue };
            let key = trimmed.get(..eq).unwrap_or("").trim().to_ascii_lowercase();
            let val = clean_bib_val(trimmed.get(eq + 1..).unwrap_or(""));
            match key.as_str() {
                "author" => src.author = val.replace(" and ", "; "),
                "title" => src.title = val,
                "year" => src.year = val,
                "publisher" => src.publisher = val,
                "address" | "location" => src.city = val,
                "journal" | "booktitle" => src.journal = val,
                "volume" => src.volume = val,
                "number" | "issue" => src.issue = val,
                "pages" => src.pages = val.replace("--", "-"),
                "url" => src.url = val,
                "doi" => src.doi = val,
                "edition" => src.edition = val,
                "editor" => src.editor = val.replace(" and ", "; "),
                _ => {}
            }
        }
        out.push(src);
    }
    out
}

/// Phase 5: Parse RIS entries (`TY  -` ... `ER  -`) into `wordcraft_doc::Source` items.
pub fn parse_ris_sources(ris: &str) -> Vec<wordcraft_doc::Source> {
    let mut out = Vec::new();
    let mut cur: Option<wordcraft_doc::Source> = None;
    let mut authors: Vec<String> = Vec::new();
    let mut sp = String::new();
    let mut ep = String::new();
    let mut auto_idx = 1usize;

    let flush = |cur: &mut Option<wordcraft_doc::Source>,
                 authors: &mut Vec<String>,
                 sp: &mut String,
                 ep: &mut String,
                 out: &mut Vec<wordcraft_doc::Source>,
                 auto_idx: &mut usize| {
        if let Some(mut s) = cur.take() {
            if !authors.is_empty() {
                s.author = authors.join("; ");
            }
            if !sp.is_empty() {
                s.pages = if ep.is_empty() { sp.clone() } else { format!("{sp}-{ep}") };
            }
            if s.tag.is_empty() {
                s.tag = format!("ref{auto_idx}");
                *auto_idx += 1;
            }
            out.push(s);
        }
        authors.clear();
        sp.clear();
        ep.clear();
    };

    for raw_line in ris.lines() {
        let line = raw_line.trim_end();
        if line.len() < 6 || line.get(2..6) != Some("  - ") {
            continue;
        }
        let code = line.get(..2).unwrap_or("");
        let val = line.get(6..).unwrap_or("").trim();
        match code {
            "TY" => {
                flush(&mut cur, &mut authors, &mut sp, &mut ep, &mut out, &mut auto_idx);
                let kind = match val {
                    "JOUR" => "article",
                    "CONF" | "CPAPER" => "conference",
                    "CHAP" => "bookSection",
                    "ELEC" => "website",
                    "RPRT" | "THES" => "report",
                    _ => "book",
                };
                cur = Some(wordcraft_doc::Source { kind: kind.to_string(), ..Default::default() });
            }
            "ER" => flush(&mut cur, &mut authors, &mut sp, &mut ep, &mut out, &mut auto_idx),
            _ => {
                if let Some(s) = &mut cur {
                    match code {
                        "ID" => s.tag = val.to_string(),
                        "AU" | "A1" => authors.push(val.to_string()),
                        "TI" | "T1" => s.title = val.to_string(),
                        "PY" | "Y1" => s.year = val.chars().take(4).collect(),
                        "PB" => s.publisher = val.to_string(),
                        "CY" => s.city = val.to_string(),
                        "JO" | "JF" | "T2" => s.journal = val.to_string(),
                        "VL" => s.volume = val.to_string(),
                        "IS" => s.issue = val.to_string(),
                        "SP" => sp = val.to_string(),
                        "EP" => ep = val.to_string(),
                        "UR" => s.url = val.to_string(),
                        "DO" => s.doi = val.to_string(),
                        _ => {}
                    }
                }
            }
        }
    }
    flush(&mut cur, &mut authors, &mut sp, &mut ep, &mut out, &mut auto_idx);
    out
}

/// Phase 5: Auto-detect BibTeX or RIS and merge new sources into `doc.sources` (deduplicating by tag).
pub fn import_bibliography_sources(doc: &mut Document, input: &str) -> usize {
    let parsed = if input.contains("TY  -") { parse_ris_sources(input) } else { parse_bibtex_sources(input) };
    let mut added = 0usize;
    for src in parsed {
        if !doc.sources.iter().any(|existing| existing.tag == src.tag) {
            doc.sources.push(src);
            added += 1;
        }
    }
    added
}

fn is_thai_first(s: &str) -> bool {
    s.trim_start().chars().next().is_some_and(|c| ('\u{0E00}'..='\u{0E7F}').contains(&c))
}

/// Phase 5: Sort sources in Thai academic order: Thai entries first (ก–ฮ), then English/Latin (A–Z).
pub fn sort_sources_thai_first(sources: &[wordcraft_doc::Source]) -> Vec<wordcraft_doc::Source> {
    let mut v = sources.to_vec();
    v.sort_by(|a, b| {
        let a_key = if a.author.trim().is_empty() { &a.title } else { &a.author };
        let b_key = if b.author.trim().is_empty() { &b.title } else { &b.author };
        let a_th = is_thai_first(a_key);
        let b_th = is_thai_first(b_key);
        b_th.cmp(&a_th)
            .then_with(|| a_key.to_lowercase().cmp(&b_key.to_lowercase()))
            .then_with(|| a.year.cmp(&b.year))
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });
    v
}

/// Phase 5: Format an in-text citation in APA 7 (`(ผู้แต่ง, ปี)`) or IEEE (`[n]`).
pub fn format_in_text_citation(src: &wordcraft_doc::Source, style: ThesisBibStyle, n: usize, pages: &str) -> String {
    match style {
        ThesisBibStyle::Ieee => {
            if pages.trim().is_empty() {
                format!("[{n}]")
            } else {
                format!("[{n}, p. {}]", pages.trim())
            }
        }
        ThesisBibStyle::Apa7 => {
            let first_author = src.author.split(';').next().unwrap_or("").trim();
            let short_author = if is_thai_first(first_author) {
                first_author.to_string()
            } else {
                first_author.split(',').next().unwrap_or(first_author).trim().to_string()
            };
            let lead = if short_author.is_empty() { src.title.as_str() } else { short_author.as_str() };
            let yr = if src.year.trim().is_empty() { "n.d." } else { src.year.trim() };
            if pages.trim().is_empty() {
                format!("({lead}, {yr})")
            } else {
                format!("({lead}, {yr}, p. {})", pages.trim())
            }
        }
    }
}

/// Phase 5: Format one bibliography entry in APA 7 (Thai/English) or IEEE.
pub fn format_thesis_bib_entry(src: &wordcraft_doc::Source, style: ThesisBibStyle, n: usize) -> String {
    let authors = src.author.replace("; ", ", ");
    let yr = if src.year.trim().is_empty() { "ม.ป.ป." } else { src.year.trim() };
    match style {
        ThesisBibStyle::Ieee => {
            let mut parts = vec![format!("[{n}]")];
            if !authors.is_empty() {
                parts.push(format!("{authors},"));
            }
            if !src.title.is_empty() {
                parts.push(format!("\"{},\"", src.title));
            }
            if !src.journal.is_empty() {
                parts.push(format!("{},", src.journal));
            } else if !src.publisher.is_empty() {
                parts.push(format!("{},", src.publisher));
            }
            if !src.volume.is_empty() {
                parts.push(format!("vol. {},", src.volume));
            }
            if !src.pages.is_empty() {
                parts.push(format!("pp. {},", src.pages));
            }
            parts.push(format!("{yr}."));
            if !src.doi.is_empty() {
                parts.push(format!("doi: {}.", src.doi));
            }
            parts.join(" ")
        }
        ThesisBibStyle::Apa7 => {
            let mut out = String::new();
            if !authors.is_empty() {
                out.push_str(&authors);
                if !out.ends_with('.') {
                    out.push('.');
                }
                out.push(' ');
            }
            out.push_str(&format!("({yr}). "));
            if !src.title.is_empty() {
                out.push_str(&src.title);
                if !out.ends_with('.') {
                    out.push('.');
                }
                out.push(' ');
            }
            if !src.journal.is_empty() {
                out.push_str(&src.journal);
                if !src.volume.is_empty() {
                    out.push_str(&format!(", {}", src.volume));
                    if !src.issue.is_empty() {
                        out.push_str(&format!("({})", src.issue));
                    }
                }
                if !src.pages.is_empty() {
                    out.push_str(&format!(", {}", src.pages));
                }
                out.push('.');
            } else if !src.publisher.is_empty() {
                if !src.city.is_empty() {
                    out.push_str(&format!("{}: ", src.city));
                }
                out.push_str(&src.publisher);
                out.push('.');
            }
            if !src.doi.is_empty() {
                out.push_str(&format!(" https://doi.org/{}", src.doi.trim_start_matches("https://doi.org/")));
            } else if !src.url.is_empty() {
                out.push_str(&format!(" {}", src.url));
            }
            out.trim().to_string()
        }
    }
}

/// Phase 5: Rebuild the `บรรณานุกรม` section with sorted entries (Thai first, then English)
/// and hanging indentation (0.5 in = 36 pt).
pub fn rebuild_thesis_bibliography(s: &mut Session, style: ThesisBibStyle) -> usize {
    let sorted = if style == ThesisBibStyle::Apa7 {
        sort_sources_thai_first(&s.doc.sources)
    } else {
        s.doc.sources.clone()
    };

    // Locate `บรรณานุกรม` heading; remove existing placeholder/entries up to next Heading1 or section break.
    let bib_idx = s.doc.body.iter().position(|b| match &**b {
        Block::Para(p) => {
            let t = p.plain_text();
            let tr = t.trim();
            tr == "บรรณานุกรม" || tr == "เอกสารอ้างอิง" || tr.eq_ignore_ascii_case("References")
        }
        _ => false,
    });

    let insert_at = if let Some(idx) = bib_idx {
        let mut end = idx + 1;
        while let Some(b) = s.doc.body.get(end) {
            match &**b {
                Block::Para(p) if p.section.is_some() || p.props.style.as_deref() == Some("Heading1") => break,
                _ => end += 1,
            }
        }
        s.doc.body.drain(idx + 1..end);
        idx + 1
    } else {
        s.doc.body.push(para_block(plain_para("บรรณานุกรม", "Heading1")));
        s.doc.body.len()
    };

    let mut entries: Blocks = Vec::with_capacity(sorted.len());
    for (i, src) in sorted.iter().enumerate() {
        let line = format_thesis_bib_entry(src, style, i + 1);
        let mut p = plain_para(&line, "Normal");
        p.props.align = Some(Align::Left);
        p.props.indent_left = Some(36.0);
        p.props.indent_first = Some(-36.0);
        entries.push(para_block(p));
    }
    let count = entries.len();
    for (offset, blk) in entries.into_iter().enumerate() {
        s.doc.body.insert(insert_at + offset, blk);
    }
    s.doc.ensure_nonempty();
    s.clamp_selection();
    count
}

/// Cross-check result between in-text `CITATION` fields and `Document::sources` (Phase 5).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CitationAudit {
    pub total_sources: usize,
    pub total_citations: usize,
    pub cited_but_missing_source: Vec<String>,
    pub in_sources_but_uncited: Vec<String>,
}

/// Phase 5: Audit all `CITATION <tag>` fields in `doc` against `doc.sources` to catch
/// dangling citations and uncited bibliography entries.
pub fn audit_thesis_citations(doc: &Document) -> CitationAudit {
    let mut cited_tags: Vec<String> = Vec::new();
    for path in doc.para_paths(StoryRef::Body) {
        let Some(p) = doc.para(StoryRef::Body, &path) else { continue };
        for obj in &p.objects {
            if let InlineObject::Field { instr, .. } = obj {
                let parts: Vec<&str> = instr.split_whitespace().collect();
                if parts.first().is_some_and(|name| name.eq_ignore_ascii_case("CITATION"))
                    && let Some(tag) = parts.get(1)
                    && !cited_tags.iter().any(|t| t == tag)
                {
                    cited_tags.push((*tag).to_string());
                }
            }
        }
    }

    let cited_but_missing_source: Vec<String> = cited_tags
        .iter()
        .filter(|tag| !doc.sources.iter().any(|s| &s.tag == *tag))
        .cloned()
        .collect();
    let in_sources_but_uncited: Vec<String> = doc
        .sources
        .iter()
        .filter(|s| !cited_tags.iter().any(|t| t == &s.tag))
        .map(|s| s.tag.clone())
        .collect();

    CitationAudit {
        total_sources: doc.sources.len(),
        total_citations: cited_tags.len(),
        cited_but_missing_source,
        in_sources_but_uncited,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header_or_footer_text(pg: &wordcraft_layout::Page, top_right: bool) -> String {
        let items = if top_right { &pg.header } else { &pg.footer };
        items
            .iter()
            .flat_map(|it| match it {
                wordcraft_layout::Placed::Lines { para, .. } => para.shown.iter().map(|x| x.1.clone()).collect(),
                _ => Vec::new(),
            })
            .collect::<String>()
            .trim()
            .to_string()
    }

    #[test]
    fn profile_json_round_trip() {
        let p = ThesisProfile::default();
        let json = p.to_json().unwrap();
        let back = ThesisProfile::from_json(&json).unwrap();
        assert_eq!(p, back);
        assert_eq!(ThesisProfile::presets().len(), 3);
    }

    #[test]
    fn template_has_5_chapters_sections_and_page_numbers() {
        let profile = ThesisProfile::default();
        let mut s = create_thesis_template(&profile).unwrap();

        let text = s.doc.plain_text(StoryRef::Body);
        for ch in ["บทที่ 1", "บทที่ 2", "บทที่ 3", "บทที่ 4", "บทที่ 5", "สารบัญ", "บรรณานุกรม"] {
            assert!(text.contains(ch), "missing `{ch}` in template");
        }

        let pages = &s.layout().pages;
        assert!(pages.len() >= 10, "expected >= 10 pages, got {}", pages.len());
        let nums: Vec<String> = pages.iter().map(|pg| header_or_footer_text(pg, true)).collect();
        // Page 0 (outer cover), 1 (inner title), and 2 (approval) must be empty.
        assert_eq!(nums.first().map(String::as_str), Some(""));
        assert_eq!(nums.get(1).map(String::as_str), Some(""));
        assert_eq!(nums.get(2).map(String::as_str), Some(""));
        // Front matter starts with ก.
        assert_eq!(nums.get(3).map(String::as_str), Some("ก"), "nums={nums:?}");

        // DOCX round-trip
        let docx = export_thesis_bytes(&s, "thesis.docx").unwrap();
        let reopened = io::open_bytes("thesis.docx", &docx).unwrap();
        assert!(reopened.sections().len() >= 8);

        // PDF export
        let pdf = export_thesis_bytes(&s, "thesis.pdf").unwrap();
        assert!(pdf.starts_with(b"%PDF-"), "valid PDF header");
    }

    #[test]
    fn markdown_import_builds_chapters_tables_captions_equations_and_pdf() {
        let md = "\
# บทคัดย่อ

งานวิจัยนี้ศึกษาการจัดหน้าเล่มวิจัยอัตโนมัติ

# บทที่ 1 บทนำ

## 1.1 ความเป็นมา

ข้อความทดสอบในบทที่ 1

ตาราง: ข้อมูลตัวอย่าง

| รายการ | ค่า |
|---|---|
| ก | 10 |
| ข | 20 |

$$E = mc^2$$

# บทที่ 2 เอกสารที่เกี่ยวข้อง

## 2.1 ทฤษฎี

ภาพ: สถาปัตยกรรมระบบ

# บรรณานุกรม

สมชาย ใจดี. (2569). การจัดหน้าเอกสาร.
";
        let profile = ThesisProfile::default();
        let s = import_thesis_markdown(md, &profile).unwrap();
        let body = s.doc.plain_text(StoryRef::Body);
        assert!(body.contains("ตารางที่ 1.1 ข้อมูลตัวอย่าง"), "body={body}");
        assert!(body.contains("ภาพที่ 2.1 สถาปัตยกรรมระบบ"), "body={body}");
        assert!(body.contains("(1.1)"), "equation number in body={body}");
        assert!(body.contains("สารบัญ"), "TOC generated");

        let has_formatted_table = s.doc.body.iter().any(|b| match &**b {
            Block::Table(t) => t.rows.first().is_some_and(|r| r.props.header && r.props.cant_split),
            _ => false,
        });
        assert!(has_formatted_table, "table should have header=true and cant_split=true");

        let pdf = export_thesis_bytes(&s, "imported.pdf").unwrap();
        assert!(pdf.starts_with(b"%PDF-"));
    }

    #[test]
    fn metadata_generates_cover_inner_title_approval_and_abstracts() {
        let meta = ThesisMetadata {
            title_th: "ระบบจัดหน้าเล่มวิจัยอัตโนมัติ".to_string(),
            title_en: "Automated Thesis Layout System".to_string(),
            author_th: "นายสมชาย ใจดี".to_string(),
            author_en: "Mr. Somchai Jaidee".to_string(),
            student_id: "65010001".to_string(),
            advisor_th: "รศ.ดร.วิชัย เก่งมาก".to_string(),
            university_th: "มหาวิทยาลัยเทคโนโลยีตัวอย่าง".to_string(),
            academic_year_th: "2569".to_string(),
            abstract_th: "บทคัดย่อทดสอบ".to_string(),
            abstract_en: "Test abstract.".to_string(),
            ..Default::default()
        };
        let json = meta.to_json().unwrap();
        let back = ThesisMetadata::from_json(&json).unwrap();
        assert_eq!(meta, back);

        let profile = ThesisProfile::default();
        let mut s = create_thesis_template_with_meta(&profile, &meta).unwrap();
        let body = s.doc.plain_text(StoryRef::Body);
        assert!(body.contains("ระบบจัดหน้าเล่มวิจัยอัตโนมัติ"));
        assert!(body.contains("Automated Thesis Layout System"));
        assert!(body.contains("นายสมชาย ใจดี"));
        assert!(body.contains("รศ.ดร.วิชัย เก่งมาก"));
        assert!(body.contains("หน้าอนุมัติ"));
        assert!(body.contains("บทคัดย่อทดสอบ"));

        // Re-applying metadata replaces Section 0 cleanly.
        let mut updated_meta = meta.clone();
        updated_meta.title_th = "ชื่อเรื่องใหม่หลังแก้ไข".to_string();
        apply_thesis_metadata(&mut s, &updated_meta, &profile).unwrap();
        let updated_body = s.doc.plain_text(StoryRef::Body);
        assert!(updated_body.contains("ชื่อเรื่องใหม่หลังแก้ไข"));
    }

    #[test]
    fn format_checker_detects_and_auto_fixes_violations() {
        let profile = ThesisProfile::default();
        let mut s = create_thesis_template(&profile).unwrap();

        // Clean template should have 0 formatting errors.
        let clean = check_thesis_format(&s.doc, &profile);
        assert_eq!(clean.issue_count, 0, "unexpected issues: {:?}", clean.issues);

        // Introduce violations: wrong margin, wrong font/size, double space, consecutive blanks.
        s.doc.last_section.margin_left = 36.0;
        let mut bad_p = Paragraph::with_text("ข้อความ  ทดสอบ", CharProps { font: Some("Arial".into()), size: Some(12.0), ..Default::default() });
        bad_p.props.indent_first = Some(0.0);
        s.doc.body.push(para_block(bad_p));
        s.doc.body.push(para_block(Paragraph::new()));
        s.doc.body.push(para_block(Paragraph::new()));

        let report = check_thesis_format(&s.doc, &profile);
        assert!(report.issues.iter().any(|i| i.rule == CheckRule::Margins));
        assert!(report.issues.iter().any(|i| i.rule == CheckRule::FontFamily));
        assert!(report.issues.iter().any(|i| i.rule == CheckRule::FirstLineIndent));
        assert!(report.issues.iter().any(|i| i.rule == CheckRule::BlankParagraphRun));

        let fixed = auto_fix_thesis_format(&mut s.doc, &profile);
        assert!(fixed > 0);
        let after = check_thesis_format(&s.doc, &profile);
        assert_eq!(after.issue_count, 0, "remaining issues: {:?}", after.issues);
    }

    #[test]
    fn bibtex_ris_import_thai_english_sort_and_citation_audit() {
        let bib = r#"
@book{smith2025,
  author = {Smith, John},
  title = {Automated Layout},
  year = {2025},
  publisher = {Tech Press},
}
@article{somchai2569,
  author = {สมชาย ใจดี},
  title = {การจัดหน้าเล่มวิจัย},
  journal = {วารสารวิชาการ},
  year = {2569},
  volume = {10},
  pages = {1--15},
}
"#;
        let ris = "TY  - JOUR\nID  - jane2024\nAU  - Doe, Jane\nTI  - Thai Typography\nPY  - 2024\nJO  - Journal of Print\nER  - \n";

        let profile = ThesisProfile::default();
        let mut s = create_thesis_template(&profile).unwrap();
        assert_eq!(import_bibliography_sources(&mut s.doc, bib), 2);
        assert_eq!(import_bibliography_sources(&mut s.doc, ris), 1);
        assert_eq!(s.doc.sources.len(), 3);

        // Thai-first sorting: สมชาย comes before Doe, Jane and Smith, John
        let sorted = sort_sources_thai_first(&s.doc.sources);
        assert_eq!(sorted.first().map(|x| x.tag.as_str()), Some("somchai2569"));
        assert_eq!(format_in_text_citation(&sorted[0], ThesisBibStyle::Apa7, 1, ""), "(สมชาย ใจดี, 2569)");
        assert_eq!(format_in_text_citation(&sorted[1], ThesisBibStyle::Ieee, 2, ""), "[2]");

        // Rebuild APA 7 bibliography
        let written = rebuild_thesis_bibliography(&mut s, ThesisBibStyle::Apa7);
        assert_eq!(written, 3);
        let text = s.doc.plain_text(StoryRef::Body);
        assert!(text.contains("สมชาย ใจดี. (2569). การจัดหน้าเล่มวิจัย."));

        // Insert a CITATION field for somchai2569 and a dangling missing2099
        let mut p = Paragraph::new();
        let _ = p.insert_object(
            0,
            InlineObject::Field {
                instr: "CITATION somchai2569".into(),
                result: "(สมชาย ใจดี, 2569)".into(),
                locked: false,
                dirty: false,
                code: false,
                form: String::new(),
            },
            &CharProps::default(),
        );
        let _ = p.insert_object(
            p.len(),
            InlineObject::Field {
                instr: "CITATION missing2099".into(),
                result: "(missing)".into(),
                locked: false,
                dirty: false,
                code: false,
                form: String::new(),
            },
            &CharProps::default(),
        );
        s.doc.body.push(para_block(p));

        let audit = audit_thesis_citations(&s.doc);
        assert_eq!(audit.cited_but_missing_source, vec!["missing2099"]);
        assert_eq!(audit.in_sources_but_uncited, vec!["smith2025", "jane2024"]);
    }
}
