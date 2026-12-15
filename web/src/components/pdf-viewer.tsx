/** Inline PDF on wide screens; the new-tab/download link is always there and is the only way on phones. */
export function PdfViewer({ versionId, title = "ตัวอย่างไฟล์ PDF" }: { versionId: string; title?: string }) {
  const src = `/api/versions/${versionId}/file`;
  return (
    <div className="flex flex-col gap-gutter-sm">
      <iframe title={title} src={`${src}?inline=1`} className="hidden h-[70vh] w-full rounded-md border border-border bg-card md:block" />
      <a href={`${src}?inline=1`} target="_blank" rel="noopener noreferrer" className="inline-flex items-center gap-gutter-xs self-start rounded-default border border-border bg-card px-gutter-md py-gutter-sm font-label text-label-lg text-on-card hover:bg-muted focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring">
        <span className="material-symbols-outlined text-title-md" aria-hidden="true">open_in_new</span>
        เปิดในแท็บใหม่ / ดาวน์โหลด
      </a>
    </div>
  );
}
