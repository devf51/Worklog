"use client";
import Link from "next/link";
import { useEffect, useRef, useState } from "react";
import { daysSince, formatThaiDate } from "@/lib/thai-date";
import { useApi } from "@/lib/use-api";
import { EmptyState, ErrorState, LOAD_ERROR, Skeleton } from "@/components/states";
import { ManagerOnly } from "@/components/guards";
import { Toast } from "@/components/toast";

export type PendingRow = { versionId: string; reportId: string; ownerId: string; ownerName: string; versionNo: number; fileName: string; uploadedAt: string; previousRejection: string | null };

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
  return (
    <main className="mx-auto flex w-full max-w-6xl flex-1 flex-col gap-gutter-lg px-gutter-md py-gutter-lg md:px-page-margin">
      <div>
        <h1 className="font-headline text-headline-lg text-on-background">รอตรวจ</h1>
        <p className="max-w-prose font-body text-body-md text-on-surface-variant">รายการหลักฐานของลูกทีมที่รอการยืนยัน เรียงตามลำดับที่ส่งเข้ามาก่อน (เก่าสุดก่อน) กดที่รายการเพื่อเปิดตรวจ</p>
      </div>
      <ManagerOnly><Queue /></ManagerOnly>
    </main>
  );
}

function Queue() {
  const q = useApi<PendingRow[]>("/api/reviews/pending");
  const [toast, setToast] = useState<string | null>(null);
  const taken = useRef(false); // dev runs effects twice; the flash can only be read once
  useEffect(() => {
    if (taken.current) return;
    taken.current = true;
    setToast(takeFlash());
  }, []);

  return (
    <>
      {q.loading && <Skeleton rows={3} />}
      {q.error && <ErrorState message={LOAD_ERROR} onRetry={q.reload} />}
      {q.data && q.data.length === 0 && (
        <EmptyState>
          <strong className="block font-title text-title-lg text-on-card">ไม่มีรายการค้าง</strong>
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
                className="flex flex-col gap-gutter-sm rounded-lg border border-border bg-card p-gutter-md hover:bg-muted focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
              >
                <div className="flex flex-wrap items-center gap-gutter-sm">
                  <span className="font-title text-title-md text-on-card">{r.ownerName}</span>
                  {r.versionNo > 1 && r.previousRejection && <span className="rounded-full border border-border bg-secondary px-gutter-sm py-gutter-xs font-label text-label-sm text-on-secondary">ฉบับแก้</span>}
                  <span className="ml-auto font-label text-label-md tabular-nums text-on-surface-variant">รอมา {daysSince(r.uploadedAt)} วัน</span>
                </div>
                <p className="break-words font-body text-body-md text-on-card">{r.fileName}</p>
                <p className="font-body text-body-sm tabular-nums text-on-surface-variant">v{r.versionNo} · ส่งเมื่อ {formatThaiDate(r.uploadedAt)}</p>
                {r.versionNo > 1 && r.previousRejection && (
                  <p className="rounded-md border border-border bg-surface-container-low p-gutter-sm font-body text-body-sm text-on-card">
                    <span className="block font-label text-label-md text-on-surface-variant">ข้อเสนอแนะเดิมของคุณ (ใน v{r.versionNo - 1}):</span>
                    {r.previousRejection}
                  </p>
                )}
              </Link>
            </li>
          ))}
        </ul>
      )}
      {toast && <Toast message={toast} onDone={() => setToast(null)} />}
    </>
  );
}
