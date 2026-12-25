/** Rows per page, as in backend/src/lib.rs. */
export const PAGE_SIZE = 100;

export type GetResult = { status: number; ok: boolean; data: unknown };
export type Page<T> = { items: T[]; hasMore: boolean; failed?: boolean };

/**
 * The first `pages` pages of a list (Infinity = all of it), following `?after=<last id>`. A later page that fails keeps
 * the rows already read (`failed`), except when all of it was asked for: a partial picker or lookup would mislead.
 */
export async function getPages<T>(path: string, pages: number, idOf: (row: T) => string, get: (url: string) => Promise<GetResult>): Promise<GetResult> {
  const items: T[] = [];
  let url = path;
  for (let n = 0; n < pages; n++) {
    const r = await get(url);
    if (!r.ok) {
      if (n === 0 || pages === Infinity) return r;
      return { status: 200, ok: true, data: { items, hasMore: true, failed: true } };
    }
    const page = r.data as T[];
    items.push(...page);
    if (page.length < PAGE_SIZE) return { status: r.status, ok: true, data: { items, hasMore: false } };
    url = `${path}${path.includes("?") ? "&" : "?"}after=${idOf(page[page.length - 1])}`;
  }
  return { status: 200, ok: true, data: { items, hasMore: true } };
}
