"use client";
import { useEffect, useId, useRef, type ReactNode } from "react";

/**
 * The one dialog for every page: native <dialog> opened modally (focus trap, Esc and backdrop come from the browser),
 * plus a label id per instance (modals can stack) and focus handed back to the opener even when the parent unmounts us.
 */
export function Modal({ title, description, onClose, dismissible = true, children }: { title: string; description?: string; onClose: () => void; dismissible?: boolean; children: ReactNode }) {
  const ref = useRef<HTMLDialogElement>(null);
  const titleId = useId();
  const descId = useId();
  // Taken during render: effects run twice in dev and showModal() moves focus before the second run.
  const opener = useRef<HTMLElement | null>(typeof document === "undefined" ? null : (document.activeElement as HTMLElement));
  useEffect(() => {
    const d = ref.current;
    if (d && !d.open) d.showModal();
    const back = opener.current;
    return () => { if (back?.isConnected) back.focus(); };
  }, []);
  return (
    <dialog
      ref={ref}
      role="dialog"
      aria-modal="true"
      aria-labelledby={titleId}
      aria-describedby={description ? descId : undefined}
      onClose={onClose}
      onCancel={(e) => !dismissible && e.preventDefault()}
      onClick={(e) => dismissible && e.target === ref.current && ref.current?.close()}
      className="m-auto w-full max-w-lg rounded-lg border border-border bg-card p-gutter-lg text-on-card shadow-lg backdrop:bg-on-background/40"
    >
      <header className="mb-gutter-md flex items-start justify-between gap-gutter-md">
        <div>
          <h2 id={titleId} className="font-title text-title-lg text-on-card">{title}</h2>
          {description && <p id={descId} className="font-body text-body-sm text-on-surface-variant">{description}</p>}
        </div>
        {dismissible && <button type="button" aria-label="ปิดหน้าต่าง" onClick={() => ref.current?.close()} className="inline-flex h-9 w-9 shrink-0 items-center justify-center rounded-default text-on-surface-variant hover:bg-muted focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring">
          <span className="material-symbols-outlined text-title-lg" aria-hidden="true">close</span>
        </button>}
      </header>
      {children}
    </dialog>
  );
}
