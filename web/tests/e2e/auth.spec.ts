import { expect, test } from "@playwright/test";
import { loginAs } from "./fixtures";

test("wrong password shows the generic error", async ({ page }) => {
  await loginAs(page, "lonely", "wrong-password-xyz");
  await expect(page.getByText("อีเมลหรือรหัสผ่านไม่ถูกต้อง")).toBeVisible();
  await expect(page).toHaveURL(/\/login$/);
});

test("temp user is forced to /change-password and cannot open /my-work", async ({ page }) => {
  await loginAs(page, "temp");
  await expect(page).toHaveURL(/\/change-password$/);
  await page.goto("/my-work");
  await expect(page).toHaveURL(/\/change-password$/);
});

test("after login HR lands on /hr/people, manager on /reviews, employee on /my-work", async ({ page }) => {
  for (const [who, path] of [["hr", "/hr/people"], ["manager", "/reviews"], ["employee", "/my-work"]] as const) {
    await loginAs(page, who);
    await expect(page).toHaveURL(new RegExp(`${path}$`));
    await expect(page.getByRole("button", { name: "ออกจากระบบ" })).toBeVisible(); // nav loaded; no /api/me in flight
    await page.context().clearCookies();
  }
});

test("login page shows the reset hint", async ({ page }) => {
  await page.goto("/login");
  await expect(page.getByText("ติดต่อ HR เพื่อรีเซ็ตรหัสผ่าน")).toBeVisible();
});

test("a session lost mid-visit sends the user to /login and back", async ({ page }) => {
  await loginAs(page, "employee");
  await expect(page).toHaveURL(/\/my-work$/);
  await page.goto("/change-password");
  await expect(page.getByRole("button", { name: "ออกจากระบบ" })).toBeVisible();
  await page.context().clearCookies();
  await page.getByLabel("รหัสผ่านปัจจุบัน").fill("e2e-password-123");
  await page.getByLabel("รหัสผ่านใหม่", { exact: true }).fill("another-password-456");
  await page.getByLabel("ยืนยันรหัสผ่านใหม่").fill("another-password-456");
  await page.getByRole("button", { name: "บันทึกรหัสผ่านใหม่" }).click();
  await expect(page).toHaveURL(/\/login\?next=%2Fchange-password$/);
});
