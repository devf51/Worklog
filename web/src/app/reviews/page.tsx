"use client";
import Link from "next/link";
import { useEffect, useRef, useState } from "react";
import { daysSince, formatThaiDate } from "@/lib/thai-date";
import { useList } from "@/lib/use-api";
import { byVersionId, type PendingRow } from "@/lib/types";
import { LoadMore } from "@/components/load-more";
import { EmptyState, ErrorState, LOAD_ERROR, Skeleton } from "@/components/states";
import { ManagerOnly } from "@/components/guards";
import { card } from "@/components/report-card";
import { Toast } from "@/components/toast";

/** Result message left by the review page just before it navigated here. */
export function takeFlash(): string | null {
  try {
    const m = sessionStorage.getItem("flash");
    sessionStorage.removeItem("flash");
    return m;
  } catch {
    return null;
  }
}

export default function ReviewsPage() {
  // Outside the guard: hidden content would use up the message's few seconds while /api/me is pending.
  const [toast, setToast] = useState<string | null>(null);
  const taken = useRef(false); // dev runs effects twice; the flash can only be read once
  useEffect(() => {
    if (taken.current) return;
    taken.current = true;
    setToast(takeFlash());
  }, []);

  return (
    <main className="mx-auto flex w-full max-w-[1200px] flex-1 flex-col gap-gutter-lg px-gutter-md py-gutter-lg sm:px-gutter-lg">
      <div>
        <h1 className="font-headline text-headline-lg text-on-background">รอตรวจ</h1>
        <p className="font-body text-body-md text-on-surface-variant">รายการหลักฐานของลูกทีมที่รอการยืนยัน เรียงตามลำดับที่ส่งเข้ามาก่อน (เก่าสุดก่อน) กดที่รายการเพื่อเปิดตรวจ</p>
      </div>
      <ManagerOnly><Queue /></ManagerOnly>
      {toast && <Toast message={toast} onDone={() => setToast(null)} />}
    </main>
  );
}

function Queue() {
  const q = useList<PendingRow>("/api/reviews/pending", byVersionId);
  return (
    <>
      {q.loading && !q.data && <Skeleton rows={3} />}
      {q.error && <ErrorState message={LOAD_ERROR} onRetry={q.reload} />}
      {q.data && q.data.length === 0 && (
        <EmptyState>
          <strong className="block font-headline text-headline-sm text-on-card">ไม่มีรายการค้าง</strong>
          ขณะนี้ไม่มีหลักฐานของลูกทีมที่รอการยืนยัน
        </EmptyState>
      )}
      {q.data && q.data.length > 0 && (
        <ul aria-label="รายการรอตรวจ" className="flex flex-col gap-gutter-md">
          {q.data.map((r) => (
            <li key={r.versionId}>
              <Link
                href={`/reviews/${r.versionId}?report=${r.reportId}`}
                data-testid="pending-row"
                className={`${card} flex flex-col gap-gutter-sm p-gutter-lg transition-colors hover:bg-muted focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring`}
              >
                <div className="flex flex-wrap items-center gap-gutter-sm">
                  <span className="font-headline text-headline-sm text-on-card">{r.ownerName}</span>
                  {r.versionNo > 1 && r.previousRejection && <span className="rounded-full bg-status-pending px-gutter-sm py-gutter-xs font-label text-label-sm text-on-status-pending">ฉบับแก้</span>}
                  <span className="ml-auto inline-flex items-center gap-gutter-sm">
                    <span className="rounded-default border border-border bg-muted px-gutter-sm py-gutter-xs font-label text-label-md tabular-nums text-on-card">รอมา {daysSince(r.uploadedAt)} วัน</span>
                    <span className="material-symbols-outlined text-[20px]! text-on-surface-variant" aria-hidden="true">chevron_right</span>
                  </span>
                </div>
                <p className="break-words font-body text-body-md text-on-card">{r.fileName}</p>
                <p className="font-mono text-mono-md tabular-nums text-on-surface-variant">v{r.versionNo} · ส่งเมื่อ {formatThaiDate(r.uploadedAt)}</p>
                {r.versionNo > 1 && r.previousRejection && (
                  <p className="rounded-default border border-border bg-muted p-gutter-md font-body text-body-md text-on-card">
                    <span className="block font-label text-label-sm text-on-muted">ข้อเสนอแนะเดิมของคุณ (ใน v{r.versionNo - 1}):</span>
                    {r.previousRejection}
                  </p>
                )}
              </Link>
            </li>
          ))}
        </ul>
      )}
      <LoadMore list={q} />
    </>
  );
}
