import "server-only";
import pg from "pg";

import { serverEnv } from "@/server/env";

export type Db = pg.Pool | pg.PoolClient;

const g = globalThis as unknown as { __aiopsPool?: pg.Pool };

/** Một pool cho cả tiến trình (giữ qua hot reload ở dev). */
export function pool(): pg.Pool {
  g.__aiopsPool ??= new pg.Pool({ connectionString: serverEnv().DATABASE_URL, max: 5 });
  return g.__aiopsPool;
}

/** Chạy fn trong một transaction; lỗi thì rollback. */
export async function withTx<T>(fn: (client: pg.PoolClient) => Promise<T>, p: pg.Pool = pool()): Promise<T> {
  const client = await p.connect();
  try {
    await client.query("begin");
    const result = await fn(client);
    await client.query("commit");
    return result;
  } catch (error) {
    await client.query("rollback");
    throw error;
  } finally {
    client.release();
  }
}
