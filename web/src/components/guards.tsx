"use client";
import type { ReactNode } from "react";
import { useApi } from "@/lib/use-api";
import type { Me } from "@/lib/types";
import { NotFoundState } from "@/components/states";

/** Typing a manager/HR URL without the permission shows "ไม่พบ", the same as the backend's 404 (never "no permission"). */
function Only({ allow, children }: { allow: (m: Me) => boolean; children: ReactNode }) {
  const me = useApi<Me>("/api/me");
  // Children load in parallel with /api/me; the backend answers 404 for them without the permission, so nothing leaks.
  if (me.loading) return <>{children}</>;
  if (!me.data || !allow(me.data)) return <NotFoundState />;
  return <>{children}</>;
}

export const ManagerOnly = ({ children }: { children: ReactNode }) => <Only allow={(m) => m.isManager}>{children}</Only>;
export const HrOnly = ({ children }: { children: ReactNode }) => <Only allow={(m) => m.role === "hr"}>{children}</Only>;
