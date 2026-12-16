/** Ids from the URL go into API paths; only a real uuid may (no "../", no query or path tricks). */
export const isUuid = (s: string | null | undefined): s is string =>
  typeof s === "string" && /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i.test(s);
