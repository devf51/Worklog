use unicode_normalization::UnicodeNormalization;

#[derive(Debug)]
pub struct Extracted {
    pub text: String,
    pub has_text: bool,
}

#[derive(Debug)]
pub enum ExtractError {
    NotPdf,
    Unreadable,
}

pub fn extract_text(bytes: &[u8]) -> Result<Extracted, ExtractError> {
    if !bytes.starts_with(b"%PDF") {
        return Err(ExtractError::NotPdf);
    }
    // pdf-extract can panic on malformed input; treat that as unreadable.
    let raw = std::panic::catch_unwind(|| pdf_extract::extract_text_from_mem(bytes))
        .map_err(|_| ExtractError::Unreadable)?
        .map_err(|_| ExtractError::Unreadable)?;
    let text: String = raw.nfc().collect();
    let has_text = text.chars().any(|c| !c.is_whitespace());
    Ok(Extracted { text, has_text })
}
