"use client";
import Link from "next/link";
import { useParams } from "next/navigation";
import { isUuid } from "@/lib/uuid";
import { useApi } from "@/lib/use-api";
import type { PersonRow, ReportRow } from "@/lib/types";
import { EmptyState, ErrorState, LOAD_ERROR, NotFoundState, Skeleton } from "@/components/states";
import { HrOnly } from "@/components/guards";
import { ReportCard } from "@/components/report-card";
import { waiting } from "../page";

export default function PortfolioPage() {
  return (
    <main className="mx-auto flex w-full max-w-6xl flex-1 flex-col gap-gutter-lg px-gutter-md py-gutter-lg md:px-page-margin">
      <Link href="/hr/people" className="inline-flex items-center gap-gutter-xs self-start font-label text-label-lg text-on-card hover:underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring">
        <span className="material-symbols-outlined text-title-md" aria-hidden="true">arrow_back</span>
        กลับไปรายชื่อพนักงาน
      </Link>
      <HrOnly><Portfolio /></HrOnly>
    </main>
  );
}

function Portfolio() {
  const { personId } = useParams<{ personId: string }>();
  const people = useApi<PersonRow[]>("/api/hr/people?includeInactive=true"); // no single-person endpoint: name and numbers come from the list
  const reports = useApi<ReportRow[]>(isUuid(personId) ? `/api/hr/people/${personId}/reports` : null);
  if (!isUuid(personId)) return <NotFoundState />;
  if (people.loading || reports.loading) return <Skeleton rows={3} />;
  const p = people.data?.find((x) => x.id === personId);
  if (reports.notFound || (people.data && !p)) return <NotFoundState />;
  if (people.error || reports.error || !p || !reports.data) return <ErrorState message={LOAD_ERROR} onRetry={() => { people.reload(); reports.reload(); }} />;
  return (
    <>
      <div className="flex flex-col gap-gutter-xs">
        <h1 className="font-headline text-headline-lg text-on-background">
          {p.name}
          {!p.active && <span className="ml-gutter-sm rounded-full border border-border bg-muted px-gutter-sm py-gutter-xs align-middle font-label text-label-sm text-on-muted">ปิดบัญชี</span>}
        </h1>
        <p className="font-body text-body-md text-on-surface-variant">แผนก: {p.departmentName ?? "-"} · หัวหน้า: {p.managerName ?? "-"}</p>
        <p className="font-body text-body-md tabular-nums text-on-card">
          {`ค้างรอยืนยัน ${waiting(p.pendingCount, p.pendingOldestDays)} · ถูกปฏิเสธยังไม่ส่งใหม่ ${waiting(p.rejectedCount, p.rejectedOldestDays)}`}
        </p>
      </div>
      <h2 className="font-title text-title-lg text-on-background">รายการที่หัวหน้ายืนยันแล้ว <span className="font-body text-body-sm text-on-surface-variant">เรียงจากอัปโหลดล่าสุด</span></h2>
      {reports.data.length === 0 ? (
        <EmptyState>
          <strong className="block font-title text-title-lg text-on-card">ยังไม่มีรายการที่หัวหน้ายืนยัน</strong>
          รายงานที่ยังรอตรวจหรือถูกปฏิเสธจะไม่แสดงในพอร์ตนี้
        </EmptyState>
      ) : (
        <ul aria-label="รายการที่หัวหน้ายืนยันแล้ว" className="flex flex-col gap-gutter-md">
          {reports.data.map((r) => <ReportCard key={r.reportId} row={r} />)}
        </ul>
      )}
    </>
  );
}
