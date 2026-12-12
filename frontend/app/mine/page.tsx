"use client";
import { useCallback, useEffect, useState } from "react";
import { useRouter } from "next/navigation";
import { api, type Item, type Me } from "@/lib/api";
import { ItemRow } from "../items";

function ItemForm({ item, onDone, onCancel }: { item?: Item; onDone: () => void; onCancel?: () => void }) {
  const [error, setError] = useState("");
  return (
    <form
      className="panel"
      onSubmit={async (e) => {
        e.preventDefault();
        const form = e.currentTarget;
        try {
          await api(item ? `/api/items/${item.id}` : "/api/items", { method: item ? "PUT" : "POST", body: new FormData(form) });
          form.reset(); setError(""); onDone();
        } catch (x) { setError((x as Error).message); }
      }}
    >
      <label className="field"><span>ชื่องาน</span><input name="title" required defaultValue={item?.title} /></label>
      <div className="grid2">
        <label className="field"><span>วันที่เริ่ม</span><input name="started" type="date" required defaultValue={item?.started} /></label>
        <label className="field"><span>วันที่สิ้นสุด (ถ้ามี)</span><input name="ended" type="date" defaultValue={item?.ended ?? ""} /></label>
      </div>
      <label className="field"><span>ผลงาน</span><textarea name="description" defaultValue={item?.description} /></label>
      <label className="field">
        <span>หลักฐาน</span>
        <input name="file" type="file" accept="application/pdf" multiple />
        <small>ไฟล์ PDF แนบได้หลายไฟล์ {item && "ไฟล์เดิมยังอยู่ ไฟล์ที่เลือกใหม่จะถูกเพิ่ม"}</small>
      </label>
      {error && <p className="err" role="alert">{error}</p>}
      <div className="actions" style={{ marginTop: 0 }}>
        <button className="btn btn-primary">{item ? "แก้ไขและส่งใหม่" : "บันทึกงาน"}</button>
        {onCancel && <button type="button" className="btn btn-quiet" onClick={onCancel}>ยกเลิก</button>}
      </div>
    </form>
  );
}

export default function Mine() {
  const [items, setItems] = useState<Item[] | null>(null);
  const [editing, setEditing] = useState<string | null>(null);
  const load = useCallback(() => api<Item[]>("/api/items").then(setItems).catch(() => {}), []);
  const router = useRouter();
  // HR ไม่บันทึกงาน (backend ปฏิเสธ) → ส่งไปรายชื่อ
  useEffect(() => { api<Me>("/api/me").then((m) => { if (m.role === "hr") router.replace("/people"); }).catch(() => {}); load(); }, [load, router]);
  const editingItem = items?.find((i) => i.id === editing);
  return (
    <div className="wrap">
      <h1 className="page-title">งานของฉัน</h1>
      {/* ระหว่างแก้รายการ ซ่อนฟอร์มเพิ่ม เพื่อให้มีปุ่มหลักเดียวต่อหน้าจอ */}
      {editingItem ? (
        <>
          <h2 className="section-title" style={{ marginTop: 0 }}>แก้ไข “{editingItem.title}”</h2>
          <ItemForm item={editingItem} onDone={() => { setEditing(null); load(); }} onCancel={() => setEditing(null)} />
        </>
      ) : (
        <>
          <h2 className="section-title" style={{ marginTop: 0 }}>เพิ่มงาน</h2>
          <ItemForm onDone={load} />
        </>
      )}
      <h2 className="section-title">รายการทั้งหมด</h2>
      {items && items.length === 0 && <p className="muted">ยังไม่มีงานที่บันทึก เริ่มจากเพิ่มงานแรกด้านบน พร้อมแนบรายงาน PDF เป็นหลักฐาน</p>}
      {items && items.length > 0 && (
        <ul className="rows">
          {items.map((it) => (
            <ItemRow key={it.id} it={it}>
              {it.status !== "confirmed" && editing !== it.id && (
                <div className="actions"><button className="btn btn-secondary" onClick={() => { setEditing(it.id); window.scrollTo({ top: 0 }); }}>แก้ไข</button></div>
              )}
            </ItemRow>
          ))}
        </ul>
      )}
    </div>
  );
}
