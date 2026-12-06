import { randomBytes } from "node:crypto";
import { describe, expect, it } from "vitest";

import { isAllowedEmail, parseAllowlist } from "@/server/auth/allowlist";
import { decryptToken, encryptToken, parseKey } from "@/server/crypto/token-cipher";
import { MAX_SKEW_SECONDS, signJob, verifyJob } from "@/server/jobs/hmac";

describe("allowlist (P-001)", () => {
  const list = parseAllowlist(" Owner@Example.com , ,second@example.com");
  it("so khớp không phân biệt hoa thường và khoảng trắng", () => {
    expect(isAllowedEmail("owner@example.com", list)).toBe(true);
    expect(isAllowedEmail("  SECOND@example.com ", list)).toBe(true);
  });
  it("từ chối email lạ, rỗng hoặc null", () => {
    expect(isAllowedEmail("intruder@example.com", list)).toBe(false);
    expect(isAllowedEmail("", list)).toBe(false);
    expect(isAllowedEmail(null, list)).toBe(false);
  });
});

describe("token cipher", () => {
  const key = randomBytes(32);
  it("mã hóa rồi giải mã ra đúng token", () => {
    const blob = encryptToken("EAAG-secret-token", key, 1);
    expect(blob.includes(Buffer.from("EAAG-secret-token"))).toBe(false);
    expect(decryptToken(blob, new Map([[1, key]]))).toBe("EAAG-secret-token");
  });
  it("hai lần mã hóa cho kết quả khác nhau (IV ngẫu nhiên)", () => {
    expect(encryptToken("x", key, 1).equals(encryptToken("x", key, 1))).toBe(false);
  });
  it("phát hiện dữ liệu bị sửa", () => {
    const blob = encryptToken("token", key, 1);
    blob[blob.length - 1]! ^= 0xff;
    expect(() => decryptToken(blob, new Map([[1, key]]))).toThrow();
  });
  it("dùng đúng key theo phiên bản khi xoay key", () => {
    const k2 = randomBytes(32);
    const old = encryptToken("cũ", key, 1);
    const fresh = encryptToken("mới", k2, 2);
    const ring = new Map([
      [1, key],
      [2, k2],
    ]);
    expect(decryptToken(old, ring)).toBe("cũ");
    expect(decryptToken(fresh, ring)).toBe("mới");
    expect(() => decryptToken(fresh, new Map([[1, key]]))).toThrow(/phiên bản 2/);
  });
  it("từ chối key không đủ 32 byte", () => {
    expect(() => parseKey(Buffer.alloc(16).toString("base64"))).toThrow();
  });
});

describe("HMAC cho cron", () => {
  const secret = "s".repeat(40);
  const now = 1_800_000_000;
  it("chấp nhận chữ ký đúng", () => {
    expect(verifyJob(secret, String(now), signJob(secret, now, "{}"), "{}", now)).toBe(true);
  });
  it("từ chối chữ ký sai, body bị đổi, thiếu header", () => {
    const sig = signJob(secret, now, "{}");
    expect(verifyJob("x".repeat(40), String(now), sig, "{}", now)).toBe(false);
    expect(verifyJob(secret, String(now), sig, '{"a":1}', now)).toBe(false);
    expect(verifyJob(secret, null, sig, "{}", now)).toBe(false);
    expect(verifyJob(secret, String(now), null, "{}", now)).toBe(false);
    expect(verifyJob(secret, "abc", sig, "{}", now)).toBe(false);
  });
  it("từ chối lời gọi cũ hơn 5 phút (chống phát lại)", () => {
    const ts = now - MAX_SKEW_SECONDS - 1;
    expect(verifyJob(secret, String(ts), signJob(secret, ts, "{}"), "{}", now)).toBe(false);
  });
});
