"use client";
import { useCallback, useEffect, useState } from "react";
import { api, post, type Item } from "@/lib/api";
import { ItemRow } from "../items";

type ReviewItem = Item & { owner_name: string };

export default function Review() {
  const [items, setItems] = useState<ReviewItem[] | null>(null);
  const [error, setError] = useState("");
  const [rejecting, setRejecting] = useState<string | null>(null);
  const [reason, setReason] = useState("");
  const load = useCallback(() => api<ReviewItem[]>("/api/review").then(setItems).catch((e) => setError(e.message)), []);
  useEffect(() => { load(); }, [load]);
  const act = async (fn: () => Promise<unknown>) => {
    try { await fn(); setError(""); setRejecting(null); setReason(""); load(); } catch (e) { setError((e as Error).message); }
  };
  return (
    <div className="wrap">
      <h1 className="page-title">รอยืนยัน</h1>
      {error && <p className="err" role="alert">{error}</p>}
      {items && items.length === 0 && <p className="muted">ไม่มีรายการรอยืนยัน</p>}
      {items && items.length > 0 && (
        <ul className="rows">
          {items.map((it) => (
            <ItemRow key={it.id} it={it} owner={it.owner_name}>
              {rejecting === it.id ? (
                <form onSubmit={(e) => { e.preventDefault(); act(() => post(`/api/items/${it.id}/reject`, { reason })); }}>
                  <label className="field">
                    <span>เหตุผลที่ปฏิเสธ</span>
                    <textarea value={reason} onChange={(e) => setReason(e.target.value)} required autoFocus />
                    <small>พนักงานจะเห็นเหตุผลนี้และแก้ไขส่งใหม่ได้</small>
                  </label>
                  <div className="actions" style={{ marginTop: 0 }}>
                    <button className="btn btn-secondary" disabled={!reason.trim()}>ส่งเหตุผลและปฏิเสธ</button>
                    <button type="button" className="btn btn-quiet" onClick={() => { setRejecting(null); setReason(""); }}>ยกเลิก</button>
                  </div>
                </form>
              ) : (
                <div className="actions">
                  <button className="btn btn-secondary" onClick={() => act(() => post(`/api/items/${it.id}/confirm`))}>ยืนยัน</button>
                  <button className="btn btn-secondary" onClick={() => { setRejecting(it.id); setReason(""); }}>ปฏิเสธ</button>
                </div>
              )}
            </ItemRow>
          ))}
        </ul>
      )}
    </div>
  );
}
