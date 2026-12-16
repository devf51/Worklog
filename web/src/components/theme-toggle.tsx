"use client";
import { useEffect, useState } from "react";

/** Light/dark switch; the saved choice is read by the inline script in layout.tsx before paint. */
export function ThemeToggle({ withLabel = false }: { withLabel?: boolean }) {
  const [dark, setDark] = useState(false);
  useEffect(() => setDark(document.documentElement.classList.contains("dark")), []);

  function toggle() {
    const next = !dark;
    document.documentElement.classList.toggle("dark", next);
    try { localStorage.setItem("theme", next ? "dark" : "light"); } catch {}
    setDark(next);
  }

  return (
    <button
      type="button"
      onClick={toggle}
      aria-pressed={dark}
      aria-label="สลับโหมดสว่างหรือโหมดมืด"
      className="inline-flex h-10 min-w-10 items-center justify-center gap-gutter-xs rounded-default border border-border bg-background px-gutter-sm font-label text-label-md text-on-card transition-colors duration-state-change ease-state-change hover:bg-muted focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
    >
      <span className="material-symbols-outlined text-[18px]!" aria-hidden="true">{dark ? "light_mode" : "dark_mode"}</span>
      {withLabel && <span>{dark ? "โหมดสว่าง" : "โหมดมืด"}</span>}
    </button>
  );
}
