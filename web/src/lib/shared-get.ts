const inflight = new Map<string, Promise<unknown>>();

/** Concurrent callers of the same `key` share one `load()`; the entry is dropped once it settles. */
export function sharedGet<T>(key: string, load: () => Promise<T>): Promise<T> {
  let p = inflight.get(key) as Promise<T> | undefined;
  if (!p) {
    const mine: Promise<T> = load().finally(() => { if (inflight.get(key) === mine) inflight.delete(key); });
    inflight.set(key, (p = mine));
  }
  return p;
}

/** Next `sharedGet` starts a new request: the pending one may predate a change the caller just made. */
export const forget = (key: string) => void inflight.delete(key);
