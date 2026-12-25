"use client";
import { useSearchParams } from "next/navigation";
import { Suspense, useState, type FormEvent } from "react";
import { clientApi } from "@/lib/client-api";
import { GENERIC_ERROR, errorText } from "@/lib/errors";
import { useApi, useList } from "@/lib/use-api";
import { byId, type Department, type Me, type UserRow } from "@/lib/types";
import { LoadMore } from "@/components/load-more";
import { EmptyState, ErrorState, LOAD_ERROR, Skeleton } from "@/components/states";
import { Field, FormError, inputCls } from "@/components/form";
import { HrOnly } from "@/components/guards";
import { Modal } from "@/components/modal";
import { btn, card, primaryBtn, secondaryBtn } from "@/components/report-card";
import { Toast } from "@/components/toast";

const btnLook = "border border-border bg-card text-on-card hover:bg-muted";
const NO_MANAGER = "ยังไม่มีหัวหน้า รายงานที่ส่งจะไม่มีใครยืนยัน";
const json = (method: string, body: unknown): RequestInit => ({ method, headers: { "content-type": "application/json" }, body: JSON.stringify(body) });
const th = "px-gutter-md py-gutter-md text-left font-label text-label-md text-on-card";
const small = "inline-flex h-9 items-center justify-center rounded-default px-gutter-sm font-label text-label-sm transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:cursor-not-allowed disabled:opacity-50";

type Dialog =
  | { kind: "add" }
  | { kind: "edit"; user: UserRow }
  | { kind: "reset" | "deactivate" | "activate"; user: UserRow }
  | { kind: "password"; name: string; password: string }
  | { kind: "reassign"; user: UserRow }
  | null;

export default function UsersPage() {
  return (
    <main className="mx-auto flex w-full max-w-[1200px] flex-1 flex-col gap-gutter-lg px-gutter-md py-gutter-lg sm:px-gutter-lg">
      <HrOnly><Suspense fallback={<Skeleton rows={4} />}><Users /></Suspense></HrOnly>
    </main>
  );
}

function Users() {
  const [dept, setDept] = useState(useSearchParams().get("department") ?? "");
  const [inactive, setInactive] = useState(false);
  const params = new URLSearchParams();
  if (dept) params.set("departmentId", dept);
  if (inactive) params.set("includeInactive", "true");
  const query = params.toString();
  const list = useList<UserRow>(`/api/hr/users${query ? `?${query}` : ""}`, byId);
  const everyone = useList<UserRow>("/api/hr/users", byId, true); // every active person, for the manager choices whatever the filter is
  const depts = useApi<Department[]>("/api/hr/departments");
  const me = useApi<Me>("/api/me");
  const [dialog, setDialog] = useState<Dialog>(null);
  const [orphans, setOrphans] = useState<{ manager: UserRow; count: number } | null>(null);
  const [toast, setToast] = useState<string | null>(null);
  const reload = () => { list.reload(); everyone.reload(); depts.reload(); };
  const managers = everyone.data ?? [];

  return (
    <>
      <div className="flex flex-wrap items-start justify-between gap-gutter-md">
        <div>
          <h1 className="font-headline text-headline-lg text-on-background">จัดการพนักงาน</h1>
          <p className="font-body text-body-md text-on-surface-variant">เพิ่ม แก้ไข รีเซ็ตรหัสผ่าน และเปิดหรือปิดบัญชีพนักงาน (เรียงตามชื่อ)</p>
        </div>
        <button type="button" className={primaryBtn} onClick={() => setDialog({ kind: "add" })}>
          <span className="material-symbols-outlined text-[18px]!" aria-hidden="true">person_add</span>เพิ่มพนักงาน
        </button>
      </div>
      <div className={`${card} flex flex-wrap items-end justify-between gap-gutter-md p-gutter-lg`}>
        <Field label="แผนก">
          <select value={dept} onChange={(e) => setDept(e.target.value)} className={`${inputCls} md:w-72`}>
            <option value="">ทุกแผนก</option>
            {depts.data?.map((d) => <option key={d.id} value={d.id}>{d.name}</option>)}
          </select>
        </Field>
        <label className="flex items-center gap-gutter-sm py-gutter-sm font-body text-body-sm text-on-card">
          <input type="checkbox" checked={inactive} onChange={(e) => setInactive(e.target.checked)} className="h-4 w-4" />
          รวมคนที่ปิดบัญชี
        </label>
      </div>

      {orphans && (
        <div role="alert" className="flex flex-col gap-gutter-sm rounded-md border border-status-warning-border bg-status-warning p-gutter-md text-on-status-warning">
          <p className="font-title text-title-md"><span className="material-symbols-outlined align-middle text-[20px]!" aria-hidden="true">warning</span> ลูกทีม {orphans.count} คนไม่มีคนยืนยันรายงาน</p>
          <p className="font-body text-body-md">เนื่องจากหัวหน้า {orphans.manager.name} ถูกปิดบัญชี กรุณากำหนดหัวหน้าใหม่ให้ลูกทีม</p>
          <button type="button" className={`${btn} self-start`} onClick={() => setDialog({ kind: "reassign", user: orphans.manager })}>ดูรายชื่อลูกทีมและกำหนดหัวหน้าใหม่</button>
        </div>
      )}

      {list.loading && !list.data && <Skeleton rows={4} />}
      {list.error && <ErrorState message={LOAD_ERROR} onRetry={list.reload} />}
      {list.data && list.data.length === 0 && (
        <EmptyState><strong className="block font-title text-title-lg text-on-card">ไม่พบพนักงานตามเงื่อนไข</strong>ลองเลือกแผนกอื่นหรือเปิดแสดงบัญชีที่ปิดอยู่</EmptyState>
      )}
      {list.data && list.data.length > 0 && (
        <div role="table" aria-label="รายชื่อพนักงานทั้งหมด" className={`${card} block overflow-hidden md:table md:w-full md:border-collapse`}>
          <div role="rowgroup" className="hidden md:table-header-group">
            <div role="row" className="bg-muted md:table-row">
              {["ชื่อ (เรียงตามชื่อ)", "อีเมล", "บทบาท", "แผนก", "หัวหน้า", "สถานะ", "จัดการ"].map((h) => <div key={h} role="columnheader" className={`${th} md:table-cell`}>{h}</div>)}
            </div>
          </div>
          <div role="rowgroup" className="block md:table-row-group">
            {list.data.map((u) => (
              <div key={u.id} role="row" className="flex flex-col gap-gutter-xs border-t border-border p-gutter-md md:table-row md:p-0">
                <Cell className="font-headline text-title-md">{u.name}{me.data?.id === u.id && " (คุณ)"}</Cell>
                <Cell label="อีเมล"><span className="font-mono text-mono-sm">{u.email}</span></Cell>
                <Cell label="บทบาท">{u.role === "hr" ? "HR" : "พนักงาน"}</Cell>
                <Cell label="แผนก">{u.departmentName ?? "-"}</Cell>
                <Cell label="หัวหน้า">
                  {u.managerName ?? (u.role === "employee" && u.active ? <span className="inline-flex items-center gap-gutter-xs"><span className="material-symbols-outlined text-[18px]!" aria-hidden="true">warning</span>ยังไม่มีหัวหน้า</span> : "-")}
                </Cell>
                <Cell label="สถานะ"><span className={`rounded-sm px-gutter-sm py-gutter-xs font-label text-label-sm ${u.active ? "bg-status-verified text-on-status-verified" : "bg-status-withdrawn text-on-status-withdrawn"}`}>{u.active ? "ใช้งาน" : "ปิดบัญชี"}</span></Cell>
                <Cell>
                  <div className="flex flex-wrap gap-gutter-xs">
                    <button type="button" aria-label={`แก้ไข ${u.name}`} className={`${small} ${btnLook}`} onClick={() => setDialog({ kind: "edit", user: u })}>แก้ไข</button>
                    {u.active && <button type="button" aria-label={`รีเซ็ตรหัสผ่าน ${u.name}`} className={`${small} ${btnLook}`} onClick={() => setDialog({ kind: "reset", user: u })}>รีเซ็ตรหัสผ่าน</button>}
                    <button
                      type="button"
                      aria-label={`${u.active ? "ปิดบัญชี" : "เปิดบัญชี"} ${u.name}`}
                      disabled={u.id === me.data?.id}
                      title={u.id === me.data?.id ? "ปิดบัญชีตัวเองไม่ได้" : undefined}
                      className={`${small} ${u.active ? "bg-destructive text-on-destructive hover:opacity-90" : btnLook}`}
                      onClick={() => setDialog({ kind: u.active ? "deactivate" : "activate", user: u })}
                    >{u.active ? "ปิดบัญชี" : "เปิดบัญชี"}</button>
                  </div>
                </Cell>
              </div>
            ))}
          </div>
        </div>
      )}

      <LoadMore list={list} />

      {(dialog?.kind === "add" || dialog?.kind === "edit") && (
        <UserForm
          user={dialog.kind === "edit" ? dialog.user : null}
          managers={managers.filter((m) => m.id !== (dialog.kind === "edit" ? dialog.user.id : ""))}
          depts={depts.data ?? []}
          onClose={() => setDialog(null)}
          onSaved={(secret) => { reload(); setDialog(secret ?? null); if (!secret) setToast("บันทึกแล้ว"); }}
        />
      )}
      {(dialog?.kind === "reset" || dialog?.kind === "deactivate" || dialog?.kind === "activate") && (
        <Confirm
          dialog={dialog}
          onClose={() => setDialog(null)}
          onDone={(r) => {
            reload();
            if (dialog.kind === "reset") return setDialog({ kind: "password", name: dialog.user.name, password: r.tempPassword! });
            setDialog(null);
            if (dialog.kind === "deactivate" && (r.subordinateCount ?? 0) > 0) setOrphans({ manager: dialog.user, count: r.subordinateCount! });
          }}
        />
      )}
      {dialog?.kind === "password" && <TempPassword name={dialog.name} password={dialog.password} onClose={() => setDialog(null)} />}
      {dialog?.kind === "reassign" && (
        <Reassign
          manager={dialog.user}
          managers={managers.filter((m) => m.id !== dialog.user.id)}
          onClose={() => setDialog(null)}
          onDone={(left) => { reload(); setDialog(null); setOrphans(left > 0 ? { manager: dialog.user, count: left } : null); }}
        />
      )}
      {toast && <Toast message={toast} onDone={() => setToast(null)} />}
    </>
  );
}

function Cell({ label, className = "", children }: { label?: string; className?: string; children: React.ReactNode }) {
  return (
    <div role="cell" className={`font-body text-body-md text-on-card md:table-cell md:border-t md:border-border md:px-gutter-md md:py-gutter-md ${className}`}>
      {label && <span className="font-label text-label-sm text-on-surface-variant md:hidden">{label}: </span>}
      {children}
    </div>
  );
}

/** Add (user = null) or edit. Edit sends only what changed; a cleared department/manager is sent as null. */
function UserForm({ user, managers, depts, onClose, onSaved }: { user: UserRow | null; managers: UserRow[]; depts: Department[]; onClose: () => void; onSaved: (secret?: { kind: "password"; name: string; password: string }) => void }) {
  const [email, setEmail] = useState(user?.email ?? "");
  const [name, setName] = useState(user?.name ?? "");
  const [role, setRole] = useState<"employee" | "hr">(user?.role ?? "employee");
  const [deptId, setDeptId] = useState(user?.departmentId ?? "");
  const [managerId, setManagerId] = useState(user?.managerId ?? "");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function submit(e: FormEvent) {
    e.preventDefault();
    setError(null);
    if (!email.trim() || !name.trim()) return setError("ข้อมูลไม่ครบหรือไม่ถูกต้อง กรอกอีเมลและชื่อ-นามสกุล");
    const body: Record<string, unknown> = user ? {} : { email, name, role, departmentId: deptId || null, managerId: managerId || null };
    if (user) {
      if (email !== user.email) body.email = email;
      if (name !== user.name) body.name = name;
      if (role !== user.role) body.role = role;
      if (deptId !== (user.departmentId ?? "")) body.departmentId = deptId || null;
      if (managerId !== (user.managerId ?? "")) body.managerId = managerId || null;
      if (Object.keys(body).length === 0) return onClose();
    }
    setBusy(true);
    try {
      const res = await clientApi(user ? `/api/hr/users/${user.id}` : "/api/hr/users", json(user ? "PATCH" : "POST", body));
      if (!res.ok) return setError(await errorText(res));
      const out = user ? null : await res.json();
      onSaved(out ? { kind: "password", name, password: out.tempPassword } : undefined);
    } catch {
      setError(GENERIC_ERROR);
    } finally {
      setBusy(false);
    }
  }

  return (
    <Modal title={user ? "แก้ไขข้อมูลพนักงาน" : "เพิ่มพนักงาน"} onClose={onClose}>
      <form onSubmit={submit} className="flex flex-col gap-gutter-md">
        <Field label="อีเมล *"><input type="email" value={email} onChange={(e) => setEmail(e.target.value)} placeholder="name@company.co.th" className={inputCls} /></Field>
        <Field label="ชื่อ-นามสกุล *"><input value={name} onChange={(e) => setName(e.target.value)} className={inputCls} /></Field>
        <Field label="บทบาท *">
          <select value={role} onChange={(e) => setRole(e.target.value as "employee" | "hr")} className={inputCls}>
            <option value="employee">พนักงาน</option>
            <option value="hr">HR</option>
          </select>
        </Field>
        <Field label={user ? "แผนก (ล้างค่าได้)" : "แผนก"}>
          <select value={deptId} onChange={(e) => setDeptId(e.target.value)} className={inputCls}>
            <option value="">ไม่ระบุแผนก</option>
            {depts.map((d) => <option key={d.id} value={d.id}>{d.name}</option>)}
          </select>
        </Field>
        <Field label={user ? "หัวหน้าสายตรง (ล้างค่าได้)" : "หัวหน้าสายตรง (เลือกจากพนักงานที่ใช้งานอยู่)"}>
          <select value={managerId} onChange={(e) => setManagerId(e.target.value)} className={inputCls}>
            <option value="">ไม่มีหัวหน้า</option>
            {managers.map((m) => <option key={m.id} value={m.id}>{m.name}</option>)}
          </select>
        </Field>
        {user && <p className="flex gap-gutter-sm font-body text-body-sm text-on-surface-variant"><span className="material-symbols-outlined text-[18px]!" aria-hidden="true">info</span>การเปลี่ยนหัวหน้าจะมีผลต่อผู้มีสิทธิ์เห็นและยืนยันรายงานของพนักงานคนนี้ทันที</p>}
        {role === "employee" && !managerId && <p className="flex gap-gutter-sm font-body text-body-sm text-on-card"><span className="material-symbols-outlined text-[18px]!" aria-hidden="true">warning</span>{NO_MANAGER}</p>}
        {error && <FormError>{error}</FormError>}
        <div className="flex justify-end gap-gutter-sm border-t border-border pt-gutter-md">
          <button type="button" className={secondaryBtn} onClick={onClose}>ยกเลิก</button>
          <button type="submit" disabled={busy} className={primaryBtn}>{user ? "บันทึกการแก้ไข" : "สร้างบัญชี"}</button>
        </div>
      </form>
    </Modal>
  );
}

function Confirm({ dialog, onClose, onDone }: { dialog: { kind: "reset" | "deactivate" | "activate"; user: UserRow }; onClose: () => void; onDone: (r: { tempPassword?: string; subordinateCount?: number }) => void }) {
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const { kind, user } = dialog;
  const TEXT = {
    reset: ["ยืนยันการรีเซ็ตรหัสผ่าน", `ระบบจะสร้างรหัสผ่านชั่วคราวใหม่ให้ ${user.name} และให้ออกจากระบบทุกอุปกรณ์ ต้องเปลี่ยนรหัสผ่านเมื่อเข้าสู่ระบบครั้งถัดไป`],
    deactivate: ["ยืนยันการปิดบัญชี", `คุณต้องการปิดบัญชีของ ${user.name} ใช่หรือไม่ ผู้ใช้จะถูกให้ออกจากระบบทันทีและเข้าสู่ระบบไม่ได้`],
    activate: ["ยืนยันการเปิดบัญชี", `คุณต้องการเปิดบัญชีของ ${user.name} กลับมาใช้งานใช่หรือไม่`],
  }[kind];
  const body = kind === "reset" ? { resetPassword: true } : { active: kind === "activate" };

  async function go() {
    setBusy(true);
    setError(null);
    try {
      const res = await clientApi(`/api/hr/users/${user.id}`, json("PATCH", body));
      if (res.ok) return onDone(await res.json());
      setError(await errorText(res));
    } catch {
      setError(GENERIC_ERROR);
    } finally {
      setBusy(false);
    }
  }

  return (
    <Modal title={TEXT[0]} description={TEXT[1]} onClose={onClose}>
      {error && <div className="mb-gutter-md"><FormError>{error}</FormError></div>}
      <div className="flex justify-end gap-gutter-sm border-t border-border pt-gutter-md">
        <button type="button" className={secondaryBtn} onClick={onClose}>ยกเลิก</button>
        <button type="button" disabled={busy} className={primaryBtn} onClick={go}>ยืนยัน</button>
      </div>
    </Modal>
  );
}

/** The one-time secret: not dismissible until the HR person confirms they copied it, and never stored anywhere. */
function TempPassword({ name, password, onClose }: { name: string; password: string; onClose: () => void }) {
  const [ack, setAck] = useState(false);
  const [copied, setCopied] = useState(false);
  async function copy() {
    try { await navigator.clipboard.writeText(password); setCopied(true); } catch { setCopied(false); }
  }
  return (
    <Modal title="รหัสผ่านชั่วคราว (แสดงครั้งเดียว)" description={`ส่งรหัสผ่านชั่วคราวนี้ให้ ${name} เพื่อเข้าสู่ระบบและเปลี่ยนรหัสผ่านใหม่`} dismissible={false} onClose={onClose}>
      <div className="flex flex-col gap-gutter-md">
        <div className="flex items-center justify-between gap-gutter-sm rounded-md border border-border bg-surface-container-low p-gutter-md">
          <code data-testid="temp-password" className="break-all font-mono text-mono-md text-on-card">{password}</code>
          <button type="button" className={btn} onClick={copy}>{copied ? "คัดลอกแล้ว" : "คัดลอก"}</button>
        </div>
        <p className="font-body text-body-sm text-on-card">แสดงครั้งเดียว ปิดแล้วดูอีกไม่ได้ (รีเซ็ตรหัสผ่านใหม่ได้)</p>
        <label className="flex items-center gap-gutter-sm font-label text-label-lg text-on-card">
          <input type="checkbox" checked={ack} onChange={(e) => setAck(e.target.checked)} className="h-4 w-4" />
          รับทราบและคัดลอกรหัสผ่านเก็บไว้แล้ว
        </label>
        <div className="flex justify-end border-t border-border pt-gutter-md">
          <button type="button" disabled={!ack} className={primaryBtn} onClick={onClose}>ปิดหน้าต่าง</button>
        </div>
      </div>
    </Modal>
  );
}

function Reassign({ manager, managers, onClose, onDone }: { manager: UserRow; managers: UserRow[]; onClose: () => void; onDone: (left: number) => void }) {
  const subs = useApi<UserRow[]>(`/api/hr/users/${manager.id}/subordinates`);
  const [choice, setChoice] = useState<Record<string, string>>({});
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const members = (subs.data ?? []).filter((s) => s.active);

  async function save() {
    setBusy(true);
    setError(null);
    let left = members.length;
    try {
      for (const s of members) {
        if (!choice[s.id]) continue;
        const res = await clientApi(`/api/hr/users/${s.id}`, json("PATCH", { managerId: choice[s.id] }));
        if (!res.ok) { setError(`${s.name}: ${await errorText(res)}`); subs.reload(); return; }
        left -= 1;
      }
      onDone(left);
    } catch {
      setError(GENERIC_ERROR);
    } finally {
      setBusy(false);
    }
  }

  return (
    <Modal title={`กำหนดหัวหน้าใหม่ให้ลูกทีม (${members.length} คน)`} description={`เดิมอยู่ใต้ ${manager.name}`} onClose={onClose}>
      <div className="flex flex-col gap-gutter-md">
        {subs.loading && <Skeleton rows={2} />}
        {subs.error && <FormError>{LOAD_ERROR}</FormError>}
        {members.map((s) => (
          <Field key={s.id} label={s.name}>
            <select aria-label={`หัวหน้าใหม่ของ ${s.name}`} value={choice[s.id] ?? ""} onChange={(e) => setChoice({ ...choice, [s.id]: e.target.value })} className={inputCls}>
              <option value="">เลือกหัวหน้าใหม่...</option>
              {managers.filter((m) => m.id !== s.id).map((m) => <option key={m.id} value={m.id}>{m.name}</option>)}
            </select>
          </Field>
        ))}
        {error && <FormError>{error}</FormError>}
        <div className="flex justify-end gap-gutter-sm border-t border-border pt-gutter-md">
          <button type="button" className={secondaryBtn} onClick={onClose}>ยกเลิก</button>
          <button type="button" disabled={busy || subs.loading} className={primaryBtn} onClick={save}>บันทึกหัวหน้าใหม่</button>
        </div>
      </div>
    </Modal>
  );
}
