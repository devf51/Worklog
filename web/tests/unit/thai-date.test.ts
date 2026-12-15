import { describe, expect, it } from "vitest";
import { daysSince, formatThaiDate } from "@/lib/thai-date";

describe("thai-date", () => {
  it("formats in Buddhist year, Asia/Bangkok", () => {
    expect(formatThaiDate(new Date("2026-12-13T05:00:00Z"))).toBe("13 ธ.ค. 2569");
  });
  it("rolls over to the next Bangkok day and year", () => {
    expect(formatThaiDate(new Date("2026-12-31T18:00:00Z"))).toBe("1 ม.ค. 2570");
  });
  it("counts whole days since", () => {
    const now = new Date("2026-12-13T05:00:00Z");
    expect(daysSince(new Date(now.getTime() - 10 * 86_400_000), now)).toBe(10);
  });
  it("counts Bangkok calendar days, not elapsed hours", () => {
    // 23:30 Bangkok on the 12th -> 00:30 Bangkok on the 13th is one day, though only 1 hour passed
    expect(daysSince(new Date("2026-12-12T16:30:00Z"), new Date("2026-12-12T17:30:00Z"))).toBe(1);
    expect(daysSince(new Date("2026-12-12T17:30:00Z"), new Date("2026-12-13T16:00:00Z"))).toBe(0);
  });
});
