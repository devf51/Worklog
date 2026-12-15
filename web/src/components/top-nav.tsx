"use client";
import Link from "next/link";
import { usePathname } from "next/navigation";
import { useEffect, useState } from "react";
import { clientApi } from "@/lib/client-api";
import { ThemeToggle } from "@/components/theme-toggle";

type Me = { name: string; role: "employee" | "hr"; isManager: boolean; pendingReviewCount: number; mustChangePassword: boolean };

export function TopNav() {
  const path = usePathname();
  const [me, setMe] = useState<Me | null>(null);

  useEffect(() => {
    if (path === "/login") return;
    let live = true;
    clientApi("/api/me")
      .then((r) => (r.ok ? r.json() : null))
      .then((m) => live && setMe(m))
      .catch(() => {});
    return () => { live = false; };
  }, [path]);

  if (path === "/login") return null;

  const links: { href: string; label: string; badge?: number }[] = [];
  if (me && !me.mustChangePassword) {
    links.push({ href: "/my-work", label: "งานของฉัน" });
    if (me.isManager) links.push({ href: "/reviews", label: "รอตรวจ", badge: me.pendingReviewCount }, { href: "/team", label: "ลูกทีมของฉัน" });
    if (me.role === "hr") links.push({ href: "/hr/people", label: "พนักงาน" }, { href: "/hr/users", label: "จัดการพนักงาน" }, { href: "/hr/departments", label: "จัดการแผนก" });
  }

  async function logout() {
    await fetch("/api/auth/logout", { method: "POST" }).catch(() => {});
    window.location.assign("/login");
  }

  const ring = "focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring";
  const linkEls = links.map((l) => (
    <Link
      key={l.href}
      href={l.href}
      aria-current={path.startsWith(l.href) ? "page" : undefined}
      className={`inline-flex shrink-0 items-center gap-gutter-sm rounded-default px-gutter-md py-gutter-sm font-label text-label-lg transition-colors duration-state-change ease-state-change hover:bg-muted hover:text-on-card aria-[current=page]:bg-secondary aria-[current=page]:text-on-secondary ${ring} text-on-surface-variant`}
    >
      {l.label}
      {l.badge ? (
        <span role="status" aria-label={`${l.badge} รายการค้างรอตรวจ`} className="inline-flex h-6 min-w-6 items-center justify-center rounded-full bg-accent px-gutter-xs font-mono text-mono-sm tabular-nums text-on-accent">
          {l.badge}
        </span>
      ) : null}
    </Link>
  ));

  return (
    <header className="sticky top-0 z-30 border-b border-border bg-card">
      <div className="mx-auto flex min-h-16 max-w-6xl items-center justify-between gap-gutter-md px-gutter-md md:px-page-margin">
        <div className="flex min-w-0 items-center gap-gutter-lg">
          <Link href="/" className={`flex items-center gap-gutter-sm rounded-sm text-on-card ${ring}`}>
            <span className="material-symbols-outlined text-headline-md text-accent" aria-hidden="true">folder_check</span>
            <span className="sr-only truncate font-title text-title-md sm:not-sr-only">ระบบประเมินพนักงานด้วยหลักฐานงาน</span>
          </Link>
          <nav aria-label="เมนูหลัก" className="hidden items-center gap-gutter-xs md:flex">{linkEls}</nav>
        </div>
        <div className="flex items-center gap-gutter-sm">
          <ThemeToggle />
          {me && (<>
            <details className="group relative">
              <summary className={`flex cursor-pointer list-none items-center gap-gutter-xs rounded-default bg-secondary px-gutter-sm py-gutter-sm font-label text-label-lg text-on-secondary ${ring}`}>
                <span className="material-symbols-outlined text-title-lg" aria-hidden="true">account_circle</span>
                <span className="max-w-32 truncate sm:max-w-none">{me.name}</span>
              </summary>
              <div className="absolute right-0 top-full mt-gutter-xs w-48 rounded-md border border-border bg-card p-gutter-xs shadow-lg">
                <Link href="/change-password" className={`block rounded-default px-gutter-md py-gutter-sm font-label text-label-lg text-on-card hover:bg-muted ${ring}`}>เปลี่ยนรหัสผ่าน</Link>
              </div>
            </details>
            <button type="button" onClick={logout} className={`inline-flex items-center gap-gutter-xs rounded-default border border-border bg-card px-gutter-sm py-gutter-sm font-label text-label-md text-on-card transition-colors duration-state-change ease-state-change hover:bg-muted ${ring}`}>
              <span className="material-symbols-outlined text-title-md text-on-surface-variant" aria-hidden="true">logout</span>
              <span className="hidden sm:inline">ออกจากระบบ</span>
              <span className="sr-only sm:hidden">ออกจากระบบ</span>
            </button>
          </>)}
        </div>
      </div>
      {links.length > 0 && (
        <nav aria-label="เมนูหลัก (มือถือ)" className="flex gap-gutter-xs overflow-x-auto border-t border-border px-gutter-md py-gutter-xs md:hidden">{linkEls}</nav>
      )}
    </header>
  );
}
