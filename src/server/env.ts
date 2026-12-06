import "server-only";
import { z } from "zod";

/**
 * Biến môi trường phía server, kiểm một lần khi dùng lần đầu.
 * Không có giá trị nào ở đây được gửi xuống client.
 */
const schema = z.object({
  APP_BASE_URL: z.url(),
  ALLOWED_EMAILS: z.string().min(3),
  DATABASE_URL: z.string().min(1),
  NEXT_PUBLIC_SUPABASE_URL: z.url(),
  NEXT_PUBLIC_SUPABASE_ANON_KEY: z.string().min(1),
  STORAGE_BUCKET: z.string().min(1),
  S3_ENDPOINT: z.url(),
  S3_REGION: z.string().default("auto"),
  S3_ACCESS_KEY_ID: z.string().min(1),
  S3_SECRET_ACCESS_KEY: z.string().min(1),
  S3_FORCE_PATH_STYLE: z.enum(["true", "false"]).default("false"),
  STORAGE_SIGNED_URL_TTL_SECONDS: z.coerce.number().int().min(60).max(7 * 24 * 3600).default(3600),
  MAX_VIDEO_BYTES: z.coerce.number().int().positive().default(1024 * 1024 * 1024),
  TOKEN_ENCRYPTION_KEY: z.string().min(1),
  TOKEN_KEY_VERSION: z.coerce.number().int().positive().default(1),
  JOBS_HMAC_SECRET: z.string().min(32),
});

export type ServerEnv = z.infer<typeof schema>;

let cached: ServerEnv | undefined;

export function serverEnv(): ServerEnv {
  if (cached) return cached;
  const parsed = schema.safeParse(process.env);
  if (!parsed.success) {
    const missing = parsed.error.issues.map((i) => i.path.join(".")).join(", ");
    throw new Error(`Cấu hình môi trường không hợp lệ: ${missing}. Xem .env.example.`);
  }
  cached = parsed.data;
  return cached;
}
