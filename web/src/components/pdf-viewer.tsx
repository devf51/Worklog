/** The new-tab/download link; on phones (no inline frame) it is the only way to read the file. */
export function PdfOpenLink({ versionId, primary = false }: { versionId: string; primary?: boolean }) {
  return (
    <a
      href={`/api/versions/${versionId}/file?inline=1`}
      target="_blank"
      rel="noopener noreferrer"
      className={`inline-flex h-10 items-center gap-gutter-xs rounded-default px-gutter-md font-label text-label-lg transition-colors duration-state-change ease-state-change focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring ${primary ? "bg-primary text-on-primary hover:opacity-90" : "bg-secondary text-on-secondary hover:bg-accent"}`}
    >
      <span className="material-symbols-outlined text-[18px]!" aria-hidden="true">open_in_new</span>
      เปิดในแท็บใหม่ / ดาวน์โหลด
    </a>
  );
}

/** Inline PDF on wide screens, with the open link under it unless `hideLink` (the caller puts it in its own header). */
export function PdfViewer({ versionId, title = "ตัวอย่างไฟล์ PDF", hideLink = false, tall = false }: { versionId: string; title?: string; hideLink?: boolean; tall?: boolean }) {
  return (
    <div className="flex flex-col gap-gutter-sm">
      <iframe title={title} src={`/api/versions/${versionId}/file?inline=1`} className={`hidden w-full rounded-default border border-border bg-muted md:block ${tall ? "h-[75vh]" : "h-[70vh]"}`} />
      {!hideLink && <div><PdfOpenLink versionId={versionId} /></div>}
    </div>
  );
}
