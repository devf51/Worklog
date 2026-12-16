import Link from "next/link";
import { NotFoundState } from "@/components/states";
import { primaryBtn } from "@/components/report-card";

export default function NotFound() {
  return (
    <main className="mx-auto flex w-full max-w-[1200px] flex-1 flex-col items-center gap-gutter-md px-gutter-md py-gutter-xl">
      <NotFoundState message="ไม่พบหน้าที่คุณต้องการ" />
      <Link href="/my-work" className={primaryBtn}>กลับไปงานของฉัน</Link>
    </main>
  );
}
