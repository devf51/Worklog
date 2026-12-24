"use client";
import { useCallback, useEffect, useState } from "react";
import { clientApi } from "@/lib/client-api";

type Result = { status: number; ok: boolean; data: unknown };
const inflight = new Map<string, Promise<Result>>();

/** Concurrent GETs of the same path (nav + guard + page all ask /api/me) share one request; the entry is dropped once it settles, so reload() always refetches. */
function get(path: string): Promise<Result> {
  let p = inflight.get(path);
  if (!p) {
    p = clientApi(path)
      .then(async (r) => ({ status: r.status, ok: r.ok, data: r.ok ? await r.json() : null }))
      .finally(() => inflight.delete(path));
    inflight.set(path, p);
  }
  return p;
}

export type ApiState<T> = { data: T | null; loading: boolean; error: boolean; notFound: boolean; reload: () => void };

/** GET `path` (null = do not fetch yet). 404 is its own state because the backend answers 404 for "no permission" too. */
export function useApi<T>(path: string | null): ApiState<T> {
  const [s, setS] = useState({ data: null as T | null, loading: path !== null, error: false, notFound: false });
  const [tick, setTick] = useState(0);
  useEffect(() => {
    if (path === null) return;
    let live = true;
    setS((p) => ({ ...p, loading: true, error: false, notFound: false }));
    get(path)
      .then((r) => {
        if (!live) return;
        if (r.status === 404) return setS({ data: null, loading: false, error: false, notFound: true });
        if (!r.ok) return setS({ data: null, loading: false, error: true, notFound: false });
        setS({ data: r.data as T, loading: false, error: false, notFound: false });
      })
      .catch(() => live && setS({ data: null, loading: false, error: true, notFound: false }));
    return () => { live = false; };
  }, [path, tick]);
  const reload = useCallback(() => setTick((t) => t + 1), []);
  return { ...s, reload };
}
