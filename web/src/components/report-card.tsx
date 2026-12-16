"use client";
import { useState, type ReactNode } from "react";
import { formatThaiDate } from "@/lib/thai-date";
import type { ReportRow } from "@/lib/types";
import { PdfViewer } from "@/components/pdf-viewer";
import { StatusBadge } from "@/components/status-badge";
import { VersionHistory } from "@/components/version-history";

const base = "inline-flex h-10 items-center justify-center gap-gutter-xs rounded-default px-gutter-md font-label text-label-lg transition-colors duration-state-change ease-state-change focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:cursor-not-allowed disabled:opacity-50";
/** Button looks from the Stitch mockups: brown primary, tan secondary, outlined, red destructive, plain link. */
export const primaryBtn = `${base} bg-primary text-on-primary hover:opacity-90`;
export const secondaryBtn = `${base} bg-secondary text-on-secondary hover:bg-accent`;
export const btn = `${base} border border-border bg-card text-on-card hover:bg-muted`;
export const dangerBtn = `${base} bg-destructive text-on-destructive hover:opacity-90`;
export const linkBtn = `${base} text-on-card hover:bg-muted`;
export const card = "rounded-lg border border-border bg-card shadow-sm";

/**
 * One report: file, version, status, reviewer feedback, inline PDF and version history.
 * `lead` is the page's main action (shown first, primary); `actions` are the secondary buttons in between.
 */
export function ReportCard({ row, lead, actions }: { row: ReportRow; lead?: ReactNode; actions?: ReactNode }) {
  const v = row.latest;
  const [open, setOpen] = useState<"pdf" | "history" | null>(null);
  const toggle = (k: "pdf" | "history") => setOpen(open === k ? null : k);
  return (
    <li data-testid="report" className={`${card} flex flex-col gap-gutter-md p-gutter-lg`}>
      <div className="flex flex-wrap items-start justify-between gap-gutter-sm">
        <div className="min-w-0">
          <h2 className="break-words font-headline text-headline-sm text-on-card">{v.fileName}</h2>
          <p className="font-mono text-mono-md tabular-nums text-on-surface-variant">
            v{v.versionNo} · อัปโหลด {formatThaiDate(v.uploadedAt)}
            {v.status === "confirmed" && v.reviewedAt && ` · ยืนยันโดย ${v.reviewerName} (${formatThaiDate(v.reviewedAt)})`}
            {v.status !== "confirmed" && row.latestConfirmed && ` · เวอร์ชันที่ยืนยันล่าสุดคือ v${row.latestConfirmed.versionNo}`}
          </p>
        </div>
        <StatusBadge status={v.status} />
      </div>
      {v.status === "rejected" && v.reviewComment && (
        <div className="rounded-default border border-border bg-muted p-gutter-md">
          <p className="font-label text-label-md text-on-muted">ข้อเสนอแนะจาก {v.reviewerName}{v.reviewedAt && ` · ${formatThaiDate(v.reviewedAt)}`}</p>
          <p className="font-body text-body-md text-on-card">{v.reviewComment}</p>
        </div>
      )}
      <div className="flex flex-wrap items-center gap-gutter-sm">
        {lead}
        <button type="button" className={secondaryBtn} aria-expanded={open === "pdf"} onClick={() => toggle("pdf")}>เปิดอ่าน PDF</button>
        {actions}
        <button type="button" className={linkBtn} aria-expanded={open === "history"} onClick={() => toggle("history")}>
          ประวัติเวอร์ชัน
          <span className={`material-symbols-outlined text-[18px]! transition-transform ${open === "history" ? "rotate-180" : ""}`} aria-hidden="true">expand_more</span>
        </button>
      </div>
      {open === "pdf" && <PdfViewer versionId={v.id} title={`ไฟล์ ${v.fileName}`} />}
      {open === "history" && <VersionHistory reportId={row.reportId} />}
    </li>
  );
}
