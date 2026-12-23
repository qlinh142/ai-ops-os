import { describe, expect, it } from "vitest";

import type { Account, SyncConflict } from "./api";
import { accountProblems, show, vnDay } from "./operator";

const acc = (platform: Account["platform"], exp: string | null, enabled = true): Account => ({
  id: platform,
  platform,
  external_account_id: "x",
  display_name: platform,
  enabled,
  token_expires_at: exp,
  connected_at: "2026-12-01T00:00:00Z",
  login_name: null,
});

describe("accountProblems", () => {
  const now = Date.parse("2026-12-08T12:00:00Z");
  it("hết hạn là lỗi, dưới 7 ngày là cảnh báo, tắt hoặc không hạn thì bỏ qua", () => {
    const r = accountProblems(
      [acc("threads", "2026-12-08T11:00:00Z"), acc("instagram", "2026-12-10T00:00:00Z"), acc("youtube", null), acc("facebook", "2026-12-01T00:00:00Z", false)],
      now,
    );
    expect(r.bad).toEqual(["Threads"]);
    expect(r.soon).toEqual(["Instagram"]);
  });
});

describe("vnDay", () => {
  it("tính ngày theo giờ Việt Nam", () => {
    // 23:30 giờ VN ngày 8 và 00:30 giờ VN ngày 9 khác ngày.
    expect(vnDay("2026-12-08T16:30:00Z")).not.toBe(vnDay("2026-12-08T17:30:00Z"));
    expect(vnDay("2026-12-08T01:00:00Z")).toBe(vnDay("2026-12-08T16:59:00Z"));
  });
});

describe("show", () => {
  const c = (field: SyncConflict["field"]): SyncConflict => ({
    post_id: "p",
    video_file_name: "a.mp4",
    field,
    field_label: "",
    app_value: null,
    file_value: null,
    scheduled: false,
    detected_at: "",
  });
  it("hiện nền tảng, giờ và giá trị trống dễ đọc", () => {
    expect(show(c("platforms"), '["threads","youtube"]')).toBe("Threads, YouTube");
    expect(show(c("caption"), "")).toBe("(trống)");
    expect(show(c("planned_at"), "2026-12-08T02:00:00Z")).toContain("09:00");
  });
});
