/**
 * BẢN MẪU GIAO DIỆN (chỉ có trong bản demo trình duyệt, bật bằng VITE_PROTOTYPE=1).
 * Dữ liệu mẫu để chủ dự án xem luồng Soạn bài / Hàng đợi / Tài khoản trước khi làm phần thật (D3–D6).
 * Luật cắt caption ở đây chỉ để minh họa; bản thật nằm trong lõi Rust và shared/platform-limits.json.
 */
export type Platform = "facebook" | "instagram" | "threads" | "youtube";
export const PLATFORMS: Platform[] = ["facebook", "instagram", "threads", "youtube"];
export const NAME: Record<Platform, string> = { facebook: "Facebook", instagram: "Instagram", threads: "Threads", youtube: "YouTube" };

export type Status = "draft" | "scheduled" | "publishing" | "published" | "failed" | "needs_review";
export const STATUS_LABEL: Record<Status, string> = {
  draft: "Nháp",
  scheduled: "Đã lên lịch",
  publishing: "Đang đăng",
  published: "Đã đăng",
  failed: "Lỗi",
  needs_review: "Cần kiểm",
};
export const STATUS_STYLE: Record<Status, string> = {
  draft: "bg-[#eee9df] text-[#5c574f]",
  scheduled: "bg-[#e7eefb] text-[#2d5fb8]",
  publishing: "bg-[#fbeee6] text-[#c96442]",
  published: "bg-ok-soft text-ok",
  failed: "bg-bad-soft text-bad",
  needs_review: "bg-warn-soft text-warn",
};

export type Target = {
  id: number;
  video: string;
  platform: Platform;
  at: string; // "2026-12-07T09:00"
  status: Status;
  url?: string;
  error?: string;
  missed?: boolean;
};

export type Account = { platform: Platform; name: string | null; expires: string | null };

export type PostingSettings = {
  perDay: Record<Platform, number>;
  gapHours: number;
  from: string;
  to: string;
  missed: "manual" | "shift";
};

export const SAMPLE_CAPTIONS: Record<string, string> = {
  "Review son môi tháng 12.mp4":
    "Review 5 cây son đỏ hot nhất tháng 12 🎄\nMàu nào lên môi đẹp nhất? Xem tới cuối để biết cây son mình chọn đi tiệc Noel.\nMua tại shop: https://shop.example.vn/son\n#review #sonmoi #noel #makeup #lamdep #giangsinh #tet",
  "Unbox quà Noel.mp4": "Mở hộp quà Noel bí mật 🎁 Bên trong có gì?\n#unbox #noel #quatang",
  "Khuyến mãi cuối tuần.mp4": "Cuối tuần giảm 30% toàn bộ son và kem nền. Chỉ 2 ngày 13–14/12!\nhttps://shop.example.vn/sale\n#sale #khuyenmai",
};

export const MAX = { igHashtags: 5, threadsChars: 500, ytTitle: 100 };

/** Minh họa cách một caption chung được điều chỉnh cho từng nền tảng (P-014). */
export function adapt(caption: string) {
  const lines = caption.split("\n");
  const firstLine = (lines[0] ?? "").trim();
  const tags = caption.match(/#[\p{L}\p{N}_]+/gu) ?? [];
  const extraTags = tags.slice(MAX.igHashtags);
  let ig = caption;
  for (const t of extraTags) ig = ig.replace(new RegExp(`\\s*${t}(?![\\p{L}\\p{N}_])`, "u"), "");
  const threadsLen = [...caption].length;
  return {
    youtubeTitle: firstLine.slice(0, MAX.ytTitle),
    youtubeTitleCut: firstLine.length > MAX.ytTitle,
    instagram: ig,
    igDropped: extraTags,
    threadsLen,
    threadsTooLong: threadsLen > MAX.threadsChars,
  };
}

export function fmtTime(at: string): string {
  const [d, t] = at.split("T");
  const [, m, day] = (d ?? "").split("-");
  return `${t} · ${day}/${m}`;
}
