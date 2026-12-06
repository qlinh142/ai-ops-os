/**
 * Kho video trên object storage (ADR-V1-06). Code nghiệp vụ chỉ biết interface này;
 * cài đặt S3-compatible dùng được Cloudflare R2, Google Cloud Storage, Supabase Storage.
 */
export type ObjectInfo = { sizeBytes: number; contentType: string | null };

export interface VideoStorage {
  /** URL PUT ký sẵn để trình duyệt upload thẳng. Content-Type và độ dài bị ràng buộc trong chữ ký. */
  presignPut(key: string, contentType: string, sizeBytes?: number): Promise<string>;
  /** URL GET ký sẵn, hết hạn sau ttlSeconds, cho trình duyệt xem và cho nền tảng tải video. */
  presignGet(key: string, ttlSeconds: number): Promise<string>;
  /** Thông tin object, hoặc null nếu chưa có. */
  head(key: string): Promise<ObjectInfo | null>;
}

const SAFE_ID = /^[0-9a-f-]{36}$/;

export function videoKey(id: string, now: Date = new Date()): string {
  if (!SAFE_ID.test(id)) throw new Error("id video không hợp lệ");
  const y = now.getUTCFullYear();
  const m = String(now.getUTCMonth() + 1).padStart(2, "0");
  return `videos/${y}/${m}/${id}.mp4`;
}

export function thumbnailKey(id: string): string {
  if (!SAFE_ID.test(id)) throw new Error("id video không hợp lệ");
  return `thumbnails/${id}.jpg`;
}
