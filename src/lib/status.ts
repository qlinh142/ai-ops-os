import type { TargetStatus } from "./api";

/**
 * Nhãn và màu trạng thái dùng chung (style.md, P-068): brand chỉ cho nút/điều hướng; xanh lá = đã đăng;
 * info = chờ/đang đăng; vàng = cần kiểm tra hoặc lỡ giờ; đỏ = lỗi; xám = nháp.
 */
export const STATUS_BADGE: Record<TargetStatus | "draft" | "missed", [string, string]> = {
  draft: ["bg-line text-mute", "Nháp có giờ"],
  scheduled: ["bg-info-soft text-info", "Chờ đăng"],
  publishing: ["bg-info-soft text-info", "Đang đăng…"],
  published: ["bg-ok-soft text-ok", "Đã đăng"],
  failed: ["bg-bad-soft text-bad", "Lỗi, chưa đăng"],
  needs_review: ["bg-warn-soft text-warn", "Cần kiểm tra"],
  missed: ["bg-warn-soft text-warn", "Lỡ giờ"],
};
