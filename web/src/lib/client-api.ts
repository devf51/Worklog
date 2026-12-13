/** Browser fetch that sends an expired/missing session to /login, returning to the current page afterwards. */
export async function clientApi(path: string, init?: RequestInit): Promise<Response> {
  const res = await fetch(path, init);
  if (res.status === 401 && location.pathname !== "/login") {
    location.assign("/login?next=" + encodeURIComponent(location.pathname + location.search));
  }
  return res;
}
