import { readFileSync, readdirSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { ICON_NAMES } from "@/lib/icons";

const src = new URL("../../src/", import.meta.url).pathname;
const code = readdirSync(src, { recursive: true, encoding: "utf8" })
  .filter((f) => f.endsWith(".tsx"))
  .map((f) => readFileSync(src + f, "utf8"))
  .join("\n");

// The font is subset to ICON_NAMES: a name missing there shows on screen as plain text.
describe("ICON_NAMES", () => {
  const inSpans = [...code.matchAll(/material-symbols-outlined[^>]*>([^<]*)</g)].flatMap(([, body]) =>
    body.startsWith("{") ? [...body.matchAll(/"([a-z_]+)"/g)].map((m) => m[1]) : [body.trim()],
  );
  const inProps = [...code.matchAll(/\bicon: "([a-z_]+)"/g)].map((m) => m[1]);
  const used = [...new Set([...inSpans, ...inProps].filter((n) => /^[a-z_]+$/.test(n)))].sort();

  it("lists exactly the icons the pages use, sorted as Google Fonts requires", () => {
    expect(used.length).toBeGreaterThan(20);
    expect([...ICON_NAMES]).toEqual(used);
  });
});
