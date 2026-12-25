import { useEffect, useRef } from "react";
import { secondaryBtn } from "@/components/report-card";

type Paged = { data: unknown[] | null; hasMore: boolean; failed: boolean; loading: boolean; more: () => void; reload: () => void };

export function LoadMore({ list }: { list: Paged }) {
  const used = useRef(false);
  const count = useRef<HTMLParagraphElement>(null);
  // The button goes away with the last page: hand its focus to the count rather than dropping it on <body>.
  useEffect(() => {
    if (used.current && !list.hasMore && !list.loading) count.current?.focus();
  }, [list.hasMore, list.loading]);

  if (!list.data || (!list.hasMore && !used.current)) return null;
  return (
    <div className="flex flex-col items-center gap-gutter-sm">
      <p ref={count} tabIndex={-1} role="status" className="font-body text-body-sm text-on-surface-variant">แสดง {list.data.length} รายการ</p>
      {list.failed && <p role="alert" className="font-body text-body-md text-on-card">โหลดหน้าถัดไปไม่สำเร็จ</p>}
      {list.hasMore && (
        // aria-disabled, not disabled: a disabled button loses the keyboard focus while loading.
        <button
          type="button"
          className={secondaryBtn}
          aria-disabled={list.loading}
          onClick={() => {
            if (list.loading) return;
            used.current = true;
            if (list.failed) list.reload();
            else list.more();
          }}
        >
          {list.loading ? "กำลังโหลด…" : list.failed ? "ลองอีกครั้ง" : "โหลดเพิ่ม"}
        </button>
      )}
    </div>
  );
}
