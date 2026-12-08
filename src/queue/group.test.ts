import { describe, expect, it } from "vitest";

import type { QueueItem } from "../lib/api";
import { groupByPost, isAttention } from "./QueueScreen";

const item = (post: string, target: string, over: Partial<QueueItem> = {}): QueueItem => ({
  target_id: target,
  post_id: post,
  video_file_name: `${post}.mp4`,
  platform: "facebook",
  account_name: "Page",
  status: "scheduled",
  scheduled_at: "2026-12-09T02:00:00Z",
  published_at: null,
  external_url: null,
  error_message: null,
  caption: "",
  title: null,
  missed: false,
  ...over,
});

describe("Hàng đợi gom theo bài (UX_GUIDE mục 7)", () => {
  it("gom lượt đăng cùng bài, giữ thứ tự và từng lượt riêng", () => {
    const g = groupByPost([item("a", "1"), item("b", "2"), item("a", "3", { platform: "threads", status: "failed" })]);
    expect(g.map((x) => x.map((i) => i.target_id))).toEqual([["1", "3"], ["2"]]);
  });

  it("chỉ lượt lỗi, chưa rõ kết quả hoặc lỡ giờ là cần xử lý", () => {
    expect(isAttention(item("a", "1", { status: "failed" }))).toBe(true);
    expect(isAttention(item("a", "1", { status: "needs_review" }))).toBe(true);
    expect(isAttention(item("a", "1", { missed: true }))).toBe(true);
    expect(isAttention(item("a", "1"))).toBe(false);
    expect(isAttention(item("a", "1", { status: "published" }))).toBe(false);
  });
});
