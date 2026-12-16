export type Status = "pending" | "confirmed" | "rejected" | "withdrawn";

const LOOK: Record<Status, { label: string; icon: string; cls: string }> = {
  pending: { label: "รอหัวหน้ายืนยัน", icon: "schedule", cls: "bg-status-pending text-on-status-pending border-status-pending-border" },
  confirmed: { label: "ยืนยันแล้ว", icon: "verified", cls: "bg-status-verified text-on-status-verified border-status-verified-border" },
  rejected: { label: "ถูกปฏิเสธ", icon: "cancel", cls: "bg-status-rejected text-on-status-rejected border-status-rejected-border" },
  withdrawn: { label: "ถอนแล้ว", icon: "undo", cls: "bg-status-withdrawn text-on-status-withdrawn border-status-withdrawn-border" },
};

/** Text + icon + colour, so status never rests on colour alone. `label` overrides the text, e.g. "ยืนยันแล้ว". */
export function StatusBadge({ status, label }: { status: Status; label?: string }) {
  const s = LOOK[status];
  return (
    <span className={`inline-flex items-center gap-gutter-xs rounded-full border px-gutter-sm py-gutter-xs font-label text-label-sm whitespace-nowrap ${s.cls}`}>
      <span className="material-symbols-outlined text-[14px]!" aria-hidden="true">{s.icon}</span>
      {label ?? s.label}
    </span>
  );
}
