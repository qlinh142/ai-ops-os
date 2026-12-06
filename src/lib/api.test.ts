import { describe, expect, it } from "vitest";

import { backupLabel } from "./api";

describe("backupLabel", () => {
  it("đổi giờ UTC trong tên file sang giờ Việt Nam", () => {
    expect(backupLabel("data-20261206-170500.db")).toContain("00:05");
    expect(backupLabel("data-20261206-170500.db")).toContain("7/12/26");
  });
  it("tên lạ giữ nguyên", () => {
    expect(backupLabel("khac.db")).toBe("khac.db");
  });
});
