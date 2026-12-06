import { readFile } from "node:fs/promises";
import path from "node:path";
import pg from "pg";

/** Integration test cần TEST_DATABASE_URL (Postgres trống, có quyền tạo schema). Không có thì bỏ qua. */
export const TEST_DB_URL = process.env.TEST_DATABASE_URL;

export async function freshDb(): Promise<pg.Pool> {
  const p = new pg.Pool({ connectionString: TEST_DB_URL, max: 4 });
  await p.query("drop schema if exists public cascade; create schema public;");
  const sql = await readFile(path.resolve("supabase/migrations/0001_v1.sql"), "utf8");
  await p.query(sql);
  return p;
}

export const USER_ID = "11111111-1111-4111-8111-111111111111";

export async function seedTarget(p: pg.Pool, platform = "facebook") {
  const v = await p.query(
    `insert into videos (file_name, storage_path, size_bytes, status, created_by)
     values ('a.mp4', 'videos/' || gen_random_uuid() || '.mp4', 100, 'ready', $1) returning id`,
    [USER_ID],
  );
  const a = await p.query(
    `insert into platform_accounts (platform, external_account_id, display_name, encrypted_token)
     values ($1, gen_random_uuid()::text, 'Tài khoản test', '\\x00') returning id`,
    [platform],
  );
  const post = await p.query(`insert into posts (video_id, created_by) values ($1, $2) returning id`, [
    v.rows[0].id,
    USER_ID,
  ]);
  const t = await p.query(
    `insert into post_targets (post_id, platform_account_id, platform, format) values ($1, $2, $3, 'video') returning id`,
    [post.rows[0].id, a.rows[0].id, platform],
  );
  return { videoId: v.rows[0].id, accountId: a.rows[0].id, postId: post.rows[0].id, targetId: t.rows[0].id as string };
}
