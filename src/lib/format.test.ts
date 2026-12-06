import { describe, expect, it } from "vitest";

import { formatBytes, formatDuration, formatShape } from "./format";

describe("format", () => {
  it("thời lượng", () => {
    expect(formatDuration(null)).toBe("--:--");
    expect(formatDuration(2_000)).toBe("0:02");
    expect(formatDuration(90_400)).toBe("1:30");
    expect(formatDuration(3_725_000)).toBe("1:02:05");
  });
  it("dung lượng dùng dấu phẩy thập phân", () => {
    expect(formatBytes(2_487)).toBe("2 KB");
    expect(formatBytes(15 * 1024 * 1024 + 512 * 1024)).toBe("15,5 MB");
    expect(formatBytes(1.5 * 1024 * 1024 * 1024)).toBe("1,50 GB");
  });
  it("khung hình", () => {
    expect(formatShape(1080, 1920)).toBe("1080×1920 · dọc");
    expect(formatShape(1920, 1080)).toBe("1920×1080 · ngang");
    expect(formatShape(null, 1080)).toBe("chưa rõ khung hình");
  });
});
