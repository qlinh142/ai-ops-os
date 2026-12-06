import { createHmac, timingSafeEqual } from "node:crypto";

/**
 * Chữ ký cho lời gọi cron tới /api/jobs/*.
 * Header: x-aiops-timestamp (giây Unix) và x-aiops-signature = hex(HMAC-SHA256(secret, `${ts}.${body}`)).
 * Lệch quá 5 phút thì từ chối để chống phát lại.
 */
export const MAX_SKEW_SECONDS = 300;

export function signJob(secret: string, timestamp: number, body: string): string {
  return createHmac("sha256", secret).update(`${timestamp}.${body}`).digest("hex");
}

export function verifyJob(
  secret: string,
  timestampHeader: string | null,
  signatureHeader: string | null,
  body: string,
  nowSeconds: number = Math.floor(Date.now() / 1000),
): boolean {
  if (!timestampHeader || !signatureHeader || !/^\d+$/.test(timestampHeader)) return false;
  const ts = Number(timestampHeader);
  if (Math.abs(nowSeconds - ts) > MAX_SKEW_SECONDS) return false;
  const expected = Buffer.from(signJob(secret, ts, body), "hex");
  const given = Buffer.from(signatureHeader, "hex");
  return given.length === expected.length && timingSafeEqual(given, expected);
}
