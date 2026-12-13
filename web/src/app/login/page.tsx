"use client";
import { useState, type FormEvent } from "react";

const field = "w-full rounded-default border border-input bg-card px-gutter-md py-gutter-sm font-body text-body-lg text-on-card placeholder:text-on-surface-variant focus:border-primary focus:outline-none focus:ring-2 focus:ring-ring";

export default function LoginPage() {
  const [error, setError] = useState<string | null>(null);
  const [show, setShow] = useState(false);
  const [busy, setBusy] = useState(false);

  async function submit(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    const f = new FormData(e.currentTarget);
    const email = String(f.get("email")).trim();
    const password = String(f.get("password"));
    if (!email || !password) return setError("อีเมลหรือรหัสผ่านไม่ถูกต้อง");
    setError(null);
    setBusy(true);
    try {
      const res = await fetch("/api/auth/login", {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ email, password }),
      });
      if (res.status === 422) return setError("อีเมลหรือรหัสผ่านไม่ถูกต้อง");
      if (!res.ok) return setError("เข้าสู่ระบบไม่สำเร็จ ลองอีกครั้งในอีกสักครู่");
      const { mustChangePassword } = await res.json();
      const next = new URLSearchParams(location.search).get("next");
      // Only same-site paths: "//host" would be an open redirect.
      const safe = next && next.startsWith("/") && !next.startsWith("//") ? next : "/";
      location.assign(mustChangePassword ? "/change-password" : safe);
    } catch {
      setError("เชื่อมต่อระบบไม่ได้ ลองอีกครั้งในอีกสักครู่");
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="flex min-h-screen flex-col items-center justify-center px-gutter-md py-gutter-xl">
      <main className="flex w-full max-w-md flex-col gap-gutter-lg">
        <div className="flex flex-col items-center gap-gutter-sm text-center">
          <div className="inline-flex h-12 w-12 items-center justify-center rounded-lg border border-border bg-card">
            <span className="material-symbols-outlined text-headline-lg text-accent" aria-hidden="true">folder_check</span>
          </div>
          <h1 className="font-headline text-headline-lg text-balance text-on-background">ระบบประเมินพนักงานด้วยหลักฐานงาน</h1>
          <p className="font-body text-body-md text-on-surface-variant">ลงชื่อเข้าใช้ด้วยบัญชีอีเมลขององค์กร</p>
        </div>

        <section className="rounded-lg border border-border bg-card p-gutter-lg text-on-card md:p-gutter-xl">
          <form onSubmit={submit} noValidate className="flex flex-col gap-gutter-md">
            {error && (
              <div role="alert" className="flex items-center gap-gutter-sm rounded-md border border-status-rejected-border bg-status-rejected p-gutter-md text-on-status-rejected">
                <span className="material-symbols-outlined shrink-0 text-title-lg" aria-hidden="true">error</span>
                <span className="font-body text-body-md">{error}</span>
              </div>
            )}
            <div className="flex flex-col gap-gutter-xs">
              <label htmlFor="login-email" className="font-label text-label-lg text-on-card">อีเมล</label>
              <input id="login-email" name="email" type="email" autoComplete="email" required placeholder="name@company.co.th" className={field} />
            </div>
            <div className="flex flex-col gap-gutter-xs">
              <label htmlFor="login-password" className="font-label text-label-lg text-on-card">รหัสผ่าน</label>
              <div className="relative flex items-center">
                <input id="login-password" name="password" type={show ? "text" : "password"} autoComplete="current-password" required className={`${field} pr-12`} />
                <button
                  type="button"
                  onClick={() => setShow((s) => !s)}
                  aria-label={show ? "ซ่อนรหัสผ่าน" : "แสดงรหัสผ่าน"}
                  aria-pressed={show}
                  className="absolute right-gutter-xs inline-flex h-9 w-9 items-center justify-center rounded-default text-on-surface-variant hover:bg-muted focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                >
                  <span className="material-symbols-outlined text-title-lg" aria-hidden="true">{show ? "visibility_off" : "visibility"}</span>
                </button>
              </div>
            </div>
            <button
              type="submit"
              disabled={busy}
              className="mt-gutter-xs inline-flex w-full items-center justify-center gap-gutter-sm rounded-default bg-primary px-gutter-md py-gutter-sm font-label text-label-lg text-on-primary transition-colors duration-state-change ease-state-change hover:opacity-90 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-card disabled:opacity-60"
            >
              เข้าสู่ระบบ
            </button>
          </form>
          <footer className="mt-gutter-lg border-t border-border pt-gutter-md text-center">
            <p className="font-body text-body-sm text-on-surface-variant">ลืมรหัสผ่าน? ติดต่อ HR เพื่อรีเซ็ตรหัสผ่าน</p>
          </footer>
        </section>
      </main>
    </div>
  );
}
