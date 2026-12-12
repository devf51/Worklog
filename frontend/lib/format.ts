const fmt = new Intl.DateTimeFormat("th-TH", { day: "numeric", month: "short", year: "numeric" });

/** "2026-03-01" → "1 มี.ค. 2569" (พ.ศ.) */
export const thDate = (iso: string) => fmt.format(new Date(`${iso}T00:00:00`));
/** timestamp (UTC) → วันที่ตามเวลาท้องถิ่นของผู้ใช้ */
export const thStamp = (iso: string) => fmt.format(new Date(iso));
export const thRange = (a: string, b: string | null) => (b ? `${thDate(a)} – ${thDate(b)}` : thDate(a));
