import { createCipheriv, createDecipheriv, randomBytes } from "node:crypto";

/**
 * Mã hóa token tài khoản nền tảng bằng AES-256-GCM.
 * Định dạng: [1 byte version][12 byte IV][16 byte tag][ciphertext].
 * Token giải mã chỉ dùng trong adapter, không trả về client, không ghi log.
 */
const IV_BYTES = 12;
const TAG_BYTES = 16;

export type KeyRing = Map<number, Buffer>;

export function parseKey(base64: string): Buffer {
  const key = Buffer.from(base64, "base64");
  if (key.length !== 32) throw new Error("TOKEN_ENCRYPTION_KEY phải là 32 byte mã hóa base64.");
  return key;
}

export function encryptToken(plain: string, key: Buffer, version: number): Buffer {
  if (version < 1 || version > 255) throw new Error("Phiên bản key phải từ 1 đến 255.");
  const iv = randomBytes(IV_BYTES);
  const cipher = createCipheriv("aes-256-gcm", key, iv);
  const body = Buffer.concat([cipher.update(plain, "utf8"), cipher.final()]);
  return Buffer.concat([Buffer.from([version]), iv, cipher.getAuthTag(), body]);
}

export function decryptToken(blob: Buffer, keys: KeyRing): string {
  if (blob.length < 1 + IV_BYTES + TAG_BYTES) throw new Error("Token mã hóa bị hỏng.");
  const version = blob.readUInt8(0);
  const key = keys.get(version);
  if (!key) throw new Error(`Không có key cho phiên bản ${version}.`);
  const iv = blob.subarray(1, 1 + IV_BYTES);
  const tag = blob.subarray(1 + IV_BYTES, 1 + IV_BYTES + TAG_BYTES);
  const body = blob.subarray(1 + IV_BYTES + TAG_BYTES);
  const decipher = createDecipheriv("aes-256-gcm", key, iv);
  decipher.setAuthTag(tag);
  return Buffer.concat([decipher.update(body), decipher.final()]).toString("utf8");
}
