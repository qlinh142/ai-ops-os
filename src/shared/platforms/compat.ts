import { FACEBOOK, type Platform, THREADS } from "@/shared/platforms/limits";

/**
 * Huy hiệu tương thích của một video với từng nền tảng (P-011).
 * Chỉ dựa trên metadata đọc được (thời lượng, kích thước, dung lượng). Nền tảng
 * vẫn tự kiểm khi đăng; đây là gợi ý sớm cho người dùng, không phải bảo đảm.
 */
export type VideoFacts = {
  durationMs: number | null;
  width: number | null;
  height: number | null;
  sizeBytes: number;
};

export type CompatStatus = "ok" | "warning" | "blocked";
export type Compat = {
  platform: Platform;
  status: CompatStatus;
  format: "reel" | "video";
  reasons: string[];
};

const VERTICAL_9_16 = 16 / 9;

export function isVertical916(width: number | null, height: number | null): boolean {
  if (!width || !height) return false;
  return Math.abs(height / width - VERTICAL_9_16) <= 0.02;
}

function fmtSeconds(ms: number): string {
  const total = Math.round(ms / 1000);
  return `${Math.floor(total / 60)}:${String(total % 60).padStart(2, "0")}`;
}

export function facebookCompat(v: VideoFacts): Compat {
  const reasons: string[] = [];
  if (v.durationMs === null) {
    return { platform: "facebook", status: "warning", format: "video", reasons: ["Chưa đọc được thời lượng video."] };
  }
  const seconds = v.durationMs / 1000;
  const reelByLength = seconds >= FACEBOOK.reelMinSeconds && seconds <= FACEBOOK.reelMaxSeconds;
  const reelByShape =
    isVertical916(v.width, v.height) &&
    (v.width ?? 0) >= FACEBOOK.reelMinWidth &&
    (v.height ?? 0) >= FACEBOOK.reelMinHeight;
  if (reelByLength && reelByShape) return { platform: "facebook", status: "ok", format: "reel", reasons };
  if (!reelByLength) {
    reasons.push(
      `Dài ${fmtSeconds(v.durationMs)}, ngoài khoảng ${FACEBOOK.reelMinSeconds}–${FACEBOOK.reelMaxSeconds} giây của Reels: sẽ đăng thành video Page.`,
    );
  } else {
    reasons.push("Không phải khung dọc 9:16 đủ 540×960: sẽ đăng thành video Page.");
  }
  return { platform: "facebook", status: "ok", format: "video", reasons };
}

export function instagramCompat(v: VideoFacts): Compat {
  const reasons: string[] = [];
  let status: CompatStatus = "ok";
  if (!isVertical916(v.width, v.height)) {
    status = "warning";
    reasons.push("Reels hiển thị tốt nhất ở khung dọc 9:16.");
  }
  return { platform: "instagram", status, format: "reel", reasons };
}

export function threadsCompat(v: VideoFacts): Compat {
  const reasons: string[] = [];
  let status: CompatStatus = "ok";
  if (v.durationMs === null) {
    status = "warning";
    reasons.push("Chưa đọc được thời lượng video.");
  } else if (v.durationMs > THREADS.videoMaxSeconds * 1000) {
    status = "blocked";
    reasons.push(`Dài ${fmtSeconds(v.durationMs)}, Threads chỉ nhận video tối đa 5 phút.`);
  }
  if (v.sizeBytes > THREADS.videoMaxBytes) {
    status = "blocked";
    reasons.push("Dung lượng vượt 1 GB, Threads không nhận.");
  }
  return { platform: "threads", status, format: "video", reasons };
}

export function youtubeCompat(): Compat {
  return { platform: "youtube", status: "ok", format: "video", reasons: [] };
}

export function compatAll(v: VideoFacts): Compat[] {
  return [facebookCompat(v), instagramCompat(v), threadsCompat(v), youtubeCompat()];
}
