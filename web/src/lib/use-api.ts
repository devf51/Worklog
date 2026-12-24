"use client";
import { useCallback, useEffect, useState } from "react";
import { clientApi } from "@/lib/client-api";
import { forget, sharedGet } from "@/lib/shared-get";

type GetResult = { status: number; ok: boolean; data: unknown };

// Nav, guard and page all ask /api/me at once; they share that one request.
export const getJson = (path: string) =>
  sharedGet<GetResult>(path, async () => {
    const r = await clientApi(path);
    return { status: r.status, ok: r.ok, data: r.ok ? await r.json() : null };
  });

export type ApiState<T> = { data: T | null; loading: boolean; error: boolean; notFound: boolean; reload: () => void };

/** GET `path` (null = do not fetch yet). 404 is its own state because the backend answers 404 for "no permission" too. */
export function useApi<T>(path: string | null): ApiState<T> {
  const [s, setS] = useState({ data: null as T | null, loading: path !== null, error: false, notFound: false });
  const [tick, setTick] = useState(0);
  useEffect(() => {
    if (path === null) return;
    let live = true;
    setS((p) => ({ ...p, loading: true, error: false, notFound: false }));
    getJson(path)
      .then((r) => {
        if (!live) return;
        if (r.status === 404) return setS({ data: null, loading: false, error: false, notFound: true });
        if (!r.ok) return setS({ data: null, loading: false, error: true, notFound: false });
        setS({ data: r.data as T, loading: false, error: false, notFound: false });
      })
      .catch(() => live && setS({ data: null, loading: false, error: true, notFound: false }));
    return () => { live = false; };
  }, [path, tick]);
  const reload = useCallback(() => {
    if (path !== null) forget(path);
    setTick((t) => t + 1);
  }, [path]);
  return { ...s, reload };
}
