import type { Page } from "@playwright/test";

export const PASSWORD = "e2e-password-123";
export const EMAILS = {
  hr: "hr@e2e.test",
  manager: "manager@e2e.test",
  employee: "emp@e2e.test",
  lonely: "lonely@e2e.test",
  temp: "temp@e2e.test",
} as const;
export type Who = keyof typeof EMAILS;

export async function loginAs(page: Page, who: Who, password = PASSWORD) {
  await page.goto("/login");
  await page.getByLabel("อีเมล").fill(EMAILS[who]);
  await page.getByLabel("รหัสผ่าน", { exact: true }).fill(password);
  await page.getByRole("button", { name: "เข้าสู่ระบบ" }).click();
}
