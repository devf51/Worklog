import { NextResponse, type NextRequest } from "next/server";

const BACKEND_URL = process.env.BACKEND_URL ?? "http://127.0.0.1:8080";

// Gate every page: no session -> /login (remembering the page); temp password -> /change-password.
export async function proxy(req: NextRequest) {
  const { pathname, search } = req.nextUrl;
  if (pathname === "/login") return NextResponse.next();

  const cookie = req.headers.get("cookie") ?? "";
  const me = cookie.includes("wl_session=")
    ? await fetch(`${BACKEND_URL}/api/me`, { headers: { cookie }, cache: "no-store" }).catch(() => null)
    : null;
  if (!me || me.status === 401) {
    const url = new URL("/login", req.url);
    if (pathname !== "/") url.searchParams.set("next", pathname + search);
    return NextResponse.redirect(url);
  }
  if (me.ok && (await me.json()).mustChangePassword && pathname !== "/change-password") {
    return NextResponse.redirect(new URL("/change-password", req.url));
  }
  return NextResponse.next();
}

export const config = { matcher: ["/((?!api|_next/static|_next/image|favicon.ico).*)"] };
