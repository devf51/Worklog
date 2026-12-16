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

const day = new Intl.DateTimeFormat("en-CA", { timeZone: "Asia/Bangkok" });
const dayNumber = (d: Date) => Date.parse(day.format(d)) / 86_400_000;

/** Calendar days (Asia/Bangkok) from `d` to `now`, the same count the backend uses for the HR numbers. */
export function daysSince(d: Date | string, now: Date = new Date()): number {
  return dayNumber(now) - dayNumber(new Date(d));
}
