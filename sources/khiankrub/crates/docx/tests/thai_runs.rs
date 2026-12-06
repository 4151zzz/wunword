//! Thai text is saved in runs marked complex script (`w:cs`, ECMA-376 Part 1 §17.3.2.7), as Word
//! saves typed Thai. Word breaks lines in unmarked Thai only at spaces (and mid-word where a
//! stretch is longer than the line), so a Thai Distributed paragraph spread whole lines letter by
//! letter (checked in Word for Mac with the owner's document).

use std::io::Read;

use wordcraft_doc::props::{Align, CharProps};
use wordcraft_doc::{Document, para_block};

fn part(bytes: &[u8], name: &str) -> String {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut s = String::new();
    z.by_name(name).unwrap().read_to_string(&mut s).unwrap();
    s
}

fn doc(text: &str) -> Document {
    let mut d = Document::from_text(text);
    let mut p = d.body[0].as_para().unwrap().clone();
    p.props.align = Some(Align::ThaiDistribute);
    d.body = vec![para_block(p)];
    d
}

#[test]
fn thai_text_is_written_in_complex_script_runs() {
    let text = "ในยามเช้าตรู่ ที่สายหมอก Word 2024 แสงแดด.";
    let out = wordcraft_docx::write(&doc(text)).unwrap();
    let body = part(&out, "word/document.xml");
    assert!(body.contains(r#"<w:r><w:rPr><w:cs/></w:rPr><w:t xml:space="preserve">ในยามเช้าตรู่ ที่สายหมอก</w:t></w:r>"#), "{body}");
    assert!(body.contains(r#"<w:r><w:t xml:space="preserve"> Word 2024 </w:t></w:r>"#), "{body}");
    assert!(body.contains(r#"<w:r><w:rPr><w:cs/></w:rPr><w:t xml:space="preserve">แสงแดด</w:t></w:r>"#), "{body}");
    // The text reads back whole, and saving again adds no further marks or runs.
    let back = wordcraft_docx::read(&out).unwrap();
    assert_eq!(back.body[0].as_para().unwrap().text, text);
    let again = part(&wordcraft_docx::write(&back).unwrap(), "word/document.xml");
    assert_eq!(again.matches("<w:cs/>").count(), 2, "{again}");
}

#[test]
fn bold_thai_stays_bold_in_word() {
    let mut d = doc("ตัวหนา");
    let mut p = d.body[0].as_para().unwrap().clone();
    for r in p.runs.iter_mut() {
        r.props = CharProps { bold: Some(true), ..r.props.clone() };
    }
    d.body = vec![para_block(p)];
    let body = part(&wordcraft_docx::write(&d).unwrap(), "word/document.xml");
    assert!(body.contains("<w:b/><w:bCs/>") && body.contains("<w:cs/>"), "{body}");
}

#[test]
fn latin_text_is_unchanged() {
    let body = part(&wordcraft_docx::write(&doc("Plain English, 2024.")).unwrap(), "word/document.xml");
    assert!(!body.contains("<w:cs/>"), "{body}");
    assert!(body.contains(r#"<w:r><w:t xml:space="preserve">Plain English, 2024.</w:t></w:r>"#), "{body}");
}
