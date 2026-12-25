"use client";
import Link from "next/link";
import { useParams, useRouter, useSearchParams } from "next/navigation";
import { Suspense, useState } from "react";
import { clientApi } from "@/lib/client-api";
import { daysSince, formatThaiDate } from "@/lib/thai-date";
import { isUuid } from "@/lib/uuid";
import { useApi, useList } from "@/lib/use-api";
import { byVersionId, type PendingRow, type Version } from "@/lib/types";
import { ErrorState, LOAD_ERROR, NotFoundState, Skeleton } from "@/components/states";
import { ManagerOnly } from "@/components/guards";
import { Modal } from "@/components/modal";
import { PdfOpenLink, PdfViewer } from "@/components/pdf-viewer";
import { card, dangerBtn, primaryBtn, secondaryBtn } from "@/components/report-card";
import { StatusBadge } from "@/components/status-badge";
import { VersionHistory } from "@/components/version-history";

const MIN_COMMENT = 10;

export default function ReviewPage() {
  return (
    <main className="mx-auto flex w-full max-w-[1200px] flex-1 flex-col gap-gutter-lg px-gutter-md py-gutter-lg sm:px-gutter-lg">
      <Link href="/reviews" className="inline-flex items-center gap-gutter-xs self-start font-label text-label-md text-on-surface-variant hover:underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring">
        <span className="material-symbols-outlined text-[18px]!" aria-hidden="true">arrow_back</span>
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
  const pending = useList<PendingRow>("/api/reviews/pending", byVersionId, true);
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
          <p className="font-mono text-mono-md tabular-nums text-on-surface-variant">
            {row && `เจ้าของ: ${row.ownerName} · `}เวอร์ชัน v{version.versionNo} · ส่งเมื่อ {formatThaiDate(version.uploadedAt)}
            {!changed && ` (ค้าง ${daysSince(version.uploadedAt)} วัน)`}
          </p>
        </div>
        <StatusBadge status={version.status} />
      </div>

      {changed && (
        <div role="status" className={`${card} flex flex-col gap-gutter-sm p-gutter-lg`}>
          <p className="font-headline text-headline-sm text-on-card"><span className="material-symbols-outlined align-middle text-[20px]!" aria-hidden="true">info</span> รายการนี้เปลี่ยนไปแล้ว</p>
          <p className="font-body text-body-md text-on-surface-variant">เจ้าของรายการอาจถอนหรือส่งเวอร์ชันใหม่ทับไปแล้ว จึงไม่สามารถยืนยันหรือปฏิเสธเวอร์ชันนี้ได้</p>
          <Link href="/reviews" className={`${secondaryBtn} self-start`}>กลับไปคิวรอตรวจ</Link>
        </div>
      )}

      <div className="grid items-start gap-gutter-lg lg:grid-cols-[minmax(0,3fr)_minmax(0,2fr)]">
        <section aria-label={`หลักฐาน PDF (v${version.versionNo})`} className={`${card} flex flex-col gap-gutter-md p-gutter-lg`}>
          <div className="flex flex-wrap items-center justify-between gap-gutter-sm border-b border-border pb-gutter-md">
            <h2 className="font-headline text-headline-sm text-on-card">หลักฐาน PDF (v{version.versionNo})</h2>
            <PdfOpenLink versionId={version.id} />
          </div>
          <PdfViewer versionId={version.id} title={`ไฟล์ ${version.fileName}`} hideLink />
        </section>

        <aside className="flex flex-col gap-gutter-lg">
          <section aria-label="ข้อมูลรายงาน" className={`${card} flex flex-col gap-gutter-xs p-gutter-lg`}>
            <h2 className="mb-gutter-xs font-headline text-headline-sm text-on-card">ข้อมูลรายงาน</h2>
            {row && <p className="font-body text-body-md text-on-surface-variant">เจ้าของ: <span className="text-on-card">{row.ownerName}</span></p>}
            <p className="break-words font-body text-body-md text-on-surface-variant">ไฟล์: <span className="text-on-card">{version.fileName}</span></p>
            <p className="font-body text-body-md text-on-surface-variant">เวอร์ชัน: <span className="font-mono text-mono-md tabular-nums text-on-card">v{version.versionNo} · ส่งเมื่อ {formatThaiDate(version.uploadedAt)}</span></p>
          </section>

          {!changed && (
            <section aria-label="พิจารณาหลักฐาน" className={`${card} flex flex-col gap-gutter-md p-gutter-lg`}>
              <h2 className="font-headline text-headline-sm text-on-card">พิจารณาหลักฐาน</h2>
              <p className="font-body text-body-md text-on-surface-variant">การยืนยัน = รับรองว่างานนี้เกิดขึ้นจริง และเวอร์ชันนี้จะแก้ไขไม่ได้อีก</p>
              {row?.previousRejection && (
                <p className="rounded-default border border-border bg-muted p-gutter-md font-body text-body-md text-on-card">
                  <span className="block font-label text-label-sm text-on-muted">ข้อเสนอแนะเดิมของคุณ (ใน v{version.versionNo - 1}):</span>
                  {row.previousRejection}
                </p>
              )}
              {error && <p role="alert" className="font-body text-body-md text-on-card">{error}</p>}
              {!rejecting ? (
                <div className="flex flex-wrap gap-gutter-sm">
                  <button type="button" className={primaryBtn} disabled={busy} onClick={() => setDialog("confirm")}>ยืนยัน</button>
                  <button type="button" className={dangerBtn} disabled={busy} onClick={() => setRejecting(true)}>ปฏิเสธ</button>
                </div>
              ) : (
                <form className="flex flex-col gap-gutter-sm" onSubmit={(e) => { e.preventDefault(); if (!tooShort && !busy) decide("reject"); }}>
                  <label htmlFor="comment" className="font-label text-label-lg text-on-card">ข้อเสนอแนะสำหรับพนักงาน (บังคับ อย่างน้อย {MIN_COMMENT} ตัวอักษร)</label>
                  <textarea
                    id="comment"
                    value={comment}
                    onChange={(e) => setComment(e.target.value)}
                    rows={4}
                    maxLength={2000}
                    placeholder="ระบุสิ่งที่ต้องแก้ไขในเอกสาร PDF..."
                    aria-describedby="comment-help"
                    className="rounded-default border border-border bg-muted p-gutter-md font-body text-body-md text-on-card focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                  />
                  <p id="comment-help" aria-live="polite" className="font-mono text-mono-sm tabular-nums text-on-surface-variant">
                    {len} / {MIN_COMMENT} ตัวอักษร
                    {len > 0 && tooShort && <span className="block font-body text-body-sm text-on-card">ข้อเสนอแนะสั้นเกินไป ต้องอย่างน้อย {MIN_COMMENT} ตัวอักษร</span>}
                  </p>
                  <div className="flex flex-wrap justify-end gap-gutter-sm">
                    <button type="button" className={secondaryBtn} onClick={() => { setRejecting(false); setComment(""); }}>ยกเลิก</button>
                    <button type="submit" className={dangerBtn} disabled={tooShort || busy}>ส่งผลปฏิเสธ</button>
                  </div>
                </form>
              )}
            </section>
          )}

          <section aria-label="ประวัติเวอร์ชัน" className={`${card} flex flex-col gap-gutter-md p-gutter-lg`}>
            <h2 className="font-headline text-headline-sm text-on-card">ประวัติเวอร์ชัน</h2>
            <VersionHistory reportId={reportId} selectedId={version.id} />
          </section>
        </aside>
      </div>

      {dialog === "confirm" && (
        <Modal title="ยืนยันรายงานฉบับนี้?" description="การยืนยัน = รับรองว่างานนี้เกิดขึ้นจริง และเวอร์ชันนี้จะแก้ไขไม่ได้อีก HR จะเห็นรายการนี้หลังยืนยัน" onClose={() => setDialog(null)}>
          <div className="flex justify-end gap-gutter-sm border-t border-border pt-gutter-md">
            <button type="button" className={secondaryBtn} onClick={() => setDialog(null)}>ยกเลิก</button>
            <button type="button" className={primaryBtn} disabled={busy} onClick={() => decide("confirm")}>ยืนยันรายงาน</button>
          </div>
        </Modal>
      )}
    </div>
  );
}
