"use client";
import Link from "next/link";
import { useEffect, useState } from "react";
import { useApi, useList } from "@/lib/use-api";
import { byId, type Department, type PersonRow } from "@/lib/types";
import { LoadMore } from "@/components/load-more";
import { EmptyState, ErrorState, LOAD_ERROR, Skeleton } from "@/components/states";
import { Field, inputCls } from "@/components/form";
import { card } from "@/components/report-card";
import { HrOnly } from "@/components/guards";

export const waiting = (count: number, days: number | null) => (count > 0 ? `${count} รายการ${days !== null ? ` (นานสุด ${days} วัน)` : ""}` : "-");

const NOTE = "ไว้ตามหัวหน้า ไม่ใช่ตัวชี้วัดผลงาน";
const th = "px-gutter-md py-gutter-md text-left align-bottom font-label text-label-md text-on-card";

export default function HrPeoplePage() {
  return (
    <main className="mx-auto flex w-full max-w-[1200px] flex-1 flex-col gap-gutter-lg px-gutter-md py-gutter-lg sm:px-gutter-lg">
      <div>
        <h1 className="font-headline text-headline-lg text-on-background">พนักงาน</h1>
        <p className="font-body text-body-md text-on-surface-variant">รายชื่อพนักงานเรียงตามชื่อ กดที่ชื่อเพื่อเปิดอ่านพอร์ตหลักฐานที่หัวหน้ายืนยันแล้ว</p>
      </div>
      <HrOnly><People /></HrOnly>
    </main>
  );
}

function People() {
  const [name, setName] = useState("");
  const [q, setQ] = useState("");
  const [dept, setDept] = useState("");
  const [inactive, setInactive] = useState(false);
  useEffect(() => { const t = setTimeout(() => setQ(name.trim()), 250); return () => clearTimeout(t); }, [name]);

  const params = new URLSearchParams();
  if (dept) params.set("department", dept);
  if (inactive) params.set("includeInactive", "true");
  if (q) params.set("q", q);
  const people = useList<PersonRow>(`/api/hr/people?${params}`, byId);
  const depts = useApi<Department[]>("/api/hr/departments");

  return (
    <>
      <div className={`${card} grid items-end gap-gutter-md p-gutter-lg md:grid-cols-[1fr_1fr_auto]`}>
        <Field label="ค้นหาชื่อพนักงาน">
          <span className="relative block">
            <span className="material-symbols-outlined pointer-events-none absolute left-gutter-sm top-1/2 -translate-y-1/2 text-[18px]! text-on-surface-variant" aria-hidden="true">search</span>
            <input type="search" value={name} onChange={(e) => setName(e.target.value)} placeholder="พิมพ์ชื่อพนักงาน..." className={`${inputCls} pl-10`} />
          </span>
        </Field>
        <Field label="แผนก">
          <select value={dept} onChange={(e) => setDept(e.target.value)} className={inputCls}>
            <option value="">ทุกแผนก</option>
            {depts.data?.map((d) => <option key={d.id} value={d.id}>{d.name}</option>)}
          </select>
        </Field>
        <label className="flex items-center gap-gutter-sm py-gutter-sm font-body text-body-sm text-on-card">
          <input type="checkbox" checked={inactive} onChange={(e) => setInactive(e.target.checked)} className="h-4 w-4" />
          รวมคนที่ปิดบัญชี
        </label>
      </div>

      {people.loading && !people.data && <Skeleton rows={4} />}
      {people.error && <ErrorState message={LOAD_ERROR} onRetry={people.reload} />}
      {people.data && people.data.length === 0 && (
        <EmptyState>
          <strong className="block font-title text-title-lg text-on-card">ไม่พบพนักงานตามเงื่อนไข</strong>
          ลองล้างคำค้นหาหรือเปลี่ยนตัวกรองแผนก
        </EmptyState>
      )}
      {people.data && people.data.length > 0 && (
        <div role="table" aria-label="รายชื่อพนักงาน" className={`${card} block overflow-hidden md:table md:w-full md:border-collapse`}>
          <div role="rowgroup" className="hidden md:table-header-group">
            <div role="row" className="bg-muted md:table-row">
              <div role="columnheader" className={`${th} md:table-cell`}>ชื่อ (เรียงตามชื่อ)</div>
              <div role="columnheader" className={`${th} md:table-cell`}>แผนก</div>
              <div role="columnheader" className={`${th} md:table-cell`}>หัวหน้า</div>
              <div role="columnheader" className={`${th} md:table-cell`}>ค้างรอยืนยัน<span className="block font-body text-body-sm font-normal text-on-muted">{NOTE}</span></div>
              <div role="columnheader" className={`${th} md:table-cell`}>ถูกปฏิเสธ ยังไม่ส่งใหม่<span className="block font-body text-body-sm font-normal text-on-muted">{NOTE}</span></div>
            </div>
          </div>
          <div role="rowgroup" className="block md:table-row-group">
            {people.data.map((p) => (
              <div key={p.id} role="row" className="flex flex-col gap-gutter-xs border-t border-border p-gutter-md md:table-row md:p-0">
                <Cell className="font-headline text-title-md">
                  <Link href={`/hr/people/${p.id}`} className="underline hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring">{p.name}</Link>
                  {!p.active && <span className="ml-gutter-sm rounded-full border border-border bg-muted px-gutter-sm py-gutter-xs font-label text-label-sm text-on-muted">ปิดบัญชี</span>}
                </Cell>
                <Cell label="แผนก">{p.departmentName ?? "-"}</Cell>
                <Cell label="หัวหน้า">{p.managerName ?? "-"}</Cell>
                <Cell label="ค้างรอยืนยัน" mono>{waiting(p.pendingCount, p.pendingOldestDays)}</Cell>
                <Cell label="ถูกปฏิเสธ ยังไม่ส่งใหม่" mono>{waiting(p.rejectedCount, p.rejectedOldestDays)}</Cell>
              </div>
            ))}
          </div>
          <p className="border-t border-border p-gutter-md font-body text-body-sm text-on-surface-variant md:table-caption md:caption-bottom">หมายเหตุ: ตัวเลขค้างรอยืนยัน/ถูกปฏิเสธมีไว้เพื่อติดตามหัวหน้า ไม่ใช่ตัวชี้วัดผลงาน</p>
        </div>
      )}
      <LoadMore list={people} />
    </>
  );
}

function Cell({ label, className = "", mono = false, children }: { label?: string; className?: string; mono?: boolean; children: React.ReactNode }) {
  return (
    <div role="cell" className={`font-body text-body-md tabular-nums text-on-card md:table-cell md:border-t md:border-border md:px-gutter-md md:py-gutter-md ${className}`}>
      {label && <span className="font-label text-label-sm text-on-surface-variant md:hidden">{label}: </span>}
      {mono ? <span className="font-mono text-mono-md">{children}</span> : children}
    </div>
  );
}
