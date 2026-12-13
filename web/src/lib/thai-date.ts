const fmt = new Intl.DateTimeFormat("th-TH-u-ca-buddhist", {
  day: "numeric",
  month: "short",
  year: "numeric",
  timeZone: "Asia/Bangkok",
});

/** "13 ธ.ค. 2569" (Buddhist year, Asia/Bangkok). */
export function formatThaiDate(d: Date | string): string {
  return fmt.format(new Date(d));
}

/** Whole days elapsed between `d` and `now`. */
export function daysSince(d: Date | string, now: Date = new Date()): number {
  return Math.floor((now.getTime() - new Date(d).getTime()) / 86_400_000);
}
