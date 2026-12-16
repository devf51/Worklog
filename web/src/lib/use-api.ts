"use client";
import { useCallback, useEffect, useState } from "react";
import { clientApi } from "@/lib/client-api";

export type ApiState<T> = { data: T | null; loading: boolean; error: boolean; notFound: boolean; reload: () => void };

/** GET `path` (null = do not fetch yet). 404 is its own state because the backend answers 404 for "no permission" too. */
export function useApi<T>(path: string | null): ApiState<T> {
  const [s, setS] = useState({ data: null as T | null, loading: path !== null, error: false, notFound: false });
  const [tick, setTick] = useState(0);
  useEffect(() => {
    if (path === null) return;
    let live = true;
    setS((p) => ({ ...p, loading: true, error: false, notFound: false }));
    clientApi(path)
      .then(async (r) => {
        if (!live) return;
        if (r.status === 404) return setS({ data: null, loading: false, error: false, notFound: true });
        if (!r.ok) return setS({ data: null, loading: false, error: true, notFound: false });
        setS({ data: await r.json(), loading: false, error: false, notFound: false });
      })
      .catch(() => live && setS({ data: null, loading: false, error: true, notFound: false }));
    return () => { live = false; };
  }, [path, tick]);
  const reload = useCallback(() => setTick((t) => t + 1), []);
  return { ...s, reload };
}
