/** Ngày giờ theo giờ Việt Nam cho các màn dạng lịch tuần (Lịch đăng, Lịch sử). */
export const DAY = 86_400_000;
export const VN = 7 * 3_600_000;
export const WEEKDAY = ["CN", "T2", "T3", "T4", "T5", "T6", "T7"];

/** Ngày (giờ Việt Nam) dưới dạng số ms của 00:00 UTC cùng ngày, để cộng trừ ngày cho dễ. */
export function vnDay(ms: number): number {
  return Math.floor((ms + VN) / DAY) * DAY;
}
/** Thứ Hai của tuần chứa ngày `day`. */
export function monday(day: number): number {
  const wd = new Date(day).getUTCDay();
  return day - ((wd + 6) % 7) * DAY;
}
/** Ngày + "HH:MM" giờ Việt Nam → ISO UTC. */
export function slotIso(day: number, hhmm: string): string {
  const [h, m] = hhmm.split(":").map(Number);
  return new Date(day + ((h ?? 0) * 60 + (m ?? 0)) * 60_000 - VN).toISOString().replace(/\.\d{3}Z$/, "Z");
}
export function hhmm(iso: string): string {
  const d = new Date(Date.parse(iso) + VN);
  return `${String(d.getUTCHours()).padStart(2, "0")}:${String(d.getUTCMinutes()).padStart(2, "0")}`;
}
export function dm(day: number): string {
  const d = new Date(day);
  return `${String(d.getUTCDate()).padStart(2, "0")}/${String(d.getUTCMonth() + 1).padStart(2, "0")}`;
}
export function dayTime(iso: string): string {
  return `${WEEKDAY[new Date(vnDay(Date.parse(iso))).getUTCDay()]} ${dm(vnDay(Date.parse(iso)))} ${hhmm(iso)}`;
}

