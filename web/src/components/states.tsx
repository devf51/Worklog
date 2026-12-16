import type { ReactNode } from "react";

/** Placeholder shaped like the content while it loads; no spinner. */
export function Skeleton({ rows = 3 }: { rows?: number }) {
  return (
    <div aria-busy="true" aria-label="กำลังโหลด" className="flex flex-col gap-gutter-sm">
      {Array.from({ length: rows }, (_, i) => (
        <div key={i} className="h-14 rounded-md bg-muted animate-pulse motion-reduce:animate-none" />
      ))}
    </div>
  );
}

/** Says why it is empty and what to do next. */
export function EmptyState({ children, action }: { children: ReactNode; action?: ReactNode }) {
  return (
    <div className="flex flex-col items-center gap-gutter-md rounded-lg border border-border bg-card p-gutter-xl shadow-sm text-center">
      <p className="max-w-prose font-body text-body-md text-on-surface-variant">{children}</p>
      {action}
    </div>
  );
}

/** Plain-language failure with a retry; the caller keeps any entered data. */
export function ErrorState({ message, onRetry }: { message: string; onRetry: () => void }) {
  return (
    <div role="alert" className="flex flex-wrap items-center gap-gutter-md rounded-md border border-status-rejected-border bg-status-rejected p-gutter-md text-on-status-rejected">
      <span className="material-symbols-outlined text-[20px]! shrink-0" aria-hidden="true">error</span>
      <span className="flex-1 font-body text-body-md">{message}</span>
      <button type="button" onClick={onRetry} className="rounded-default border border-status-rejected-border bg-card px-gutter-md py-gutter-sm font-label text-label-lg text-on-card hover:bg-muted focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring">
        ลองใหม่
      </button>
    </div>
  );
}

/** The backend answers 404 for both "does not exist" and "not yours"; the page must not tell the two apart. */
export function NotFoundState({ message = "ไม่พบข้อมูลหรือรายการที่คุณต้องการ" }: { message?: string }) {
  return (
    <div className="flex flex-col items-center gap-gutter-sm rounded-lg border border-border bg-card p-gutter-xl shadow-sm text-center">
      <h2 className="font-title text-title-lg text-on-card">ไม่พบ</h2>
      <p className="font-body text-body-md text-on-surface-variant">{message}</p>
    </div>
  );
}

export const LOAD_ERROR = "ไม่สามารถโหลดข้อมูลได้ เกิดข้อขัดข้องชั่วคราว กรุณาลองใหม่อีกครั้ง";
