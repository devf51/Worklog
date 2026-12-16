"use client";
import { useState } from "react";
import { clientApi } from "@/lib/client-api";
import { useApi } from "@/lib/use-api";
import type { Me, ReportRow } from "@/lib/types";
import { EmptyState, ErrorState, LOAD_ERROR, NotFoundState, Skeleton } from "@/components/states";
import { Modal } from "@/components/modal";
import { ReportCard, dangerBtn, primaryBtn, secondaryBtn } from "@/components/report-card";
import { Toast } from "@/components/toast";
import { UploadDialog } from "@/components/upload-dialog";


type Dialog = { kind: "new" } | { kind: "version"; row: ReportRow } | { kind: "withdraw"; row: ReportRow } | null;

export default function MyWorkPage() {
  const reports = useApi<ReportRow[]>("/api/reports/mine");
  const me = useApi<Me>("/api/me");
  const [dialog, setDialog] = useState<Dialog>(null);
  const [toast, setToast] = useState<string | null>(null);
  const [withdrawError, setWithdrawError] = useState<string | null>(null);
  const [withdrawing, setWithdrawing] = useState(false);

  const done = (msg: string) => { setDialog(null); setToast(msg); reports.reload(); };

  async function withdraw(row: ReportRow) {
    setWithdrawing(true);
    const res = await clientApi(`/api/versions/${row.latest.id}/withdraw`, { method: "POST" }).finally(() => setWithdrawing(false));
    if (res.ok) return done("ถอนรายงานแล้ว");
    if (res.status === 409) { setDialog(null); setToast("รายการนี้เปลี่ยนไปแล้ว โหลดรายการใหม่ให้แล้ว"); return reports.reload(); }
    setWithdrawError("ถอนไม่สำเร็จ ลองอีกครั้งในอีกสักครู่");
  }

  return (
    <main className="mx-auto flex w-full max-w-[1200px] flex-1 flex-col gap-gutter-lg px-gutter-md py-gutter-lg sm:px-gutter-lg">
      <div className="flex flex-wrap items-start justify-between gap-gutter-md">
        <div>
          <h1 className="font-headline text-headline-lg text-on-background">งานของฉัน</h1>
          <p className="font-body text-body-md text-on-surface-variant">อัปโหลดรายงานฉบับ PDF ขนาดไม่เกิน 20 MB เพื่อเป็นหลักฐานการทำงาน (ไม่มีช่องกรอกคำอธิบาย)</p>
        </div>
        <button type="button" className={primaryBtn} onClick={() => setDialog({ kind: "new" })}>
          <span className="material-symbols-outlined text-[18px]!" aria-hidden="true">upload_file</span>
          อัปโหลดรายงานใหม่
        </button>
      </div>

      {me.data && !me.data.hasManager && (
        <div role="note" className="flex items-center gap-gutter-sm rounded-md border border-status-warning-border bg-status-warning p-gutter-md text-on-status-warning">
          <span className="material-symbols-outlined text-[20px]!" aria-hidden="true">warning</span>
          <span className="font-body text-body-md">ยังไม่มีหัวหน้า รายงานที่ส่งจะไม่มีใครยืนยัน ติดต่อ HR</span>
        </div>
      )}

      {reports.loading && <Skeleton rows={3} />}
      {reports.error && <ErrorState message={LOAD_ERROR} onRetry={reports.reload} />}
      {reports.notFound && <NotFoundState />}
      {reports.data && reports.data.length === 0 && (
        <EmptyState action={<button type="button" className={primaryBtn} onClick={() => setDialog({ kind: "new" })}>อัปโหลดรายงานใหม่</button>}>
          <strong className="block font-title text-title-lg text-on-card">ยังไม่มีรายงาน</strong>
          ระบบนี้ใช้สำหรับเก็บหลักฐานการทำงานในรูปแบบไฟล์ PDF เพื่อให้หัวหน้าสายตรงยืนยัน อัปโหลดรายงานฉบับแรกของคุณเพื่อเริ่มต้น
        </EmptyState>
      )}
      {reports.data && reports.data.length > 0 && (
        <ul aria-label="รายงานของฉัน" className="flex flex-col gap-gutter-md">
          {reports.data.map((r) => (
            <ReportCard
              key={r.reportId}
              row={r}
              lead={r.latest.status === "rejected" ? <button type="button" className={primaryBtn} onClick={() => setDialog({ kind: "version", row: r })}>ส่งเวอร์ชันใหม่</button> : null}
              actions={<>
                {r.latest.status !== "rejected" && <button type="button" className={secondaryBtn} onClick={() => setDialog({ kind: "version", row: r })}>ส่งเวอร์ชันใหม่</button>}
                {r.latest.status === "pending" && <button type="button" className={dangerBtn} onClick={() => { setWithdrawError(null); setDialog({ kind: "withdraw", row: r }); }}>ถอน</button>}
              </>}
            />
          ))}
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
            <button type="button" className={secondaryBtn} onClick={() => setDialog(null)}>ยกเลิก</button>
            <button type="button" className={dangerBtn} disabled={withdrawing} onClick={() => withdraw(dialog.row)}>ยืนยันการถอน</button>
          </div>
        </Modal>
      )}
      {toast && <Toast message={toast} onDone={() => setToast(null)} />}
    </main>
  );
}
