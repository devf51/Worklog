/** Backend `error` codes -> the Thai messages of the UX/UI spec (3.4). Unknown codes fall back to a generic retry message. */
const TEXT: Record<string, string> = {
  NOT_PDF: "ไฟล์ต้องเป็น PDF",
  TOO_LARGE: "ไฟล์ใหญ่เกิน 20 MB",
  INVALID: "ข้อมูลไม่ครบหรือไม่ถูกต้อง",
  NOT_PENDING: "รายการนี้ถูกดำเนินการไปแล้ว",
  COMMENT_TOO_SHORT: "ข้อเสนอแนะสั้นเกินไป ต้องอย่างน้อย 10 ตัวอักษร",
  WRONG_CURRENT: "รหัสผ่านปัจจุบันไม่ถูกต้อง",
  PASSWORD_TOO_SHORT: "รหัสผ่านใหม่ต้องยาวอย่างน้อย 12 ตัวอักษร",
  SAME_AS_OLD: "รหัสผ่านใหม่ต้องไม่ซ้ำรหัสเดิม",
  EMAIL_TAKEN: "อีเมลนี้มีผู้ใช้แล้ว",
  MANAGER_CYCLE: "ตั้งหัวหน้าแบบนี้ไม่ได้ เพราะจะวนกลับมาที่คนเดิม",
  SELF_DEACTIVATE: "ปิดบัญชีตัวเองไม่ได้",
  SELF_DEMOTE: "ลดสิทธิ์ตัวเองจาก HR ไม่ได้",
  DEPARTMENT_NAME_TAKEN: "ชื่อแผนกนี้มีอยู่แล้ว",
  DEPARTMENT_NOT_EMPTY: "ลบแผนกที่ยังมีพนักงานไม่ได้ ต้องย้ายคนออกก่อน",
  NOT_FOUND: "ไม่พบข้อมูลหรือรายการที่คุณต้องการ",
};

export const GENERIC_ERROR = "ทำรายการไม่สำเร็จ ลองอีกครั้งในอีกสักครู่";

export async function errorText(res: Response): Promise<string> {
  const code = (await res.json().catch(() => ({}))).error;
  return TEXT[code] ?? GENERIC_ERROR;
}
