import { cookies } from "next/headers";

const BACKEND_URL = process.env.BACKEND_URL ?? "http://127.0.0.1:8080";
const APP_ORIGIN = process.env.APP_ORIGIN ?? "http://localhost:3000";

/** Server components only: call the backend directly with the caller's session cookie. */
export async function serverApi(path: string, init: RequestInit = {}): Promise<Response> {
  const headers = new Headers(init.headers);
  headers.set("cookie", (await cookies()).toString());
  headers.set("origin", APP_ORIGIN); // backend requires Origin on POST/PATCH/DELETE
  return fetch(`${BACKEND_URL}${path}`, { ...init, headers, cache: "no-store" });
}
