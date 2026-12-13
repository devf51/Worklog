use extractor::{extract_text, ExtractError};

fn normalize(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn thai_text_is_extracted() {
    let e = extract_text(include_bytes!("fixtures/thai-text.pdf")).unwrap();
    assert!(e.has_text);
    assert!(normalize(&e.text).contains("ดูแลเซิร์ฟเวอร์ตลอดปี 2569 ไม่มีความเสียหาย"));
}

#[test]
fn english_text_is_extracted() {
    let e = extract_text(include_bytes!("fixtures/english-text.pdf")).unwrap();
    assert!(normalize(&e.text).contains("Server maintained all year"));
}

#[test]
fn image_only_has_no_text() {
    let e = extract_text(include_bytes!("fixtures/image-only.pdf")).unwrap();
    assert!(!e.has_text);
}

#[test]
fn non_pdf_is_rejected() {
    let r = extract_text(include_bytes!("fixtures/not-a-pdf.bin"));
    assert!(matches!(r, Err(ExtractError::NotPdf)));
}

#[test]
fn corrupt_pdf_is_unreadable() {
    let r = extract_text(include_bytes!("fixtures/corrupt.pdf"));
    assert!(matches!(r, Err(ExtractError::Unreadable)));
}
