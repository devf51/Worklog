"use client";
import { useApi } from "@/lib/use-api";
import { formatThaiDate } from "@/lib/thai-date";
import type { Version } from "@/lib/types";
import { StatusBadge } from "@/components/status-badge";

/**
 * Every version of a report the viewer may read, newest first (the backend already hides what a role may not see:
 * HR gets confirmed versions only). `onSelect` lets a page show one inline; the file link always opens a new tab.
 */
export function VersionHistory({ reportId, selectedId, onSelect }: { reportId: string; selectedId?: string; onSelect?: (v: Version) => void }) {
  const { data, loading, error, reload } = useApi<Version[]>(`/api/reports/${reportId}/versions`);

  if (error) return <p role="alert" className="font-body text-body-md text-on-card">โหลดประวัติเวอร์ชันไม่ได้ <button type="button" onClick={reload} className="underline">ลองใหม่</button></p>;
  if (loading || !data) return <p aria-busy="true" className="font-body text-body-md text-on-surface-variant">กำลังโหลด…</p>;
  const versions = [...data].sort((a, b) => b.versionNo - a.versionNo);
  return (
    <ol aria-label="ประวัติเวอร์ชันทั้งหมด (ใหม่ไปเก่า)" className="flex flex-col divide-y divide-border">
      {versions.map((v) => (
        <li key={v.id} className="flex flex-col gap-gutter-xs py-gutter-sm">
          <div className="flex flex-wrap items-center gap-gutter-sm">
            <span className="font-mono text-mono-md tabular-nums text-on-card">v{v.versionNo}</span>
            <StatusBadge status={v.status} />
            <span className="font-body text-body-sm tabular-nums text-on-surface-variant">อัปโหลด {formatThaiDate(v.uploadedAt)}</span>
            {v.reviewedAt && (
              <span className="font-body text-body-sm tabular-nums text-on-surface-variant">
                {v.status === "confirmed" ? "ยืนยัน" : "ตรวจ"} {formatThaiDate(v.reviewedAt)}{v.reviewerName ? ` · ผู้ตรวจ: ${v.reviewerName}` : ""}
              </span>
            )}
          </div>
          {v.reviewComment && <p className="font-body text-body-sm text-on-surface-variant">ข้อเสนอแนะ: {v.reviewComment}</p>}
          <div className="flex flex-wrap gap-gutter-md">
            <a href={`/api/versions/${v.id}/file?inline=1`} target="_blank" rel="noopener noreferrer" className="font-label text-label-md text-on-card underline hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring">
              เปิดอ่านไฟล์ v{v.versionNo}
            </a>
            {onSelect && (
              <button type="button" aria-pressed={v.id === selectedId} onClick={() => onSelect(v)} className="rounded-default border border-border px-gutter-sm py-gutter-xs font-label text-label-md text-on-card hover:bg-muted aria-pressed:bg-secondary focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring">
                ดู v{v.versionNo} ในหน้านี้
              </button>
            )}
          </div>
        </li>
      ))}
    </ol>
  );
}
