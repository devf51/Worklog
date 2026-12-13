"use client";
import { useEffect } from "react";

/** Corner message that dismisses itself after 4 seconds. Render it only while there is a message. */
export function Toast({ message, onDone }: { message: string; onDone?: () => void }) {
  useEffect(() => {
    const t = setTimeout(() => onDone?.(), 4000);
    return () => clearTimeout(t);
  }, [message, onDone]);
  return (
    <div role="status" className="fixed bottom-gutter-lg right-gutter-lg left-gutter-md sm:left-auto z-50 inline-flex items-center gap-gutter-sm rounded-md bg-primary text-on-primary px-gutter-md py-gutter-sm shadow-lg">
      <span className="material-symbols-outlined text-title-md" aria-hidden="true">check_circle</span>
      <span className="font-label text-label-lg">{message}</span>
    </div>
  );
}
