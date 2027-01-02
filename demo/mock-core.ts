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
  v(7, "Mix đồ đi tiệc Noel [1ZV2kQp8rTx].mp4", 32_000, 1080, 1920, 26 * MB),
  v(8, "Skincare buổi tối 5 bước [1Hq7Lm3NcVb].mp4", 58_000, 1080, 1920, 44 * MB),
  v(9, "Đập hộp son mới [1Pz9Wd2KsRe].mp4", 41_000, 1080, 1920, 30 * MB),
  v(10, "Mẹo trang điểm 5 phút [1Tg4Xn6YaMu].mp4", 52_000, 1080, 1920, 39 * MB),
  v(11, "Feedback khách tháng 11 [1Bc8Vr5QeJo].mp4", 27_000, 1080, 1920, 19 * MB),
  v(12, "Livestream highlight [1Nd3Ks7PwLi].mp4", 88_000, 1080, 1920, 70 * MB),
  v(13, "Mẹo chọn kem chống nắng [1Kc5Hs8DuNa].mp4", 36_000, 1080, 1920, 27 * MB),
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

type Draft = {
  id: string; video_id: string; video_file_name: string; caption: string; youtube_title: string | null;
  platforms: string[]; planned_at: string | null; source: "manual" | "excel"; updated_at: string;
  counts: { chars: number; hashtags: number; links: number }; issues: { platform: string | null; level: string; message: string }[];
};
type DraftInput = Pick<Draft, "video_id" | "caption" | "youtube_title" | "platforms" | "planned_at">;
let drafts: Draft[] = [];
let excelPath: string | null = null;
let driveKey = false;
let driveEmail: string | null = null;
let driveScan: string | null = null;
let driveDir: string | null = null;
let driveAuto = true;
let sheetAuto = false;
let driveRetryAt: string | null = null;
let driveSheet: string | null = null;
let driveFolder: string | null = null;
let driveReport: unknown = null;
const idOf = (link: string) => /\/(?:d|folders)\/([A-Za-z0-9_-]{10,})/.exec(link)?.[1] ?? null;
let excelReport: unknown = null;

/** Bản demo chỉ kiểm vài luật chính; bản thật kiểm ở lõi Rust theo shared/platform-limits.json. */
function check(i: DraftInput) {
  const chars = [...i.caption].length;
  const hashtags = (i.caption.match(/#[\p{L}\p{N}_]+/gu) ?? []).length;
  const links = (i.caption.match(/https?:\/\/\S+/g) ?? []).length;
  const issues: Draft["issues"] = [];
  if (!i.caption.trim()) issues.push({ platform: null, level: "error", message: "Chưa có caption." });
  if (i.platforms.length === 0) issues.push({ platform: null, level: "error", message: "Chưa chọn nền tảng nào." });
  if (i.platforms.includes("instagram") && hashtags > 5) {
    const dropped = (i.caption.match(/#[\p{L}\p{N}_]+/gu) ?? []).slice(5).join(" ");
    issues.push({ platform: "instagram", level: "warning", message: `Có ${hashtags} hashtag, Instagram chỉ nhận 5: khi đăng Instagram phần mềm giữ 5 hashtag đầu, bỏ ${dropped}. Nền tảng khác vẫn đủ. Muốn giữ hashtag nào thì đưa lên trước.` });
  }
  if (i.platforms.includes("threads") && chars > 500) issues.push({ platform: "threads", level: "warning", message: `Caption dài ${chars} ký tự, Threads nhận tối đa 500 mỗi bài: bài chính đăng phần đầu kèm toàn bộ hashtag, phần còn lại đăng thành bình luận ngay dưới bài.` });
  if (i.platforms.includes("youtube") && !i.youtube_title?.trim() && !i.caption.trim()) issues.push({ platform: "youtube", level: "error", message: "YouTube cần tiêu đề." });
  const first = i.caption.split("\n").find((l) => l.trim())?.trim().slice(0, 100) ?? null;
  return { counts: { chars, hashtags, links }, issues, suggested_title: first };
}

function saveDraft(id: string, i: DraftInput, source: Draft["source"]): Draft {
  const video = videos.find((x) => x.id === i.video_id);
  if (!video) throw "Không tìm thấy video.";
  const { suggested_title, ...checked } = check(i);
  const d: Draft = { ...i, youtube_title: i.youtube_title?.trim() || (i.platforms.includes("youtube") ? suggested_title : null), id, video_file_name: video.file_name, source, updated_at: new Date().toISOString(), ...checked };
  drafts = [d, ...drafts.filter((x) => x.id !== id)];
  return d;
}

function demoImport(path: string) {
  excelPath = path;
  let created = 0;
  const pick = videos.slice(0, 3);
  for (const vid of pick) {
    if (drafts.some((d) => d.video_id === vid.id && d.source === "excel")) continue;
    saveDraft(crypto.randomUUID(), { video_id: vid.id, caption: `${vid.file_name.replace(/\.mp4$/, "")} 🎄 #noel #review`, youtube_title: vid.file_name.replace(/\.mp4$/, ""), platforms: ["facebook", "instagram", "youtube"], planned_at: null }, "excel");
    created += 1;
  }
  excelReport = {
    file_name: path.split("\\").pop(), imported_at: new Date().toISOString(), rows: pick.length + 1, created, updated: 0,
    unchanged: pick.length - created, missing_videos: ["Video chưa quay.mp4"], notes: [],
  };
  return excelReport;
}

type Acc = { id: string; platform: string; external_account_id: string; display_name: string; enabled: boolean; token_expires_at: null; connected_at: string; login_name: string | null };
let accounts: Acc[] = [];
let tiktok: { open_id: string; name: string; connected_at: string } | null = null;
let tiktokSends: { id: string; post_id: string; status: string; error: string | null; publish_id: string | null; updated_at: string }[] = [];
let paused = false;
type QItem = {
  target_id: string; post_id: string; video_file_name: string; platform: string; account_name: string; status: string;
  scheduled_at: string | null; published_at: string | null; external_url: string | null; error_message: string | null;
  caption: string; title: string | null; missed: boolean;
};
let queue: QItem[] = [];
let conflicts: { post_id: string; video_file_name: string; field: string; field_label: string; app_value: string | null; file_value: string | null; scheduled: boolean; detected_at: string }[] = [];
const scheduledDrafts = new Map<string, Draft>();

function demoSchedule(postId: string, at: string | null) {
  const d = drafts.find((x) => x.id === postId);
  if (!d) throw "Không tìm thấy bài nháp.";
  if (d.issues.some((i) => i.level === "error")) throw "Dữ liệu không hợp lệ: bài còn lỗi.";
  for (const p of d.platforms) {
    if (!accounts.some((a) => a.platform === p && a.enabled)) throw `Dữ liệu không hợp lệ: chưa kết nối tài khoản ${p}.`;
  }
  const when = at ?? new Date().toISOString();
  for (const p of d.platforms) {
    const acc = accounts.find((a) => a.platform === p)!;
    queue.push({
      target_id: crypto.randomUUID(), post_id: d.id, video_file_name: d.video_file_name, platform: p, account_name: acc.display_name,
      status: at ? "scheduled" : "publishing", scheduled_at: when, published_at: null, external_url: null, error_message: null,
      caption: d.caption, title: p === "youtube" ? d.youtube_title : null, missed: false,
    });
  }
  scheduledDrafts.set(postId, d);
  drafts = drafts.filter((x) => x.id !== postId);
  // Bản demo: bài "đăng ngay" xong sau 3 giây.
  setTimeout(() => {
    for (const q of queue) if (q.post_id === postId && q.status === "publishing") {
      q.status = "published"; q.published_at = new Date().toISOString(); q.external_url = "https://youtu.be/demo";
    }
  }, 3000);
  return d.platforms.length;
}

let calSlots = ["09:00", "12:00", "19:00"];
let calPrivacy = "public";
function calRange(from: string, to: string) {
  const f = Date.parse(from), t = Date.parse(to);
  const byPost = new Map<string, { post_id: string; video_file_name: string; caption: string; at: string; draft: boolean; targets: unknown[] }>();
  for (const q of queue) {
    const at = q.status === "published" ? q.published_at ?? q.scheduled_at : q.scheduled_at;
    if (!at || Date.parse(at) < f || Date.parse(at) >= t) continue;
    const p = byPost.get(q.post_id) ?? { post_id: q.post_id, video_file_name: q.video_file_name, caption: q.caption.split("\n")[0] ?? "", at, draft: false, targets: [] };
    p.targets.push({ target_id: q.target_id, platform: q.platform, status: q.status, external_url: q.external_url, error_message: q.error_message });
    byPost.set(q.post_id, p);
  }
  for (const d of drafts) {
    if (d.planned_at && Date.parse(d.planned_at) >= f && Date.parse(d.planned_at) < t)
      byPost.set(d.id, { post_id: d.id, video_file_name: d.video_file_name, caption: d.caption.split("\n")[0] ?? "", at: d.planned_at, draft: true, targets: [] });
  }
  return [...byPost.values()].sort((a, b) => a.at.localeCompare(b.at));
}
function calPlan(fromTomorrow: boolean) {
  const VN = 7 * 3600_000, DAY = 86_400_000;
  const taken = new Set(queue.filter((q) => q.status === "scheduled").map((q) => q.scheduled_at));
  let day = Math.floor((Date.now() + VN) / DAY) * DAY + (fromTomorrow ? DAY : 0);
  let i = 0;
  const next = () => {
    for (;;) {
      if (i >= calSlots.length) { i = 0; day += DAY; }
      const [h, m] = calSlots[i++]!.split(":").map(Number);
      const at = new Date(day + (h! * 60 + m!) * 60_000 - VN).toISOString().replace(/\.\d{3}Z$/, "Z");
      if (Date.parse(at) > Date.now() + 300_000 && !taken.has(at)) { taken.add(at); return at; }
    }
  };
  return drafts.map((d) => {
    const err = d.issues.find((x) => x.level === "error");
    const missing = d.platforms.find((p) => !accounts.some((a) => a.platform === p && a.enabled));
    const problem = err ? `Còn lỗi: ${err.message}` : missing ? `Chưa kết nối ${missing}` : null;
    return { post_id: d.id, video_file_name: d.video_file_name, caption: d.caption.split("\n")[0] ?? "", at: problem ? null : next(), planned: false, problem };
  });
}

/**
 * Dữ liệu mẫu cho người thử: kho video, 4 tài khoản đã kết nối, bài nháp từ Excel (có bài còn lỗi), bài đã lên lịch
 * trong tuần, bài đã đăng (Lịch sử đăng), một bài cần xem lại và một bài đăng lỗi. Mở `?trong` để bắt đầu từ trống.
 */
function seed() {
  if (typeof location !== "undefined" && location.search.includes("trong")) return;
  const now = Date.now();
  const VN = 7 * 3600_000, DAY = 86_400_000, HOUR = 3600_000;
  const today = Math.floor((now + VN) / DAY) * DAY - VN; // 00:00 hôm nay giờ VN, tính theo UTC
  const iso = (ms: number) => new Date(ms).toISOString().replace(/\.\d{3}Z$/, "Z");
  folders = [{ id: "11111111-1111-4111-8111-111111111111", path: "D:\\Video\\Content Publisher - Drive", last_scanned_at: iso(now - HOUR) }];
  videos = [...LIBRARY];
  const acc = (platform: string, name: string): Acc => ({ id: crypto.randomUUID(), platform, external_account_id: `${platform}-demo`, display_name: name, enabled: true, token_expires_at: null, connected_at: iso(now - 3 * DAY), login_name: platform === "facebook" ? "Nguyễn Văn Demo" : null });
  accounts = [acc("facebook", "Shop Mỹ phẩm Demo"), acc("instagram", "@shopmypham.demo"), acc("threads", "@shopmypham.demo"), acc("youtube", "Kênh Shop Mỹ phẩm Demo")];
  const byName = (n: string) => videos.find((x) => x.file_name.startsWith(n))!;
  const cap = (head: string, tags: string) => `${head}\nLink sản phẩm ở bio nhé!\n\n${tags}`;
  // Bài nháp từ Excel, chưa lên lịch.
  const draftsSeed: [string, string, string[], string | null][] = [
    ["Mix đồ đi tiệc Noel", cap("3 cách mix đồ đi tiệc Noel siêu xinh 🎄", "#noel #outfit #mixdo"), ["threads", "youtube", "instagram"], null],
    ["Skincare buổi tối", cap("Skincare buổi tối 5 bước cho da dầu mụn ✨", "#skincare #damun #reviewmypham"), ["facebook", "instagram", "threads", "youtube"], null],
    ["Mẹo trang điểm", cap("Trang điểm 5 phút đi làm vẫn xinh 💄", "#makeup #meotrangdiem"), ["threads", "youtube"], null],
    ["Khuyến mãi cuối tuần", cap("Giảm 20% toàn bộ son cuối tuần này! " + "Nhanh tay kẻo lỡ. ".repeat(30), "#sale #son"), ["threads", "facebook"], null],
  ];
  for (const [n, c, ps, at] of draftsSeed) {
    const vid = byName(n);
    saveDraft(crypto.randomUUID(), { video_id: vid.id, caption: c, youtube_title: null, platforms: ps, planned_at: at }, "excel");
  }
  // Bài đã lên lịch / đã đăng / cần xem lại / lỗi.
  const post = (n: string, head: string, tags: string, ps: string[], at: number, status: string, extra: Partial<QItem> = {}) => {
    const vid = byName(n);
    const id = crypto.randomUUID();
    const d: Draft = { id, video_id: vid.id, video_file_name: vid.file_name, caption: cap(head, tags), youtube_title: head, platforms: ps, planned_at: iso(at), source: "excel", updated_at: iso(now), ...check({ video_id: vid.id, caption: cap(head, tags), youtube_title: head, platforms: ps, planned_at: null }) } as Draft;
    scheduledDrafts.set(id, d);
    for (const p of ps) {
      const a = accounts.find((x) => x.platform === p)!;
      const url = { youtube: "https://youtube.com/shorts/demo", threads: "https://www.threads.com/@shopmypham.demo/post/demo", facebook: "https://facebook.com/reel/demo", instagram: "https://instagram.com/reel/demo" }[p] ?? null;
      queue.push({
        target_id: crypto.randomUUID(), post_id: id, video_file_name: vid.file_name, platform: p, account_name: a.display_name, status,
        scheduled_at: iso(at), published_at: status === "published" ? iso(at + 40_000) : null, external_url: status === "published" ? url : null,
        error_message: null, caption: d.caption, title: p === "youtube" ? head : null, missed: false, ...extra,
      });
    }
  };
  post("Review son môi", "Review son môi tháng 12: màu nào đáng mua?", "#review #son", ["threads", "youtube", "facebook"], today - 3 * DAY + 19 * HOUR, "published");
  post("Unbox quà Noel", "Unbox quà Noel cùng mình 🎁", "#unbox #noel", ["threads", "youtube"], today - 2 * DAY + 12 * HOUR, "published");
  post("Feedback khách", "Khách nói gì sau 1 tháng dùng serum?", "#feedback", ["threads", "youtube", "instagram"], today - DAY + 19 * HOUR, "published");
  post("Hậu trường quay", "Hậu trường quay quảng cáo vui xỉu 😂", "#behindthescenes", ["threads"], today - DAY + 9 * HOUR, "needs_review");
  post("Phỏng vấn khách", "Phỏng vấn khách hàng thân thiết", "#khachhang", ["facebook"], today - DAY + 12 * HOUR, "failed", { error_message: "Facebook báo lỗi mạng khi tải video lên (đã thử 3 lần). Bấm Đăng lại hoặc chọn giờ khác." });
  post("Đập hộp son", "Đập hộp son mới về: 5 màu hot nhất", "#unbox #son", ["threads", "youtube"], today + DAY + 9 * HOUR, "scheduled");
  post("Livestream highlight", "Highlight livestream tối qua 🔥", "#livestream", ["threads", "youtube", "facebook"], today + 2 * DAY + 19 * HOUR, "scheduled");
  post("Mẹo chọn kem chống nắng", "Mẹo chọn kem chống nắng cho da dầu", "#kemchongnang", ["threads", "instagram"], today - 6 * HOUR, "scheduled", { missed: true });
  post("Hướng dẫn dùng máy", "Hướng dẫn dùng máy rửa mặt đúng cách", "#huongdan", ["youtube"], today + 3 * DAY + 12 * HOUR, "scheduled");
  {
    const d = drafts.find((x) => x.video_file_name.startsWith("Mẹo trang điểm"));
    if (d) conflicts.push({ post_id: d.id, video_file_name: d.video_file_name, field: "caption", field_label: "caption", app_value: d.caption, file_value: cap("Trang điểm 5 phút đi làm, bản mới từ Sheet 💄", "#makeup #meotrangdiem #dilam"), scheduled: false, detected_at: iso(now - HOUR) });
  }
  excelPath = "D:\\Video\\caption-thang-12.xlsx";
  excelReport = { file_name: "caption-thang-12.xlsx", imported_at: iso(now - HOUR), rows: 13, created: 4, updated: 1, unchanged: 6, already_posted: 3, rescheduled: 1, conflicts: 1, missing_videos: ["Video chưa quay.mp4"], notes: [{ row: 12, message: "Caption giống hệt dòng 4. Nên viết caption khác cho mỗi video." }] };
  driveEmail = "ban@gmail.com";
  driveScan = "07:00";
}
seed();

/** Dải báo trên cùng: đây là bản demo. */
if (typeof document !== "undefined") {
  const add = () => {
    if (document.getElementById("demo-ribbon")) return;
    const d = document.createElement("div");
    d.id = "demo-ribbon";
    d.setAttribute("role", "note");
    d.style.cssText = "position:sticky;top:0;z-index:30;background:#1f2937;color:#fff;font:14px/1.4 system-ui,sans-serif;padding:8px 16px;text-align:center";
    d.textContent = "Bản demo Content Publisher 0.0.57: dữ liệu mẫu, không đăng lên mạng xã hội thật. Đặt mã PIN bất kỳ (6 số) để vào. Tải lại trang là về dữ liệu ban đầu.";
    document.body.prepend(d);
  };
  if (document.body) add();
  else document.addEventListener("DOMContentLoaded", add);
}

const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

export async function invoke<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  await wait(cmd === "drive_sync" ? 1500 : 150);
  const out = ((): unknown => {
    switch (cmd) {
      case "app_info": return { version: "0.0.31 (demo)", limits_verified_on: "2026-12-06" };
      case "open_post_url": window.open(String(args.url ?? ""), "_blank", "noopener"); return null;
      case "open_release_page": window.open("https://github.com/qlinh142/ai-ops-os/releases/latest", "_blank", "noopener"); return null;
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
      case "update_scan": return { enabled: true, folder: "C:\\Users\\ban\\Downloads", found: null, rejected: 0 };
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
      case "library_remove_folder": return 0;
      case "library_videos": {
        const q = typeof args.query === "string" ? args.query.toLowerCase() : "";
        return videos
          .map((x, i) => {
            const d = drafts.find((dr) => dr.video_id === x.id);
            return { ...x, code: i + 1, copies: 1, post: d ? { post_id: d.id, state: "draft", published: 0, total: 0 } : null };
          })
          .filter((x) => x.file_name.toLowerCase().includes(q) || `v-${String(x.code).padStart(4, "0")}`.includes(q));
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
      case "compose_check": return check(args.input as DraftInput);
      case "compose_list": return drafts;
      case "compose_create": return saveDraft(crypto.randomUUID(), args.input as DraftInput, "manual");
      case "compose_update": return saveDraft(String(args.id), args.input as DraftInput, drafts.find((d) => d.id === args.id)?.source ?? "manual");
      case "compose_set_platforms": {
        const ps = args.platforms as DraftInput["platforms"];
        if (ps.length === 0) throw "Dữ liệu không hợp lệ: chọn ít nhất một nền tảng.";
        let updated = 0;
        for (const id of args.ids as string[]) {
          const d = drafts.find((x) => x.id === id);
          if (d) { saveDraft(d.id, { video_id: d.video_id, caption: d.caption, youtube_title: d.youtube_title, platforms: ps, planned_at: d.planned_at }, d.source); updated += 1; }
        }
        return { updated, errors: [] };
      }
      case "compose_delete": drafts = drafts.filter((d) => d.id !== args.id); return null;
      case "excel_source": return { path: excelPath, last_report: excelReport };
      case "excel_choose": if (videos.length === 0) throw "Kho video đang trống, thêm thư mục video trước."; return demoImport(String(args.path));
      case "excel_reimport": if (!excelPath) throw "Chưa chọn file Excel."; return demoImport(excelPath);
      case "drive_stop": return null;
      case "drive_open_dir": return null;
      case "videos_missing": return [];
      case "relink_preview": {
        const item = (d: Draft) => ({ post_id: d.id, caption: d.caption.split("\n")[0].slice(0, 60), old_file_name: d.video_file_name.replace(/( \[[^\]]+\])?\.mp4$/i, ""), new_path: null as string | null });
        const matched = drafts.slice(0, Math.max(0, drafts.length - 1)).map((d) => ({ ...item(d), new_path: `${String(args.path ?? "")}\\${d.video_file_name}` }));
        return { folder: String(args.path ?? ""), matched, unmatched: drafts.slice(-1).map(item), already: 0 };
      }
      case "relink_apply": return Math.max(0, drafts.length - 1);
      case "drive_set_auto_retry": driveAuto = Boolean(args.on); return null;
      case "drive_get": return { sheet_id: driveSheet, folder_id: driveFolder, last_report: driveReport, local_excel: excelPath ? excelPath.split("\\").pop() ?? null : null, has_api_key: driveKey, google_email: driveEmail, daily_scan_time: driveScan, daily_scan_last: driveScan ? new Date(Date.now() - 3600_000).toISOString() : null, running: false, download_dir: driveDir ?? "C:\\Users\\ban\\Videos\\Content Publisher - Drive", custom_download_dir: driveDir !== null, retry_at: driveRetryAt, retry_round: driveRetryAt ? 1 : 0, auto_retry: driveAuto, sheet_auto: sheetAuto };
      case "drive_set_download_dir": driveDir = String(args.path ?? "") || null; return null;
      case "drive_set_api_key": driveKey = String(args.key).trim() !== ""; return null;
      case "drive_google_login": driveEmail = "nguoidung@gmail.com"; return driveEmail;
      case "drive_google_logout": driveEmail = null; return null;
      case "drive_mark_posted": return 3;
      case "drive_set_sheet_auto": sheetAuto = Boolean(args.on); return null;
      case "drive_set_daily_scan": driveScan = String(args.time).trim() || null; return null;
      case "drive_set_source": {
        const s = String(args.sheetLink).trim();
        const f = String(args.folderLink).trim();
        if (s && !s.includes("docs.google.com/spreadsheets/") && !s.includes("/file/d/")) throw "Dữ liệu không hợp lệ: link file caption phải là link Google Sheet hoặc file .xlsx trên Drive.";
        driveSheet = s ? idOf(s) : null;
        driveFolder = f ? idOf(f) : null;
        return null;
      }
      case "drive_progress": return { stage: "tai_video", file_name: "Ruza.mp4", index: 1, total: 2, bytes: 30, size: 100 };
      case "drive_sync": {
        const imp = videos.length > 0 ? demoImport("caption.xlsx") : { file_name: "Google Sheet", imported_at: new Date().toISOString(), rows: 0, created: 0, updated: 0, unchanged: 0, missing_videos: [], notes: [] };
        driveReport = { synced_at: new Date().toISOString(), downloaded: ["Ruza.mp4", "Matrix Event.mp4"], download_errors: ["brief.pdf: không phải video .mp4, bỏ qua."], paused: 12, retry_later: 12, import: imp };
        driveRetryAt = new Date(Date.now() + 15 * 60000).toISOString();
        return driveReport;
      }
      case "excel_save_template": return "C:\\Users\\ban\\Downloads\\Mau-caption-Content-Publisher.xlsx";
      case "accounts_list": return { accounts, youtube_ready: true, meta_ready: false, instagram_ready: true, instagram_direct: true, threads_ready: true };
      case "account_connect_meta": return [
        { page_id: "1001", page_name: "Shop Mỹ phẩm Demo", instagram_username: "shopmypham.demo" },
        { page_id: "1002", page_name: "Page phụ", instagram_username: null },
      ];
      case "account_choose_page": {
        const now = new Date().toISOString();
        const fb: Acc = { id: crypto.randomUUID(), platform: "facebook", external_account_id: String(args.pageId), display_name: "Shop Mỹ phẩm Demo", enabled: true, token_expires_at: null, connected_at: now, login_name: "Nguyễn Văn Demo" };
        const ig: Acc = { id: crypto.randomUUID(), platform: "instagram", external_account_id: "17841", display_name: "@shopmypham.demo", enabled: true, token_expires_at: null, connected_at: now, login_name: null };
        accounts = [...accounts.filter((a) => a.platform !== "facebook" && a.platform !== "instagram"), fb, ig];
        return [fb, ig];
      }
      case "account_connect_threads": {
        const a: Acc = { id: crypto.randomUUID(), platform: "threads", external_account_id: "th1", display_name: "@shopmypham.demo", enabled: true, token_expires_at: null, connected_at: new Date().toISOString(), login_name: null };
        accounts = [...accounts.filter((x) => x.platform !== "threads"), a];
        return a;
      }
      case "account_connect_instagram": {
        const a: Acc = { id: crypto.randomUUID(), platform: "instagram", external_account_id: "ig1", display_name: "@nangthuvathich", enabled: true, token_expires_at: null, connected_at: new Date().toISOString(), login_name: null };
        accounts = [...accounts.filter((x) => x.platform !== "instagram"), a];
        return a;
      }
      case "account_connect_youtube": {
        const a: Acc = { id: crypto.randomUUID(), platform: "youtube", external_account_id: "UCdemo", display_name: "Kênh demo", enabled: true, token_expires_at: null, connected_at: new Date().toISOString(), login_name: null };
        accounts = [...accounts.filter((x) => x.platform !== "youtube"), a];
        return a;
      }
      case "account_disconnect": accounts = accounts.filter((a) => a.id !== args.id); return null;
      case "tiktok_get": return { account: tiktok, sends: tiktokSends, daily_limit: 5, can_direct: tiktok !== null };
      case "tiktok_creator_info": return { nickname: "Nàng thử & thích", username: "nangthuvathich", privacy_level_options: ["SELF_ONLY"], comment_disabled: false, duet_disabled: false, stitch_disabled: true, max_video_post_duration_sec: 600 };
      case "tiktok_open_video": return null;
      case "tiktok_open_policy": return null;
      case "tiktok_direct_post": {
        const id = String(args.postId);
        tiktokSends = [{ id: crypto.randomUUID(), post_id: id, status: "sent", error: null, publish_id: "v_pub~demo", updated_at: new Date().toISOString(), mode: "direct" } as (typeof tiktokSends)[number], ...tiktokSends.filter((x) => x.post_id !== id)];
        return null;
      }
      case "tiktok_connect": tiktok = { open_id: "tt1", name: "Nàng thử & thích", connected_at: new Date().toISOString() }; return tiktok;
      case "tiktok_disconnect": tiktok = null; return null;
      case "tiktok_refresh_status": return null;
      case "tiktok_send":
      case "tiktok_send_again": {
        const id = String(args.postId);
        tiktokSends = [{ id: crypto.randomUUID(), post_id: id, status: "sent", error: null, publish_id: "v_inbox~demo", updated_at: new Date().toISOString(), mode: "inbox" }, ...tiktokSends.filter((x) => x.post_id !== id)];
        const d = drafts.find((x) => x.id === id) ?? scheduledDrafts.get(id);
        return d?.caption ?? "";
      }
      case "calendar_post": {
        const id = String(args.postId);
        const ts = queue.filter((q) => q.post_id === id);
        const d = drafts.find((x) => x.id === id) ?? scheduledDrafts.get(id);
        if (!d) throw "Không tìm thấy bài.";
        return {
          draft: d, at: ts.find((q) => q.status === "scheduled")?.scheduled_at ?? d.planned_at, youtube_privacy: ts.length ? "public" : null,
          content_editable: ts.every((q) => q.status === "scheduled"),
          targets: ts.map((q) => ({ target_id: q.target_id, platform: q.platform, status: q.status, external_url: q.external_url, error_message: q.error_message })),
        };
      }
      case "calendar_edit_scheduled": {
        const id = String(args.postId);
        const input = args.input as DraftInput;
        const old = scheduledDrafts.get(id);
        if (!old) throw "Không tìm thấy bài.";
        queue = queue.filter((q) => q.post_id !== id);
        drafts.push({ ...old, ...input });
        return demoSchedule(id, String(args.at));
      }
      case "calendar_range": return calRange(String(args.from), String(args.to));
      case "calendar_settings": return { slots: calSlots, youtube_privacy: calPrivacy };
      case "calendar_set_settings": calSlots = (args.slots as string[]).slice().sort(); calPrivacy = String(args.youtubePrivacy); return { slots: calSlots, youtube_privacy: calPrivacy };
      case "calendar_plan": { const only = args.postIds as string[] | null; const all = calPlan(Boolean(args.fromTomorrow)); return only ? all.filter((p) => only.includes(p.post_id)) : all; }
      case "calendar_apply": { let n = 0; const errors: string[] = []; for (const it of args.items as { post_id: string; at: string }[]) { try { demoSchedule(it.post_id, it.at); n++; } catch (e) { errors.push(String(e)); } } return { scheduled: n, errors }; }
      case "calendar_move_post": { let n = 0; for (const q of queue) if (q.post_id === args.postId && q.status === "scheduled") { q.scheduled_at = String(args.at); n++; } return n; }
      case "queue_list": return queue;
      case "history_list": {
        const q = String(args.query ?? "").toLowerCase();
        const done = queue.filter((x) => x.status === "published");
        const sample = done.length > 0 ? done : [
          { target_id: "h1", post_id: "h1", video_file_name: "Review son môi tháng 12.mp4", platform: "youtube" as const, account_name: "Kênh demo", status: "published" as const, scheduled_at: null, published_at: "2026-12-06T12:00:00Z", external_url: "https://youtube.com/shorts/demo", error_message: null, caption: "Review son môi tháng 12 🎄 #noel #review", title: "Review son môi tháng 12", missed: false },
          { target_id: "h2", post_id: "h1", video_file_name: "Review son môi tháng 12.mp4", platform: "threads" as const, account_name: "Kênh demo", status: "published" as const, scheduled_at: null, published_at: "2026-12-06T12:00:00Z", external_url: "https://threads.com/@demo/post/1", error_message: null, caption: "Review son môi tháng 12 🎄 #noel #review", title: null, missed: false },
        ];
        const hit = sample.filter((x) => (!args.platform || x.platform === args.platform) && (!q || `${x.video_file_name} ${x.caption} ${x.title ?? ""}`.toLowerCase().includes(q)));
        const entries = hit.map((x) => ({ target_id: x.target_id, post_id: x.post_id, video_file_name: x.video_file_name, platform: x.platform, account_name: x.account_name, status: x.status, at: x.published_at ?? x.scheduled_at, external_url: x.external_url, caption: x.caption, title: x.title }));
        const by: Record<string, number> = {};
        for (const x of sample) if (x.status === "published") by[x.platform] = (by[x.platform] ?? 0) + 1;
        return { entries, total: entries.length, by_platform: Object.entries(by) };
      }
      case "sync_conflicts": return conflicts;
      case "sync_conflict_resolve": {
        const c = conflicts.find((x) => x.post_id === args.postId && x.field === args.field);
        if (!c) throw "Xung đột này đã được xử lý.";
        if (args.useFile) { const d = drafts.find((x) => x.id === c.post_id); if (d && c.field === "caption") d.caption = c.file_value ?? ""; }
        conflicts = conflicts.filter((x) => x !== c);
        return null;
      }
      case "sync_conflict_resolve_all": {
        const list = conflicts.filter((x) => x.field === args.field);
        for (const c of list) { if (args.useFile) { const d = drafts.find((x) => x.id === c.post_id); if (d && c.field === "caption") d.caption = c.file_value ?? ""; } }
        conflicts = conflicts.filter((x) => x.field !== args.field);
        return { done: list.length, failed: [] };
      }
      case "queue_paused": return paused;
      case "queue_set_paused": paused = Boolean(args.paused); return paused;
      case "queue_schedule": return demoSchedule(String(args.postId), (args.at as string | null) ?? null);
      case "queue_cancel": queue = queue.filter((q) => q.post_id !== args.postId || q.status !== "scheduled"); return 1;
      case "queue_reschedule": { const q = queue.find((x) => x.target_id === args.targetId); if (q) { q.scheduled_at = String(args.at); q.missed = false; } return null; }
      case "queue_retry":
      case "queue_review_not_published": { const q = queue.find((x) => x.target_id === args.targetId); if (q) { q.status = "scheduled"; q.error_message = null; q.scheduled_at = (args.at as string) ?? new Date().toISOString(); } return null; }
      case "queue_review_published": { const q = queue.find((x) => x.target_id === args.targetId); if (q) { q.status = "published"; q.external_url = String(args.url); q.published_at = new Date().toISOString(); } return null; }
      default: throw `Lệnh ${cmd} chưa có trong bản demo.`;
    }
  })();
  return out as T;
}
