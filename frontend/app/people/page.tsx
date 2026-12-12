"use client";
import Link from "next/link";
import { useEffect, useState } from "react";
import { api, type Me } from "@/lib/api";

export default function People() {
  const [people, setPeople] = useState<{ id: string; name: string; role: string }[] | null>(null);
  const [error, setError] = useState("");
  const [me, setMe] = useState<Me | null>(null);
  useEffect(() => { api<Me>("/api/me").then(setMe).catch(() => {}); api<NonNullable<typeof people>>("/api/people").then(setPeople).catch((e) => setError(e.message)); }, []);
  return (
    <div className="wrap">
      <h1 className="page-title">{me?.role === "hr" ? "พนักงานทั้งหมด" : "ทีมของฉัน"}</h1>
      <p className="muted" style={{ marginBottom: "var(--space-6)" }}>เลือกชื่อเพื่อดูผลงานที่ยืนยันแล้วและเขียนสรุป</p>
      {error && <p className="err" role="alert">{error}</p>}
      {people && (
        <ul className="rows list">
          {people.map((p) => (
            <li className="person" key={p.id}>
              <Link href={`/portfolio/${p.id}`}>{p.name}</Link>
              {p.role === "hr" && <span className="badge">HR</span>}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
