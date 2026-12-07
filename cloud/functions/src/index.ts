/**
 * Hàm đổi mã của Content Publisher (ADR-B-08). Ba đường:
 *  GET  /meta            Facebook Login for Business trả mã về đây → token người dùng dài hạn.
 *  GET  /threads         Threads Login trả mã về đây → token Threads dài hạn (60 ngày).
 *  POST /threads-upload  Cấp địa chỉ ký tạm để tải video lên kho cloud, vì Threads chỉ nhận video có địa chỉ công khai.
 * Không lưu token, không có cơ sở dữ liệu. App Secret nằm trong Secret Manager (defineSecret).
 */
import { randomUUID } from "node:crypto";

import { initializeApp } from "firebase-admin/app";
import { getStorage } from "firebase-admin/storage";
import { defineSecret, defineString } from "firebase-functions/params";
import { onRequest } from "firebase-functions/v2/https";

import { MAX_VIDEO_BYTES, errorText, parseState, sealedRedirect, type Delivery } from "./core.js";

initializeApp();

const GRAPH = "https://graph.facebook.com/v27.0";
const THREADS = "https://graph.threads.net";
const META_APP_ID = defineString("META_APP_ID");
const THREADS_APP_ID = defineString("THREADS_APP_ID");
/** Địa chỉ gốc của hàm, ví dụ https://asia-southeast1-<project>.cloudfunctions.net/doima. Phải trùng với địa chỉ khai báo trong Meta App. */
const EXCHANGE_URL = defineString("EXCHANGE_URL");
const META_APP_SECRET = defineSecret("META_APP_SECRET");
const THREADS_APP_SECRET = defineSecret("THREADS_APP_SECRET");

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

async function metaExchange(code: string, redirectUri: string): Promise<Delivery> {
  const id = META_APP_ID.value();
  const secret = META_APP_SECRET.value();
  const short = await json(
    `${GRAPH}/oauth/access_token?${new URLSearchParams({ client_id: id, client_secret: secret, redirect_uri: redirectUri, code })}`,
  );
  const long = await json(
    `${GRAPH}/oauth/access_token?${new URLSearchParams({
      grant_type: "fb_exchange_token",
      client_id: id,
      client_secret: secret,
      fb_exchange_token: String(short.access_token),
    })}`,
  );
  return { kind: "meta", user_token: String(long.access_token) };
}

async function threadsExchange(code: string, redirectUri: string): Promise<Delivery> {
  const id = THREADS_APP_ID.value();
  const secret = THREADS_APP_SECRET.value();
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
  { region: "asia-southeast1", secrets: [META_APP_SECRET, THREADS_APP_SECRET], maxInstances: 3, timeoutSeconds: 60, cors: false },
  async (req, res) => {
    res.set("Cache-Control", "no-store");
    res.set("Referrer-Policy", "no-referrer");
    const path = req.path.replace(/\/+$/, "");

    if (req.method === "GET" && (path === "/meta" || path === "/threads")) {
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
          d = path === "/meta" ? await metaExchange(code, redirect) : await threadsExchange(code, redirect);
        } catch (e) {
          d = { kind: "error", message: errorText(e) };
        }
      }
      res.redirect(302, sealedRedirect(st, d));
      return;
    }

    if (req.method === "POST" && path === "/threads-upload") {
      const auth = req.get("authorization") ?? "";
      const token = auth.startsWith("Bearer ") ? auth.slice(7) : "";
      const size = Number((req.body as { size?: unknown } | undefined)?.size);
      if (!token || token.length > 1000 || !Number.isInteger(size) || size <= 0 || size > MAX_VIDEO_BYTES) {
        res.status(400).json({ error: "bad_request" });
        return;
      }
      // Chỉ người có token Threads hợp lệ của app này mới được cấp chỗ tải.
      const me = await fetch(`${THREADS}/v1.0/me?fields=id`, {
        headers: { Authorization: `Bearer ${token}` },
        signal: AbortSignal.timeout(15_000),
      }).catch(() => null);
      if (!me?.ok) {
        res.status(401).json({ error: "unauthorized" });
        return;
      }
      const file = getStorage().bucket().file(`threads-tam/${randomUUID()}.mp4`);
      const [uploadUrl] = await file.getSignedUrl({
        version: "v4",
        action: "write",
        expires: Date.now() + 60 * 60 * 1000,
        contentType: "video/mp4",
      });
      const [videoUrl] = await file.getSignedUrl({ version: "v4", action: "read", expires: Date.now() + 3 * 60 * 60 * 1000 });
      res.json({ upload_url: uploadUrl, video_url: videoUrl });
      return;
    }

    res.status(404).send("Không có gì ở đây.");
  },
);
