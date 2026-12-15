"use client";
import { useState } from "react";
import { clientApi } from "@/lib/client-api";
import { formatThaiDate } from "@/lib/thai-date";
import { useApi } from "@/lib/use-api";
import type { Me, ReportRow } from "@/lib/types";
import { EmptyState, ErrorState, LOAD_ERROR, NotFoundState, Skeleton } from "@/components/states";
import { Modal } from "@/components/modal";
import { PdfViewer } from "@/components/pdf-viewer";
import { StatusBadge } from "@/components/status-badge";
import { Toast } from "@/components/toast";
import { UploadDialog } from "@/components/upload-dialog";
import { VersionHistory } from "@/components/version-history";

const btn = "inline-flex items-center gap-gutter-xs rounded-default border border-border bg-card px-gutter-md py-gutter-sm font-label text-label-lg text-on-card hover:bg-muted focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring";
const primary = "inline-flex items-center gap-gutter-xs rounded-default bg-primary px-gutter-md py-gutter-sm font-label text-label-lg text-on-primary hover:opacity-90 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring";

type Dialog = { kind: "new" } | { kind: "version"; row: ReportRow } | { kind: "withdraw"; row: ReportRow } | null;

export default function MyWorkPage() {
  const reports = useApi<ReportRow[]>("/api/reports/mine");
  const me = useApi<Me>("/api/me");
  const [dialog, setDialog] = useState<Dialog>(null);
  const [toast, setToast] = useState<string | null>(null);
  const [withdrawError, setWithdrawError] = useState<string | null>(null);

  const done = (msg: string) => { setDialog(null); setToast(msg); reports.reload(); };

  async function withdraw(row: ReportRow) {
    const res = await clientApi(`/api/versions/${row.latest.id}/withdraw`, { method: "POST" });
    if (res.ok) return done("ถอนรายงานแล้ว");
    if (res.status === 409) { setDialog(null); setToast("รายการนี้เปลี่ยนไปแล้ว โหลดรายการใหม่ให้แล้ว"); return reports.reload(); }
    setWithdrawError("ถอนไม่สำเร็จ ลองอีกครั้งในอีกสักครู่");
  }

  return (
    <main className="mx-auto flex w-full max-w-6xl flex-1 flex-col gap-gutter-lg px-gutter-md py-gutter-lg md:px-page-margin">
      <div className="flex flex-wrap items-start justify-between gap-gutter-md">
        <div className="max-w-prose">
          <h1 className="font-headline text-headline-lg text-on-background">งานของฉัน</h1>
          <p className="font-body text-body-md text-on-surface-variant">อัปโหลดรายงานฉบับ PDF ขนาดไม่เกิน 20 MB เพื่อเป็นหลักฐานการทำงาน (ไม่มีช่องกรอกคำอธิบาย)</p>
        </div>
        <button type="button" className={primary} onClick={() => setDialog({ kind: "new" })}>
          <span className="material-symbols-outlined text-title-md" aria-hidden="true">upload_file</span>
          อัปโหลดรายงานใหม่
        </button>
      </div>

      {me.data && !me.data.hasManager && (
        <div role="note" className="flex items-center gap-gutter-sm rounded-md border border-status-warning-border bg-status-warning p-gutter-md text-on-status-warning">
          <span className="material-symbols-outlined text-title-lg" aria-hidden="true">warning</span>
          <span className="font-body text-body-md">ยังไม่มีหัวหน้า รายงานที่ส่งจะไม่มีใครยืนยัน ติดต่อ HR</span>
        </div>
      )}

      {reports.loading && <Skeleton rows={3} />}
      {reports.error && <ErrorState message={LOAD_ERROR} onRetry={reports.reload} />}
      {reports.notFound && <NotFoundState />}
      {reports.data && reports.data.length === 0 && (
        <EmptyState action={<button type="button" className={primary} onClick={() => setDialog({ kind: "new" })}>อัปโหลดรายงานใหม่</button>}>
          <strong className="block font-title text-title-lg text-on-card">ยังไม่มีรายงาน</strong>
          ระบบนี้ใช้สำหรับเก็บหลักฐานการทำงานในรูปแบบไฟล์ PDF เพื่อให้หัวหน้าสายตรงยืนยัน อัปโหลดรายงานฉบับแรกของคุณเพื่อเริ่มต้น
        </EmptyState>
      )}
      {reports.data && reports.data.length > 0 && (
        <ul aria-label="รายงานของฉัน" className="flex flex-col gap-gutter-md">
          {reports.data.map((r) => <ReportCard key={r.reportId} row={r} onNewVersion={() => setDialog({ kind: "version", row: r })} onWithdraw={() => { setWithdrawError(null); setDialog({ kind: "withdraw", row: r }); }} />)}
        </ul>
      )}

      {dialog?.kind === "new" && <UploadDialog onClose={() => setDialog(null)} onDone={() => done("ส่งรายงานให้หัวหน้าตรวจแล้ว")} />}
      {dialog?.kind === "version" && (
        <UploadDialog reportId={dialog.row.reportId} fileName={dialog.row.latest.fileName} hasPending={dialog.row.latest.status === "pending"} onClose={() => setDialog(null)} onDone={() => done("ส่งเวอร์ชันใหม่ให้หัวหน้าตรวจแล้ว")} />
      )}
      {dialog?.kind === "withdraw" && (
        <Modal title="ยืนยันการถอนรายงาน?" description="เมื่อถอนแล้วจะย้อนกลับไม่ได้ หากต้องการส่งให้หัวหน้าตรวจอีกครั้งจะต้องอัปโหลดเวอร์ชันใหม่" onClose={() => setDialog(null)}>
          {withdrawError && <p role="alert" className="mb-gutter-md font-body text-body-md text-on-card">{withdrawError}</p>}
          <div className="flex justify-end gap-gutter-sm border-t border-border pt-gutter-md">
            <button type="button" className={btn} onClick={() => setDialog(null)}>ยกเลิก</button>
            <button type="button" className="inline-flex items-center rounded-default bg-destructive px-gutter-md py-gutter-sm font-label text-label-lg text-on-destructive hover:opacity-90 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring" onClick={() => withdraw(dialog.row)}>ยืนยันการถอน</button>
          </div>
        </Modal>
      )}
      {toast && <Toast message={toast} onDone={() => setToast(null)} />}
    </main>
  );
}

function ReportCard({ row, onNewVersion, onWithdraw }: { row: ReportRow; onNewVersion: () => void; onWithdraw: () => void }) {
  const v = row.latest;
  const [open, setOpen] = useState<"pdf" | "history" | null>(null);
  const toggle = (k: "pdf" | "history") => setOpen(open === k ? null : k);
  return (
    <li data-testid="report" className="flex flex-col gap-gutter-md rounded-lg border border-border bg-card p-gutter-md">
      <div className="flex flex-wrap items-start justify-between gap-gutter-sm">
        <div className="min-w-0">
          <h2 className="break-words font-title text-title-md text-on-card">{v.fileName}</h2>
          <p className="font-body text-body-sm tabular-nums text-on-surface-variant">
            v{v.versionNo} · อัปโหลด {formatThaiDate(v.uploadedAt)}
            {v.status === "confirmed" && v.reviewedAt && ` · ยืนยันโดย ${v.reviewerName} (${formatThaiDate(v.reviewedAt)})`}
            {v.status !== "confirmed" && row.latestConfirmed && ` · เวอร์ชันที่ยืนยันล่าสุดคือ v${row.latestConfirmed.versionNo}`}
          </p>
        </div>
        <StatusBadge status={v.status} />
      </div>
      {v.status === "rejected" && v.reviewComment && (
        <div className="rounded-md border border-border bg-surface-container-low p-gutter-md">
          <p className="font-label text-label-md text-on-surface-variant">ข้อเสนอแนะจาก {v.reviewerName}{v.reviewedAt && ` · ${formatThaiDate(v.reviewedAt)}`}</p>
          <p className="font-body text-body-md text-on-card">{v.reviewComment}</p>
        </div>
      )}
      <div className="flex flex-wrap gap-gutter-sm">
        <button type="button" className={btn} aria-expanded={open === "pdf"} onClick={() => toggle("pdf")}>เปิดอ่าน PDF</button>
        <button type="button" className={btn} onClick={onNewVersion}>ส่งเวอร์ชันใหม่</button>
        {v.status === "pending" && <button type="button" className={btn} onClick={onWithdraw}>ถอน</button>}
        <button type="button" className={btn} aria-expanded={open === "history"} onClick={() => toggle("history")}>ประวัติเวอร์ชัน</button>
      </div>
      {open === "pdf" && <PdfViewer versionId={v.id} title={`ไฟล์ ${v.fileName}`} />}
      {open === "history" && <VersionHistory reportId={row.reportId} />}
    </li>
  );
}
