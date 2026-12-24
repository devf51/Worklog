import { describe, expect, it, vi } from "vitest";
import { forget, sharedGet } from "@/lib/shared-get";

const deferred = () => {
  let resolve!: (v: string) => void;
  return { promise: new Promise<string>((r) => (resolve = r)), resolve };
};

describe("sharedGet", () => {
  it("shares one request between concurrent callers and refetches after it settles", async () => {
    const load = vi.fn(async () => "x");
    await Promise.all([sharedGet("/a", load), sharedGet("/a", load)]);
    expect(load).toHaveBeenCalledTimes(1);
    await sharedGet("/a", load);
    expect(load).toHaveBeenCalledTimes(2);
  });

  it("after forget, does not reuse the older request, and the older one settling keeps the newer entry", async () => {
    const first = deferred();
    const second = deferred();
    const a = sharedGet("/b", () => first.promise);
    forget("/b"); // the caller just changed data: the pending GET may predate the change
    const b = sharedGet("/b", () => second.promise);
    expect(b).not.toBe(a);
    first.resolve("old");
    await a;
    expect(sharedGet("/b", async () => "unused")).toBe(b);
    second.resolve("new");
    expect(await b).toBe("new");
  });
});
