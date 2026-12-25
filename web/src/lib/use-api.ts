"use client";
import { useCallback, useEffect, useState } from "react";
import { clientApi } from "@/lib/client-api";
import { forget, sharedGet } from "@/lib/shared-get";
import { getPages, type GetResult, type Page } from "@/lib/pages";

// Nav, guard and page all ask /api/me at once; they share that one request.
export const getJson = (path: string) =>
  sharedGet<GetResult>(path, async () => {
    const r = await clientApi(path);
    return { status: r.status, ok: r.ok, data: r.ok ? await r.json() : null };
  });

export type ApiState<T> = { data: T | null; loading: boolean; error: boolean; notFound: boolean; reload: () => void };

/** GET `path` (null = do not fetch yet). 404 is its own state because the backend answers 404 for "no permission" too. */
export function useApi<T>(path: string | null, load: (path: string) => Promise<GetResult> = getJson): ApiState<T> {
  const [s, setS] = useState({ data: null as T | null, loading: path !== null, error: false, notFound: false });
  const [tick, setTick] = useState(0);
  useEffect(() => {
    if (path === null) return;
    let live = true;
    setS((p) => ({ ...p, loading: true, error: false, notFound: false }));
    load(path)
      .then((r) => {
        if (!live) return;
        if (r.status === 404) return setS({ data: null, loading: false, error: false, notFound: true });
        if (!r.ok) return setS({ data: null, loading: false, error: true, notFound: false });
        setS({ data: r.data as T, loading: false, error: false, notFound: false });
      })
      .catch(() => live && setS({ data: null, loading: false, error: true, notFound: false }));
    return () => { live = false; };
  }, [path, tick, load]);
  const reload = useCallback(() => {
    if (path !== null) forget(path);
    setTick((t) => t + 1);
  }, [path]);
  return { ...s, reload };
}

/** `idOf` must be stable (module level). A list that comes in pages: the first one, then `more()` for the next; `all` reads every page (for pickers and lookups). */
export function useList<T>(path: string, idOf: (row: T) => string, all = false): ApiState<T[]> & { hasMore: boolean; failed: boolean; more: () => void } {
  const [asked, setAsked] = useState({ path, pages: 1 });
  const pages = all ? Infinity : asked.path === path ? asked.pages : 1; // a new filter starts from the first page
  const load = useCallback((p: string) => getPages<T>(p, pages, idOf, getJson), [pages, idOf]);
  const r = useApi<Page<T>>(path, load);
  return { ...r, data: r.data?.items ?? null, hasMore: r.data?.hasMore ?? false, failed: r.data?.failed ?? false, more: () => setAsked({ path, pages: pages + 1 }) };
}
