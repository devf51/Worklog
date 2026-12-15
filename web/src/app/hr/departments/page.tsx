"use client";
import Link from "next/link";
import { useState, type FormEvent } from "react";
import { clientApi } from "@/lib/client-api";
import { errorText } from "@/lib/errors";
import { useApi } from "@/lib/use-api";
import type { Department } from "@/lib/types";
import { EmptyState, ErrorState, LOAD_ERROR, Skeleton } from "@/components/states";
import { Field, FormError, inputCls } from "@/components/form";
import { HrOnly } from "@/components/guards";
import { Modal } from "@/components/modal";
import { btn, primaryBtn } from "@/components/report-card";

type Dialog = { kind: "rename" | "delete"; dept: Department } | null;
const json = (method: string, body: unknown): RequestInit => ({ method, headers: { "content-type": "application/json" }, body: JSON.stringify(body) });

export default function DepartmentsPage() {
  return (
    <main className="mx-auto flex w-full max-w-3xl flex-1 flex-col gap-gutter-lg px-gutter-md py-gutter-lg md:px-page-margin">
      <div>
        <h1 className="font-headline text-headline-lg text-on-background">จัดการแผนก</h1>
        <p className="font-body text-body-md text-on-surface-variant">แผนกเป็นป้ายจัดกลุ่มและตัวกรองเท่านั้น ไม่มีผลต่อสิทธิ์</p>
      </div>
      <HrOnly><Departments /></HrOnly>
    </main>
  );
}

function Departments() {
  const list = useApi<Department[]>("/api/hr/departments");
  const [name, setName] = useState("");
  const [addError, setAddError] = useState<string | null>(null);
  const [dialog, setDialog] = useState<Dialog>(null);
  const [rename, setRename] = useState("");
  const [dialogError, setDialogError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function run(req: Promise<Response>, onError: (m: string) => void, onOk: () => void) {
    setBusy(true);
    try {
      const res = await req;
      if (res.ok) { onOk(); list.reload(); } else onError(await errorText(res));
    } catch {
      onError("เชื่อมต่อระบบไม่ได้ ลองอีกครั้งในอีกสักครู่");
    } finally {
      setBusy(false);
    }
  }

  function add(e: FormEvent) {
    e.preventDefault();
    setAddError(null);
    if (!name.trim()) return setAddError("ข้อมูลไม่ครบหรือไม่ถูกต้อง กรอกชื่อแผนก");
    run(clientApi("/api/hr/departments", json("POST", { name })), setAddError, () => setName(""));
  }
  const open = (kind: "rename" | "delete", dept: Department) => { setDialogError(null); setRename(dept.name); setDialog({ kind, dept }); };

  return (
    <>
      <form onSubmit={add} className="flex flex-col gap-gutter-sm rounded-lg border border-border bg-card p-gutter-md">
        <div className="flex flex-wrap items-end gap-gutter-sm">
          <div className="min-w-56 flex-1"><Field label="ชื่อแผนกใหม่"><input value={name} onChange={(e) => setName(e.target.value)} placeholder="เช่น ทรัพยากรบุคคล" className={inputCls} /></Field></div>
          <button type="submit" disabled={busy} className={primaryBtn}><span className="material-symbols-outlined text-title-md" aria-hidden="true">add</span>เพิ่มแผนก</button>
        </div>
        {addError && <FormError>{addError}</FormError>}
      </form>

      {list.loading && !list.data && <Skeleton rows={3} />}
      {list.error && <ErrorState message={LOAD_ERROR} onRetry={list.reload} />}
      {list.data && list.data.length === 0 && (
        <EmptyState><strong className="block font-title text-title-lg text-on-card">ยังไม่มีแผนก</strong>เพิ่มแผนกแรกด้านบนเพื่อใช้จัดกลุ่มและกรองรายชื่อพนักงาน</EmptyState>
      )}
      {list.data && list.data.length > 0 && (
        <ul aria-label="รายชื่อแผนก" className="flex flex-col gap-gutter-sm">
          {list.data.map((d) => (
            <li key={d.id} data-testid="department" className="flex flex-col gap-gutter-sm rounded-lg border border-border bg-card p-gutter-md">
              <div className="flex flex-wrap items-center justify-between gap-gutter-sm">
                <div>
                  <h2 className="font-title text-title-md text-on-card">{d.name}</h2>
                  <p className="font-body text-body-sm tabular-nums text-on-surface-variant">จำนวนสมาชิก: {d.memberCount} คน</p>
                </div>
                <div className="flex gap-gutter-sm">
                  <button type="button" className={btn} onClick={() => open("rename", d)}>เปลี่ยนชื่อ</button>
                  <button type="button" className={btn} disabled={d.memberCount > 0} onClick={() => open("delete", d)}>ลบ</button>
                </div>
              </div>
              {d.memberCount > 0 && (
                <p className="font-body text-body-sm text-on-surface-variant">
                  ลบไม่ได้ เนื่องจากยังมีสมาชิกอยู่ในแผนก ย้ายพนักงานออกก่อน{" "}
                  <Link href={`/hr/users?department=${d.id}`} className="text-on-card underline hover:no-underline">ดูรายชื่อสมาชิก</Link>
                </p>
              )}
            </li>
          ))}
        </ul>
      )}

      {dialog?.kind === "rename" && (
        <Modal title="เปลี่ยนชื่อแผนก" onClose={() => setDialog(null)}>
          <form className="flex flex-col gap-gutter-md" onSubmit={(e) => { e.preventDefault(); run(clientApi(`/api/hr/departments/${dialog.dept.id}`, json("PATCH", { name: rename })), setDialogError, () => setDialog(null)); }}>
            <Field label="ชื่อแผนกใหม่"><input value={rename} onChange={(e) => setRename(e.target.value)} className={inputCls} /></Field>
            {dialogError && <FormError>{dialogError}</FormError>}
            <div className="flex justify-end gap-gutter-sm border-t border-border pt-gutter-md">
              <button type="button" className={btn} onClick={() => setDialog(null)}>ยกเลิก</button>
              <button type="submit" disabled={busy} className={primaryBtn}>บันทึก</button>
            </div>
          </form>
        </Modal>
      )}
      {dialog?.kind === "delete" && (
        <Modal title="ยืนยันการลบแผนก" description={`คุณต้องการลบแผนก ${dialog.dept.name} ใช่หรือไม่`} onClose={() => setDialog(null)}>
          {dialogError && <div className="mb-gutter-md"><FormError>{dialogError}</FormError></div>}
          <div className="flex justify-end gap-gutter-sm border-t border-border pt-gutter-md">
            <button type="button" className={btn} onClick={() => setDialog(null)}>ยกเลิก</button>
            <button type="button" disabled={busy} className="inline-flex items-center rounded-default bg-destructive px-gutter-md py-gutter-sm font-label text-label-lg text-on-destructive hover:opacity-90 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:opacity-50" onClick={() => run(clientApi(`/api/hr/departments/${dialog.dept.id}`, { method: "DELETE" }), setDialogError, () => setDialog(null))}>ยืนยันการลบ</button>
          </div>
        </Modal>
      )}
    </>
  );
}
