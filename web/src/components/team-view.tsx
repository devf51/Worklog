"use client";
import Link from "next/link";
import { isUuid } from "@/lib/uuid";
import { useApi, type ApiState } from "@/lib/use-api";
import type { ReportRow } from "@/lib/types";
import { EmptyState, ErrorState, LOAD_ERROR, NotFoundState, Skeleton } from "@/components/states";
import { ReportCard, card, primaryBtn } from "@/components/report-card";

export type TeamMember = { id: string; name: string; pendingCount: number };

const reportsPath = (personId: string) => `/api/team/${personId}/reports`;

/** Team list on the left, the selected member's read-only portfolio on the right (first member when none is chosen). */
export function TeamView({ personId }: { personId?: string }) {
  const team = useApi<TeamMember[]>("/api/team");
  // With a personId in the URL the portfolio does not need the team list first, so both requests go out together.
  const prefetched = useApi<ReportRow[]>(personId && isUuid(personId) ? reportsPath(personId) : null);
  if (team.loading) return <Skeleton rows={3} />;
  if (team.error || !team.data) return <ErrorState message={LOAD_ERROR} onRetry={team.reload} />;
  if (team.data.length === 0) {
    return (
      <EmptyState>
        <strong className="block font-headline text-headline-sm text-on-card">ยังไม่มีลูกทีม</strong>
        หากมีการกำหนดสายบังคับบัญชาในระบบ รายชื่อลูกทีมจะปรากฏที่นี่
      </EmptyState>
    );
  }
  const selected = personId ?? team.data[0].id;
  return (
    <div className="grid items-start gap-gutter-lg lg:grid-cols-[23rem_minmax(0,1fr)]">
      <section aria-label="รายชื่อลูกทีม (เรียงตามชื่อ)" className={`${card} flex flex-col gap-gutter-sm p-gutter-lg`}>
        <h2 className="font-headline text-headline-sm text-on-card">รายชื่อลูกทีม (เรียงตามชื่อ)</h2>
        <ul className="flex flex-col gap-gutter-xs">
          {team.data.map((m) => (
            <li key={m.id}>
              <Link
                href={`/team/${m.id}`}
                aria-current={m.id === selected ? "true" : undefined}
                className="flex items-center justify-between gap-gutter-md rounded-default px-gutter-md py-gutter-md font-label text-label-lg text-on-card transition-colors hover:bg-muted aria-[current=true]:bg-accent aria-[current=true]:text-on-accent focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
              >
                <span className="font-headline text-title-md">{m.name}</span>
                <span className={`font-mono text-mono-sm tabular-nums ${m.pendingCount > 0 ? "rounded-full bg-primary px-gutter-sm py-gutter-xs text-on-primary" : "text-on-surface-variant"}`}>รอตรวจ {m.pendingCount}</span>
              </Link>
            </li>
          ))}
        </ul>
      </section>
      <Portfolio person={team.data.find((m) => m.id === selected)} personId={selected} prefetched={personId === selected ? prefetched : null} />
    </div>
  );
}

function Portfolio({ person, personId, prefetched }: { person?: TeamMember; personId: string; prefetched: ApiState<ReportRow[]> | null }) {
  const valid = isUuid(personId);
  const own = useApi<ReportRow[]>(!prefetched && valid && person ? reportsPath(personId) : null);
  const reports = prefetched ?? own;
  if (!valid || !person || reports.notFound) return <NotFoundState message="ไม่พบข้อมูลหรือลูกทีมที่คุณต้องการ" />;
  if (reports.loading) return <Skeleton rows={2} />;
  if (reports.error || !reports.data) return <ErrorState message={LOAD_ERROR} onRetry={reports.reload} />;
  return (
    <section aria-label={`พอร์ตของ ${person.name}`} className="flex flex-col gap-gutter-md">
      <div className={`${card} p-gutter-lg`}>
        <h2 className="font-headline text-headline-md text-on-card">{person.name}</h2>
        <p className="font-body text-body-sm text-on-surface-variant">พอร์ตหลักฐานงาน (อ่านอย่างเดียว)</p>
      </div>
      {reports.data.length === 0 ? (
        <EmptyState>ยังไม่มีรายงานในพอร์ตของคนนี้</EmptyState>
      ) : (
        <ul aria-label="พอร์ตหลักฐานงาน" className="flex flex-col gap-gutter-md">
          {reports.data.map((r) => (
            <ReportCard
              key={r.reportId}
              row={r}
              lead={r.latest.status === "pending" ? <Link href={`/reviews/${r.latest.id}?report=${r.reportId}`} className={primaryBtn}>ไปตรวจ</Link> : null}
            />
          ))}
        </ul>
      )}
    </section>
  );
}
