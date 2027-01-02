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
  /** Mã số ngắn, hiện là V-0012 (videoCode). */
  code: number;
  /** Bài mới nhất làm từ video này. */
  post: { post_id: string; state: "draft" | "scheduled" | "published" | "problem"; published: number; total: number } | null;
  /** Số bản của cùng video ở các thư mục (danh sách chỉ hiện một). */
  copies: number;
};
export const videoCode = (code: number) => `V-${String(code).padStart(4, "0")}`;
export type Issue = { platform: Platform | null; level: "error" | "warning"; message: string };
export type Counts = { chars: number; hashtags: number; links: number };
export type DraftInput = { video_id: string; caption: string; youtube_title: string | null; platforms: Platform[]; planned_at: string | null };
export type Draft = DraftInput & { id: string; video_file_name: string; source: "manual" | "excel"; updated_at: string; counts: Counts; issues: Issue[] };
export type DraftCheck = { counts: Counts; issues: Issue[]; suggested_title: string | null };
export type RowNote = { row: number; message: string };
export type ImportReport = { file_name: string; imported_at: string; rows: number; created: number; updated: number; unchanged: number; already_posted?: number; rescheduled?: number; conflicts?: number; marked_done?: number; missing_videos: string[]; notes: RowNote[] };
export type BulkReport = { updated: number; errors: string[] };
export type ExcelSource = { path: string | null; last_report: ImportReport | null };
export type DriveSyncReport = {
  synced_at: string;
  downloaded: string[];
  download_errors: string[];
  paused?: number | null;
  /** Video có sẵn trên máy (trùng tên và dung lượng), không tải lại. */
  reused?: string[];
  /** Người dùng bấm Tạm dừng/Dừng hẳn: còn bấy nhiêu video chưa tải. */
  stopped?: number | null;
  cancelled?: boolean;
  /** Số video bị Google chặn tạm thời, sẽ tự tải lại. */
  retry_later?: number;
  import: ImportReport;
  /** Chế độ tự động theo cột Trạng thái; null khi tắt. */
  auto?: AutoReport | null;
};
export type AutoReport = { posted_now: string[]; planned: string[]; moved?: number; errors: string[]; written?: number; write_error?: string | null; stuck?: string[]; tiktok_queued?: string[] };
export type DriveView = {
  sheet_id: string | null;
  folder_id: string | null;
  last_report: DriveSyncReport | null;
  local_excel: string | null;
  has_api_key: boolean;
  /** Email Google đã đăng nhập cho Nguồn nội dung, nếu có. */
  google_email: string | null;
  /** Giờ quét mỗi ngày "HH:MM" (giờ Việt Nam), null = tắt. */
  daily_scan_time: string | null;
  /** Lần quét theo lịch gần nhất (UTC ISO). */
  daily_scan_last: string | null;
  running: boolean;
  download_dir: string;
  custom_download_dir: boolean;
  /** Lần tự tải lại tiếp theo (UTC ISO) khi còn video bị Google chặn. */
  retry_at: string | null;
  retry_round: number;
  /** Tự tải tiếp khi Google hết chặn (người dùng bật/tắt). */
  auto_retry: boolean;
  /** Chế độ tự động theo cột Trạng thái. */
  sheet_auto: boolean;
};
export type RelinkItem = { post_id: string; caption: string; old_file_name: string; new_path: string | null };
export type RelinkPlan = { folder: string; matched: RelinkItem[]; unmatched: RelinkItem[]; already: number };
export type MissingVideo = { post_id: string; caption: string; video_file_name: string; source_path: string; scheduled_at: string };
export type DriveProgress = { stage: "doc_sheet" | "doc_thu_muc" | "tai_video" | "cho_google"; file_name: string; index: number; total: number; bytes: number; size: number };
export type CalTarget = { target_id: string; platform: Platform; status: TargetStatus; external_url: string | null; error_message?: string | null };
export type CalPost = { post_id: string; video_file_name: string; caption: string; at: string; draft: boolean; targets: CalTarget[] };
export type CalSettings = { slots: string[]; youtube_privacy: Privacy };
export type PlanItem = { post_id: string; video_file_name: string; caption: string; at: string | null; planned: boolean; problem: string | null };
export type PostView = { draft: Draft; at: string | null; youtube_privacy: Privacy | null; content_editable: boolean; targets: CalTarget[] };
export type ApplyReport = { scheduled: number; errors: string[] };
/** P-066: trường bị sửa ở cả file và phần mềm, chờ chọn phiên bản. Nền tảng là mảng JSON, giờ là ISO UTC. */
export type SyncField = "caption" | "youtube_title" | "platforms" | "planned_at";
export type SyncConflict = {
  post_id: string;
  video_file_name: string;
  field: SyncField;
  field_label: string;
  app_value: string | null;
  file_value: string | null;
  scheduled: boolean;
  detected_at: string;
};
export type TargetStatus = "draft" | "scheduled" | "publishing" | "published" | "failed" | "needs_review";
export type QueueItem = {
  target_id: string; post_id: string; video_file_name: string; platform: Platform; account_name: string;
  status: TargetStatus; scheduled_at: string | null; published_at: string | null; external_url: string | null;
  error_message: string | null; caption: string; title: string | null; missed: boolean;
};
export type HistoryEntry = {
  target_id: string; post_id: string; video_file_name: string; platform: Platform; account_name: string;
  status: "published" | "needs_review"; at: string | null; external_url: string | null; caption: string; title: string | null;
};
export type HistoryPage = { entries: HistoryEntry[]; total: number; by_platform: [Platform, number][] };
export type Account = { id: string; platform: Platform; external_account_id: string; display_name: string; enabled: boolean; token_expires_at: string | null; connected_at: string; login_name: string | null };
export type AccountsView = {
  accounts: Account[];
  youtube_ready: boolean;
  /** Facebook kết nối được (và Instagram gắn Page). */
  meta_ready: boolean;
  /** Instagram kết nối được (qua Facebook hoặc riêng). */
  instagram_ready: boolean;
  /** Instagram có nút kết nối riêng, không cần Page. */
  instagram_direct: boolean;
  threads_ready: boolean;
};
export type PageView = { page_id: string; page_name: string; instagram_username: string | null };
export type Privacy = "public" | "unlisted" | "private";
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

/** TikTok (gửi vào hộp thư). Không có token: token chỉ ở Windows Credential Manager. */
export type TikTokAccount = { open_id: string; name: string; connected_at: string };
export type TikTokSendStatus = "uploading" | "sent" | "posted" | "failed";
export type TikTokSend = { id: string; post_id: string; status: TikTokSendStatus; error: string | null; publish_id: string | null; updated_at: string; mode?: "inbox" | "direct" };
export type TikTokInfo = { account: TikTokAccount | null; sends: TikTokSend[]; daily_limit: number; can_direct?: boolean; sandbox?: boolean };
export type TikTokCreatorInfo = { nickname: string; username: string; privacy_level_options: string[]; comment_disabled: boolean; duet_disabled: boolean; stitch_disabled: boolean; max_video_post_duration_sec: number };
export type TikTokPostInfo = { title: string; privacy_level: string; allow_comment: boolean; allow_duet: boolean; allow_stitch: boolean; brand_organic: boolean; brand_content: boolean };

export const api = {
  appInfo: () => invoke<AppInfo>("app_info"),
  openPostUrl: (url: string) => invoke<null>("open_post_url", { url }),
  /** Mở trang tải bản mới nhất (địa chỉ cố định ở phía Rust). */
  openReleasePage: () => invoke<null>("open_release_page"),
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
  composeCheck: (input: DraftInput) => invoke<DraftCheck>("compose_check", { input }),
  composeSetPlatforms: (ids: string[], platforms: Platform[]) => invoke<BulkReport>("compose_set_platforms", { ids, platforms }),
  drafts: () => invoke<Draft[]>("compose_list"),
  createDraft: (input: DraftInput) => invoke<Draft>("compose_create", { input }),
  updateDraft: (id: string, input: DraftInput) => invoke<Draft>("compose_update", { id, input }),
  deleteDraft: (id: string) => invoke<unknown>("compose_delete", { id }),
  excelSource: () => invoke<ExcelSource>("excel_source"),
  excelChoose: (path: string) => invoke<ImportReport>("excel_choose", { path }),
  excelReimport: () => invoke<ImportReport>("excel_reimport"),
  excelSaveTemplate: (dir?: string) => invoke<string>("excel_save_template", { dir: dir ?? null }),
  driveGet: () => invoke<DriveView>("drive_get"),
  driveSetApiKey: (key: string) => invoke<null>("drive_set_api_key", { key }),
  driveGoogleLogin: () => invoke<string>("drive_google_login"),
  driveGoogleLogout: () => invoke<null>("drive_google_logout"),
  driveSetDailyScan: (time: string) => invoke<null>("drive_set_daily_scan", { time }),
  driveSetSheetAuto: (on: boolean) => invoke<null>("drive_set_sheet_auto", { on }),
  driveMarkPosted: () => invoke<number>("drive_mark_posted"),
  driveSetSource: (sheetLink: string, folderLink: string) => invoke<unknown>("drive_set_source", { sheetLink, folderLink }),
  driveSetDownloadDir: (path: string) => invoke<null>("drive_set_download_dir", { path }),
  driveProgress: () => invoke<DriveProgress | null>("drive_progress"),
  driveSync: () => invoke<DriveSyncReport>("drive_sync"),
  /** cancel=false: tải nốt video đang tải rồi dừng. cancel=true: cắt ngay. */
  driveStop: (cancel: boolean) => invoke<null>("drive_stop", { cancel }),
  driveSetAutoRetry: (on: boolean) => invoke<null>("drive_set_auto_retry", { on }),
  driveOpenDir: () => invoke<null>("drive_open_dir"),
  relinkPreview: (path: string) => invoke<RelinkPlan>("relink_preview", { path }),
  relinkApply: (path: string) => invoke<number>("relink_apply", { path }),
  videosMissing: () => invoke<MissingVideo[]>("videos_missing"),
  backups: () => invoke<BackupFile[]>("backup_list"),
  backupNow: () => invoke<string>("backup_now"),
  restoreBackup: (name: string) => invoke<unknown>("backup_restore", { name }),
  accounts: () => invoke<AccountsView>("accounts_list"),
  connectYoutube: () => invoke<Account>("account_connect_youtube"),
  connectMeta: () => invoke<PageView[]>("account_connect_meta"),
  choosePage: (pageId: string) => invoke<Account[]>("account_choose_page", { pageId }),
  connectThreads: () => invoke<Account>("account_connect_threads"),
  connectInstagram: () => invoke<Account>("account_connect_instagram"),
  disconnectAccount: (id: string) => invoke<unknown>("account_disconnect", { id }),
  tiktokGet: () => invoke<TikTokInfo>("tiktok_get"),
  tiktokConnect: (direct = false, sandbox = false) => invoke<TikTokAccount>("tiktok_connect", { direct, sandbox }),
  tiktokOpenVideo: (postId: string) => invoke<null>("tiktok_open_video", { postId }),
  tiktokOpenPolicy: (which: "music" | "branded") => invoke<null>("tiktok_open_policy", { which }),
  tiktokCreatorInfo: () => invoke<TikTokCreatorInfo>("tiktok_creator_info"),
  tiktokDirectPost: (postId: string, info: TikTokPostInfo) => invoke<null>("tiktok_direct_post", { postId, info }),
  tiktokDisconnect: () => invoke<null>("tiktok_disconnect"),
  /** Trả caption của bài để chép sẵn (TikTok không nhận caption khi gửi vào hộp thư). */
  tiktokSend: (postId: string) => invoke<string>("tiktok_send", { postId }),
  /** 0.0.56: gửi lại bài đã vào hộp thư hoặc đã đăng (giao diện hỏi xác nhận trước). 0.0.57: `link` Drive của video mới. */
  tiktokSendAgain: (postId: string, link?: string) =>
    invoke<string>("tiktok_send_again", { postId, link: link?.trim() || null }),
  tiktokRefreshStatus: () => invoke<null>("tiktok_refresh_status"),
  calendarRange: (from: string, to: string) => invoke<CalPost[]>("calendar_range", { from, to }),
  calendarSettings: () => invoke<CalSettings>("calendar_settings"),
  calendarSetSettings: (slots: string[], youtubePrivacy: Privacy) => invoke<CalSettings>("calendar_set_settings", { slots, youtubePrivacy }),
  /** postIds: chỉ xếp các bài này (bàn giao từ Nội dung); bỏ trống = mọi bài nháp. */
  calendarPlan: (fromTomorrow: boolean, postIds?: string[] | null) => invoke<PlanItem[]>("calendar_plan", { fromTomorrow, postIds: postIds ?? null }),
  calendarApply: (items: { post_id: string; at: string }[]) => invoke<ApplyReport>("calendar_apply", { items }),
  calendarPost: (postId: string) => invoke<PostView>("calendar_post", { postId }),
  calendarEditScheduled: (postId: string, input: DraftInput, at: string, youtubePrivacy: Privacy | null) =>
    invoke<number>("calendar_edit_scheduled", { postId, input, at, youtubePrivacy }),
  calendarMovePost: (postId: string, at: string) => invoke<number>("calendar_move_post", { postId, at }),
  queue: () => invoke<QueueItem[]>("queue_list"),
  syncConflicts: () => invoke<SyncConflict[]>("sync_conflicts"),
  resolveConflict: (postId: string, field: SyncField, useFile: boolean) => invoke<null>("sync_conflict_resolve", { postId, field, useFile }),
  resolveConflictAll: (field: SyncField, useFile: boolean) => invoke<{ done: number; failed: string[] }>("sync_conflict_resolve_all", { field, useFile }),
  history: (query: string, platform: Platform | null, offset: number) => invoke<HistoryPage>("history_list", { query, platform, offset }),
  schedule: (postId: string, at: string | null, youtubePrivacy: Privacy | null) => invoke<number>("queue_schedule", { postId, at, youtubePrivacy }),
  cancelPost: (postId: string) => invoke<number>("queue_cancel", { postId }),
  reschedule: (targetId: string, at: string) => invoke<unknown>("queue_reschedule", { targetId, at }),
  retry: (targetId: string, at: string | null) => invoke<unknown>("queue_retry", { targetId, at }),
  reviewPublished: (targetId: string, url: string) => invoke<unknown>("queue_review_published", { targetId, url }),
  reviewNotPublished: (targetId: string, at: string | null) => invoke<unknown>("queue_review_not_published", { targetId, at }),
  paused: () => invoke<boolean>("queue_paused"),
  setPaused: (paused: boolean) => invoke<boolean>("queue_set_paused", { paused }),
  autostartStatus: () => invoke<boolean>("autostart_status"),
  setAutostart: (enabled: boolean) => invoke<boolean>("autostart_set", { enabled }),
  folders: () => invoke<Folder[]>("library_folders"),
  addFolder: (path: string) => invoke<Folder>("library_add_folder", { path }),
  removeFolder: (folderId: string) => invoke<number>("library_remove_folder", { folderId }),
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

export const PLATFORMS: Platform[] = ["facebook", "instagram", "threads", "youtube"];
export const PLATFORM_NAME: Record<Platform, string> = { facebook: "Facebook", instagram: "Instagram", threads: "Threads", youtube: "YouTube" };

/** ISO UTC → giá trị ô `datetime-local` theo giờ Việt Nam ("2026-12-07T08:30"). */
export function isoToLocalInput(iso: string | null): string {
  if (!iso) return "";
  const t = Date.parse(iso);
  if (Number.isNaN(t)) return "";
  return new Date(t + 7 * 3600_000).toISOString().slice(0, 16);
}

/** Ô `datetime-local` (giờ Việt Nam) → ISO UTC, hoặc null nếu trống/sai. */
export function localInputToIso(v: string): string | null {
  if (!/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}$/.test(v)) return null;
  const t = Date.parse(`${v}:00+07:00`);
  return Number.isNaN(t) ? null : new Date(t).toISOString().replace(/\.\d{3}Z$/, "Z");
}

/** "07/12 08:30" theo giờ Việt Nam. */
export function shortTime(iso: string): string {
  return new Date(iso).toLocaleString("vi-VN", { timeZone: "Asia/Ho_Chi_Minh", day: "2-digit", month: "2-digit", hour: "2-digit", minute: "2-digit" });
}

export const PRIVACY_NAME: Record<Privacy, string> = { public: "Công khai", unlisted: "Không công khai (ai có link mới xem)", private: "Riêng tư" };

/** Đường dẫn Windows dễ đọc: bỏ tiền tố `\\?\` mà Windows thêm khi chuẩn hóa đường dẫn. */
export function displayPath(p: string): string {
  if (p.startsWith("\\\\?\\UNC\\")) return "\\\\" + p.slice(8);
  if (p.startsWith("\\\\?\\")) return p.slice(4);
  return p;
}

/** Tên video cho người đọc: bỏ mã Drive trong ngoặc vuông và đuôi .mp4 ("Ruza [1ZV2…].mp4" → "Ruza"). */
export function prettyName(fileName: string): string {
  return fileName.replace(/\s*\[[A-Za-z0-9_-]{10,}\]/, "").replace(/\.mp4$/i, "");
}
