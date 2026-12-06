import { describe, expect, it } from "vitest";

import { isMp4Name, sourceKey } from "@/app/(app)/library/folder";
import { createUploadInput } from "@/server/domain/videos/schema";
import { canTransition, outcomeForError, TARGET_STATUSES, TRANSITIONS } from "@/server/domain/targets/state";
import { compatAll, facebookCompat, isVertical916, threadsCompat } from "@/shared/platforms/compat";
import { thumbnailKey, videoKey } from "@/server/storage/video-storage";

const vertical = { width: 1080, height: 1920 };

describe("tương thích nền tảng (P-011)", () => {
  it("nhận diện khung dọc 9:16", () => {
    expect(isVertical916(1080, 1920)).toBe(true);
    expect(isVertical916(1920, 1080)).toBe(false);
    expect(isVertical916(null, 1920)).toBe(false);
  });
  it("Facebook: dọc 9:16 trong 3–90 giây là Reels, đúng biên", () => {
    expect(facebookCompat({ durationMs: 90_000, ...vertical, sizeBytes: 1 }).format).toBe("reel");
    expect(facebookCompat({ durationMs: 3_000, ...vertical, sizeBytes: 1 }).format).toBe("reel");
  });
  it("Facebook: dài hơn 90 giây hoặc khung ngang thì thành video Page kèm lý do", () => {
    const long = facebookCompat({ durationMs: 90_500, ...vertical, sizeBytes: 1 });
    expect(long.format).toBe("video");
    expect(long.reasons[0]).toMatch(/1:31/);
    const wide = facebookCompat({ durationMs: 30_000, width: 1920, height: 1080, sizeBytes: 1 });
    expect(wide.format).toBe("video");
  });
  it("Facebook: dọc nhưng dưới 540×960 không phải Reels", () => {
    expect(facebookCompat({ durationMs: 30_000, width: 360, height: 640, sizeBytes: 1 }).format).toBe("video");
  });
  it("Threads: chặn video quá 5 phút hoặc quá 1 GB", () => {
    expect(threadsCompat({ durationMs: 300_000, ...vertical, sizeBytes: 1 }).status).toBe("ok");
    expect(threadsCompat({ durationMs: 300_001, ...vertical, sizeBytes: 1 }).status).toBe("blocked");
    expect(threadsCompat({ durationMs: 10_000, ...vertical, sizeBytes: 1024 ** 3 + 1 }).status).toBe("blocked");
  });
  it("trả đủ 4 nền tảng, cảnh báo khi chưa đọc được thời lượng", () => {
    const all = compatAll({ durationMs: null, width: null, height: null, sizeBytes: 10 });
    expect(all.map((c) => c.platform)).toEqual(["facebook", "instagram", "threads", "youtube"]);
    expect(all.find((c) => c.platform === "threads")?.status).toBe("warning");
  });
});

describe("state machine post_targets", () => {
  it("chỉ hệ thống được đưa bài vào publishing và ra kết quả", () => {
    expect(canTransition("scheduled", "publishing", "system")).toBe(true);
    expect(canTransition("scheduled", "publishing", "user")).toBe(false);
    expect(canTransition("publishing", "published", "user")).toBe(false);
  });
  it("needs_review không bao giờ tự quay lại scheduled", () => {
    expect(canTransition("needs_review", "scheduled", "system")).toBe(false);
    expect(canTransition("needs_review", "scheduled", "user")).toBe(true);
  });
  it("publishing không quay lại scheduled trực tiếp (không retry mù)", () => {
    for (const by of ["user", "system"] as const) expect(canTransition("publishing", "scheduled", by)).toBe(false);
  });
  it("published là trạng thái cuối", () => {
    for (const to of TARGET_STATUSES) for (const by of ["user", "system"] as const) {
      expect(canTransition("published", to, by)).toBe(false);
    }
  });
  it("bảng chuyển khớp tài liệu (9 bước)", () => {
    expect(TRANSITIONS).toHaveLength(9);
  });
  it("lỗi sau mốc đăng → needs_review, trừ khi nền tảng từ chối rõ ràng", () => {
    expect(outcomeForError({ publishRequested: false, definitiveRejection: false })).toBe("failed");
    expect(outcomeForError({ publishRequested: true, definitiveRejection: false })).toBe("needs_review");
    expect(outcomeForError({ publishRequested: true, definitiveRejection: true })).toBe("failed");
  });
});

describe("thư mục kho trên máy (P-012)", () => {
  it("chỉ nhận file .mp4, bỏ file ẩn", () => {
    expect(isMp4Name("Review.MP4")).toBe(true);
    expect(isMp4Name("clip.mov")).toBe(false);
    expect(isMp4Name("._clip.mp4")).toBe(false);
  });
  it("khóa so khớp với bản cloud chuẩn hóa thời gian", () => {
    expect(sourceKey("a/b.mp4", 10, "2026-12-01T00:00:00Z")).toBe(sourceKey("a/b.mp4", 10, "2026-12-01T00:00:00.000Z"));
    expect(sourceKey("a/b.mp4", 10, "2026-12-01T00:00:00Z")).not.toBe(sourceKey("a/b.mp4", 11, "2026-12-01T00:00:00Z"));
  });
});

describe("đầu vào upload video (P-010)", () => {
  const ok = {
    fileName: "clip.mp4",
    sizeBytes: 10,
    mimeType: "video/mp4",
    durationMs: 1000,
    width: 1080,
    height: 1920,
    sourcePath: "a/clip.mp4",
    sourceModifiedAt: "2026-12-01T00:00:00.000Z",
  };
  it("nhận MP4 hợp lệ, mặc định có ảnh thu nhỏ", () => {
    expect(createUploadInput.parse(ok).withThumbnail).toBe(true);
  });
  it("từ chối định dạng khác MP4", () => {
    expect(createUploadInput.safeParse({ ...ok, mimeType: "video/quicktime" }).success).toBe(false);
    expect(createUploadInput.safeParse({ ...ok, fileName: "clip.mov" }).success).toBe(false);
  });
  it("từ chối dung lượng không dương", () => {
    expect(createUploadInput.safeParse({ ...ok, sizeBytes: 0 }).success).toBe(false);
  });
  it("key lưu trữ an toàn, không nhận id lạ", () => {
    const id = "123e4567-e89b-12d3-a456-426614174000";
    expect(videoKey(id, new Date(Date.UTC(2026, 11, 6)))).toBe(`videos/2026/12/${id}.mp4`);
    expect(thumbnailKey(id)).toBe(`thumbnails/${id}.jpg`);
    expect(() => videoKey("../../etc/passwd")).toThrow();
  });
});
