"use client";
import type { ReactNode } from "react";
import { useApi } from "@/lib/use-api";
import type { Me } from "@/lib/types";
import { NotFoundState, Skeleton } from "@/components/states";

/** Typing a manager/HR URL without the permission shows "ไม่พบ", the same as the backend's 404 (never "no permission"). */
function Only({ allow, children }: { allow: (m: Me) => boolean; children: ReactNode }) {
  const me = useApi<Me>("/api/me");
  if (!me.loading && (!me.data || !allow(me.data))) return <NotFoundState />;
  // Children mount (and fetch) alongside /api/me but stay hidden until it allows them: some endpoints answer
  // 200 with an empty list, so showing them early would not look like "ไม่พบ".
  return (
    <>
      {me.loading && <Skeleton rows={2} />}
      <div hidden={me.loading} className="contents">{children}</div>
    </>
  );
}

export const ManagerOnly = ({ children }: { children: ReactNode }) => <Only allow={(m) => m.isManager}>{children}</Only>;
export const HrOnly = ({ children }: { children: ReactNode }) => <Only allow={(m) => m.role === "hr"}>{children}</Only>;
