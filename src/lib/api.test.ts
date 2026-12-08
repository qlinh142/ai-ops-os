import { describe, expect, it } from "vitest";

import { attemptText, backupLabel, isoToLocalInput, localInputToIso, prettyName, updateBlockText } from "./api";

describe("backupLabel", () => {
  it("đổi giờ UTC trong tên file sang giờ Việt Nam", () => {
    expect(backupLabel("data-20261206-170500.db")).toContain("00:05");
    expect(backupLabel("data-20261206-170500.db")).toContain("7/12/26");
  });
  it("tên lạ giữ nguyên", () => {
    expect(backupLabel("khac.db")).toBe("khac.db");
  });
});

describe("attemptText", () => {
  const now = Date.parse("2026-12-06T15:00:00Z");
  it("báo số lần còn lại", () => {
    expect(attemptText({ kind: "wrong", attempts_left: 3, blocked_until: null }, "Mã PIN", now)).toBe(
      "Mã PIN không đúng. Còn 3 lần thử trước khi phải chờ.",
    );
  });
  it("báo thời gian chờ theo giây rồi phút", () => {
    expect(attemptText({ kind: "wrong", attempts_left: 0, blocked_until: "2026-12-06T15:00:30Z" }, "Mã PIN", now)).toContain("chờ 30 giây");
    expect(attemptText({ kind: "blocked", until: "2026-12-06T15:08:00Z" }, "Mã PIN", now)).toBe("Nhập sai nhiều lần. Chờ 8 phút rồi thử lại.");
  });
});

describe("updateBlockText", () => {
  it("cho cài khi không có bài đang hoặc sắp đăng", () => {
    expect(updateBlockText({ kind: "ok" })).toBeNull();
  });
  it("chặn khi đang đăng hoặc sắp đăng", () => {
    expect(updateBlockText({ kind: "publishing", count: 2 })).toContain("2 bài đang đăng");
    expect(updateBlockText({ kind: "scheduled_soon", count: 1 })).toContain("15 phút");
  });
});

describe("giờ Việt Nam ↔ UTC", () => {
  it("đổi qua lại", () => {
    expect(localInputToIso("2026-12-07T08:30")).toBe("2026-12-07T01:30:00Z");
    expect(isoToLocalInput("2026-12-07T01:30:00Z")).toBe("2026-12-07T08:30");
    expect(localInputToIso("")).toBeNull();
    expect(isoToLocalInput(null)).toBe("");
  });
});

describe("prettyName", () => {
  it("bỏ mã Drive và đuôi .mp4", () => {
    expect(prettyName("Ruza [1ZV2xJglPrnKYxWsUzyKxDsyiPkx86qX7].mp4")).toBe("Ruza");
    expect(prettyName("(Nữ) Lotteria MONO [1i5xk0tiF3KUn-jzn0I9GoQK7lRuWvh0r].mp4")).toBe("(Nữ) Lotteria MONO");
    expect(prettyName("Video [cảnh 1].MP4")).toBe("Video [cảnh 1]");
  });
});
