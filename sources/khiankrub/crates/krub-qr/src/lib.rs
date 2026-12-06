//! QR codes for the KrubOffice applications (QR.1, owner 2026-12-01): a link, an e-mail address
//! or any text to a QR code picture, made on the computer itself (no web service, the link goes
//! nowhere). Shared by KhianKrub, KhitKrub and PhutKrub: keep the three copies the same.
//!
//! Error correction level M (about 15% of the code can be dirty or covered), a quiet zone of
//! four modules all round, a white background. [`png`] draws whole pixels per module so the
//! picture stays sharp; [`svg`] is one path of module squares.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use qrcode::{Color, EcLevel, QrCode};

/// The quiet zone round the code, in modules (the QR standard's four).
pub const QUIET: usize = 4;
/// Past this many characters the code gets dense and hard to scan: the dialogs warn.
pub const LONG_TEXT: usize = 1000;
/// The pixel width [`png`] aims for (about 1000 × 1000, sharp in print at 4 cm).
pub const PNG_TARGET: u32 = 1000;
/// The dialog's sizes: small, medium (the default), large, in centimetres.
pub const SIZES_CM: [f32; 3] = [3.0, 4.0, 6.0];
/// The dialog's colours: black (the default), navy, dark red, dark green.
pub const COLOURS: [[u8; 3]; 4] = [[0x00, 0x00, 0x00], [0x0E, 0x2F, 0x84], [0x7A, 0x1F, 0x1F], [0x1F, 0x5F, 0x3A]];

/// Why no code could be made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QrError {
    /// Nothing to encode.
    Empty,
    /// More than a QR code holds.
    TooLong,
}

impl QrError {
    /// The English source text the apps translate.
    pub fn message(self) -> &'static str {
        match self {
            QrError::Empty => "Type or paste a link",
            QrError::TooLong => "This text is too long for a QR code",
        }
    }
}

impl std::fmt::Display for QrError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.message())
    }
}

impl std::error::Error for QrError {}

/// The code's modules without the quiet zone: `n` modules square, row by row, `true` = dark.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Matrix {
    pub n: usize,
    pub dark: Vec<bool>,
}

impl Matrix {
    /// Whether the module at column `x`, row `y` is dark (outside the code: light).
    pub fn at(&self, x: usize, y: usize) -> bool {
        x < self.n && y < self.n && self.dark[y * self.n + x]
    }

    /// Modules across including the quiet zone on both sides.
    pub fn width_with_quiet(&self) -> usize {
        self.n + 2 * QUIET
    }
}

/// The text the code holds: as typed, without the spaces and line breaks round it.
pub fn clean(text: &str) -> &str {
    text.trim()
}

/// Encode `text` (trimmed) at error correction level M.
pub fn matrix(text: &str) -> Result<Matrix, QrError> {
    let text = clean(text);
    if text.is_empty() {
        return Err(QrError::Empty);
    }
    let code = QrCode::with_error_correction_level(text.as_bytes(), EcLevel::M).map_err(|_| QrError::TooLong)?;
    let n = code.width();
    let dark = code.to_colors().into_iter().map(|c| c == Color::Dark).collect();
    Ok(Matrix { n, dark })
}

/// A warning to show under the field, or `None` when the text makes a good code. `Err` texts
/// can't be encoded at all (the dialogs disable Insert, Save and Copy); a long text still
/// encodes but warns.
pub fn check(text: &str) -> Result<Option<&'static str>, QrError> {
    matrix(text)?;
    Ok((clean(text).chars().count() > LONG_TEXT).then_some("The link is very long: the QR code will be dense and hard to scan"))
}

/// The code as RGBA pixels, `scale` pixels per module, quiet zone included, white background.
pub fn rgba(m: &Matrix, fg: [u8; 3], scale: u32) -> image::RgbaImage {
    let scale = scale.max(1);
    let side = m.width_with_quiet() as u32 * scale;
    image::RgbaImage::from_fn(side, side, |x, y| {
        let (mx, my) = ((x / scale) as usize, (y / scale) as usize);
        let dark = mx >= QUIET && my >= QUIET && m.at(mx - QUIET, my - QUIET);
        if dark { image::Rgba([fg[0], fg[1], fg[2], 255]) } else { image::Rgba([255, 255, 255, 255]) }
    })
}

/// Whole pixels per module for a picture about `px_target` pixels across (at least 1).
pub fn scale_for(m: &Matrix, px_target: u32) -> u32 {
    (px_target / m.width_with_quiet() as u32).max(1)
}

/// Encode an RGBA image as PNG bytes.
pub fn encode_png(img: &image::RgbaImage) -> Vec<u8> {
    let mut out = Vec::new();
    let enc = image::codecs::png::PngEncoder::new(&mut out);
    // Writing to a Vec can't fail for a well-formed image.
    let _ = image::ImageEncoder::write_image(enc, img.as_raw(), img.width(), img.height(), image::ExtendedColorType::Rgba8);
    out
}

/// The code as a square PNG about `px_target` pixels across (whole pixels per module), `fg` on
/// white.
pub fn png(text: &str, fg: [u8; 3], px_target: u32) -> Result<Vec<u8>, QrError> {
    let m = matrix(text)?;
    Ok(encode_png(&rgba(&m, fg, scale_for(&m, px_target))))
}

/// The code as an SVG picture: a white square and one path of module squares in `fg`, one user
/// unit per module, with `caption` (the link, say) in a line under it when given.
pub fn svg(text: &str, fg: [u8; 3], caption: Option<&str>) -> Result<String, QrError> {
    let m = matrix(text)?;
    let side = m.width_with_quiet();
    let mut path = String::new();
    for y in 0..m.n {
        let mut x = 0;
        while x < m.n {
            if m.at(x, y) {
                // One rectangle per run of dark modules in the row keeps the file small.
                let start = x;
                while x < m.n && m.at(x, y) {
                    x += 1;
                }
                path.push_str(&format!("M{} {}h{}v1h-{}z", start + QUIET, y + QUIET, x - start, x - start));
            } else {
                x += 1;
            }
        }
    }
    let colour = format!("#{:02X}{:02X}{:02X}", fg[0], fg[1], fg[2]);
    let caption = caption.map(clean).filter(|c| !c.is_empty());
    // The caption line: 2.4 modules high, under the code inside the quiet zone's white.
    let height = if caption.is_some() { side + 3 } else { side };
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {side} {height}\" width=\"{w}\" height=\"{h}\" shape-rendering=\"crispEdges\">\n\
         <rect width=\"{side}\" height=\"{height}\" fill=\"#FFFFFF\"/>\n\
         <path fill=\"{colour}\" d=\"{path}\"/>\n",
        w = side * 10,
        h = height * 10,
    );
    if let Some(c) = caption {
        out.push_str(&format!(
            "<text x=\"{x}\" y=\"{y}\" text-anchor=\"middle\" font-family=\"sans-serif\" font-size=\"2\" fill=\"{colour}\" textLength=\"{len}\" lengthAdjust=\"spacingAndGlyphs\">{t}</text>\n",
            x = side as f32 / 2.0,
            y = side as f32 - 0.5,
            len = caption_length(c, side),
            t = escape(c),
        ));
    }
    out.push_str("</svg>\n");
    Ok(out)
}

/// A caption no wider than the picture (squeezed only when it would run over).
fn caption_length(c: &str, side: usize) -> f32 {
    let natural = c.chars().count() as f32 * 1.1;
    natural.min(side as f32 - 2.0)
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The file name to suggest, without the extension: `qr-<host>` for a web link (the part after
/// `://` up to the first `/`, `?` or `#`, and after a `user@`), `qr-<domain>` for an e-mail
/// address, else `qr-code`.
pub fn file_stem(text: &str) -> String {
    let t = clean(text);
    let lower = t.to_ascii_lowercase();
    let host = if let Some(i) = lower.find("://") {
        let rest = &t[i + 3..];
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let auth = &rest[..end];
        let auth = auth.rsplit('@').next().unwrap_or(auth);
        Some(auth.split(':').next().unwrap_or(auth).to_string())
    } else if let Some(addr) = lower.strip_prefix("mailto:").map(|_| &t[7..]).or(Some(t)).filter(|a| a.contains('@') && !a.contains(' ')) {
        let d = addr.rsplit('@').next().unwrap_or("");
        Some(d.split(['?', '/']).next().unwrap_or(d).to_string())
    } else {
        None
    };
    let host: String = host.unwrap_or_default().chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-')).collect();
    let host = host.trim_matches(['.', '-']);
    if host.is_empty() { "qr-code".to_string() } else { format!("qr-{host}") }
}

/// Whether `text` looks like something worth a QR code without asking: a web address or an
/// e-mail link. The dialogs prefill from the clipboard only when it does.
pub fn looks_like_link(text: &str) -> bool {
    let t = clean(text).to_ascii_lowercase();
    !t.contains(char::is_whitespace) && (t.starts_with("http://") || t.starts_with("https://") || t.starts_with("mailto:"))
}

/// Centimetres to points.
pub fn cm_to_pt(cm: f32) -> f32 {
    cm * 72.0 / 2.54
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_known_link_is_a_version_3_code() {
        // 25 bytes at level M fit version 2 (25 × 25 modules); 29 bytes need version 3.
        let m = matrix("https://khiankrub.pages.dev").unwrap();
        assert_eq!(m.n, 29);
        assert_eq!(m.dark.len(), 29 * 29);
        // The three finder patterns: dark corners, light separator inside.
        assert!(m.at(0, 0) && m.at(28, 0) && m.at(0, 28));
        assert!(!m.at(1, 1) && m.at(2, 2));
        assert_eq!(m.width_with_quiet(), 37);
    }

    #[test]
    fn empty_and_too_long_texts_are_refused() {
        assert_eq!(matrix("   "), Err(QrError::Empty));
        assert_eq!(matrix(&"x".repeat(5000)), Err(QrError::TooLong));
        assert_eq!(check("https://example.com"), Ok(None));
        assert!(check(&"a".repeat(1200)).unwrap().is_some());
    }

    #[test]
    fn the_png_is_square_sharp_and_about_1000_pixels() {
        let bytes = png("https://khiankrub.pages.dev", [0x0E, 0x2F, 0x84], PNG_TARGET).unwrap();
        assert_eq!(&bytes[..4], b"\x89PNG");
        let img = image::load_from_memory(&bytes).unwrap().to_rgba8();
        assert_eq!(img.width(), img.height());
        // 37 modules × 27 px.
        assert_eq!(img.width(), 999);
        // Quiet zone white, finder corner in the colour.
        assert_eq!(img.get_pixel(5, 5).0, [255, 255, 255, 255]);
        assert_eq!(img.get_pixel(4 * 27 + 1, 4 * 27 + 1).0, [0x0E, 0x2F, 0x84, 255]);
    }

    #[test]
    fn the_svg_is_one_path_with_an_optional_caption() {
        let s = svg("https://example.com/?a=1&b=2", [0, 0, 0], None).unwrap();
        assert!(s.contains("<path fill=\"#000000\" d=\"M4 4h7v1h-7z"));
        assert_eq!(s.matches("<path").count(), 1);
        assert!(s.contains("shape-rendering=\"crispEdges\""));
        assert!(!s.contains("<text"));
        let s = svg("https://example.com/?a=1&b=2", [0, 0, 0], Some("https://example.com/?a=1&b=2")).unwrap();
        assert!(s.contains(">https://example.com/?a=1&amp;b=2</text>"));
    }

    #[test]
    fn file_names_come_from_the_host() {
        assert_eq!(file_stem("https://khiankrub.pages.dev"), "qr-khiankrub.pages.dev");
        assert_eq!(file_stem("http://user@www.example.com:8080/path?q#x"), "qr-www.example.com");
        assert_eq!(file_stem("mailto:someone@example.org?subject=hi"), "qr-example.org");
        assert_eq!(file_stem("ข้อความอะไรก็ได้"), "qr-code");
        assert_eq!(file_stem(""), "qr-code");
    }

    #[test]
    fn only_links_count_as_links() {
        assert!(looks_like_link(" https://example.com "));
        assert!(!looks_like_link("hello world"));
        assert!(!looks_like_link("https://a b"));
    }
}
