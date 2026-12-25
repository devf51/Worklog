import { secondaryBtn } from "@/components/report-card";

export function LoadMore({ list }: { list: { hasMore: boolean; loading: boolean; more: () => void } }) {
  if (!list.hasMore) return null;
  return (
    <button type="button" className={`${secondaryBtn} self-center`} disabled={list.loading} onClick={list.more}>
      {list.loading ? "กำลังโหลด…" : "โหลดเพิ่ม"}
    </button>
  );
}
