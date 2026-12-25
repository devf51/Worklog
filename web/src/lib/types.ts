import type { Status } from "@/components/status-badge";

export type Version = { id: string; versionNo: number; fileName: string; status: Status; uploadedAt: string; reviewedAt: string | null; reviewComment: string | null; reviewerName: string | null };
export type ReportRow = { reportId: string; latest: Version; latestConfirmed: Version | null };
export type Me = { id: string; name: string; role: "employee" | "hr"; isManager: boolean; hasManager: boolean; pendingReviewCount: number; mustChangePassword: boolean };
export type PendingRow = { versionId: string; reportId: string; ownerId: string; ownerName: string; versionNo: number; fileName: string; uploadedAt: string; previousRejection: string | null };
export type PersonRow = { id: string; name: string; departmentName: string | null; managerName: string | null; pendingCount: number; pendingOldestDays: number | null; rejectedCount: number; rejectedOldestDays: number | null; active: boolean };
export type UserRow = { id: string; email: string; name: string; role: "employee" | "hr"; departmentId: string | null; departmentName: string | null; managerId: string | null; managerName: string | null; active: boolean };
export type Department = { id: string; name: string; memberCount: number };

/** Cursors for the paged lists. */
export const byId = (row: { id: string }) => row.id;
export const byVersionId = (row: PendingRow) => row.versionId;
