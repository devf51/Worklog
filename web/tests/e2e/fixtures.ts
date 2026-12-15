import { execFileSync } from "node:child_process";
import { expect, type APIRequestContext, type Page, type PlaywrightWorkerArgs } from "@playwright/test";

export const PASSWORD = "e2e-password-123";
export const ORIGIN = "http://localhost:3000";
export const EMAILS = {
  hr: "hr@e2e.test",
  manager: "manager@e2e.test",
  employee: "emp@e2e.test",
  lonely: "lonely@e2e.test",
  temp: "temp@e2e.test",
} as const;
export type Who = keyof typeof EMAILS;

/** Back to the five seeded users and nothing else. Each spec file calls this once so files do not leak state into each other. */
export function reseed() {
  execFileSync("cargo", ["run", "-q", "--manifest-path", "../backend/Cargo.toml", "--bin", "seed_e2e"], {
    env: { ...process.env, DATABASE_URL: "postgres://worklog@127.0.0.1:5433/worklog_e2e" },
    stdio: "inherit",
  });
}

export async function loginAs(page: Page, who: Who, password = PASSWORD) {
  await page.goto("/login");
  await page.getByLabel("อีเมล").fill(EMAILS[who]);
  await page.getByLabel("รหัสผ่าน", { exact: true }).fill(password);
  await page.getByRole("button", { name: "เข้าสู่ระบบ" }).click();
}

/** An authenticated API client (own cookie jar) for setting up data without the UI. */
export async function apiAs(pw: PlaywrightWorkerArgs["playwright"], who: Who, password = PASSWORD): Promise<APIRequestContext> {
  const api = await pw.request.newContext({ baseURL: ORIGIN, extraHTTPHeaders: { origin: ORIGIN } });
  const res = await api.post("/api/auth/login", { data: { email: EMAILS[who], password } });
  expect(res.ok()).toBeTruthy();
  return api;
}

const PDF = Buffer.from("%PDF-1.4\n%%EOF\n");
export const pdf = (name: string) => ({ file: { name, mimeType: "application/pdf", buffer: PDF } });

/** Log in and wait until the landing page is up, so a following page.goto() cannot cut the login request short. */
export async function signIn(page: Page, who: Who) {
  await loginAs(page, who);
  await page.waitForURL(/\/my-work$/);
}
