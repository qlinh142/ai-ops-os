import { invoke } from "@tauri-apps/api/core";

/**
 * Lời gọi tới lõi Rust. Giao diện chỉ hiển thị và gửi lệnh; mọi kiểm luật và ghi dữ liệu ở lõi
 * (ADR-B-01). Kiểu ở đây khớp struct serde trong core/src/library.rs và compat.rs.
 */
export type Platform = "facebook" | "instagram" | "threads" | "youtube";
export type CompatStatus = "ok" | "warning" | "blocked";
export type Compat = { platform: Platform; status: CompatStatus; format: "reel" | "video"; reasons: string[] };

export type Folder = { id: string; path: string; last_scanned_at: string | null };
export type ScanReport = { found: number; added: number; missing: number; unreadable: number; truncated: boolean };
export type Video = {
  id: string;
  file_name: string;
  source_path: string;
  size_bytes: number;
  duration_ms: number | null;
  width: number | null;
  height: number | null;
  status: string;
  compat: Compat[];
};
export type AppInfo = { version: string; limits_verified_on: string };
export type HelloResult = "verified" | "canceled" | "not_configured" | "unsupported" | "failed";
export type BackupFile = { name: string; size_bytes: number };

export const api = {
  appInfo: () => invoke<AppInfo>("app_info"),
  lockStatus: () => invoke<boolean>("lock_status"),
  unlock: () => invoke<HelloResult>("unlock"),
  backups: () => invoke<BackupFile[]>("backup_list"),
  backupNow: () => invoke<string>("backup_now"),
  restoreBackup: (name: string) => invoke<unknown>("backup_restore", { name }),
  autostartStatus: () => invoke<boolean>("autostart_status"),
  setAutostart: (enabled: boolean) => invoke<boolean>("autostart_set", { enabled }),
  folders: () => invoke<Folder[]>("library_folders"),
  addFolder: (path: string) => invoke<Folder>("library_add_folder", { path }),
  scan: (folderId: string) => invoke<ScanReport>("library_scan", { folderId }),
  videos: (query: string) => invoke<Video[]>("library_videos", { query: query.trim() || null }),
};

/** Lỗi từ lõi Rust về dạng chuỗi tiếng Việt (xem CommandError trong src-tauri). */
export function errorText(e: unknown): string {
  if (typeof e === "string") return e;
  if (e instanceof Error) return e.message;
  return "Có lỗi không rõ. Thử lại, nếu vẫn lỗi hãy khởi động lại phần mềm.";
}

/** Tên bản sao lưu `data-YYYYMMDD-HHMMSS.db` (giờ UTC) → ngày giờ Việt Nam để hiển thị. */
export function backupLabel(name: string): string {
  const m = /^data-(\d{4})(\d{2})(\d{2})-(\d{2})(\d{2})(\d{2})\.db$/.exec(name);
  if (!m) return name;
  const [, y, mo, d, h, mi, s] = m;
  const utc = new Date(Date.UTC(Number(y), Number(mo) - 1, Number(d), Number(h), Number(mi), Number(s)));
  return utc.toLocaleString("vi-VN", { timeZone: "Asia/Ho_Chi_Minh", dateStyle: "short", timeStyle: "short" });
}
