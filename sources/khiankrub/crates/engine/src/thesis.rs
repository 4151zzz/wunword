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
    b.push(para_block(plain_para(&format!("ผู้วิจัย: {}   อาจารย์ที่ปรึกษา: {}", meta.author_th, meta.advisor_th), "Normal")));
    b.push(para_block(plain_para(&meta.abstract_th, "Normal")));
    if !meta.keywords_th.is_empty() {
        b.push(para_block(plain_para(&format!("คำสำคัญ: {}", meta.keywords_th.join(", ")), "Normal")));
    }

    b.push(para_block(para_with_page_break("Abstract", "TOCHeading")));
    b.push(para_block(plain_para(&format!("Title: {}", meta.title_en), "Normal")));
    b.push(para_block(plain_para(&format!("Author: {}   Academic Year: {}", meta.author_en, meta.academic_year_en), "Normal")));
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
}
