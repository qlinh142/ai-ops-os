import type { ObjectInfo, VideoStorage } from "@/server/storage/video-storage";

/** Kho giả trong bộ nhớ, cho test và chạy thử không cần bucket. */
export class MemoryVideoStorage implements VideoStorage {
  readonly objects = new Map<string, ObjectInfo>();

  async presignPut(key: string, contentType: string, sizeBytes?: number): Promise<string> {
    return `memory://put/${key}?type=${encodeURIComponent(contentType)}&size=${sizeBytes ?? "any"}`;
  }

  async presignGet(key: string, ttlSeconds: number): Promise<string> {
    return `memory://get/${key}?ttl=${ttlSeconds}`;
  }

  async head(key: string): Promise<ObjectInfo | null> {
    return this.objects.get(key) ?? null;
  }

  /** Giả lập trình duyệt đã upload xong. */
  put(key: string, info: ObjectInfo): void {
    this.objects.set(key, info);
  }
}
