import { expect, test, type Page } from "@playwright/test";
import { apiAs, pdf, reseed, signIn } from "./fixtures";

test.describe.configure({ mode: "serial" });
test.beforeAll(reseed);

const row = (page: Page, name: string) => page.getByTestId("pending-row").filter({ hasText: name });

test("queue lists oldest first with owner, version and days waiting", async ({ page, playwright }) => {
  const emp = await apiAs(playwright, "employee");
  await emp.post("/api/reports", { multipart: pdf("first-in.pdf") });
  await emp.post("/api/reports", { multipart: pdf("second-in.pdf") });
  await signIn(page, "manager");
  await page.goto("/reviews");
  await expect(page.getByRole("heading", { name: "รอตรวจ" })).toBeVisible();
  const rows = page.getByTestId("pending-row");
  await expect(rows.first()).toContainText("first-in.pdf");
  await expect(rows.nth(1)).toContainText("second-in.pdf");
  await expect(rows.first()).toContainText("พนักงาน อีทูอี");
  await expect(rows.first()).toContainText(/v1 · ส่งเมื่อ \d{1,2} \S+ 25\d\d/);
  await expect(rows.first()).toContainText("รอมา 0 วัน");
  await expect(page.getByRole("link", { name: /รอตรวจ/ }).first().getByRole("status")).toHaveText("2"); // menu badge
});

test("confirm asks first, then returns to the queue and the count drops", async ({ page }) => {
  await signIn(page, "manager");
  await page.goto("/reviews");
  await row(page, "first-in.pdf").click();
  await expect(page.getByRole("heading", { name: /ตรวจรายการ: first-in\.pdf/ })).toBeVisible();
  await expect(page.getByText("การยืนยัน = รับรองว่างานนี้เกิดขึ้นจริง และเวอร์ชันนี้จะแก้ไขไม่ได้อีก").first()).toBeVisible();
  await page.getByRole("button", { name: "ยืนยัน", exact: true }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByText("HR จะเห็นรายการนี้")).toBeVisible();
  await dialog.getByRole("button", { name: "ยืนยันรายงาน" }).click();
  await expect(page).toHaveURL(/\/reviews(\?|$)/);
  await expect(page.getByText("ยืนยันรายงานแล้ว")).toBeVisible();
  await expect(page.getByTestId("pending-row")).toHaveCount(1);
  await expect(page.getByRole("link", { name: /รอตรวจ/ }).first().getByRole("status")).toHaveText("1");
});

test("reject stays disabled until the comment has 10 characters, then the owner sees it", async ({ page, playwright }) => {
  await signIn(page, "manager");
  await page.goto("/reviews");
  await row(page, "second-in.pdf").click();
  await page.getByRole("button", { name: "ปฏิเสธ", exact: true }).click();
  const send = page.getByRole("button", { name: "ส่งผลปฏิเสธ" });
  await expect(send).toBeDisabled();
  await page.getByLabel(/ข้อเสนอแนะสำหรับพนักงาน/).fill("สั้นไป");
  await expect(page.getByText("ข้อเสนอแนะสั้นเกินไป ต้องอย่างน้อย 10 ตัวอักษร")).toBeVisible();
  await expect(send).toBeDisabled();
  await page.getByLabel(/ข้อเสนอแนะสำหรับพนักงาน/).fill("กรุณาแนบตารางสรุปท้ายเล่ม");
  await expect(send).toBeEnabled();
  await send.click();
  await expect(page.getByText("ส่งผลปฏิเสธแล้ว")).toBeVisible();
  const emp = await apiAs(playwright, "employee");
  const mine = await (await emp.get("/api/reports/mine")).json();
  expect(mine.find((r: { latest: { fileName: string } }) => r.latest.fileName === "second-in.pdf").latest.reviewComment).toBe("กรุณาแนบตารางสรุปท้ายเล่ม");
});

test("a resubmitted version shows the manager's previous rejection", async ({ page, playwright }) => {
  const emp = await apiAs(playwright, "employee");
  const mine = await (await emp.get("/api/reports/mine")).json();
  const rejected = mine.find((r: { latest: { fileName: string } }) => r.latest.fileName === "second-in.pdf");
  await emp.post(`/api/reports/${rejected.reportId}/versions`, { multipart: pdf("second-in.pdf") });
  await signIn(page, "manager");
  await page.goto("/reviews");
  const r = row(page, "second-in.pdf");
  await expect(r.getByText("ฉบับแก้")).toBeVisible();
  await expect(r).toContainText("กรุณาแนบตารางสรุปท้ายเล่ม");
  await r.click();
  await expect(page.getByText("กรุณาแนบตารางสรุปท้ายเล่ม").first()).toBeVisible(); // version history
});

test("a version withdrawn while open says so and offers no actions", async ({ page, playwright }) => {
  const emp = await apiAs(playwright, "employee");
  const made = await (await emp.post("/api/reports", { multipart: pdf("gone-soon.pdf") })).json();
  await signIn(page, "manager");
  await page.goto("/reviews");
  await row(page, "gone-soon.pdf").click();
  await expect(page.getByRole("button", { name: "ยืนยัน", exact: true })).toBeVisible();
  expect((await emp.post(`/api/versions/${made.versionId}/withdraw`)).status()).toBe(204);
  await page.getByRole("button", { name: "ยืนยัน", exact: true }).click();
  await page.getByRole("dialog").getByRole("button", { name: "ยืนยันรายงาน" }).click(); // 409 NOT_PENDING
  await expect(page.getByText("รายการนี้เปลี่ยนไปแล้ว")).toBeVisible();
  await expect(page.getByRole("button", { name: "ยืนยัน", exact: true })).toHaveCount(0);
  await expect(page.getByRole("button", { name: "ปฏิเสธ", exact: true })).toHaveCount(0);
  await page.goto(`/reviews/${made.versionId}?report=${made.reportId}`); // opened cold
  await expect(page.getByText("รายการนี้เปลี่ยนไปแล้ว")).toBeVisible();
});

test("team lists direct reports only; a member's portfolio shows every status read-only", async ({ page }) => {
  await signIn(page, "manager");
  await page.goto("/team");
  await expect(page.getByRole("heading", { name: "ลูกทีมของฉัน" })).toBeVisible();
  await expect(page.getByRole("link", { name: /พนักงาน อีทูอี/ })).toContainText("รอตรวจ 1");
  await expect(page.getByText("โดดเดี่ยว อีทูอี")).toHaveCount(0); // not a direct report
  await page.getByRole("link", { name: /พนักงาน อีทูอี/ }).click();
  await expect(page.getByRole("heading", { name: "พนักงาน อีทูอี" })).toBeVisible();
  const cards = page.getByTestId("report");
  await expect(cards.filter({ hasText: "first-in.pdf" }).getByText("ยืนยันแล้ว")).toBeVisible();
  await expect(cards.filter({ hasText: "gone-soon.pdf" }).getByText("ถอนแล้ว")).toBeVisible();
  await expect(cards.filter({ hasText: "second-in.pdf" }).getByRole("link", { name: "ไปตรวจ" })).toBeVisible();
  await expect(page.getByRole("button", { name: /ส่งเวอร์ชันใหม่|ถอน$/ })).toHaveCount(0); // read-only
});

test("people who are not managers get ไม่พบ on manager pages", async ({ page }) => {
  await signIn(page, "lonely");
  await page.goto("/reviews");
  await expect(page.getByText("ไม่พบ", { exact: true })).toBeVisible();
  await page.goto("/team");
  await expect(page.getByText("ไม่พบ", { exact: true })).toBeVisible();
  await expect(page.getByRole("link", { name: "รอตรวจ" })).toHaveCount(0);
});

test("a manager cannot open someone else's team member", async ({ page, playwright }) => {
  const hr = await apiAs(playwright, "hr");
  const users = await (await hr.get("/api/hr/users")).json();
  const lonely = users.find((u: { email: string }) => u.email === "lonely@e2e.test");
  await signIn(page, "manager");
  await page.goto(`/team/${lonely.id}`);
  await expect(page.getByText("ไม่พบ", { exact: true })).toBeVisible();
});

test("ids that are not uuids never reach the API: ไม่พบ", async ({ page }) => {
  await signIn(page, "manager");
  await page.goto("/reviews/not-a-uuid?report=../../hr/users");
  await expect(page.getByText("ไม่พบ", { exact: true })).toBeVisible();
  await page.goto("/team/..%2F..%2Fhr");
  await expect(page.getByText("ไม่พบ", { exact: true })).toBeVisible();
});

test("while /api/me is slow, someone who is not a manager sees nothing of the manager page", async ({ page }) => {
  await signIn(page, "lonely");
  let release!: () => void;
  const held = new Promise<void>((r) => (release = r));
  await page.route("**/api/me", async (route) => { await held; await route.continue(); });
  const team = page.waitForResponse("**/api/team");
  await page.goto("/team");
  await (await team).finished();
  await page.waitForTimeout(500); // long enough for the page's own data to render
  await expect(page.getByText("ยังไม่มีลูกทีม")).toBeHidden();
  release();
  await expect(page.getByText("ไม่พบ", { exact: true })).toBeVisible();
});

test("the result message is visible while /api/me is still pending", async ({ page }) => {
  await signIn(page, "manager");
  await page.evaluate(() => sessionStorage.setItem("flash", "ยืนยันรายงานแล้ว"));
  let release!: () => void;
  const held = new Promise<void>((r) => (release = r));
  await page.route("**/api/me", async (route) => { await held; await route.continue(); });
  await page.goto("/reviews");
  await expect(page.getByText("ยืนยันรายงานแล้ว")).toBeVisible();
  release();
});
