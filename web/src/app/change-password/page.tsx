"use client";
import Link from "next/link";
import { useState, type FormEvent } from "react";
import { clientApi } from "@/lib/client-api";
import { Toast } from "@/components/toast";

const field = "w-full rounded-default border border-border bg-background px-gutter-md py-gutter-sm font-body text-body-lg text-on-card placeholder:text-on-surface-variant focus:border-primary focus:outline-none focus:ring-2 focus:ring-ring";
const API_ERRORS: Record<string, string> = {
  WRONG_CURRENT: "รหัสผ่านปัจจุบันไม่ถูกต้อง",
  PASSWORD_TOO_SHORT: "รหัสผ่านใหม่ต้องยาวอย่างน้อย 12 ตัวอักษร",
  SAME_AS_OLD: "รหัสผ่านใหม่ต้องไม่ซ้ำกับรหัสผ่านเดิม",
  INVALID: "รหัสผ่านยาวเกินไป ต้องไม่เกิน 1,024 ตัวอักษร",
  TOO_MANY_ATTEMPTS: "ลองหลายครั้งเกินไป รอ 15 นาทีแล้วลองใหม่ หรือติดต่อ HR",
};

export default function ChangePasswordPage() {
  const [error, setError] = useState<string | null>(null);
  const [done, setDone] = useState(false);
  const [busy, setBusy] = useState(false);

  async function submit(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    const f = new FormData(e.currentTarget);
    const current = String(f.get("current"));
    const next = String(f.get("next"));
    setError(null);
    if (next.length < 12) return setError(API_ERRORS.PASSWORD_TOO_SHORT);
    if (next === current) return setError(API_ERRORS.SAME_AS_OLD);
    if (next !== String(f.get("confirm"))) return setError("ยืนยันรหัสผ่านใหม่ไม่ตรงกัน");
    setBusy(true);
    try {
      const res = await clientApi("/api/me/password", {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ current, next }),
      });
      if (res.status === 204) {
        setDone(true);
        setTimeout(() => location.assign("/"), 1500);
        return;
      }
      const code = res.status === 422 || res.status === 429 ? (await res.json().catch(() => ({}))).error : null;
      setError(API_ERRORS[code] ?? "บันทึกรหัสผ่านไม่สำเร็จ ลองอีกครั้งในอีกสักครู่");
    } catch {
      setError("เชื่อมต่อระบบไม่ได้ ลองอีกครั้งในอีกสักครู่");
    } finally {
      setBusy(false);
    }
  }

  return (
    <main className="mx-auto flex w-full max-w-[1200px] flex-1 flex-col items-center px-gutter-md py-gutter-lg sm:px-gutter-lg md:py-gutter-xl">
      <div className="flex w-full max-w-lg flex-col gap-gutter-lg">
        <section className="rounded-lg border border-border bg-card p-gutter-lg text-on-card shadow-sm md:p-gutter-xl">
          <h1 className="mb-gutter-md font-headline text-headline-lg text-on-card">เปลี่ยนรหัสผ่าน</h1>
          <form onSubmit={submit} noValidate className="flex flex-col gap-gutter-md">
            <div className="rounded-default border border-border bg-muted p-gutter-md">
              <p className="font-label text-label-md text-on-card">ข้อกำหนดรหัสผ่านใหม่</p>
              <ul className="list-disc pl-gutter-lg font-body text-body-md text-on-surface-variant">
                <li>ต้องยาวอย่างน้อย 12 ตัวอักษร</li>
                <li>ต้องไม่ซ้ำกับรหัสผ่านเดิม</li>
              </ul>
            </div>
            {error && (
              <div role="alert" className="flex items-center gap-gutter-sm rounded-md border border-status-rejected-border bg-status-rejected p-gutter-md text-on-status-rejected">
                <span className="material-symbols-outlined shrink-0 text-[20px]!" aria-hidden="true">error</span>
                <span className="font-body text-body-md">{error}</span>
              </div>
            )}
            <div className="flex flex-col gap-gutter-xs">
              <label htmlFor="current-pw" className="font-label text-label-md">รหัสผ่านปัจจุบัน</label>
              <input id="current-pw" name="current" type="password" required autoComplete="current-password" placeholder="กรอกรหัสผ่านปัจจุบัน" className={field} />
            </div>
            <div className="flex flex-col gap-gutter-xs">
              <label htmlFor="new-pw" className="font-label text-label-md">รหัสผ่านใหม่</label>
              <input id="new-pw" name="next" type="password" required minLength={12} autoComplete="new-password" placeholder="อย่างน้อย 12 ตัวอักษร" className={field} />
                          </div>
            <div className="flex flex-col gap-gutter-xs">
              <label htmlFor="confirm-pw" className="font-label text-label-md">ยืนยันรหัสผ่านใหม่</label>
              <input id="confirm-pw" name="confirm" type="password" required minLength={12} autoComplete="new-password" placeholder="กรอกรหัสผ่านใหม่อีกครั้ง" className={field} />
            </div>
            <div className="flex items-start gap-gutter-sm rounded-md border border-border bg-surface-container-low p-gutter-md">
              <span className="material-symbols-outlined shrink-0 text-[18px]! text-on-surface-variant" aria-hidden="true">devices</span>
              <p className="font-body text-body-sm text-on-surface-variant">เมื่อเปลี่ยนรหัสผ่านสำเร็จ ระบบจะออกจากระบบในเครื่องอื่นทั้งหมดโดยอัตโนมัติ</p>
            </div>
            <div className="flex items-center justify-end gap-gutter-sm pt-gutter-sm">
              <Link href="/my-work" className="inline-flex h-10 items-center rounded-default bg-secondary px-gutter-md font-label text-label-lg text-on-secondary hover:bg-accent focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring">ยกเลิก</Link>
              <button type="submit" disabled={busy || done} className="inline-flex h-10 items-center justify-center rounded-default bg-primary px-gutter-md font-label text-label-lg text-on-primary hover:opacity-90 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:opacity-60">
                บันทึกรหัสผ่านใหม่
              </button>
            </div>
          </form>
        </section>
      </div>
      {done && <Toast message="เปลี่ยนรหัสผ่านสำเร็จแล้ว" />}
    </main>
  );
}
