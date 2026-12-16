import { describe, expect, it } from "vitest";
import { isUuid } from "@/lib/uuid";

describe("isUuid", () => {
  it("accepts a uuid", () => expect(isUuid("0f4eb93a-1b2c-4d5e-8f90-123456789abc")).toBe(true));
  it("rejects anything that could change the API path", () => {
    for (const bad of ["", "../../hr/users", "abc", "0f4eb93a-1b2c-4d5e-8f90-123456789abc/x", "0f4eb93a-1b2c-4d5e-8f90-123456789abc?x=1", null, undefined]) expect(isUuid(bad)).toBe(false);
  });
});
