"use client";
import { useState } from "react";
import { useRouter } from "next/navigation";
import { post } from "@/lib/api";

export default function Login() {
  const router = useRouter();
  const [error, setError] = useState("");
  return (
    <>
      <section className="band" data-theme="night">
        <div className="wrap">
          <h1 className="band-title">ประเมินจาก<span className="nobr" style={{ display: "inline", color: "inherit" }}>หลักฐานงานจริง</span><span>ไม่ใช้คะแนน</span></h1>
          <p style={{ color: "var(--ink-muted)", font: "var(--text-body-lg)" }}>
            บันทึกงานพร้อมไฟล์รายงาน PDF ให้หัวหน้ายืนยัน ผู้ประเมินจะอ่านจากงานที่ยืนยันแล้วเท่านั้น
          </p>
        </div>
      </section>
      <div className="wrap">
        <form
          className="panel"
          style={{ maxWidth: 420 }}
          onSubmit={async (e) => {
            e.preventDefault();
            const f = new FormData(e.currentTarget);
            try {
              const me = await post<{ role: string }>("/api/login", { username: f.get("username"), password: f.get("password") });
              router.push(me.role === "hr" ? "/people" : "/mine");
            } catch (x) { setError((x as Error).message === "bad credentials" ? "ชื่อผู้ใช้หรือรหัสผ่านไม่ถูกต้อง ลองตรวจอีกครั้ง" : (x as Error).message); }
          }}
        >
          <h2 className="section-title" style={{ marginTop: 0 }}>เข้าสู่ระบบ</h2>
          <p className="muted">ใช้ชื่อผู้ใช้และรหัสผ่านที่ได้รับเพื่อเข้าใช้งาน</p>
          <label className="field"><span>ชื่อผู้ใช้</span><input name="username" required autoComplete="username" /></label>
          <label className="field"><span>รหัสผ่าน</span><input name="password" type="password" required autoComplete="current-password" /></label>
          {error && <p className="err" role="alert">{error}</p>}
          <button className="btn btn-primary">เข้าสู่ระบบ</button>
        </form>
      </div>
    </>
  );
}
