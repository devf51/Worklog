"use client";
import { useParams } from "next/navigation";
import { ManagerOnly } from "@/components/guards";
import { TeamView } from "@/components/team-view";

export default function MemberPage() {
  const { personId } = useParams<{ personId: string }>();
  return (
    <main className="mx-auto flex w-full max-w-[1200px] flex-1 flex-col gap-gutter-lg px-gutter-md py-gutter-lg sm:px-gutter-lg">
      <div>
        <h1 className="font-headline text-headline-lg text-on-background">ลูกทีมของฉัน</h1>
        <p className="font-body text-body-md text-on-surface-variant">รายชื่อลูกทีมสายตรงเรียงตามชื่อ (แสดงเฉพาะจำนวนรายการค้างรอตรวจ) เลือกชื่อเพื่อดูพอร์ตหลักฐานแบบอ่านอย่างเดียว</p>
      </div>
      <ManagerOnly><TeamView personId={personId} /></ManagerOnly>
    </main>
  );
}
