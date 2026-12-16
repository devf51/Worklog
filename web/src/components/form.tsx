import type { ReactNode } from "react";

export const inputCls = "w-full rounded-default border border-border bg-background px-gutter-md py-gutter-sm font-body text-body-md text-on-background placeholder:text-on-surface-variant focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring";

/** Label wrapping its control, so the control's accessible name is the label text. */
export function Field({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) {
  return (
    <label className="flex flex-col gap-gutter-xs">
      <span className="font-label text-label-md text-on-card">{label}</span>
      {children}
      {hint && <span className="font-body text-body-sm text-on-surface-variant">{hint}</span>}
    </label>
  );
}

export function FormError({ children }: { children: ReactNode }) {
  return <p role="alert" className="flex items-center gap-gutter-sm rounded-md border border-status-rejected-border bg-status-rejected p-gutter-sm font-body text-body-md text-on-status-rejected"><span className="material-symbols-outlined text-[18px]!" aria-hidden="true">error</span>{children}</p>;
}
