"use client";
import Link from "next/link";
import { useParams, useRouter, useSearchParams } from "next/navigation";
import { Suspense, useState } from "react";
import { clientApi } from "@/lib/client-api";
import { daysSince, formatThaiDate } from "@/lib/thai-date";
import { isUuid } from "@/lib/uuid";
import { useApi } from "@/lib/use-api";
import type { Version } from "@/lib/types";
import { ErrorState, LOAD_ERROR, NotFoundState, Skeleton } from "@/components/states";
import { ManagerOnly } from "@/components/guards";
import { Modal } from "@/components/modal";
import { PdfViewer } from "@/components/pdf-viewer";
import { btn, primaryBtn } from "@/components/report-card";
import { StatusBadge } from "@/components/status-badge";
import { VersionHistory } from "@/components/version-history";
import type { PendingRow } from "../page";

const MIN_COMMENT = 10;

export default function ReviewPage() {
  return (
    <main className="mx-auto flex w-full max-w-6xl flex-1 flex-col gap-gutter-lg px-gutter-md py-gutter-lg md:px-page-margin">
      <Link href="/reviews" className="inline-flex items-center gap-gutter-xs self-start font-label text-label-lg text-on-card hover:underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring">
        <span className="material-symbols-outlined text-title-md" aria-hidden="true">arrow_back</span>
        กลับไปรายการรอตรวจ
      </Link>
      <ManagerOnly>
        <Suspense fallback={<Skeleton rows={3} />}><Review /></Suspense>
      </ManagerOnly>
    </main>
  );
}

function Review() {
  const { versionId } = useParams<{ versionId: string }>();
  const reportId = useSearchParams().get("report");
  const pending = useApi<PendingRow[]>("/api/reviews/pending");
  // No "get one version" endpoint: the report's versions tell "changed since" apart from "not yours / not there".
  const valid = isUuid(reportId) && isUuid(versionId);
  const versions = useApi<Version[]>(valid ? `/api/reports/${reportId}/versions` : null);
  const reload = () => { pending.reload(); versions.reload(); };

  if (!valid || versions.notFound) return <NotFoundState />;
  if (pending.error || versions.error) return <ErrorState message={LOAD_ERROR} onRetry={reload} />;
  if (pending.loading || versions.loading || !pending.data || !versions.data) return <Skeleton rows={3} />;
  const version = versions.data.find((v) => v.id === versionId);
  if (!version) return <NotFoundState />;
  const row = pending.data.find((p) => p.versionId === versionId);
  return <Detail version={version} row={row ?? null} reportId={reportId!} onStale={reload} />;
}

function Detail({ version, row, reportId, onStale }: { version: Version; row: PendingRow | null; reportId: string; onStale: () => void }) {
  const router = useRouter();
  const [dialog, setDialog] = useState<"confirm" | null>(null);
  const [rejecting, setRejecting] = useState(false);
  const [comment, setComment] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const len = [...comment.trim()].length;
  const tooShort = len < MIN_COMMENT;

  async function decide(kind: "confirm" | "reject") {
    setBusy(true);
    setError(null);
    try {
      const res = await clientApi(`/api/versions/${version.id}/${kind}`, kind === "reject"
        ? { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ comment }) }
        : { method: "POST" });
      if (res.ok) {
        try { sessionStorage.setItem("flash", kind === "confirm" ? "ยืนยันรายงานแล้ว" : "ส่งผลปฏิเสธแล้ว"); } catch {}
        return router.push("/reviews");
      }
      if (res.status === 409) { setDialog(null); return onStale(); } // owner withdrew or replaced it
      setDialog(null);
      setError(res.status === 422 ? "ข้อเสนอแนะสั้นเกินไป ต้องอย่างน้อย 10 ตัวอักษร" : "ทำรายการไม่สำเร็จ ลองอีกครั้งในอีกสักครู่");
    } catch {
      setDialog(null);
      setError("เชื่อมต่อระบบไม่ได้ ลองอีกครั้งในอีกสักครู่");
    } finally {
      setBusy(false);
    }
  }

  const changed = !row || version.status !== "pending";
  return (
    <div className="flex flex-col gap-gutter-lg">
      <div className="flex flex-wrap items-start justify-between gap-gutter-md">
        <div className="min-w-0">
          <h1 className="break-words font-headline text-headline-lg text-on-background">ตรวจรายการ: {version.fileName}</h1>
          <p className="font-body text-body-md tabular-nums text-on-surface-variant">
            {row && `เจ้าของ: ${row.ownerName} · `}เวอร์ชัน v{version.versionNo} · ส่งเมื่อ {formatThaiDate(version.uploadedAt)}
            {!changed && ` (ค้าง ${daysSince(version.uploadedAt)} วัน)`}
          </p>
        </div>
        <StatusBadge status={version.status} />
      </div>

      {changed && (
        <div role="status" className="flex flex-col gap-gutter-sm rounded-md border border-border bg-card p-gutter-md">
          <p className="font-title text-title-md text-on-card"><span className="material-symbols-outlined align-middle text-title-lg" aria-hidden="true">info</span> รายการนี้เปลี่ยนไปแล้ว</p>
          <p className="font-body text-body-md text-on-surface-variant">เจ้าของรายการอาจถอนหรือส่งเวอร์ชันใหม่ทับไปแล้ว จึงไม่สามารถยืนยันหรือปฏิเสธเวอร์ชันนี้ได้</p>
          <Link href="/reviews" className={`${btn} self-start`}>กลับไปคิวรอตรวจ</Link>
        </div>
      )}

      <div className="grid gap-gutter-lg lg:grid-cols-[1fr_22rem]">
        <section aria-label={`หลักฐาน PDF (v${version.versionNo})`} className="flex flex-col gap-gutter-sm">
          <h2 className="font-title text-title-lg text-on-background">หลักฐาน PDF (v{version.versionNo})</h2>
          <PdfViewer versionId={version.id} title={`ไฟล์ ${version.fileName}`} />
        </section>

        <aside className="flex flex-col gap-gutter-lg">
          {!changed && (
            <section aria-label="พิจารณาหลักฐาน" className="flex flex-col gap-gutter-md rounded-lg border border-border bg-card p-gutter-md">
              <h2 className="font-title text-title-lg text-on-card">พิจารณาหลักฐาน</h2>
              <p className="font-body text-body-sm text-on-surface-variant">การยืนยัน = รับรองว่างานนี้เกิดขึ้นจริง และเวอร์ชันนี้จะแก้ไขไม่ได้อีก</p>
              {row?.previousRejection && (
                <p className="rounded-md border border-border bg-surface-container-low p-gutter-sm font-body text-body-sm text-on-card">
                  <span className="block font-label text-label-md text-on-surface-variant">ข้อเสนอแนะเดิมของคุณ (ใน v{version.versionNo - 1}):</span>
                  {row.previousRejection}
                </p>
              )}
              {error && <p role="alert" className="font-body text-body-md text-on-card">{error}</p>}
              {!rejecting ? (
                <div className="flex flex-wrap gap-gutter-sm">
                  <button type="button" className={primaryBtn} disabled={busy} onClick={() => setDialog("confirm")}>ยืนยัน</button>
                  <button type="button" className={btn} disabled={busy} onClick={() => setRejecting(true)}>ปฏิเสธ</button>
                </div>
              ) : (
                <form className="flex flex-col gap-gutter-sm" onSubmit={(e) => { e.preventDefault(); if (!tooShort && !busy) decide("reject"); }}>
                  <label htmlFor="comment" className="font-label text-label-lg text-on-card">ข้อเสนอแนะสำหรับพนักงาน (บังคับ อย่างน้อย {MIN_COMMENT} ตัวอักษร)</label>
                  <textarea
                    id="comment"
                    value={comment}
                    onChange={(e) => setComment(e.target.value)}
                    rows={4}
                    placeholder="ระบุสิ่งที่ต้องแก้ไขในเอกสาร PDF..."
                    aria-describedby="comment-help"
                    className="rounded-default border border-input bg-background p-gutter-sm font-body text-body-md text-on-background focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                  />
                  <p id="comment-help" aria-live="polite" className="font-body text-body-sm tabular-nums text-on-surface-variant">
                    {len} / {MIN_COMMENT} ตัวอักษร
                    {len > 0 && tooShort && <span className="block text-on-card">ข้อเสนอแนะสั้นเกินไป ต้องอย่างน้อย {MIN_COMMENT} ตัวอักษร</span>}
                  </p>
                  <div className="flex flex-wrap justify-end gap-gutter-sm">
                    <button type="button" className={btn} onClick={() => { setRejecting(false); setComment(""); }}>ยกเลิก</button>
                    <button type="submit" className={primaryBtn} disabled={tooShort || busy}>ส่งผลปฏิเสธ</button>
                  </div>
                </form>
              )}
            </section>
          )}
          <section aria-label="ประวัติเวอร์ชัน" className="flex flex-col gap-gutter-sm rounded-lg border border-border bg-card p-gutter-md">
            <h2 className="font-title text-title-lg text-on-card">ประวัติเวอร์ชัน</h2>
            <VersionHistory reportId={reportId} />
          </section>
        </aside>
      </div>

      {dialog === "confirm" && (
        <Modal title="ยืนยันรายงานฉบับนี้?" description="การยืนยัน = รับรองว่างานนี้เกิดขึ้นจริง และเวอร์ชันนี้จะแก้ไขไม่ได้อีก HR จะเห็นรายการนี้หลังยืนยัน" onClose={() => setDialog(null)}>
          <div className="flex justify-end gap-gutter-sm border-t border-border pt-gutter-md">
            <button type="button" className={btn} onClick={() => setDialog(null)}>ยกเลิก</button>
            <button type="button" className={primaryBtn} disabled={busy} onClick={() => decide("confirm")}>ยืนยันรายงาน</button>
          </div>
        </Modal>
      )}
    </div>
  );
}
