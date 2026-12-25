import nacl from "tweetnacl";
import { describe, expect, it } from "vitest";

import { b64urlDecode, b64urlEncode, igShort, parseState, sealedRedirect, tiktokBucket, tiktokTokenRequest, tiktokTokens, uploadCheckUrl } from "./core";

function state(p: unknown, k: Uint8Array, n = "abcdefghijklmnopqrstuv") {
  return Buffer.from(JSON.stringify({ p, k: b64urlEncode(k), n })).toString("base64url");
}

describe("parseState", () => {
  const kp = nacl.box.keyPair();
  it("nhận state đúng", () => {
    expect(parseState(state(51234, kp.publicKey))?.port).toBe(51234);
  });
  it("từ chối cổng hệ thống, khóa sai độ dài, rác", () => {
    expect(parseState(state(80, kp.publicKey))).toBeNull();
    expect(parseState(state("51234", kp.publicKey))).toBeNull();
    expect(parseState(state(51234, new Uint8Array(31)))).toBeNull();
    expect(parseState("rác")).toBeNull();
    expect(parseState(undefined)).toBeNull();
  });
});

describe("sealedRedirect", () => {
  it("chỉ chuyển về loopback và chỉ chủ khóa mở được", () => {
    const kp = nacl.box.keyPair();
    const st = parseState(state(40001, kp.publicKey));
    if (!st) throw new Error("state hỏng");
    const url = new URL(sealedRedirect(st, { kind: "meta", user_token: "EAAB" }));
    expect(url.origin).toBe("http://127.0.0.1:40001");
    expect(url.search).not.toContain("EAAB");
    const raw = b64urlDecode(url.searchParams.get("d") ?? "");
    const plain = nacl.box.open(raw.slice(56), raw.slice(32, 56), raw.slice(0, 32), kp.secretKey);
    expect(plain).not.toBeNull();
    expect(JSON.parse(new TextDecoder().decode(plain ?? new Uint8Array()))).toEqual({ kind: "meta", user_token: "EAAB", n: "abcdefghijklmnopqrstuv" });
    expect(nacl.box.open(raw.slice(56), raw.slice(32, 56), raw.slice(0, 32), nacl.box.keyPair().secretKey)).toBeNull();
  });
});

describe("Instagram", () => {
  it("đọc kết quả đổi mã cả hai dạng", () => {
    expect(igShort({ access_token: "IGQ", user_id: 1789 })).toEqual({ token: "IGQ", userId: "1789" });
    expect(igShort({ data: [{ access_token: "IGQ", user_id: "1789" }] })).toEqual({ token: "IGQ", userId: "1789" });
    expect(() => igShort({})).toThrow();
  });
  it("chỉ kiểm token với Threads hoặc Instagram", () => {
    expect(uploadCheckUrl(undefined)).toContain("graph.threads.net");
    expect(uploadCheckUrl("instagram")).toContain("graph.instagram.com");
    expect(uploadCheckUrl("instagram_fb")).toContain("graph.facebook.com");
    expect(uploadCheckUrl("tiktok")).toContain("open.tiktokapis.com");
    expect(uploadCheckUrl("https://evil.example")).toBeNull();
  });
  it("kho TikTok theo tên project", () => {
    expect(tiktokBucket("content-publisher-4a54f")).toBe("content-publisher-4a54f-tiktok");
    expect(tiktokBucket(undefined)).toBeNull();
    expect(tiktokBucket("../x")).toBeNull();
  });
});

describe("tiktok", () => {
  const ok = { code: "abc", code_verifier: "a".repeat(64), redirect_uri: "http://127.0.0.1:51234/callback/" };
  it("nhận yêu cầu đổi mã hợp lệ", () => {
    expect(tiktokTokenRequest(ok)).toEqual(ok);
  });
  it("chặn redirect không phải máy người dùng, verifier sai", () => {
    expect(tiktokTokenRequest({ ...ok, redirect_uri: "https://evil.example/callback/" })).toBeNull();
    expect(tiktokTokenRequest({ ...ok, redirect_uri: "http://127.0.0.1:80/callback/" })).toBeNull();
    expect(tiktokTokenRequest({ ...ok, code_verifier: "short" })).toBeNull();
    expect(tiktokTokenRequest({ ...ok, code: "" })).toBeNull();
    expect(tiktokTokenRequest(undefined)).toBeNull();
  });
  it("chỉ trả các trường cần", () => {
    const t = tiktokTokens({ open_id: "o", access_token: "a", refresh_token: "r", expires_in: 86400, refresh_expires_in: 1, extra: "x" });
    expect(t).toEqual({ open_id: "o", access_token: "a", refresh_token: "r", expires_in: 86400, refresh_expires_in: 1, scope: "" });
    expect(() => tiktokTokens({ error: "invalid_grant", error_description: "bad" })).toThrow("bad");
  });
});
