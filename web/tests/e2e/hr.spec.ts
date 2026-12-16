import { expect, test, type APIRequestContext, type Page } from "@playwright/test";
import { apiAs, pdf, reseed, signIn } from "./fixtures";

// The tests build on each other's data; a failure must stop the file instead of restarting the worker and re-seeding.
test.describe.configure({ mode: "serial" });
test.beforeAll(reseed);

type U = { id: string; email: string; name: string; active: boolean };
const users = async (hr: APIRequestContext): Promise<U[]> => (await hr.get("/api/hr/users?includeInactive=true")).json();
const idOf = async (hr: APIRequestContext, email: string) => (await users(hr)).find((u) => u.email === email)!.id;
// Anchored: a manager's name also appears in the manager column of their reports' rows.
const tr = (page: Page, name: string) => page.getByRole("row", { name: new RegExp(`^${name}`) });

test("HR menu has the three HR links and no search; non-HR gets ไม่พบ", async ({ page }) => {
  await signIn(page, "hr");
  const nav = page.getByRole("navigation", { name: "เมนูหลัก" });
  await expect(nav.getByRole("link", { name: "พนักงาน", exact: true })).toBeVisible();
  await expect(nav.getByRole("link", { name: "จัดการพนักงาน" })).toBeVisible();
  await expect(nav.getByRole("link", { name: "จัดการแผนก" })).toBeVisible();
  await expect(nav.getByRole("link", { name: /ค้นหา/ })).toHaveCount(0);
  await page.context().clearCookies();
  await signIn(page, "employee");
  for (const p of ["/hr/people", "/hr/users", "/hr/departments"]) {
    await page.goto(p);
    await expect(page.getByText("ไม่พบ", { exact: true })).toBeVisible();
  }
});

test("people table: sorted by name, the pending/rejected columns, no confirmed count, no sortable headers", async ({ page, playwright }) => {
  const emp = await apiAs(playwright, "employee");
  const mgr = await apiAs(playwright, "manager");
  const rej = await (await emp.post("/api/reports", { multipart: pdf("rej.pdf") })).json();
  await mgr.post(`/api/versions/${rej.versionId}/reject`, { data: { comment: "ขอเอกสารแนบเพิ่มเติม" } });
  const ok = await (await emp.post("/api/reports", { multipart: pdf("ok.pdf") })).json();
  await mgr.post(`/api/versions/${ok.versionId}/confirm`);
  await emp.post("/api/reports", { multipart: pdf("pend.pdf") });

  await signIn(page, "hr");
  await page.goto("/hr/people");
  await expect(page.getByRole("heading", { name: "พนักงาน", exact: true })).toBeVisible();
  const heads = page.getByRole("columnheader");
  await expect(heads).toHaveText([/ชื่อ/, /แผนก/, /หัวหน้า/, /ค้างรอยืนยัน/, /ถูกปฏิเสธ ยังไม่ส่งใหม่/]);
  await expect(heads.getByRole("button")).toHaveCount(0); // not sortable
  await expect(page.getByText("ไว้ตามหัวหน้า ไม่ใช่ตัวชี้วัดผลงาน").first()).toBeVisible();
  const names = await page.getByRole("row").getByRole("link").allTextContents();
  expect(names.length).toBeGreaterThanOrEqual(5);
  const hr = await apiAs(playwright, "hr");
  const order = ((await (await hr.get("/api/hr/people")).json()) as { name: string }[]).map((p) => p.name);
  expect(names).toEqual(order); // the backend's name order, untouched
  const e = tr(page, "พนักงาน อีทูอี");
  await expect(e).toContainText("หัวหน้า อีทูอี");
  await expect(e).toContainText("1 รายการ (นานสุด 0 วัน)"); // pending
  await expect(e.getByRole("cell").nth(4)).toContainText("1 รายการ (นานสุด 0 วัน)"); // rejected
  const none = tr(page, "โดดเดี่ยว อีทูอี").getByRole("cell").nth(3);
  await expect(none).toHaveText(/-$/); // "-" (the hidden mobile label may precede it), never "0"
  await expect(none).not.toContainText("รายการ");
  await expect(page.getByRole("table").getByText(/ยืนยันแล้ว/)).toHaveCount(0); // no confirmed count in the table
});

test("department filter, name box and inactive toggle narrow the table", async ({ page, playwright }) => {
  const hr = await apiAs(playwright, "hr");
  const dept = await (await hr.post("/api/hr/departments", { data: { name: "แผนกกรอง" } })).json();
  await hr.post("/api/hr/users", { data: { email: "filter@e2e.test", name: "สมหมาย กรอง", role: "employee", departmentId: dept.id } });
  const gone = await (await hr.post("/api/hr/users", { data: { email: "gone@e2e.test", name: "สมศรี เลิกงาน", role: "employee", departmentId: dept.id } })).json();
  await hr.patch(`/api/hr/users/${gone.id}`, { data: { active: false } });

  await signIn(page, "hr");
  await page.goto("/hr/people");
  await page.getByLabel("แผนก").selectOption({ label: "แผนกกรอง" });
  await expect(tr(page, "สมหมาย กรอง")).toBeVisible();
  await expect(tr(page, "พนักงาน อีทูอี")).toHaveCount(0);
  await expect(tr(page, "สมศรี เลิกงาน")).toHaveCount(0); // inactive hidden
  await page.getByLabel("รวมคนที่ปิดบัญชี").check();
  await expect(tr(page, "สมศรี เลิกงาน")).toContainText("ปิดบัญชี");
  await page.getByLabel("ค้นหาชื่อพนักงาน").fill("สมหมาย");
  await expect(tr(page, "สมศรี เลิกงาน")).toHaveCount(0);
  await expect(tr(page, "สมหมาย กรอง")).toBeVisible();
});

test("portfolio shows only confirmed work, the chase bar, and the PDF inline", async ({ page }) => {
  await signIn(page, "hr");
  await page.goto("/hr/people");
  await page.getByRole("link", { name: "พนักงาน อีทูอี" }).click();
  await expect(page.getByRole("heading", { name: "พนักงาน อีทูอี" })).toBeVisible();
  await expect(page.getByTestId("chase-pending")).toContainText("1 รายการ (นานสุด 0 วัน)");
  await expect(page.getByTestId("chase-rejected")).toContainText("1 รายการ (นานสุด 0 วัน)");
  await expect(page.getByTestId("chase-pending")).toContainText("ค้างรอยืนยัน");
  await expect(page.getByTestId("chase-rejected")).toContainText("ถูกปฏิเสธ ยังไม่ส่งใหม่");
  const cards = page.getByTestId("report");
  await expect(cards).toHaveCount(1);
  await expect(cards.first()).toContainText("ok.pdf");
  await expect(page.getByText("rej.pdf")).toHaveCount(0);
  await expect(page.getByText("ขอเอกสารแนบเพิ่มเติม")).toHaveCount(0); // rejection feedback stays private
  await expect(page.getByRole("button", { name: /^ยืนยัน$|^ปฏิเสธ$/ })).toHaveCount(0); // HR cannot decide
  // the first confirmed report is already open on the right, no click needed
  await expect(page.locator("iframe")).toHaveAttribute("src", /\/api\/versions\/[0-9a-f-]+\/file\?inline=1/);
  await expect(page.getByRole("link", { name: "เปิดในแท็บใหม่ / ดาวน์โหลด" }).first()).toHaveAttribute("target", "_blank");
});

test("users list warns about a person without a manager", async ({ page }) => {
  await signIn(page, "hr");
  await page.goto("/hr/users");
  await expect(page.getByRole("heading", { name: "จัดการพนักงาน" })).toBeVisible();
  await expect(tr(page, "โดดเดี่ยว อีทูอี")).toContainText("ยังไม่มีหัวหน้า");
  await expect(tr(page, "พนักงาน อีทูอี")).not.toContainText("ยังไม่มีหัวหน้า");
});

test("add employee shows the temporary password once", async ({ page }) => {
  await signIn(page, "hr");
  await page.goto("/hr/users");
  await page.getByRole("button", { name: "เพิ่มพนักงาน" }).click();
  const form = page.getByRole("dialog");
  await form.getByLabel(/อีเมล/).fill("new@e2e.test");
  await form.getByLabel(/ชื่อ-นามสกุล/).fill("สมปอง ใหม่");
  await form.getByRole("button", { name: "สร้างบัญชี" }).click();
  const pw = page.getByTestId("temp-password");
  await expect(pw).toBeVisible();
  await expect(page.getByText("แสดงครั้งเดียว ปิดแล้วดูอีกไม่ได้")).toBeVisible();
  const secret = (await pw.textContent())!.trim();
  expect(secret.length).toBeGreaterThanOrEqual(12);
  const close = page.getByRole("dialog").getByRole("button", { name: "ปิดหน้าต่าง", exact: true }).last();
  await expect(page.getByRole("button", { name: "ปิดหน้าต่าง", exact: true }).last()).toBeDisabled(); // not before acknowledging
  await page.getByLabel("รับทราบและคัดลอกรหัสผ่านเก็บไว้แล้ว").check();
  await page.getByRole("button", { name: "ปิดหน้าต่าง", exact: true }).last().click();
  await expect(tr(page, "สมปอง ใหม่")).toBeVisible();
  await expect(page.locator("body")).not.toContainText(secret);
  void close;
});

test("duplicate email and manager cycle show clear messages", async ({ page }) => {
  await signIn(page, "hr");
  await page.goto("/hr/users");
  await page.getByRole("button", { name: "เพิ่มพนักงาน" }).click();
  const add = page.getByRole("dialog");
  await add.getByLabel(/อีเมล/).fill("emp@e2e.test");
  await add.getByLabel(/ชื่อ-นามสกุล/).fill("ซ้ำ ซ้ำ");
  await add.getByRole("button", { name: "สร้างบัญชี" }).click();
  await expect(add.getByText("อีเมลนี้มีผู้ใช้แล้ว")).toBeVisible();
  await add.getByRole("button", { name: "ยกเลิก" }).click();

  await tr(page, "หัวหน้า อีทูอี").getByRole("button", { name: "แก้ไข" }).click();
  const edit = page.getByRole("dialog");
  await expect(edit.getByText("การเปลี่ยนหัวหน้าจะมีผลต่อผู้มีสิทธิ์เห็นและยืนยันรายงานของพนักงานคนนี้ทันที")).toBeVisible();
  await edit.getByLabel(/หัวหน้า/).selectOption({ label: "พนักงาน อีทูอี" });
  await edit.getByRole("button", { name: "บันทึกการแก้ไข" }).click();
  await expect(edit.getByText("ตั้งหัวหน้าแบบนี้ไม่ได้ เพราะจะวนกลับมาที่คนเดิม")).toBeVisible();
});

test("reset password asks first, then shows a new one-time password", async ({ page }) => {
  await signIn(page, "hr");
  await page.goto("/hr/users");
  await tr(page, "โดดเดี่ยว อีทูอี").getByRole("button", { name: "รีเซ็ตรหัสผ่าน" }).click();
  await expect(page.getByTestId("temp-password")).toHaveCount(0);
  const confirm = page.getByRole("dialog");
  await expect(confirm.getByText("ให้ออกจากระบบทุกอุปกรณ์")).toBeVisible();
  await confirm.getByRole("button", { name: "ยืนยัน", exact: true }).click();
  await expect(page.getByTestId("temp-password")).toBeVisible();
});

test("departments: add, duplicate, rename, delete empty; non-empty cannot be deleted", async ({ page }) => {
  await signIn(page, "hr");
  await page.goto("/hr/departments");
  await expect(page.getByText("แผนกเป็นป้ายจัดกลุ่มและตัวกรองเท่านั้น ไม่มีผลต่อสิทธิ์")).toBeVisible();
  await page.getByLabel("ชื่อแผนกใหม่").fill("แผนกลบ");
  await page.getByRole("button", { name: "เพิ่มแผนก" }).click();
  const li = (n: string) => page.getByTestId("department").filter({ hasText: n });
  await expect(li("แผนกลบ")).toContainText("จำนวนสมาชิก: 0 คน");
  await page.getByLabel("ชื่อแผนกใหม่").fill("แผนกลบ");
  await page.getByRole("button", { name: "เพิ่มแผนก" }).click();
  await expect(page.getByText("ชื่อแผนกนี้มีอยู่แล้ว")).toBeVisible();

  await li("แผนกลบ").getByRole("button", { name: "เปลี่ยนชื่อ" }).click();
  await page.getByRole("dialog").getByLabel("ชื่อแผนกใหม่").fill("แผนกลบสอง");
  await page.getByRole("dialog").getByRole("button", { name: "บันทึก" }).click();
  await expect(li("แผนกลบสอง")).toBeVisible();

  const full = li("แผนกกรอง");
  await expect(full).toContainText("ลบไม่ได้ เนื่องจากยังมีสมาชิกอยู่ในแผนก");
  await expect(full.getByRole("button", { name: "ลบ", exact: true })).toBeDisabled();
  await expect(full.getByRole("link", { name: "ดูรายชื่อสมาชิก" })).toHaveAttribute("href", /\/hr\/users\?department=/);

  await li("แผนกลบสอง").getByRole("button", { name: "ลบ", exact: true }).click();
  await page.getByRole("dialog").getByRole("button", { name: "ยืนยันการลบ" }).click();
  await expect(li("แผนกลบสอง")).toHaveCount(0);
});

test("HR cannot deactivate or demote themselves", async ({ page }) => {
  await signIn(page, "hr");
  await page.goto("/hr/users");
  const me = tr(page, "ฮาร์ อีทูอี");
  await expect(me.getByRole("button", { name: "ปิดบัญชี" })).toBeDisabled(); // as in the mockup; the backend refuses it too (SELF_DEACTIVATE)
  await me.getByRole("button", { name: "แก้ไข" }).click();
  await page.getByRole("dialog").getByLabel(/บทบาท/).selectOption("employee");
  await page.getByRole("dialog").getByRole("button", { name: "บันทึกการแก้ไข" }).click();
  await expect(page.getByText("ลดสิทธิ์ตัวเองจาก HR ไม่ได้")).toBeVisible();
});

test("deactivating a manager warns about the team and lets HR assign a new manager", async ({ page, playwright }) => {
  const hr = await apiAs(playwright, "hr");
  const managerId = await idOf(hr, "manager@e2e.test");
  const subs = ((await (await hr.get(`/api/hr/users/${managerId}/subordinates`)).json()) as U[]).filter((u) => u.active);
  expect(subs.length).toBeGreaterThan(0);

  await signIn(page, "hr");
  await page.goto("/hr/users");
  await tr(page, "หัวหน้า อีทูอี").getByRole("button", { name: "ปิดบัญชี" }).click();
  const confirm = page.getByRole("dialog");
  await expect(confirm.getByText("ผู้ใช้จะถูกให้ออกจากระบบทันทีและเข้าสู่ระบบไม่ได้")).toBeVisible();
  await confirm.getByRole("button", { name: "ยืนยัน", exact: true }).click();
  await expect(page.getByText(`ลูกทีม ${subs.length} คนไม่มีคนยืนยันรายงาน`)).toBeVisible();
  await page.getByRole("button", { name: "ดูรายชื่อลูกทีมและกำหนดหัวหน้าใหม่" }).click();
  const dialog = page.getByRole("dialog");
  for (const s of subs) await dialog.getByLabel(`หัวหน้าใหม่ของ ${s.name}`).selectOption({ label: "ฮาร์ อีทูอี" });
  await dialog.getByRole("button", { name: "บันทึกหัวหน้าใหม่" }).click();
  await expect(page.getByText(`ลูกทีม ${subs.length} คนไม่มีคนยืนยันรายงาน`)).toHaveCount(0);
  const left = ((await (await hr.get(`/api/hr/users/${managerId}/subordinates`)).json()) as U[]).filter((u) => u.active);
  expect(left).toHaveLength(0);
});
