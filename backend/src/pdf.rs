use crate::error::AppError;
use std::fmt::Write;

pub const MAX_PDF_BYTES: usize = 20 * 1024 * 1024;

pub fn check_pdf(bytes: &[u8]) -> Result<(), AppError> {
    if bytes.len() > MAX_PDF_BYTES {
        return Err(AppError::TooLarge);
    }
    if !bytes.starts_with(b"%PDF") {
        return Err(AppError::NotPdf);
    }
    Ok(())
}

/// `filename` is an ASCII fallback (one `_` per unsafe char); `filename*` carries the real name.
pub fn content_disposition(file_name: &str, inline: bool) -> String {
    let clean: String = file_name.chars().filter(|c| !matches!(c, '\r' | '\n')).collect();
    let fallback: String = clean
        .chars()
        .map(|c| if (' '..='~').contains(&c) && c != '"' && c != '\\' { c } else { '_' })
        .collect();
    let mut enc = String::new();
    for b in clean.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            enc.push(b as char);
        } else {
            write!(enc, "%{b:02X}").unwrap();
        }
    }
    format!("{}; filename=\"{fallback}\"; filename*=UTF-8''{enc}", if inline { "inline" } else { "attachment" })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_pdf_accepts_pdf_prefix() {
        assert!(check_pdf(b"%PDF-1.7 rest").is_ok());
        assert!(check_pdf(&vec![b'x'; 0]).is_err());
    }

    #[test]
    fn check_pdf_rejects_non_pdf_and_oversize() {
        assert!(matches!(check_pdf(b"<html>"), Err(AppError::NotPdf)));
        let mut big = b"%PDF".to_vec();
        big.resize(MAX_PDF_BYTES + 1, 0);
        assert!(matches!(check_pdf(&big), Err(AppError::TooLarge)));
        big.truncate(MAX_PDF_BYTES);
        assert!(check_pdf(&big).is_ok());
    }

    #[test]
    fn content_disposition_thai_name() {
        assert_eq!(
            content_disposition("รายงาน ปิดงบ.pdf", false),
            "attachment; filename=\"______ _____.pdf\"; filename*=UTF-8''%E0%B8%A3%E0%B8%B2%E0%B8%A2%E0%B8%87%E0%B8%B2%E0%B8%99%20%E0%B8%9B%E0%B8%B4%E0%B8%94%E0%B8%87%E0%B8%9A.pdf"
        );
    }

    #[test]
    fn content_disposition_strips_crlf_and_quotes() {
        let s = content_disposition("a\r\nb\"c\\d.pdf", true);
        assert!(!s.contains('\r') && !s.contains('\n'));
        assert_eq!(s, "inline; filename=\"ab_c_d.pdf\"; filename*=UTF-8''ab%22c%5Cd.pdf");
    }
}
