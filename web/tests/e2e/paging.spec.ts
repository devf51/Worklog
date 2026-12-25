import { expect, test, type Page } from "@playwright/test";
import { execFileSync } from "node:child_process";
import { reseed, signIn } from "./fixtures";

/** 105 more people under the seeded manager, each with one pending report: past one page of 100 everywhere. */
function addPeople() {
  const sql = `
    WITH u AS (
      INSERT INTO users (email, name, password_hash, role, manager_id)
      SELECT 'p' || g || '@e2e.test', 'ฮ หน้า ' || lpad(g::text, 3, '0'), 'x', 'employee', (SELECT id FROM users WHERE email = 'manager@e2e.test')
      FROM generate_series(1, 105) g RETURNING id, name),
    r AS (INSERT INTO reports (owner_id) SELECT id FROM u RETURNING id)
    INSERT INTO report_versions (report_id, version_no, file_name, file_bytes, sha256, status)
    SELECT id, 1, 'paged.pdf', 'x', 'x', 'pending' FROM r;`;
  execFileSync("psql", ["-X", "-q", "-v", "ON_ERROR_STOP=1", "-h", "127.0.0.1", "-p", "5433", "-U", "worklog", "-d", "worklog_e2e", "-c", sql]);
}

test.beforeAll(() => {
  reseed();
  addPeople();
});
test.afterAll(reseed);

const more = (page: Page) => page.getByRole("button", { name: "โหลดเพิ่ม" });

test("HR people: 100 rows, then the rest, then no more button", async ({ page }) => {
  await signIn(page, "hr");
  await page.goto("/hr/people");
  const rows = page.getByRole("table", { name: "รายชื่อพนักงาน" }).getByRole("link");
  await expect(rows).toHaveCount(100);
  await more(page).click();
  await expect(rows).toHaveCount(110); // 105 added + 5 seeded
  await expect(more(page)).toHaveCount(0);
});

test("HR users: the next page is added, a filter starts over, and the manager picker has everyone", async ({ page }) => {
  await signIn(page, "hr");
  await page.goto("/hr/users");
  const rows = page.getByRole("button", { name: /^แก้ไข / });
  await expect(rows).toHaveCount(100);
  await more(page).click();
  await expect(rows).toHaveCount(110);
  await page.getByRole("checkbox", { name: "รวมคนที่ปิดบัญชี" }).check();
  await expect(rows).toHaveCount(100);
  await page.getByRole("button", { name: "เพิ่มพนักงาน" }).click();
  await expect(page.getByRole("dialog").locator("option", { hasText: "ฮ หน้า 105" })).toHaveCount(1);
});

test("review queue: loads the next page, and a row beyond the first page still opens with its owner", async ({ page }) => {
  await signIn(page, "manager");
  await page.goto("/reviews");
  const rows = page.getByTestId("pending-row");
  await expect(rows).toHaveCount(100);
  await more(page).click();
  await expect(rows).toHaveCount(105);
  const last = rows.last();
  const owner = (await last.locator("span").first().innerText()).trim();
  await last.click();
  await expect(page.getByText(`เจ้าของ: ${owner}`).first()).toBeVisible();
  await expect(page.getByRole("button", { name: "ยืนยัน", exact: true })).toBeVisible();
});

test("HR opens the portfolio of someone beyond the first page", async ({ page }) => {
  await signIn(page, "hr");
  await page.goto("/hr/people");
  await more(page).click();
  const link = page.getByRole("link", { name: "ฮ หน้า 105" });
  await link.click();
  await expect(page.getByRole("heading", { name: "ฮ หน้า 105" })).toBeVisible();
});

test("a next page that fails keeps the rows and can be retried; focus is not lost", async ({ page }) => {
  await signIn(page, "hr");
  await page.goto("/hr/people");
  const rows = page.getByRole("table", { name: "รายชื่อพนักงาน" }).getByRole("link");
  await expect(rows).toHaveCount(100);
  await page.route("**/api/hr/people?*after=*", (route) => route.fulfill({ status: 500, body: "{}" }));
  await more(page).click();
  await expect(page.getByRole("alert").filter({ hasText: "โหลดหน้าถัดไปไม่สำเร็จ" })).toBeVisible();
  await expect(rows).toHaveCount(100);
  await page.unroute("**/api/hr/people?*after=*");
  await page.getByRole("button", { name: "ลองอีกครั้ง" }).press("Enter");
  await expect(rows).toHaveCount(110);
  await expect(page.getByRole("status").filter({ hasText: "แสดง 110 รายการ" })).toBeFocused();
});
