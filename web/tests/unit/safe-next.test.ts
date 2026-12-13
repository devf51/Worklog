import { describe, expect, it } from "vitest";
import { safeNext } from "@/lib/safe-next";

describe("safeNext", () => {
  it.each([
    ["/my-work", "/my-work"],
    ["/a?b=1", "/a?b=1"],
    ["//evil.com", "/"],
    ["/\\evil.com", "/"],
    ["/\t/evil.com", "/"],
    ["https://evil.com", "/"],
    ["javascript:alert(1)", "/"],
    [null, "/"],
    ["", "/"],
  ])("%s -> %s", (input, out) => expect(safeNext(input)).toBe(out));

  it("keeps %5C literal, so it stays a same-origin path", () => {
    expect(safeNext("/%5Cevil.com")).toBe("/%5Cevil.com");
  });
});
