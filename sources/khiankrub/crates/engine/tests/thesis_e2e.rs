//! End-to-end integration tests for Thai 5-chapter thesis layout across all institution
//! profiles: cover/approval, front-matter numbering, chapter page-number hiding, TOC/LOF/LOT,
//! BibTeX/APA7 bibliography, format checker/auto-fix, DOCX round-trip, and PDF export.
#![cfg(not(target_arch = "wasm32"))]

use wordcraft_doc::StoryRef;
use wordcraft_engine::io;
use wordcraft_engine::thesis::{
    ThesisBibStyle, ThesisMetadata, ThesisProfile, audit_thesis_citations, auto_fix_thesis_format, check_thesis_format,
    create_thesis_template_with_meta, export_thesis_bytes, import_bibliography_sources, import_thesis_markdown_with_meta,
    rebuild_thesis_bibliography,
};

fn header_text(pg: &wordcraft_layout::Page) -> String {
    pg.header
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
fn all_institution_profiles_round_trip_docx_and_pdf() {
    let meta = ThesisMetadata {
        title_th: "ระบบจัดหน้าเล่มวิจัยอัตโนมัติ".to_string(),
        title_en: "Automated Thesis Layout System".to_string(),
        author_th: "นายสมชาย ใจดี".to_string(),
        author_en: "Somchai Jaidee".to_string(),
        advisor_th: "รศ.ดร.วิชัย เก่งมาก".to_string(),
        university_th: "มหาวิทยาลัยตัวอย่าง".to_string(),
        ..Default::default()
    };

    for profile in ThesisProfile::presets() {
        let mut s = create_thesis_template_with_meta(&profile, &meta).unwrap();
        let pages = &s.layout().pages;
        assert!(pages.len() >= 10, "{}: expected >= 10 pages", profile.id);

        let nums: Vec<String> = pages.iter().map(header_text).collect();
        // Cover, inner title, approval have no page numbers.
        assert_eq!(nums.first().map(String::as_str), Some(""), "{}: cover", profile.id);
        assert_eq!(nums.get(1).map(String::as_str), Some(""), "{}: inner", profile.id);
        assert_eq!(nums.get(2).map(String::as_str), Some(""), "{}: approval", profile.id);

        let expected_front_1 = if profile.id == "roman-front" { "i" } else { "ก" };
        assert_eq!(nums.get(3).map(String::as_str), Some(expected_front_1), "{}: nums={nums:?}", profile.id);

        // Format checker passes on clean template.
        let report = check_thesis_format(&s.doc, &profile);
        assert_eq!(report.issue_count, 0, "{}: {:?}", profile.id, report.issues);

        // DOCX round-trip preserves sections and metadata.
        let docx = export_thesis_bytes(&s, "thesis.docx").unwrap();
        let reopened = io::open_bytes("thesis.docx", &docx).unwrap();
        assert!(reopened.sections().len() >= 8, "{}: sections after reopen", profile.id);
        assert!(reopened.plain_text(StoryRef::Body).contains("ระบบจัดหน้าเล่มวิจัยอัตโนมัติ"));

        // PDF export produces valid PDF.
        let pdf = export_thesis_bytes(&s, "thesis.pdf").unwrap();
        assert!(pdf.starts_with(b"%PDF-"), "{}: valid PDF", profile.id);
    }
}

#[test]
fn full_markdown_to_bibliography_check_fix_and_export_pipeline() {
    let md = "\
# บทคัดย่อ

งานวิจัยนี้ทดสอบกระบวนการทำงานครบวงจร

# บทที่ 1 บทนำ

## 1.1 ความเป็นมา

ข้อความทดสอบในบทที่ 1

ตาราง: สรุปผล

| หัวข้อ | ค่า |
|---|---|
| A | 100 |

$$a^2 + b^2 = c^2$$

# บทที่ 2 เอกสารที่เกี่ยวข้อง

## 2.1 ทฤษฎี

# บทที่ 3 วิธีดำเนินการวิจัย

## 3.1 ขั้นตอน

# บทที่ 4 ผลการวิจัย

## 4.1 ผลลัพธ์

# บทที่ 5 สรุปผล อภิปรายผล และข้อเสนอแนะ

## 5.1 สรุปผล

# บรรณานุกรม
";

    let bib = r#"
@article{thai2569,
  author = {กมล ใจดี},
  title = {การจัดหน้าเอกสารภาษาไทย},
  journal = {วารสารวิจัย},
  year = {2569},
}
@book{eng2025,
  author = {Doe, John},
  title = {Modern Typesetting},
  year = {2025},
  publisher = {Academic Press},
}
"#;

    let profile = ThesisProfile::default();
    let meta = ThesisMetadata::default();
    let mut s = import_thesis_markdown_with_meta(md, &profile, &meta).unwrap();
    assert_eq!(import_bibliography_sources(&mut s.doc, bib), 2);
    assert_eq!(rebuild_thesis_bibliography(&mut s, ThesisBibStyle::Apa7), 2);

    let audit = audit_thesis_citations(&s.doc);
    assert_eq!(audit.total_sources, 2);

    let _ = auto_fix_thesis_format(&mut s.doc, &profile);
    let report = check_thesis_format(&s.doc, &profile);
    assert_eq!(
        report.issues.iter().filter(|i| i.fixable).count(),
        0,
        "all fixable issues resolved: {:?}",
        report.issues
    );

    let docx = export_thesis_bytes(&s, "pipeline.docx").unwrap();
    let reopened = io::open_bytes("pipeline.docx", &docx).unwrap();
    let text = reopened.plain_text(StoryRef::Body);
    assert!(text.contains("กมล ใจดี. (2569). การจัดหน้าเอกสารภาษาไทย."));
    assert!(text.contains("Doe, John. (2025). Modern Typesetting."));
}
