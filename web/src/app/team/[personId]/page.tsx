"use client";
import Link from "next/link";
import { useParams } from "next/navigation";
import { isUuid } from "@/lib/uuid";
import { useApi } from "@/lib/use-api";
import type { ReportRow } from "@/lib/types";
import { EmptyState, ErrorState, LOAD_ERROR, NotFoundState, Skeleton } from "@/components/states";
import { ManagerOnly } from "@/components/guards";
import { ReportCard, btn } from "@/components/report-card";
import type { TeamMember } from "../page";

export default function MemberPortfolioPage() {
  return (
    <main className="mx-auto flex w-full max-w-6xl flex-1 flex-col gap-gutter-lg px-gutter-md py-gutter-lg md:px-page-margin">
      <Link href="/team" className="inline-flex items-center gap-gutter-xs self-start font-label text-label-lg text-on-card hover:underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring">
        <span className="material-symbols-outlined text-title-md" aria-hidden="true">arrow_back</span>
        กลับไปรายชื่อลูกทีม
      </Link>
      <ManagerOnly><Portfolio /></ManagerOnly>
    </main>
  );
}

function Portfolio() {
  const { personId } = useParams<{ personId: string }>();
  const team = useApi<TeamMember[]>("/api/team"); // no single-person endpoint: the name comes from the list
  const reports = useApi<ReportRow[]>(isUuid(personId) ? `/api/team/${personId}/reports` : null);
  if (!isUuid(personId)) return <NotFoundState message="ไม่พบข้อมูลหรือลูกทีมที่คุณต้องการ" />;
  if (team.loading || reports.loading) return <Skeleton rows={3} />;
  if (reports.notFound || (team.data && !team.data.some((m) => m.id === personId))) return <NotFoundState message="ไม่พบข้อมูลหรือลูกทีมที่คุณต้องการ" />;
  if (team.error || reports.error || !reports.data) return <ErrorState message={LOAD_ERROR} onRetry={() => { team.reload(); reports.reload(); }} />;
  const name = team.data?.find((m) => m.id === personId)?.name;
  return (
    <>
      <div>
        <h1 className="font-headline text-headline-lg text-on-background">{name}</h1>
        <p className="font-body text-body-md text-on-surface-variant">พอร์ตหลักฐานงาน (อ่านอย่างเดียว) ทุกสถานะ</p>
      </div>
      {reports.data.length === 0 ? (
        <EmptyState>ยังไม่มีรายงานในพอร์ตของคนนี้</EmptyState>
      ) : (
        <ul aria-label="พอร์ตหลักฐานงาน" className="flex flex-col gap-gutter-md">
          {reports.data.map((r) => (
            <ReportCard
              key={r.reportId}
              row={r}
              actions={r.latest.status === "pending" ? <Link href={`/reviews/${r.latest.id}?report=${r.reportId}`} className={btn}>ไปตรวจ</Link> : null}
            />
          ))}
        </ul>
      )}
    </>
  );
}
