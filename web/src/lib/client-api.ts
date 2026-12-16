/** Browser fetch that sends an expired/missing session to /login (back to this page afterwards) and a forced password change to /change-password. */
export async function clientApi(path: string, init?: RequestInit): Promise<Response> {
  const res = await fetch(path, init);
  if (res.status === 401 && location.pathname !== "/login") {
    location.assign("/login?next=" + encodeURIComponent(location.pathname + location.search));
  } else if (res.status === 403 && location.pathname !== "/change-password") {
    const code = (await res.clone().json().catch(() => ({}))).error;
    if (code === "MUST_CHANGE_PASSWORD") location.assign("/change-password");
  }
  return res;
}
