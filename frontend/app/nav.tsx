"use client";
import Link from "next/link";
import { usePathname, useRouter } from "next/navigation";
import { useEffect, useState } from "react";
import { api, post, type Me } from "@/lib/api";
import ThemeToggle from "./theme-toggle";

export default function Nav() {
  const path = usePathname();
  const router = useRouter();
  const [me, setMe] = useState<Me | null>(null);
  useEffect(() => {
    api<Me>("/api/me").then(setMe).catch(() => setMe(null));
  }, [path]);

  const links = me
    ? [
        ...(me.role === "hr" ? [] : [
          { href: "/mine", label: "งานของฉัน", on: path === "/mine" },
          { href: `/portfolio/${me.id}`, label: "พอร์ตของฉัน", on: path === `/portfolio/${me.id}` },
        ]),
        ...(me.is_manager ? [{ href: "/review", label: "รอยืนยัน", on: path === "/review" }] : []),
        ...(me.is_manager || me.role === "hr"
          ? [{ href: "/people", label: me.role === "hr" ? "พนักงานทั้งหมด" : "ทีมของฉัน", on: path === "/people" || (path.startsWith("/portfolio/") && path !== `/portfolio/${me.id}`) }]
          : []),
      ]
    : [];

  return (
    <nav className="topnav" aria-label="เมนูหลัก">
      <Link href="/" className="brand">Worklog</Link>
      <div className="navlinks">
        {links.map((l) => (
          <Link key={l.href} href={l.href} className={l.on ? "active" : undefined} aria-current={l.on ? "page" : undefined}>{l.label}</Link>
        ))}
      </div>
      <div className="navtools">
        {me && <span className="navuser">{me.name}</span>}
        <ThemeToggle />
        {me && (
          <button className="btn btn-quiet" onClick={async () => { await post("/api/logout"); setMe(null); router.push("/login"); }}>
            ออกจากระบบ
          </button>
        )}
      </div>
    </nav>
  );
}
