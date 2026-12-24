"use client";
import { useRef, useState } from "react";
import { clientApi } from "@/lib/client-api";
import { Modal } from "@/components/modal";

const MAX = 20 * 1024 * 1024;
const ERRORS: Record<string, string> = { NOT_PDF: "ไฟล์ต้องเป็น PDF", NAME_TOO_LONG: "ชื่อไฟล์ยาวเกิน 255 ตัวอักษร เปลี่ยนชื่อไฟล์แล้วลองอีกครั้ง", TOO_LARGE: "ไฟล์ใหญ่เกิน 20 MB", INVALID: "ข้อมูลไม่ครบหรือไม่ถูกต้อง เลือกไฟล์ PDF อีกครั้ง", QUOTA_EXCEEDED: "เก็บไฟล์เต็มโควตาแล้ว (สูงสุด 100 เวอร์ชันหรือ 100 MB ต่อคน) ติดต่อ HR" };
const size = (n: number) => (n >= 1024 * 1024 ? `${(n / 1024 / 1024).toFixed(1)} MB` : `${Math.max(1, Math.round(n / 1024))} KB`);

/** New report, or a new version when `reportId` is given. Calls `onDone` after the backend accepts the file. */
export function UploadDialog({ reportId, fileName, hasPending, onClose, onDone }: { reportId?: string; fileName?: string; hasPending?: boolean; onClose: () => void; onDone: () => void }) {
  const [file, setFile] = useState<File | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [drag, setDrag] = useState(false);
  const input = useRef<HTMLInputElement>(null);

  function pick(f: File | undefined) {
    setFile(f ?? null);
    setError(null);
  }

  async function submit() {
    if (!file) return;
    if (file.size > MAX) return setError(ERRORS.TOO_LARGE);
    setBusy(true);
    setError(null);
    try {
      const body = new FormData();
      body.set("file", file);
      const res = await clientApi(reportId ? `/api/reports/${reportId}/versions` : "/api/reports", { method: "POST", body });
      if (res.ok) return onDone();
      const code = (await res.json().catch(() => ({}))).error;
      setError(ERRORS[code] ?? "ส่งไฟล์ไม่สำเร็จ ลองอีกครั้งในอีกสักครู่");
    } catch {
      setError("เชื่อมต่อระบบไม่ได้ ลองอีกครั้งในอีกสักครู่");
    } finally {
      setBusy(false);
    }
  }

  const ring = "focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring";
  return (
    <Modal title={reportId ? "ส่งเวอร์ชันใหม่" : "อัปโหลดรายงานใหม่"} description={`${reportId && fileName ? `${fileName} · ` : ""}เฉพาะไฟล์ PDF ขนาดไม่เกิน 20 MB ไม่มีช่องกรอกอื่น`} onClose={onClose}>
      <div className="mb-gutter-lg flex flex-col gap-gutter-md">
        {hasPending && (
          <div className="flex items-center gap-gutter-sm rounded-md border border-status-warning-border bg-status-warning p-gutter-md text-on-status-warning">
            <span className="material-symbols-outlined text-[20px]!" aria-hidden="true">warning</span>
            <span className="font-body text-body-md">เวอร์ชันที่รออยู่จะถูกถอนอัตโนมัติเมื่อส่งเวอร์ชันใหม่</span>
          </div>
        )}
        <label
          onDragOver={(e) => { e.preventDefault(); setDrag(true); }}
          onDragLeave={() => setDrag(false)}
          onDrop={(e) => { e.preventDefault(); setDrag(false); pick(e.dataTransfer.files[0]); }}
          className={`flex cursor-pointer flex-col items-center gap-gutter-sm rounded-lg border-2 border-dashed border-border p-gutter-xl text-center hover:bg-muted has-[:focus-visible]:ring-2 has-[:focus-visible]:ring-ring ${drag ? "bg-muted" : "bg-surface-container-low"}`}
        >
          <span className="material-symbols-outlined text-[28px]! text-on-surface-variant" aria-hidden="true">upload_file</span>
          <span className="font-label text-label-lg text-on-card">เลือกไฟล์ PDF หรือลากไฟล์มาวางที่นี่</span>
          <input ref={input} type="file" accept=".pdf,application/pdf" className="sr-only" onChange={(e) => pick(e.target.files?.[0])} />
        </label>
        {file && (
          <div className="flex items-center gap-gutter-sm rounded-md border border-border bg-surface-container-low p-gutter-md">
            <span className="material-symbols-outlined text-[20px]! text-on-surface-variant" aria-hidden="true">picture_as_pdf</span>
            <div className="min-w-0">
              <p className="truncate font-label text-label-lg text-on-card">{file.name}</p>
              <p className="font-mono text-mono-sm tabular-nums text-on-surface-variant">{size(file.size)}</p>
            </div>
          </div>
        )}
        {error && (
          <div role="alert" className="flex items-center gap-gutter-sm rounded-md border border-status-rejected-border bg-status-rejected p-gutter-md text-on-status-rejected">
            <span className="material-symbols-outlined text-[20px]!" aria-hidden="true">error</span>
            <span className="font-body text-body-md">{error}</span>
          </div>
        )}
      </div>
      <footer className="flex items-center justify-end gap-gutter-sm border-t border-border pt-gutter-md">
        <button type="button" onClick={onClose} className={`inline-flex h-10 items-center rounded-default bg-secondary px-gutter-md font-label text-label-lg text-on-secondary hover:bg-accent ${ring}`}>ยกเลิก</button>
        <button type="button" disabled={!file || busy} onClick={submit} className={`inline-flex h-10 items-center rounded-default bg-primary px-gutter-md font-label text-label-lg text-on-primary hover:opacity-90 disabled:cursor-not-allowed disabled:opacity-50 ${ring}`}>
          {busy ? "กำลังอัปโหลด…" : "ส่งรายงาน"}
        </button>
      </footer>
    </Modal>
  );
}
