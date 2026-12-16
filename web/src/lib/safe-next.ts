const AREAS = /^\/(my-work|reviews|team|hr|change-password)(\/|$)/;

/** Post-login target from `?next=`: same-origin path inside a real page area, else "/". Returns the parsed result, never the raw value. */
export function safeNext(next: string | null): string {
  if (!next || next.includes("\\")) return "/";
  try {
    const u = new URL(next, "http://same.invalid");
    if (u.origin !== "http://same.invalid" || u.pathname.startsWith("//") || !AREAS.test(u.pathname)) return "/";
    return u.pathname + u.search + u.hash;
  } catch {
    return "/";
  }
}
