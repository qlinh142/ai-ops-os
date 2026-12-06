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
export type UpdateVerdict = { kind: "ok" } | { kind: "publishing"; count: number } | { kind: "scheduled_soon"; count: number };
export type UpdateFound = { version: string; path: string; file_name: string; verdict: UpdateVerdict };
export type UpdateScan = { enabled: boolean; folder: string | null; found: UpdateFound | null; rejected: number };
export type LockStatus = { unlocked: boolean; pin_set: boolean; blocked_until: string | null };
/** Kết quả một lần nhập PIN hoặc mã khôi phục (khớp `applock::Attempt` trong lõi). */
export type Attempt<T> =
  | { kind: "ok"; value: T }
  | { kind: "wrong"; attempts_left: number; blocked_until: string | null }
  | { kind: "blocked"; until: string };

export const api = {
  appInfo: () => invoke<AppInfo>("app_info"),
  lockStatus: () => invoke<LockStatus>("lock_status"),
  lockSetup: (pin: string) => invoke<string>("lock_setup", { pin }),
  unlockPin: (pin: string) => invoke<Attempt<null>>("unlock_pin", { pin }),
  unlockRecovery: (code: string, newPin: string) => invoke<Attempt<string>>("unlock_recovery", { code, newPin }),
  unlockHello: () => invoke<HelloResult>("unlock_hello"),
  lockNow: () => invoke<unknown>("lock_now"),
  changePin: (current: string, newPin: string) => invoke<Attempt<null>>("pin_change", { current, newPin }),
  regenerateRecovery: (pin: string) => invoke<Attempt<string>>("recovery_regenerate", { pin }),
  updateScan: () => invoke<UpdateScan>("update_scan"),
  updateCheckFile: (path: string) => invoke<UpdateFound>("update_check_file", { path }),
  updateInstall: (path: string) => invoke<unknown>("update_install", { path }),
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

/** Câu báo khi nhập sai hoặc đang bị chặn. `now` truyền vào để test được. */
export function attemptText(a: Exclude<Attempt<unknown>, { kind: "ok" }>, what: string, now = Date.now()): string {
  const until = a.kind === "blocked" ? a.until : a.blocked_until;
  if (until) {
    const secs = Math.max(1, Math.ceil((Date.parse(until) - now) / 1000));
    const wait = secs >= 120 ? `${Math.ceil(secs / 60)} phút` : `${secs} giây`;
    return a.kind === "blocked"
      ? `Nhập sai nhiều lần. Chờ ${wait} rồi thử lại.`
      : `${what} không đúng. Nhập sai nhiều lần nên phải chờ ${wait} rồi thử lại.`;
  }
  if (a.kind === "wrong") return `${what} không đúng. Còn ${a.attempts_left} lần thử trước khi phải chờ.`;
  return `${what} không đúng.`;
}

/** Lý do chưa cài được bản cập nhật, hoặc null nếu cài được ngay. */
export function updateBlockText(v: UpdateVerdict): string | null {
  if (v.kind === "publishing") return `Đang có ${v.count} bài đang đăng. Cập nhật sau khi đăng xong.`;
  if (v.kind === "scheduled_soon") return `Có ${v.count} bài sắp đến giờ đăng trong 15 phút tới. Cập nhật sau khi đã đăng.`;
  return null;
}
