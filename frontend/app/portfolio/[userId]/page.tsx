"use client";
import { use, useCallback, useEffect, useState } from "react";
import { api, post, type Item, type Me } from "@/lib/api";
import Link from "next/link";
import { thStamp } from "@/lib/format";
import { ItemRow } from "../../items";

type Summary = { id: string; author_name: string; author_kind: "manager" | "hr"; created_at: string; body: string; item_ids: string[] };
type Portfolio = { user: { id: string; name: string }; items: Item[]; summaries: Summary[] };

export default function PortfolioPage({ params }: { params: Promise<{ userId: string }> }) {
  const { userId } = use(params);
  const [p, setP] = useState<Portfolio | null>(null);
  const [me, setMe] = useState<Me | null>(null);
  const [error, setError] = useState("");
  const [formError, setFormError] = useState("");
  const load = useCallback(() => api<Portfolio>(`/api/portfolio/${userId}`).then(setP).catch((e) => setError(e.message)), [userId]);
  useEffect(() => { load(); api<Me>("/api/me").then(setMe).catch(() => {}); }, [load]);
  if (error) return <div className="wrap"><p className="err" role="alert">{error}</p></div>;
  if (!p) return <div className="wrap"><p className="muted">กำลังโหลด…</p></div>;
  const title = (id: string) => p.items.find((i) => i.id === id)?.title ?? id;
  const canWrite = !!me && me.id !== userId && p.items.length > 0; // เซิร์ฟเวอร์ตรวจสิทธิ์จริงอีกชั้น
  const showEvaluation = p.summaries.length > 0 || canWrite;
  return (
    <>
      <div className="wrap" style={{ paddingBottom: showEvaluation ? undefined : "var(--space-16)" }}>
        {me && me.id !== userId && <p><Link href="/people">← กลับไปรายชื่อ</Link></p>}
        <h1 className="page-title">ผลงานของ<span className="nobr">{p.user.name}</span><span className="title-ext">เฉพาะงานที่หัวหน้ายืนยันแล้ว</span></h1>
        <p className="eyebrow" style={{ marginTop: 0 }}>01 · ผลงาน</p>
        {p.items.length === 0 ? (
          <p className="muted">ยังไม่มีงานที่ยืนยัน</p>
        ) : (
          <ul className="rows">{p.items.map((it) => <ItemRow key={it.id} it={it} />)}</ul>
        )}
      </div>
      {showEvaluation && (
        <section className="band" data-theme="night">
          <div className="wrap">
            <p className="eyebrow" style={{ marginTop: 0 }}>02 · สรุปจากผู้ประเมิน</p>
            <h2 className="section-title" style={{ marginTop: 0 }}>สิ่งที่อ่านได้จากงานข้างต้น</h2>
            {p.summaries.length === 0 && <p className="muted">ยังไม่มีสรุป</p>}
            {p.summaries.map((s) => (
              <div className="summary" key={s.id}>
                <div className="summary-head">
                  <span className="who">{s.author_kind === "hr" ? "HR" : "หัวหน้า"} · {s.author_name}</span>
                  <span className="when">{thStamp(s.created_at)}</span>
                </div>
                <p style={{ whiteSpace: "pre-wrap" }}>{s.body}</p>
                <small>อ้างอิง: {s.item_ids.map(title).join(", ")}</small>
              </div>
            ))}
            {canWrite && (
              <form
                className="panel"
                onSubmit={async (e) => {
                  e.preventDefault();
                  const form = e.currentTarget;
                  const f = new FormData(form);
                  try { await post(`/api/portfolio/${userId}/summary`, { body: f.get("body"), item_ids: f.getAll("item") }); form.reset(); setFormError(""); load(); }
                  catch (x) { setFormError((x as Error).message === "reference at least one work item" ? "เลือกงานที่อ้างอิงอย่างน้อย 1 รายการ" : (x as Error).message); }
                }}
              >
                <h3 className="section-title" style={{ marginTop: 0, fontSize: 18, lineHeight: "28px" }}>เขียนสรุป</h3>
                <label className="field"><span>ข้อความ (ไม่มีคะแนน)</span><textarea name="body" required /></label>
                <fieldset style={{ border: 0, padding: 0, margin: "0 0 var(--space-4)" }}>
                  <legend style={{ font: "var(--text-label)", padding: 0, marginBottom: "var(--space-2)" }}>อ้างอิงงาน (เลือกอย่างน้อย 1)</legend>
                  {p.items.map((i) => (
                    <label className="check" key={i.id}><input type="checkbox" name="item" value={i.id} />{i.title}</label>
                  ))}
                </fieldset>
                {formError && <p className="err" role="alert">{formError}</p>}
                <button className="btn btn-primary">บันทึกสรุป</button>
              </form>
            )}
          </div>
        </section>
      )}
    </>
  );
}
