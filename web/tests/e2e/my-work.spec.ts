import { expect, test } from "@playwright/test";
import path from "node:path";
import { apiAs, loginAs, pdf, reseed } from "./fixtures";

const SAMPLE = path.join(__dirname, "fixtures/sample.pdf");
const NOT_PDF = path.join(__dirname, "fixtures/not-a-pdf.pdf");

test.beforeAll(reseed);

const reports = (page: import("@playwright/test").Page) => page.getByTestId("report");

test("empty state explains the system and invites the first upload", async ({ page }) => {
  await loginAs(page, "employee");
  await expect(page.getByRole("heading", { name: "งานของฉัน" })).toBeVisible();
  await expect(page.getByText("ยังไม่มีรายงาน", { exact: true })).toBeVisible();
  await expect(page.getByText("ยังไม่มีหัวหน้า")).toHaveCount(0); // has a manager: no banner
});

test("upload sample.pdf → toast and a row รอหัวหน้ายืนยัน with a Thai date", async ({ page }) => {
  await loginAs(page, "employee");
  await page.getByRole("button", { name: "อัปโหลดรายงานใหม่" }).first().click();
  const dialog = page.getByRole("dialog");
  await expect(dialog).toHaveAttribute("aria-modal", "true");
  await dialog.locator('input[type="file"]').setInputFiles(SAMPLE);
  await expect(dialog.getByText("sample.pdf")).toBeVisible();
  await dialog.getByRole("button", { name: "ส่งรายงาน" }).click();
  await expect(page.getByText("ส่งรายงานให้หัวหน้าตรวจแล้ว")).toBeVisible();
  const row = reports(page).filter({ hasText: "sample.pdf" });
  await expect(row.getByText("รอหัวหน้ายืนยัน")).toBeVisible();
  await expect(row).toContainText(/อัปโหลด \d{1,2} \S+ 25\d\d/); // no leading zero, Buddhist year
  await expect(page.getByRole("button", { name: "อัปโหลดรายงานใหม่" }).first()).toBeFocused(); // focus returns to the opener
});

test("upload not-a-pdf.pdf → ไฟล์ต้องเป็น PDF and no new row", async ({ page }) => {
  await loginAs(page, "employee");
  await expect(reports(page).first()).toBeVisible();
  const before = await reports(page).count();
  await page.getByRole("button", { name: "อัปโหลดรายงานใหม่" }).first().click();
  const dialog = page.getByRole("dialog");
  await dialog.locator('input[type="file"]').setInputFiles(NOT_PDF);
  await dialog.getByRole("button", { name: "ส่งรายงาน" }).click();
  await expect(dialog.getByText("ไฟล์ต้องเป็น PDF")).toBeVisible();
  await dialog.getByRole("button", { name: "ยกเลิก" }).click();
  await expect(reports(page)).toHaveCount(before);
});

test("withdraw asks for confirmation then shows ถอนแล้ว", async ({ page, playwright }) => {
  const emp = await apiAs(playwright, "employee");
  await emp.post("/api/reports", { multipart: pdf("withdraw-me.pdf") });
  await loginAs(page, "employee");
  const row = reports(page).filter({ hasText: "withdraw-me.pdf" });
  await row.getByRole("button", { name: "ถอน", exact: true }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByText("เมื่อถอนแล้วจะย้อนกลับไม่ได้")).toBeVisible();
  await expect(row.getByText("ถอนแล้ว")).toHaveCount(0); // not yet: needs confirmation
  await dialog.getByRole("button", { name: "ยืนยันการถอน" }).click();
  await expect(row.getByText("ถอนแล้ว")).toBeVisible();
  await expect(row.getByRole("button", { name: "ถอน", exact: true })).toHaveCount(0);
});

test("rejected row shows who and why; confirmed v1 + pending v2 shows the latest confirmed", async ({ page, playwright }) => {
  const emp = await apiAs(playwright, "employee");
  const mgr = await apiAs(playwright, "manager");
  const a = await (await emp.post("/api/reports", { multipart: pdf("rejected-one.pdf") })).json();
  expect((await mgr.post(`/api/versions/${a.versionId}/reject`, { data: { comment: "แนบตัวเลขเทียบเดือนก่อนด้วย" } })).status()).toBe(204);
  const b = await (await emp.post("/api/reports", { multipart: pdf("dual-status.pdf") })).json();
  expect((await mgr.post(`/api/versions/${b.versionId}/confirm`)).status()).toBe(204);
  expect((await emp.post(`/api/reports/${b.reportId}/versions`, { multipart: pdf("dual-status.pdf") })).status()).toBe(201);

  await loginAs(page, "employee");
  const r1 = reports(page).filter({ hasText: "rejected-one.pdf" });
  await expect(r1.getByText("ถูกปฏิเสธ")).toBeVisible();
  await expect(r1.getByText("แนบตัวเลขเทียบเดือนก่อนด้วย")).toBeVisible();
  await expect(r1.getByText("หัวหน้า อีทูอี")).toBeVisible();
  await expect(r1.getByRole("button", { name: "ส่งเวอร์ชันใหม่" })).toBeVisible();
  const r2 = reports(page).filter({ hasText: "dual-status.pdf" });
  await expect(r2.getByText("เวอร์ชันที่ยืนยันล่าสุดคือ v1")).toBeVisible();
  await expect(r2.getByText("รอหัวหน้ายืนยัน")).toBeVisible();
});

test("new version over a pending one warns it will be withdrawn; history lists every version", async ({ page, playwright }) => {
  const emp = await apiAs(playwright, "employee");
  const c = await (await emp.post("/api/reports", { multipart: pdf("history-me.pdf") })).json();
  await emp.post(`/api/reports/${c.reportId}/versions`, { multipart: pdf("history-me.pdf") });
  await loginAs(page, "employee");
  const row = reports(page).filter({ hasText: "history-me.pdf" });
  await row.getByRole("button", { name: "ประวัติเวอร์ชัน" }).click();
  await expect(row.getByText("v2", { exact: true })).toBeVisible();
  await expect(row.getByText("v1", { exact: true })).toBeVisible();
  await expect(row.getByText("ถอนแล้ว")).toBeVisible(); // v1 was superseded
  await row.getByRole("button", { name: "ส่งเวอร์ชันใหม่" }).click();
  await expect(page.getByRole("dialog").getByText("เวอร์ชันที่รออยู่จะถูกถอนอัตโนมัติเมื่อส่งเวอร์ชันใหม่")).toBeVisible();
});

test("a user without a manager sees the warning banner", async ({ page }) => {
  await loginAs(page, "lonely");
  await expect(page.getByText("ยังไม่มีหัวหน้า รายงานที่ส่งจะไม่มีใครยืนยัน ติดต่อ HR")).toBeVisible();
});

test("dark mode toggles, is remembered across reloads and does not flash", async ({ page }) => {
  await loginAs(page, "employee");
  await expect(page).toHaveURL(/\/my-work$/);
  const html = page.locator("html");
  await page.emulateMedia({ colorScheme: "light" });
  await page.reload();
  await expect(html).not.toHaveClass(/dark/);
  await page.getByRole("button", { name: "สลับโหมดสว่างหรือโหมดมืด" }).click();
  await expect(html).toHaveClass(/dark/);
  await page.reload();
  await expect(html).toHaveClass(/dark/);
  expect(await page.evaluate(() => getComputedStyle(document.body).backgroundColor)).toBe("rgb(45, 38, 33)");
  await page.getByRole("button", { name: "สลับโหมดสว่างหรือโหมดมืด" }).click();
  await expect(html).not.toHaveClass(/dark/);
});

test("the mobile menu stays closed after leaving a page and coming back", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await loginAs(page, "employee");
  await expect(page).toHaveURL(/\/my-work$/);
  const toggle = page.getByRole("button", { name: "เปิดเมนูนำทาง" });
  await toggle.click();
  await page.getByRole("link", { name: "เปลี่ยนรหัสผ่าน" }).click();
  await expect(toggle).toHaveAttribute("aria-expanded", "false");
  await page.goBack();
  await expect(page).toHaveURL(/\/my-work$/);
  await expect(toggle).toHaveAttribute("aria-expanded", "false");
});
