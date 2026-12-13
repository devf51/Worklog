# Test fixtures

Only the sample sentences below; no real data. Generated with Playwright 1.66.0 Chromium `page.pdf()` (script not committed).

- `thai-text.pdf`: `ดูแลเซิร์ฟเวอร์ตลอดปี 2569 ไม่มีความเสียหาย`. HTML asked for a font family not installed, so Chromium fell back to FreeSerif (embedded, real text). Noto Sans Thai from Chromium was NOT used: its PDF maps the alternate `ี` glyph after `ป` to U+0000 in ToUnicode, so any extractor loses it (see Task 1 report).
- `english-text.pdf`: `Server maintained all year with no outage` (same generator, Noto Sans Thai family).
- `image-only.pdf`: `magick -size 600x200 xc:white -pointsize 32 -annotate +20+100 "scan" image-only.pdf`
- `not-a-pdf.bin`: the bytes `hello`.
- `corrupt.pdf`: `head -c 200 english-text.pdf`.
