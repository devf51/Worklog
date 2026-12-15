"use client";
import Link from "next/link";
import { useApi } from "@/lib/use-api";
import { EmptyState, ErrorState, LOAD_ERROR, Skeleton } from "@/components/states";
import { ManagerOnly } from "@/components/guards";

export type TeamMember = { id: string; name: string; pendingCount: number };

export default function TeamPage() {
  return (
    <main className="mx-auto flex w-full max-w-6xl flex-1 flex-col gap-gutter-lg px-gutter-md py-gutter-lg md:px-page-margin">
      <div>
        <h1 className="font-headline text-headline-lg text-on-background">ลูกทีมของฉัน</h1>
        <p className="max-w-prose font-body text-body-md text-on-surface-variant">รายชื่อลูกทีมสายตรงเรียงตามชื่อ (แสดงเฉพาะจำนวนรายการค้างรอตรวจ) เลือกชื่อเพื่อดูพอร์ตหลักฐานแบบอ่านอย่างเดียว</p>
      </div>
      <ManagerOnly><Members /></ManagerOnly>
    </main>
  );
}

function Members() {
  const t = useApi<TeamMember[]>("/api/team");
  if (t.loading) return <Skeleton rows={3} />;
  if (t.error) return <ErrorState message={LOAD_ERROR} onRetry={t.reload} />;
  if (!t.data || t.data.length === 0) {
    return (
      <EmptyState>
        <strong className="block font-title text-title-lg text-on-card">ยังไม่มีลูกทีม</strong>
        หากมีการกำหนดสายบังคับบัญชาในระบบ รายชื่อลูกทีมจะปรากฏที่นี่
      </EmptyState>
    );
  }
  return (
    <ul aria-label="รายชื่อลูกทีม (เรียงตามชื่อ)" className="flex flex-col gap-gutter-sm">
      {t.data.map((m) => (
        <li key={m.id}>
          <Link href={`/team/${m.id}`} className="flex items-center justify-between gap-gutter-md rounded-lg border border-border bg-card p-gutter-md hover:bg-muted focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring">
            <span className="font-title text-title-md text-on-card">{m.name}</span>
            <span className="font-label text-label-md tabular-nums text-on-surface-variant">รอตรวจ {m.pendingCount}</span>
          </Link>
        </li>
      ))}
    </ul>
  );
}
