import { PLATFORM_NAME, shortTime, type Account, type Platform, type SyncConflict } from "./api";

const DAY_MS = 86_400_000;
/** Ngày theo giờ Việt Nam (số ngày từ 1970), để so "hôm nay". */
export const vnDay = (iso: string | number) =>
  Math.floor((new Date(iso).getTime() + 7 * 3_600_000) / DAY_MS);

/** Tài khoản có vấn đề: hết hạn đăng nhập (đỏ) hoặc sắp hết hạn trong 7 ngày (vàng). Tài khoản tắt là do người dùng chọn. */
export function accountProblems(accounts: Account[], now: number) {
  const bad: string[] = [];
  const soon: string[] = [];
  for (const a of accounts) {
    if (!a.enabled || !a.token_expires_at) continue;
    const t = Date.parse(a.token_expires_at);
    if (t <= now) bad.push(PLATFORM_NAME[a.platform]);
    else if (t - now < 7 * DAY_MS) soon.push(PLATFORM_NAME[a.platform]);
  }
  return { bad, soon };
}

/** Giá trị một trường xung đột cho người đọc: giờ Việt Nam, tên nền tảng, "(trống)". */
export function show(c: SyncConflict, v: string | null): string {
  if (v === null || v === "") return "(trống)";
  if (c.field === "planned_at") return shortTime(v);
  if (c.field === "platforms") {
    try {
      const ps = JSON.parse(v) as Platform[];
      return ps.length
        ? ps.map((p) => PLATFORM_NAME[p] ?? p).join(", ")
        : "(không nền tảng)";
    } catch {
      return v;
    }
  }
  return v;
}

