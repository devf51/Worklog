import { describe, expect, it } from "vitest";
import { safeNext } from "@/lib/safe-next";

describe("safeNext", () => {
  it.each([
    ["/my-work", "/my-work"],
    ["/reviews/abc?report=1", "/reviews/abc?report=1"],
    ["/mine", "/"],
    ["/my-workshop", "/"],
    ["//evil.com", "/"],
    ["/\\evil.com", "/"],
    ["/\t/evil.com", "/"],
    ["https://evil.com", "/"],
    ["javascript:alert(1)", "/"],
    [null, "/"],
    ["", "/"],
  ])("%s -> %s", (input, out) => expect(safeNext(input)).toBe(out));

  it("keeps %5C literal, so it never becomes a backslash host", () => {
    expect(safeNext("/%5Cevil.com")).toBe("/");
  });
});
