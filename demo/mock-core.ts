/**
 * Bản demo chạy trên trình duyệt: thay lõi Rust bằng dữ liệu mẫu trong bộ nhớ.
 * Chỉ dùng cho `vite.demo.config.ts`, không vào bộ cài thật.
 */
type Compat = { platform: string; status: "ok" | "warning" | "blocked"; format: "reel" | "video"; reasons: string[] };
type Video = {
  id: string; file_name: string; source_path: string; size_bytes: number;
  duration_ms: number | null; width: number | null; height: number | null; status: string; compat: Compat[];
};

const MB = 1024 * 1024;

function compat(d: number | null, w: number | null, h: number | null, size: number): Compat[] {
  const vertical = !!w && !!h && Math.abs(h / w - 16 / 9) <= 0.02;
  const s = d === null ? null : d / 1000;
  const fmt = (ms: number) => `${Math.floor(Math.round(ms / 1000) / 60)}:${String(Math.round(ms / 1000) % 60).padStart(2, "0")}`;
  const fbReel = s !== null && s >= 3 && s <= 90 && vertical && (w ?? 0) >= 540 && (h ?? 0) >= 960;
  const fb: Compat = fbReel
    ? { platform: "facebook", status: "ok", format: "reel", reasons: [] }
    : {
        platform: "facebook", status: "ok", format: "video",
        reasons: [s !== null && (s < 3 || s > 90) ? `Dài ${fmt(d!)}, ngoài khoảng 3–90 giây của Reels: sẽ đăng thành video Page.` : "Không phải khung dọc 9:16 đủ 540×960: sẽ đăng thành video Page."],
      };
  const ig: Compat = vertical
    ? { platform: "instagram", status: "ok", format: "reel", reasons: [] }
    : { platform: "instagram", status: "warning", format: "reel", reasons: ["Reels hiển thị tốt nhất ở khung dọc 9:16."] };
  const th: Compat = { platform: "threads", status: "ok", format: "video", reasons: [] };
  if (d !== null && d > 300_000) { th.status = "blocked"; th.reasons.push(`Dài ${fmt(d)}, Threads chỉ nhận video tối đa 5 phút.`); }
  if (size > 1024 * MB) { th.status = "blocked"; th.reasons.push("Dung lượng vượt 1 GB, Threads không nhận."); }
  return [fb, ig, th, { platform: "youtube", status: "ok", format: "video", reasons: [] }];
}

function v(id: number, name: string, d: number, w: number, h: number, size: number): Video {
  return {
    id: `00000000-0000-4000-8000-${String(id).padStart(12, "0")}`, file_name: name,
    source_path: `D:\\Video\\Thang 12\\${name}`, size_bytes: size, duration_ms: d, width: w, height: h,
    status: "ready", compat: compat(d, w, h, size),
  };
}

const LIBRARY: Video[] = [
  v(1, "Review son môi tháng 12.mp4", 45_000, 1080, 1920, 38 * MB),
  v(2, "Hướng dẫn dùng máy - bản dài.mp4", 400_000, 1920, 1080, 612 * MB),
  v(3, "Unbox quà Noel.mp4", 28_000, 1080, 1920, 21 * MB),
  v(4, "Khuyến mãi cuối tuần.mp4", 15_000, 1080, 1920, 12 * MB),
  v(5, "Hậu trường quay quảng cáo.mp4", 125_000, 1080, 1920, 96 * MB),
  v(6, "Phỏng vấn khách hàng.mp4", 210_000, 1920, 1080, 180 * MB),
];

let folders: { id: string; path: string; last_scanned_at: string | null }[] = [];
let videos: Video[] = [];
let unlocked = false;
let pin: string | null = null;
const UPDATE = { version: "0.0.3", path: "C:\\Users\\ban\\Downloads\\Content-Publisher_0.0.3_cap-nhat.zip", file_name: "Content-Publisher_0.0.3_cap-nhat.zip", verdict: { kind: "ok" } };
const DEMO_CODE = "7KQ3-XH9P-2MWD-T4VR-8NCF";
let autostart = true;
const backups = [
  { name: "data-20261206-010000.db", size_bytes: 180_224 },
  { name: "data-20261205-010000.db", size_bytes: 176_128 },
  { name: "data-20261204-010000.db", size_bytes: 172_032 },
];

const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

export async function invoke<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  await wait(150);
  const out = ((): unknown => {
    switch (cmd) {
      case "app_info": return { version: "0.0.1 (demo)", limits_verified_on: "2026-12-06" };
      case "lock_status": return { unlocked, pin_set: pin !== null, blocked_until: null };
      case "lock_setup": pin = String(args.pin); unlocked = true; return DEMO_CODE;
      case "unlock_pin":
        if (args.pin === pin) { unlocked = true; return { kind: "ok", value: null }; }
        return { kind: "wrong", attempts_left: 4, blocked_until: null };
      case "unlock_recovery":
        if (String(args.code).toUpperCase().replace(/[\s-]/g, "") === DEMO_CODE.replace(/-/g, "")) {
          pin = String(args.newPin); unlocked = true; return { kind: "ok", value: "M4QZ-7TRW-2KXD-9HNB-C6PE" };
        }
        return { kind: "wrong", attempts_left: 4, blocked_until: null };
      case "unlock_hello": return "not_configured";
      case "update_scan": return { enabled: true, folder: "C:\\Users\\ban\\Downloads", found: UPDATE, rejected: 0 };
      case "update_check_file": return UPDATE;
      case "update_install": throw "Bản demo không cài được cập nhật.";
      case "lock_now": unlocked = false; return null;
      case "pin_change":
        if (args.current !== pin) return { kind: "wrong", attempts_left: 4, blocked_until: null };
        pin = String(args.newPin); return { kind: "ok", value: null };
      case "recovery_regenerate":
        return args.pin === pin ? { kind: "ok", value: "R8VB-3JNA-YQ5T-6MHC-W2KF" } : { kind: "wrong", attempts_left: 4, blocked_until: null };
      case "library_folders": return folders;
      case "library_add_folder": {
        const f = { id: "11111111-1111-4111-8111-111111111111", path: String(args.path), last_scanned_at: null };
        folders = [f]; return f;
      }
      case "library_scan": {
        const added = LIBRARY.length - videos.length; videos = [...LIBRARY];
        return { found: LIBRARY.length, added, missing: 0, unreadable: 0, truncated: false };
      }
      case "library_videos": {
        const q = typeof args.query === "string" ? args.query.toLowerCase() : "";
        return videos.filter((x) => x.file_name.toLowerCase().includes(q));
      }
      case "backup_list": return backups;
      case "backup_now": {
        const name = "data-20261206-130000.db";
        if (!backups.some((b) => b.name === name)) backups.unshift({ name, size_bytes: 184_320 });
        return name;
      }
      case "backup_restore": throw "Bản demo không khôi phục dữ liệu thật.";
      case "autostart_status": return autostart;
      case "autostart_set": autostart = Boolean(args.enabled); return autostart;
      default: throw `Lệnh ${cmd} chưa có trong bản demo.`;
    }
  })();
  return out as T;
}
