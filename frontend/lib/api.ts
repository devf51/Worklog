export type FileOut = { id: string; orig_name: string };
export type Item = {
  id: string; user_id: string; title: string; started: string; ended: string | null;
  description: string; status: "pending" | "confirmed" | "rejected";
  reject_reason: string | null; files: FileOut[];
};
export type Me = { id: string; name: string; role: "employee" | "hr"; is_manager: boolean };

export async function api<T = unknown>(path: string, init?: RequestInit): Promise<T> {
  const headers = init?.body && !(init.body instanceof FormData) ? { "Content-Type": "application/json" } : undefined;
  const r = await fetch(path, { credentials: "same-origin", ...init, headers });
  if (r.status === 401 && !path.endsWith("/login") && window.location.pathname !== "/login") {
    window.location.href = "/login";
    throw new Error("login required");
  }
  if (!r.ok) throw new Error((await r.json().catch(() => null))?.error ?? `HTTP ${r.status}`);
  return r.status === 204 ? (undefined as T) : r.json();
}

export const post = <T,>(path: string, body?: unknown) =>
  api<T>(path, { method: "POST", body: body === undefined ? undefined : JSON.stringify(body) });
