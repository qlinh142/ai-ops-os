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
