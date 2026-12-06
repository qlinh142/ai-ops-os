/**
 * Giới hạn của từng nền tảng. MỌI giá trị ở đây phải khớp một dòng trong bảng
 * ADR-V1-08 của docs/DECISIONS.md (nguồn, phiên bản API, ngày kiểm). Đổi giá trị
 * thì sửa bảng đó trong cùng PR. Không hard-code giới hạn ở chỗ khác.
 */
export const LIMITS_VERIFIED_ON = "2026-12-06";

export const FACEBOOK = {
  graphVersion: "v26.0",
  // ADR-V1-08: Facebook · Thời lượng Reels · Reels Publishing API
  reelMinSeconds: 3,
  reelMaxSeconds: 90,
  // ADR-V1-08: Facebook · Tỉ lệ Reels 9:16, tối thiểu 540x960
  reelMinWidth: 540,
  reelMinHeight: 960,
  // ADR-V1-08: Facebook · 30 bài API / Page / 24 giờ cuộn
  postsPer24h: 30,
} as const;

export const INSTAGRAM = {
  graphVersion: "v26.0",
  // ADR-V1-08: Instagram · Caption ≤ 2.200 ký tự (kiểm lại bằng đăng thử ở B5)
  captionMaxChars: 2200,
  // ADR-V1-08: Instagram · ≤ 5 hashtag (áp từ 12/2025)
  maxHashtags: 5,
  // ADR-V1-08: Instagram · 100 bài API / 24 giờ (đọc giá trị thật từ content_publishing_limit)
  postsPer24h: 100,
  // ADR-V1-08: Instagram · container hết hạn sau 24 giờ
  containerTtlHours: 24,
} as const;

export const THREADS = {
  apiVersion: "v1.0",
  // ADR-V1-08: Threads · Text ≤ 500 ký tự, emoji tính theo byte UTF-8
  textMaxChars: 500,
  // ADR-V1-08: Threads · ≤ 5 link khác nhau
  maxLinks: 5,
  // ADR-V1-08: Threads · topic tag 1–50 ký tự, không có "." hay "&"
  topicTagMinChars: 1,
  topicTagMaxChars: 50,
  // ADR-V1-08: Threads · video ≤ 5 phút, ≤ 1 GB
  videoMaxSeconds: 5 * 60,
  videoMaxBytes: 1024 * 1024 * 1024,
  // ADR-V1-08: Threads · 250 bài / 24 giờ
  postsPer24h: 250,
} as const;

export const YOUTUBE = {
  apiVersion: "v3",
  // ADR-V1-08: YouTube · Title ≤ 100, Description ≤ 5.000, Tags ≤ 500 ký tự tổng
  titleMaxChars: 100,
  descriptionMaxChars: 5000,
  tagsMaxChars: 500,
  // ADR-V1-08: YouTube · 100 lần videos.insert / ngày / project
  uploadsPerDay: 100,
} as const;

export const PLATFORMS = ["facebook", "instagram", "threads", "youtube"] as const;
export type Platform = (typeof PLATFORMS)[number];
