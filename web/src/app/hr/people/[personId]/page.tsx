"use client";
import Link from "next/link";
import { useParams } from "next/navigation";
import { useState } from "react";
import { formatThaiDate } from "@/lib/thai-date";
import { isUuid } from "@/lib/uuid";
import { useApi, useList } from "@/lib/use-api";
import { byId, type PersonRow, type ReportRow } from "@/lib/types";
import { EmptyState, ErrorState, LOAD_ERROR, NotFoundState, Skeleton } from "@/components/states";
import { HrOnly } from "@/components/guards";
import { PdfOpenLink, PdfViewer } from "@/components/pdf-viewer";
import { StatusBadge } from "@/components/status-badge";
import { VersionHistory } from "@/components/version-history";
import { btn, card } from "@/components/report-card";
import { waiting } from "../page";

export default function PortfolioPage() {
  return (
    <main className="mx-auto flex w-full max-w-[1200px] flex-1 flex-col gap-gutter-lg px-gutter-md py-gutter-lg sm:px-gutter-lg">
      <Link href="/hr/people" className="inline-flex items-center gap-gutter-xs self-start font-label text-label-md text-on-surface-variant hover:underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring">
        <span className="material-symbols-outlined text-[18px]!" aria-hidden="true">arrow_back</span>
        กลับไปรายชื่อพนักงาน
      </Link>
      <HrOnly><Portfolio /></HrOnly>
    </main>
  );
}

function Portfolio() {
  const { personId } = useParams<{ personId: string }>();
  const people = useList<PersonRow>("/api/hr/people?includeInactive=true", byId, true); // no single-person endpoint: name and numbers come from the list
  const reports = useApi<ReportRow[]>(isUuid(personId) ? `/api/hr/people/${personId}/reports` : null);
  const [picked, setPicked] = useState<string | null>(null);
  const [history, setHistory] = useState<string | null>(null);
  if (!isUuid(personId)) return <NotFoundState />;
  if (people.loading || reports.loading) return <Skeleton rows={3} />;
  const p = people.data?.find((x) => x.id === personId);
  if (reports.notFound || (people.data && !p)) return <NotFoundState />;
  if (people.error || reports.error || !p || !reports.data) return <ErrorState message={LOAD_ERROR} onRetry={() => { people.reload(); reports.reload(); }} />;
  const sel = reports.data.find((r) => r.latest.id === picked) ?? reports.data[0];

  return (
    <>
      <section className={`${card} flex flex-wrap items-start justify-between gap-gutter-md p-gutter-lg`}>
        <div>
          <h1 className="font-headline text-headline-lg text-on-card">
            {p.name}
            {!p.active && <span className="ml-gutter-sm rounded-default border border-border bg-muted px-gutter-sm py-gutter-xs align-middle font-label text-label-sm text-on-muted">ปิดบัญชี</span>}
          </h1>
          <p className="font-body text-body-md text-on-surface-variant">แผนก: {p.departmentName ?? "-"} · หัวหน้า: {p.managerName ?? "-"}</p>
        </div>
        <dl className="flex flex-wrap gap-gutter-sm">
          <div data-testid="chase-pending" className="rounded-default border border-border bg-muted px-gutter-md py-gutter-sm">
            <dt className="font-label text-label-sm text-on-muted">ค้างรอยืนยัน</dt>
            <dd className="font-mono text-mono-md tabular-nums text-on-card">{waiting(p.pendingCount, p.pendingOldestDays)}</dd>
          </div>
          <div data-testid="chase-rejected" className="rounded-default border border-border bg-muted px-gutter-md py-gutter-sm">
            <dt className="font-label text-label-sm text-on-muted">ถูกปฏิเสธ ยังไม่ส่งใหม่</dt>
            <dd className="font-mono text-mono-md tabular-nums text-on-card">{waiting(p.rejectedCount, p.rejectedOldestDays)}</dd>
          </div>
        </dl>
      </section>

      {reports.data.length === 0 || !sel ? (
        <EmptyState>
          <strong className="block font-headline text-headline-sm text-on-card">ยังไม่มีรายการที่หัวหน้ายืนยัน</strong>
          รายงานที่ยังรอตรวจหรือถูกปฏิเสธจะไม่แสดงในพอร์ตนี้
        </EmptyState>
      ) : (
        <div className="grid items-start gap-gutter-lg lg:grid-cols-[minmax(0,2fr)_minmax(0,3fr)]">
          <section aria-label="รายการที่หัวหน้ายืนยันแล้ว" className="flex flex-col gap-gutter-md">
            <div className="flex items-baseline justify-between gap-gutter-sm">
              <h2 className="font-headline text-headline-sm text-on-background">รายการที่หัวหน้ายืนยันแล้ว</h2>
              <span className="font-label text-label-sm text-on-surface-variant">เรียงจากอัปโหลดล่าสุด</span>
            </div>
            <ul className="flex flex-col gap-gutter-md">
              {reports.data.map((r) => {
                const v = r.latest;
                const on = v.id === sel.latest.id;
                return (
                  <li key={r.reportId} data-testid="report" className={`${card} flex flex-col gap-gutter-sm p-gutter-md ${on ? "border-2 border-primary" : ""}`}>
                    <button type="button" aria-pressed={on} onClick={() => setPicked(v.id)} className="break-words text-left font-headline text-headline-sm text-on-card underline hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring">{v.fileName}</button>
                    <div className="flex items-center gap-gutter-sm">
                      <span className="rounded-default bg-muted px-gutter-sm py-gutter-xs font-mono text-mono-sm text-on-card">v{v.versionNo}</span>
                      <StatusBadge status={v.status} />
                    </div>
                    <p className="font-body text-body-md text-on-surface-variant">อัปโหลดเมื่อ: {formatThaiDate(v.uploadedAt)}</p>
                    {v.reviewedAt && <p className="font-body text-body-md text-on-surface-variant">ยืนยันโดย: {v.reviewerName} · {formatThaiDate(v.reviewedAt)}</p>}
                    <div className="flex flex-wrap gap-gutter-sm">
                      <PdfOpenLink versionId={v.id} />
                      <button type="button" className={btn} aria-expanded={history === r.reportId} onClick={() => setHistory(history === r.reportId ? null : r.reportId)}>
                        <span className="material-symbols-outlined text-[18px]!" aria-hidden="true">history</span>ประวัติเวอร์ชัน
                      </button>
                    </div>
                    {history === r.reportId && <VersionHistory reportId={r.reportId} />}
                  </li>
                );
              })}
            </ul>
          </section>

          <section aria-label={`ไฟล์ ${sel.latest.fileName}`} className={`${card} overflow-hidden lg:sticky lg:top-24`}>
            <div className="flex flex-wrap items-center justify-between gap-gutter-sm border-b border-border bg-muted p-gutter-md">
              <h2 className="flex min-w-0 items-center gap-gutter-sm font-headline text-title-md text-on-card">
                <span className="material-symbols-outlined text-[20px]! text-on-surface-variant" aria-hidden="true">picture_as_pdf</span>
                <span className="break-words">{sel.latest.fileName} (v{sel.latest.versionNo})</span>
              </h2>
              <PdfOpenLink versionId={sel.latest.id} primary />
            </div>
            <div className="p-gutter-md">
              <PdfViewer versionId={sel.latest.id} title={`ไฟล์ ${sel.latest.fileName}`} hideLink tall />
              <p className="font-body text-body-sm text-on-surface-variant md:hidden">เปิดไฟล์ในแท็บใหม่เพื่ออ่านบนหน้าจอขนาดเล็ก</p>
            </div>
          </section>
        </div>
      )}
    </>
  );
}
