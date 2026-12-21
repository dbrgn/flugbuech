//! Documents attached to glider events, e.g. inspection reports or invoices.

use crate::models::DocumentContentType;

/// Maximum length of a sanitized filename, in characters.
const MAX_FILENAME_CHARS: usize = 255;

const PDF_MAGIC: &[u8] = b"%PDF-";
const PNG_MAGIC: &[u8] = b"\x89PNG\r\n\x1a\n";
const JPEG_MAGIC: &[u8] = &[0xFF, 0xD8, 0xFF];

/// Detect the content type of a document from its magic bytes.
///
/// Returns `None` for anything that is not a PDF, PNG or JPEG. The client
/// supplied content type is never trusted.
pub fn detect_document_type(bytes: &[u8]) -> Option<DocumentContentType> {
    if bytes.starts_with(PDF_MAGIC) {
        Some(DocumentContentType::Pdf)
    } else if bytes.starts_with(PNG_MAGIC) {
        Some(DocumentContentType::Png)
    } else if bytes.starts_with(JPEG_MAGIC) {
        Some(DocumentContentType::Jpeg)
    } else {
        None
    }
}

/// Turn a client supplied filename into a safe filename for downloads.
///
/// Only the part after the last `/` or `\` is kept, and only the characters
/// allowed by [`is_allowed_char`]. The name always ends with an extension of
/// the detected content type: if it's missing or different, it's appended.
/// The part before the extension is trimmed (including dots) and shortened, so
/// that the whole name has at most 255 characters. If nothing is left of it,
/// `document` is used.
pub fn sanitize_filename(name: &str, content_type: DocumentContentType) -> String {
    let base = name
        .rsplit(['/', '\\'])
        .next()
        .expect("rsplit always yields at least one item");
    let cleaned: String = base.chars().filter(|&c| is_allowed_char(c)).collect();

    let (stem, extension) = match cleaned.trim_end().rsplit_once('.') {
        Some((stem, extension)) if content_type.accepts_extension(extension) => (stem, extension),
        _ => (cleaned.as_str(), content_type.extension()),
    };
    let max_stem_chars = MAX_FILENAME_CHARS - extension.chars().count() - 1;
    let stem: String = trim_stem(stem).chars().take(max_stem_chars).collect();
    let stem = match trim_stem(&stem) {
        "" => "document",
        stem => stem,
    };
    format!("{stem}.{extension}")
}

/// Trim whitespace and dots, which would otherwise end up hidden or doubled
/// around the extension.
fn trim_stem(stem: &str) -> &str {
    stem.trim_matches(|c: char| c == '.' || c.is_whitespace())
}

/// Whether a character is kept in filenames.
///
/// Only letters, marks, numbers, punctuation, symbols and spaces are allowed,
/// except `"`. This removes, among others, control characters, line breaks and
/// invisible formatting or bidi control characters, which can make a name like
/// `fdp.exe` look like `exe.pdf` in download dialogs.
fn is_allowed_char(c: char) -> bool {
    use unicode_general_category::{get_general_category, GeneralCategory as Gc};

    c != '"'
        && matches!(
            get_general_category(c),
            Gc::UppercaseLetter
                | Gc::LowercaseLetter
                | Gc::TitlecaseLetter
                | Gc::ModifierLetter
                | Gc::OtherLetter
                | Gc::NonspacingMark
                | Gc::SpacingMark
                | Gc::EnclosingMark
                | Gc::DecimalNumber
                | Gc::LetterNumber
                | Gc::OtherNumber
                | Gc::ConnectorPunctuation
                | Gc::DashPunctuation
                | Gc::OpenPunctuation
                | Gc::ClosePunctuation
                | Gc::InitialPunctuation
                | Gc::FinalPunctuation
                | Gc::OtherPunctuation
                | Gc::MathSymbol
                | Gc::CurrencySymbol
                | Gc::ModifierSymbol
                | Gc::OtherSymbol
                | Gc::SpaceSeparator
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_pdf_png_jpeg() {
        assert_eq!(
            detect_document_type(b"%PDF-1.7\n..."),
            Some(DocumentContentType::Pdf)
        );
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        png.extend_from_slice(b"rest of the image");
        assert_eq!(detect_document_type(&png), Some(DocumentContentType::Png));
        assert_eq!(
            detect_document_type(&[0xFF, 0xD8, 0xFF, 0xE0]),
            Some(DocumentContentType::Jpeg)
        );
    }

    #[test]
    fn detect_rejects_others() {
        assert_eq!(detect_document_type(b"hello.pdf"), None);
        assert_eq!(detect_document_type(b""), None);
        assert_eq!(detect_document_type(b"%PDF"), None);
        assert_eq!(detect_document_type(b"<svg"), None);
        assert_eq!(detect_document_type(&[0xFF, 0xD8]), None);
    }

    #[test]
    fn sanitize_filename_keeps_unicode() {
        assert_eq!(
            sanitize_filename("Prüfbericht 2026 (Ĉeko) №1 – 50 €.pdf", DocumentContentType::Pdf),
            "Prüfbericht 2026 (Ĉeko) №1 – 50 €.pdf"
        );
    }

    #[test]
    fn sanitize_filename_strips_paths() {
        assert_eq!(
            sanitize_filename("../../etc/passwd", DocumentContentType::Pdf),
            "passwd.pdf"
        );
        assert_eq!(
            sanitize_filename("C:\\Users\\x\\scan.jpg", DocumentContentType::Jpeg),
            "scan.jpg"
        );
    }

    #[test]
    fn sanitize_filename_strips_controls_and_quotes() {
        assert_eq!(
            sanitize_filename("a\r\nb\"c\td.pdf", DocumentContentType::Pdf),
            "abcd.pdf"
        );
    }

    #[test]
    fn sanitize_filename_fallback() {
        for name in ["", "   ", "...", "/", ".pdf", " . .pdf"] {
            assert_eq!(
                sanitize_filename(name, DocumentContentType::Pdf),
                "document.pdf",
                "input: {name:?}"
            );
        }
    }

    #[test]
    fn sanitize_filename_strips_invisible_characters() {
        assert_eq!(
            sanitize_filename("invoice\u{202E}fdp.exe", DocumentContentType::Pdf),
            "invoicefdp.exe.pdf"
        );
        // Line separator, Arabic letter mark, zero width space, private use
        // and unassigned characters
        assert_eq!(
            sanitize_filename(
                "a\u{2028}b\u{061C}c\u{200B}d\u{E000}e\u{0378}.pdf",
                DocumentContentType::Pdf
            ),
            "abcde.pdf"
        );
    }

    #[test]
    fn sanitize_filename_keeps_matching_extension() {
        assert_eq!(
            sanitize_filename("Scan.PDF", DocumentContentType::Pdf),
            "Scan.PDF"
        );
        assert_eq!(
            sanitize_filename("photo.jpeg", DocumentContentType::Jpeg),
            "photo.jpeg"
        );
        assert_eq!(
            sanitize_filename("photo.JPG", DocumentContentType::Jpeg),
            "photo.JPG"
        );
    }

    #[test]
    fn sanitize_filename_appends_missing_or_wrong_extension() {
        assert_eq!(sanitize_filename("scan", DocumentContentType::Pdf), "scan.pdf");
        assert_eq!(sanitize_filename("scan.", DocumentContentType::Pdf), "scan.pdf");
        assert_eq!(
            sanitize_filename("invoice.png", DocumentContentType::Pdf),
            "invoice.png.pdf"
        );
        assert_eq!(sanitize_filename("photo", DocumentContentType::Jpeg), "photo.jpg");
    }

    #[test]
    fn sanitize_filename_truncates_and_keeps_extension() {
        let sanitized = sanitize_filename(&format!("{}.png", "ü".repeat(300)), DocumentContentType::Png);
        assert_eq!(sanitized, format!("{}.png", "ü".repeat(251)));
        assert_eq!(sanitized.chars().count(), 255);

        let sanitized = sanitize_filename(&"ü".repeat(300), DocumentContentType::Png);
        assert_eq!(sanitized, format!("{}.png", "ü".repeat(251)));
    }

    #[test]
    fn sanitize_filename_truncates_without_trailing_whitespace_or_dots() {
        let name = format!("{} b.pdf", "a".repeat(250));
        assert_eq!(
            sanitize_filename(&name, DocumentContentType::Pdf),
            format!("{}.pdf", "a".repeat(250))
        );
        let name = format!("{}..b.pdf", "a".repeat(250));
        assert_eq!(
            sanitize_filename(&name, DocumentContentType::Pdf),
            format!("{}.pdf", "a".repeat(250))
        );
    }
}
