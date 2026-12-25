import { describe, expect, it, vi } from "vitest";
import { getPages, PAGE_SIZE } from "@/lib/pages";

const rows = (from: number, n: number) => Array.from({ length: n }, (_, i) => ({ id: String(from + i) }));
const ok = (data: unknown) => ({ status: 200, ok: true, data });
const idOf = (r: { id: string }) => r.id;

describe("getPages", () => {
  it("follows the cursor up to the pages asked for and says whether more may exist", async () => {
    const get = vi.fn(async (url: string) => ok(url.includes("after") ? rows(100, 5) : rows(0, PAGE_SIZE)));
    expect((await getPages("/a?x=1", 1, idOf, get)).data).toMatchObject({ hasMore: true });
    const all = await getPages("/a?x=1", Infinity, idOf, get);
    expect(get).toHaveBeenLastCalledWith("/a?x=1&after=99");
    expect(all.data).toMatchObject({ hasMore: false });
    expect((all.data as { items: unknown[] }).items).toHaveLength(105);
  });

  it("keeps the rows already read when a later page fails, but not when all of them were asked for", async () => {
    const get = async (url: string) => (url.includes("after") ? { status: 500, ok: false, data: null } : ok(rows(0, PAGE_SIZE)));
    expect((await getPages("/a", 2, idOf, get)).data).toMatchObject({ hasMore: true, failed: true });
    expect(await getPages("/a", Infinity, idOf, get)).toMatchObject({ ok: false, status: 500 });
  });
});
