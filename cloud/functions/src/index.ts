/**
 * Hàm đổi mã của Content Publisher (ADR-B-08). Bốn đường:
 *  GET  /meta            Facebook Login for Business trả mã về đây → token người dùng dài hạn. Instagram API with
 *                        Unified Login dùng chung đường này (cấu hình riêng) → token người dùng hệ thống.
 *  GET  /instagram       Instagram Login (không cần Page) trả mã về đây → token Instagram dài hạn (60 ngày).
 *  GET  /threads         Threads Login trả mã về đây → token Threads dài hạn (60 ngày).
 *  POST /tiktok-token   TikTok Login Kit (Desktop) trả mã về máy người dùng; phần mềm gửi {code, code_verifier,
 *                        redirect_uri} lên đây để đổi token (Client secret chỉ ở đây). Trả JSON token.
 *  POST /tiktok-refresh  Làm mới token TikTok (24 giờ). Thân {refresh_token}.
 *                        Hai đường TikTok nhận thêm `sandbox: true` để dùng app Sandbox (chỉ để quay video nộp duyệt).
 *  POST /threads-upload  Cấp địa chỉ ký tạm để tải video lên kho cloud, vì Threads và Instagram Login chỉ nhận
 *                        video có địa chỉ công khai. Thân {size, platform: "threads" | "instagram" | "instagram_fb" | "tiktok"}.
 *                        TikTok: file nằm ở kho riêng `<project>-tiktok` (đã xác minh với TikTok), video_url là địa chỉ
 *                        công khai không ký vì TikTok chỉ kéo từ địa chỉ có tiền tố đã xác minh.
 * Nền tảng nào chưa điền mã app (để trống) thì đường của nó báo chưa thiết lập; các đường khác vẫn chạy.
 * Không lưu token, không có cơ sở dữ liệu. App Secret nằm trong Secret Manager (defineSecret).
 */
import { randomUUID } from "node:crypto";

import { initializeApp } from "firebase-admin/app";
import { getStorage } from "firebase-admin/storage";
import { defineSecret, defineString } from "firebase-functions/params";
import { onRequest } from "firebase-functions/v2/https";

import {
  MAX_VIDEO_BYTES,
  errorText,
  igShort,
  parseState,
  sealedRedirect,
  tiktokBucket,
  tiktokTokenRequest,
  tiktokTokens,
  uploadCheckUrl,
  type Delivery,
} from "./core.js";

initializeApp();

const GRAPH = "https://graph.facebook.com/v27.0";
const THREADS = "https://graph.threads.net";
const IG_API = "https://api.instagram.com";
const IG_GRAPH = "https://graph.instagram.com";
const META_APP_ID = defineString("META_APP_ID", { default: "" });
const INSTAGRAM_APP_ID = defineString("INSTAGRAM_APP_ID", { default: "" });
const THREADS_APP_ID = defineString("THREADS_APP_ID", { default: "" });
/** Địa chỉ gốc của hàm, ví dụ https://asia-southeast1-<project>.cloudfunctions.net/doima. Phải trùng với địa chỉ khai báo trong Meta App. */
const EXCHANGE_URL = defineString("EXCHANGE_URL");
const META_APP_SECRET = defineSecret("META_APP_SECRET");
const THREADS_APP_SECRET = defineSecret("THREADS_APP_SECRET");
const INSTAGRAM_APP_SECRET = defineSecret("INSTAGRAM_APP_SECRET");
const TIKTOK_CLIENT_KEY = defineString("TIKTOK_CLIENT_KEY", { default: "" });
const TIKTOK_CLIENT_SECRET = defineSecret("TIKTOK_CLIENT_SECRET");
/** App Sandbox của TikTok, dùng khi quay video nộp duyệt quyền mới. Bỏ trống thì `sandbox: true` báo chưa thiết lập. */
const TIKTOK_SANDBOX_CLIENT_KEY = defineString("TIKTOK_SANDBOX_CLIENT_KEY", { default: "" });
const TIKTOK_SANDBOX_CLIENT_SECRET = defineSecret("TIKTOK_SANDBOX_CLIENT_SECRET");
const TIKTOK_TOKEN = "https://open.tiktokapis.com/v2/oauth/token/";

/** Gọi máy chủ token của TikTok với Client key/secret của hàm. Lỗi: ném Error có `code` (not_configured, invalid_grant...). */
async function tiktokToken(params: Record<string, string>, sandbox: boolean): Promise<Record<string, unknown>> {
  const key = (sandbox ? TIKTOK_SANDBOX_CLIENT_KEY : TIKTOK_CLIENT_KEY).value().trim();
  const secret = (sandbox ? TIKTOK_SANDBOX_CLIENT_SECRET : TIKTOK_CLIENT_SECRET).value().trim();
  if (!key || !secret || secret === "-") {
    throw Object.assign(new Error("Hàm chưa thiết lập TikTok. Chạy lại trien-khai.sh."), { code: "not_configured" });
  }
  const r = await fetch(TIKTOK_TOKEN, {
    method: "POST",
    headers: { "Content-Type": "application/x-www-form-urlencoded", "Cache-Control": "no-cache" },
    body: new URLSearchParams({ client_key: key, client_secret: secret, ...params }),
    signal: AbortSignal.timeout(20_000),
  });
  const body = (await r.json().catch(() => ({}))) as Record<string, unknown>;
  return tiktokTokens(body);
}

async function json(url: string, init?: RequestInit): Promise<Record<string, unknown>> {
  const r = await fetch(url, { ...init, signal: AbortSignal.timeout(20_000) });
  const body = (await r.json().catch(() => ({}))) as Record<string, unknown>;
  if (!r.ok) {
    const err = body.error as { message?: string } | string | undefined;
    const msg = typeof err === "string" ? err : (err?.message ?? `HTTP ${r.status}`);
    throw new Error(`Meta từ chối: ${msg}`);
  }
  return body;
}

/** Địa chỉ chuyển hướng phải trùng từng ký tự với địa chỉ khai báo trong Meta App, nên lấy từ cấu hình, không từ header. */
function redirectUri(path: string): string {
  return `${EXCHANGE_URL.value().replace(/\/+$/, "")}${path}`;
}

/** Mã app và App Secret của một nền tảng; thiếu thì báo chưa thiết lập (không gọi Meta). */
function creds(id: string, secret: string, name: string): { id: string; secret: string } {
  if (!id.trim() || !secret.trim() || secret.trim() === "-") throw new Error(`Hàm chưa thiết lập ${name}. Chạy lại trien-khai.sh.`);
  return { id: id.trim(), secret: secret.trim() };
}

async function metaExchange(code: string, redirectUri: string): Promise<Delivery> {
  const { id, secret } = creds(META_APP_ID.value(), META_APP_SECRET.value(), "Facebook");
  const short = await json(
    `${GRAPH}/oauth/access_token?${new URLSearchParams({ client_id: id, client_secret: secret, redirect_uri: redirectUri, code })}`,
  );
  // Instagram API with Unified Login (cấu hình "System-user access token, hết hạn Never") trả thẳng token
  // người dùng hệ thống không hết hạn; Meta có thể từ chối đổi token này sang dài hạn. Khi đó dùng token vừa nhận.
  const long = await json(
    `${GRAPH}/oauth/access_token?${new URLSearchParams({
      grant_type: "fb_exchange_token",
      client_id: id,
      client_secret: secret,
      fb_exchange_token: String(short.access_token),
    })}`,
  ).catch(() => short);
  return { kind: "meta", user_token: String(long.access_token) };
}

async function instagramExchange(code: string, redirectUri: string): Promise<Delivery> {
  const { id, secret } = creds(INSTAGRAM_APP_ID.value(), INSTAGRAM_APP_SECRET.value(), "Instagram");
  const short = await json(`${IG_API}/oauth/access_token`, {
    method: "POST",
    body: new URLSearchParams({ client_id: id, client_secret: secret, grant_type: "authorization_code", redirect_uri: redirectUri, code }),
  });
  const s = igShort(short);
  const long = await json(
    `${IG_GRAPH}/access_token?${new URLSearchParams({ grant_type: "ig_exchange_token", client_secret: secret, access_token: s.token })}`,
  );
  return { kind: "instagram", user_id: s.userId, token: String(long.access_token), expires_in: Number(long.expires_in ?? 0) };
}

async function threadsExchange(code: string, redirectUri: string): Promise<Delivery> {
  const { id, secret } = creds(THREADS_APP_ID.value(), THREADS_APP_SECRET.value(), "Threads");
  const short = await json(`${THREADS}/oauth/access_token`, {
    method: "POST",
    body: new URLSearchParams({ client_id: id, client_secret: secret, grant_type: "authorization_code", redirect_uri: redirectUri, code }),
  });
  const long = await json(
    `${THREADS}/access_token?${new URLSearchParams({ grant_type: "th_exchange_token", client_secret: secret, access_token: String(short.access_token) })}`,
  );
  return {
    kind: "threads",
    user_id: String(short.user_id),
    token: String(long.access_token),
    expires_in: Number(long.expires_in ?? 0),
  };
}

export const doima = onRequest(
  { region: "asia-southeast1", secrets: [META_APP_SECRET, THREADS_APP_SECRET, INSTAGRAM_APP_SECRET, TIKTOK_CLIENT_SECRET, TIKTOK_SANDBOX_CLIENT_SECRET], maxInstances: 3, timeoutSeconds: 60, cors: false },
  async (req, res) => {
    res.set("Cache-Control", "no-store");
    res.set("Referrer-Policy", "no-referrer");
    const path = req.path.replace(/\/+$/, "");

    if (req.method === "GET" && (path === "/meta" || path === "/threads" || path === "/instagram")) {
      const st = parseState(req.query.state);
      if (!st) {
        res.status(400).send("Phiên đăng nhập không hợp lệ. Quay lại Content Publisher và thử lại.");
        return;
      }
      let d: Delivery;
      const code = typeof req.query.code === "string" ? req.query.code : "";
      if (!code || code.length > 2000) {
        d = { kind: "error", message: "Bạn đã hủy hoặc chưa cho phép quyền." };
      } else {
        try {
          const redirect = redirectUri(path);
          d =
            path === "/meta"
              ? await metaExchange(code, redirect)
              : path === "/instagram"
                ? await instagramExchange(code, redirect)
                : await threadsExchange(code, redirect);
        } catch (e) {
          d = { kind: "error", message: errorText(e) };
        }
      }
      res.redirect(302, sealedRedirect(st, d));
      return;
    }

    if (req.method === "POST" && (path === "/tiktok-token" || path === "/tiktok-refresh")) {
      let params: Record<string, string> | null = null;
      if (path === "/tiktok-token") {
        const t = tiktokTokenRequest(req.body);
        if (t) params = { grant_type: "authorization_code", ...t };
      } else {
        const rt = (req.body as { refresh_token?: unknown } | undefined)?.refresh_token;
        if (typeof rt === "string" && rt.length > 0 && rt.length <= 1000) params = { grant_type: "refresh_token", refresh_token: rt };
      }
      if (!params) {
        res.status(400).json({ error: "bad_request", error_description: "Yêu cầu không hợp lệ." });
        return;
      }
      try {
        const sandbox = (req.body as { sandbox?: unknown } | undefined)?.sandbox === true;
        res.json(await tiktokToken(params, sandbox));
      } catch (e) {
        const code = (e as { code?: unknown }).code;
        res.status(400).json({ error: typeof code === "string" ? code : "tiktok", error_description: errorText(e) });
      }
      return;
    }

    if (req.method === "POST" && path === "/threads-upload") {
      const auth = req.get("authorization") ?? "";
      const token = auth.startsWith("Bearer ") ? auth.slice(7) : "";
      const body = req.body as { size?: unknown; platform?: unknown } | undefined;
      const size = Number(body?.size);
      const check = uploadCheckUrl(body?.platform);
      if (!token || token.length > 1000 || !check || !Number.isInteger(size) || size <= 0 || size > MAX_VIDEO_BYTES) {
        res.status(400).json({ error: "bad_request" });
        return;
      }
      // Chỉ người có token Threads hoặc Instagram hợp lệ mới được cấp chỗ tải.
      const me = await fetch(check, {
        headers: { Authorization: `Bearer ${token}` },
        signal: AbortSignal.timeout(15_000),
      }).catch(() => null);
      if (!me?.ok) {
        res.status(401).json({ error: "unauthorized" });
        return;
      }
      const tiktok = body?.platform === "tiktok";
      const tiktokName = tiktok ? tiktokBucket(process.env.GCLOUD_PROJECT) : null;
      if (tiktok && !tiktokName) {
        res.status(500).json({ error: "not_configured" });
        return;
      }
      const file = tiktokName
        ? getStorage().bucket(tiktokName).file(`tam/${randomUUID()}.mp4`)
        : getStorage().bucket().file(`threads-tam/${randomUUID()}.mp4`);
      const [uploadUrl] = await file.getSignedUrl({
        version: "v4",
        action: "write",
        expires: Date.now() + 60 * 60 * 1000,
        contentType: "video/mp4",
      });
      const videoUrl = tiktokName
        ? `https://storage.googleapis.com/${tiktokName}/${file.name}`
        : (await file.getSignedUrl({ version: "v4", action: "read", expires: Date.now() + 3 * 60 * 60 * 1000 }))[0];
      // Phần mềm xóa ngay khi nền tảng đã nhận xong video; quy tắc tự xóa sau 1 ngày vẫn dọn nếu lỡ.
      const [deleteUrl] = await file.getSignedUrl({ version: "v4", action: "delete", expires: Date.now() + 3 * 60 * 60 * 1000 });
      res.json({ upload_url: uploadUrl, video_url: videoUrl, delete_url: deleteUrl });
      return;
    }

    res.status(404).send("Không có gì ở đây.");
  },
);
