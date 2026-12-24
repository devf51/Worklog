"use client";
import Link from "next/link";
import { usePathname } from "next/navigation";
import { useEffect, useState } from "react";
import { clientApi } from "@/lib/client-api";
import type { Me } from "@/lib/types";
import { ThemeToggle } from "@/components/theme-toggle";

const ring = "focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring";

export function TopNav() {
  const path = usePathname();
  const [me, setMe] = useState<Me | null>(null);
  const [open, setOpen] = useState(false);
  const [openPath, setOpenPath] = useState(path);
  if (openPath !== path) { // close on navigation, during render rather than in an effect
    setOpenPath(path);
    setOpen(false);
  }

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

  const item = (active: boolean) =>
    `inline-flex h-10 shrink-0 items-center gap-gutter-sm rounded-default px-gutter-md font-label text-label-lg transition-colors duration-state-change ease-state-change ${active ? "bg-accent text-on-accent" : "text-on-card hover:bg-muted"} ${ring}`;
  const linkEls = links.map((l) => (
    <Link key={l.href} href={l.href} aria-current={path.startsWith(l.href) ? "page" : undefined} className={item(path.startsWith(l.href))}>
      {l.label}
      {l.badge ? (
        <span role="status" aria-label={`${l.badge} รายการค้างรอตรวจ`} className="inline-flex h-6 min-w-6 items-center justify-center rounded-full bg-primary px-gutter-xs font-mono text-mono-sm tabular-nums text-on-primary">{l.badge}</span>
      ) : null}
    </Link>
  ));
  const logoutBtn = (
    <button type="button" onClick={logout} className={`inline-flex h-10 items-center rounded-default bg-secondary px-gutter-md font-label text-label-lg text-on-secondary transition-colors duration-state-change ease-state-change hover:bg-accent ${ring}`}>ออกจากระบบ</button>
  );
  const pwLink = (
    <Link href="/change-password" aria-current={path === "/change-password" ? "page" : undefined} className={item(path === "/change-password")}>เปลี่ยนรหัสผ่าน</Link>
  );

  return (
    <header className="sticky top-0 z-30 border-b border-border bg-card text-on-card">
      <div className="mx-auto flex h-16 max-w-[1200px] items-center justify-between gap-gutter-md px-gutter-md sm:px-gutter-lg">
        <div className="flex min-w-0 items-center gap-gutter-md">
          <button type="button" aria-expanded={open} aria-controls="mobile-nav-panel" aria-label="เปิดเมนูนำทาง" onClick={() => setOpen((o) => !o)} className={`inline-flex h-10 w-10 items-center justify-center rounded-default border border-border bg-background text-on-card lg:hidden ${ring}`}>
            <span className="material-symbols-outlined text-[20px]!" aria-hidden="true">{open ? "close" : "menu"}</span>
          </button>
          <Link href="/my-work" className={`truncate rounded-default font-headline text-headline-sm text-on-card ${ring}`}>ระบบประเมินพนักงานด้วยหลักฐานงาน</Link>
        </div>
        <nav aria-label="เมนูหลัก" className="hidden items-center gap-gutter-xs lg:flex">{linkEls}</nav>
        <div className="hidden items-center gap-gutter-sm lg:flex">
          {me && <><span className="font-label text-label-md text-on-surface-variant">{me.name}</span><span className="h-6 w-px bg-border" aria-hidden="true" /></>}
          <ThemeToggle />
          {me && <>{pwLink}{logoutBtn}</>}
        </div>
      </div>
      <div id="mobile-nav-panel" hidden={!open} className="border-t border-border bg-card lg:hidden">
        <div className="mx-auto flex max-w-[1200px] flex-col gap-gutter-sm px-gutter-md py-gutter-md sm:px-gutter-lg">
          <nav aria-label="เมนูหลัก (มือถือ)" className="flex flex-col gap-gutter-xs">{linkEls}</nav>
          {me && <p className="font-label text-label-md text-on-surface-variant">ผู้ใช้: {me.name}</p>}
          <div className="flex flex-wrap items-center gap-gutter-sm">
            <ThemeToggle withLabel />
            {me && <>{pwLink}{logoutBtn}</>}
          </div>
        </div>
      </div>
    </header>
  );
}
