/**
 * Phần thuần (không gọi mạng) của hàm đổi mã, để test được.
 * state = base64url(JSON {p: cổng loopback, k: khóa công khai X25519 của phần mềm (base64url), n: nonce}).
 * Kết quả gửi về = base64url(khóa công khai tạm của hàm 32 byte | nonce 24 byte | nacl.box(JSON)).
 */
import nacl from "tweetnacl";

export type AppState = { port: number; key: Uint8Array; nonce: string };

export function b64urlDecode(s: string): Uint8Array {
  return new Uint8Array(Buffer.from(s, "base64url"));
}
export function b64urlEncode(b: Uint8Array): string {
  return Buffer.from(b).toString("base64url");
}

/** Đọc và kiểm `state`. Sai thì trả null (không chuyển hướng đi đâu cả). */
export function parseState(state: unknown): AppState | null {
  if (typeof state !== "string" || state.length > 300) return null;
  try {
    const v = JSON.parse(Buffer.from(state, "base64url").toString("utf8")) as { p?: unknown; k?: unknown; n?: unknown };
    if (typeof v.p !== "number" || !Number.isInteger(v.p) || v.p < 1024 || v.p > 65535) return null;
    if (typeof v.k !== "string" || typeof v.n !== "string" || v.n.length < 16 || v.n.length > 64) return null;
    const key = b64urlDecode(v.k);
    if (key.length !== 32) return null;
    return { port: v.p, key, nonce: v.n };
  } catch {
    return null;
  }
}

export type Delivery =
  | { kind: "meta"; user_token: string }
  | { kind: "threads"; user_id: string; token: string; expires_in: number }
  | { kind: "instagram"; user_id: string; token: string; expires_in: number }
  | { kind: "error"; message: string };

/** Mã hóa kết quả tới khóa công khai của phần mềm và tạo địa chỉ loopback để chuyển trình duyệt về. */
export function sealedRedirect(st: AppState, d: Delivery): string {
  const eph = nacl.box.keyPair();
  const nonce = nacl.randomBytes(24);
  const plain = new TextEncoder().encode(JSON.stringify({ ...d, n: st.nonce }));
  const ct = nacl.box(plain, nonce, st.key, eph.secretKey);
  const out = new Uint8Array(32 + 24 + ct.length);
  out.set(eph.publicKey, 0);
  out.set(nonce, 32);
  out.set(ct, 56);
  return `http://127.0.0.1:${st.port}/cb?d=${b64urlEncode(out)}`;
}

/** Thông điệp lỗi gửi về phần mềm: ngắn, không lặp lại dữ liệu người dùng gửi lên. */
export function errorText(e: unknown): string {
  const m = e instanceof Error ? e.message : String(e);
  return m.slice(0, 300);
}

export const MAX_VIDEO_BYTES = 1024 * 1024 * 1024;

/** Đọc kết quả đổi mã ngắn hạn của Instagram: trả thẳng {access_token, user_id} hoặc bọc trong {data:[...]}. */
export function igShort(v: Record<string, unknown>): { token: string; userId: string } {
  const data = Array.isArray(v.data) ? (v.data[0] as Record<string, unknown> | undefined) : undefined;
  const o = data ?? v;
  const token = typeof o.access_token === "string" ? o.access_token : "";
  if (!token) throw new Error("Instagram không trả token.");
  return { token, userId: String(o.user_id ?? "") };
}

/** Địa chỉ kiểm token trước khi cấp chỗ tải video. Thiếu `platform` thì coi là Threads (bản cũ). */
export function uploadCheckUrl(platform: unknown): string | null {
  if (platform === undefined || platform === "threads") return "https://graph.threads.net/v1.0/me?fields=id";
  if (platform === "instagram") return "https://graph.instagram.com/v27.0/me?fields=user_id";
  // Instagram qua Facebook (Unified login hoặc gắn Page): token người dùng hệ thống hoặc token Page.
  if (platform === "instagram_fb") return "https://graph.facebook.com/v27.0/me?fields=id";
  // TikTok kéo video từ kho riêng đã xác minh với TikTok (PULL_FROM_URL).
  if (platform === "tiktok") return "https://open.tiktokapis.com/v2/user/info/?fields=open_id";
  return null;
}

/** Kho riêng cho TikTok: `<project>-tiktok`, đọc công khai từng file (không liệt kê được), địa chỉ đã xác minh với TikTok. */
export function tiktokBucket(project: string | undefined): string | null {
  const p = (project ?? "").trim();
  return /^[a-z0-9][a-z0-9-]{4,61}$/.test(p) ? `${p}-tiktok` : null;
}

/** Thân yêu cầu /tiktok-token (đã kiểm) hoặc null. Redirect phải là địa chỉ trên máy người dùng như app khai báo. */
export function tiktokTokenRequest(
  body: unknown,
): { code: string; code_verifier: string; redirect_uri: string } | null {
  const b = (body ?? {}) as Record<string, unknown>;
  const code = typeof b.code === "string" ? b.code : "";
  const verifier = typeof b.code_verifier === "string" ? b.code_verifier : "";
  const redirect = typeof b.redirect_uri === "string" ? b.redirect_uri : "";
  if (!code || code.length > 2000) return null;
  if (!/^[A-Za-z0-9\-._~]{43,128}$/.test(verifier)) return null;
  const m = /^http:\/\/127\.0\.0\.1:(\d{2,5})\/callback\/$/.exec(redirect);
  if (!m || Number(m[1]) < 1024 || Number(m[1]) > 65535) return null;
  return { code, code_verifier: verifier, redirect_uri: redirect };
}

/** Phần trả về phần mềm từ token TikTok: chỉ các trường cần, không thêm gì. */
export function tiktokTokens(v: Record<string, unknown>): Record<string, unknown> {
  const s = (k: string) => (typeof v[k] === "string" ? (v[k] as string) : "");
  if (!s("access_token") || !s("open_id")) {
    const err = typeof v.error === "string" ? v.error : "no_token";
    const desc = typeof v.error_description === "string" ? v.error_description : "TikTok không trả token.";
    throw Object.assign(new Error(desc), { code: err });
  }
  return {
    open_id: s("open_id"),
    access_token: s("access_token"),
    refresh_token: s("refresh_token"),
    expires_in: Number(v.expires_in ?? 0),
    refresh_expires_in: Number(v.refresh_expires_in ?? 0),
    scope: s("scope"),
  };
}
