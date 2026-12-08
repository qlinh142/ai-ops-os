import { useEffect, useState } from "react";

import { api } from "./api";

/** Ảnh đã lấy trong phiên (mã video → ảnh `data:`, "" = không có ảnh). Ảnh do Windows tạo nên không cần lưu lại. */
const cache = new Map<string, string>();
const CHUNK = 200;

/** Ảnh thu nhỏ cho các video đang hiện. Lỗi thì giữ ô xám, không báo (ảnh chỉ để nhận ra video). */
export function useThumbs(ids: string[]): Record<string, string> {
  const key = [...new Set(ids)].sort().join(",");
  const [, setTick] = useState(0);
  useEffect(() => {
    const missing = key.split(",").filter((id) => id && !cache.has(id));
    if (missing.length === 0) return;
    let alive = true;
    void (async () => {
      for (let i = 0; i < missing.length; i += CHUNK) {
        const part = missing.slice(i, i + CHUNK);
        try {
          const got = await api.videoThumbs(part);
          for (const id of part) cache.set(id, got[id] ?? "");
        } catch {
          for (const id of part) cache.set(id, "");
        }
        if (alive) setTick((t) => t + 1);
      }
    })();
    return () => {
      alive = false;
    };
  }, [key]);
  const out: Record<string, string> = {};
  for (const id of ids) {
    const url = cache.get(id);
    if (url) out[id] = url;
  }
  return out;
}

/** Ô ảnh 16:9; chưa có ảnh thì hiện nền xám với dấu ▶. */
export function Thumb({ url, className = "h-12 w-20" }: { url?: string; className?: string }) {
  return url ? (
    <img src={url} alt="" className={`flex-none rounded-md bg-line object-cover ${className}`} />
  ) : (
    <span aria-hidden className={`flex flex-none items-center justify-center rounded-md bg-line text-mute ${className}`}>
      ▶
    </span>
  );
}
