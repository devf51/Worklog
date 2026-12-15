"use client";
import { useState, type ReactNode } from "react";
import { formatThaiDate } from "@/lib/thai-date";
import type { ReportRow } from "@/lib/types";
import { PdfViewer } from "@/components/pdf-viewer";
import { StatusBadge } from "@/components/status-badge";
import { VersionHistory } from "@/components/version-history";

export const btn = "inline-flex items-center gap-gutter-xs rounded-default border border-border bg-card px-gutter-md py-gutter-sm font-label text-label-lg text-on-card hover:bg-muted focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring";
export const primaryBtn = "inline-flex items-center gap-gutter-xs rounded-default bg-primary px-gutter-md py-gutter-sm font-label text-label-lg text-on-primary hover:opacity-90 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:cursor-not-allowed disabled:opacity-50";

/** One report: file, version, status, reviewer feedback, inline PDF and version history. `actions` adds page-specific buttons (owner: new version / withdraw; manager: go review). */
export function ReportCard({ row, actions }: { row: ReportRow; actions?: ReactNode }) {
  const v = row.latest;
  const [open, setOpen] = useState<"pdf" | "history" | null>(null);
  const toggle = (k: "pdf" | "history") => setOpen(open === k ? null : k);
  return (
    <li data-testid="report" className="flex flex-col gap-gutter-md rounded-lg border border-border bg-card p-gutter-md">
      <div className="flex flex-wrap items-start justify-between gap-gutter-sm">
        <div className="min-w-0">
          <h2 className="break-words font-title text-title-md text-on-card">{v.fileName}</h2>
          <p className="font-body text-body-sm tabular-nums text-on-surface-variant">
            v{v.versionNo} · อัปโหลด {formatThaiDate(v.uploadedAt)}
            {v.status === "confirmed" && v.reviewedAt && ` · ยืนยันโดย ${v.reviewerName} (${formatThaiDate(v.reviewedAt)})`}
            {v.status !== "confirmed" && row.latestConfirmed && ` · เวอร์ชันที่ยืนยันล่าสุดคือ v${row.latestConfirmed.versionNo}`}
          </p>
        </div>
        <StatusBadge status={v.status} />
      </div>
      {v.status === "rejected" && v.reviewComment && (
        <div className="rounded-md border border-border bg-surface-container-low p-gutter-md">
          <p className="font-label text-label-md text-on-surface-variant">ข้อเสนอแนะจาก {v.reviewerName}{v.reviewedAt && ` · ${formatThaiDate(v.reviewedAt)}`}</p>
          <p className="font-body text-body-md text-on-card">{v.reviewComment}</p>
        </div>
      )}
      <div className="flex flex-wrap gap-gutter-sm">
        <button type="button" className={btn} aria-expanded={open === "pdf"} onClick={() => toggle("pdf")}>เปิดอ่าน PDF</button>
        {actions}
        <button type="button" className={btn} aria-expanded={open === "history"} onClick={() => toggle("history")}>ประวัติเวอร์ชัน</button>
      </div>
      {open === "pdf" && <PdfViewer versionId={v.id} title={`ไฟล์ ${v.fileName}`} />}
      {open === "history" && <VersionHistory reportId={row.reportId} />}
    </li>
  );
}
