"use client";
import { useEffect, useState } from "react";
import { Moon, Sun } from "./icons";

export default function ThemeToggle() {
  const [theme, setTheme] = useState<"paper" | "night">("paper");
  useEffect(() => setTheme(document.documentElement.dataset.theme === "night" ? "night" : "paper"), []);
  const night = theme === "night";
  return (
    <button
      className="btn btn-quiet btn-icon"
      aria-label={night ? "สลับเป็นธีม Paper (สว่าง)" : "สลับเป็นธีม Night (มืด)"}
      aria-pressed={night}
      onClick={() => {
        const next = night ? "paper" : "night";
        document.documentElement.dataset.theme = next;
        try { localStorage.setItem("worklog-theme", next); } catch {}
        setTheme(next);
      }}
    >
      {night ? <Sun /> : <Moon />}
    </button>
  );
}
