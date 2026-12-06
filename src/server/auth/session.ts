import "server-only";
import { createServerClient } from "@supabase/ssr";
import { cookies } from "next/headers";

import { isAllowedEmail, parseAllowlist } from "@/server/auth/allowlist";
import { serverEnv } from "@/server/env";
import { HttpError } from "@/server/http";

export type SessionUser = { id: string; email: string };

/** Supabase client theo cookie của request; chỉ dùng cho Auth (dữ liệu đi qua Postgres trực tiếp). */
export async function supabaseServer() {
  const env = serverEnv();
  const store = await cookies();
  return createServerClient(env.NEXT_PUBLIC_SUPABASE_URL, env.NEXT_PUBLIC_SUPABASE_ANON_KEY, {
    cookies: {
      getAll: () => store.getAll(),
      setAll: (list) => {
        try {
          for (const { name, value, options } of list) store.set(name, value, options);
        } catch {
          // Server Component không ghi cookie được; proxy.ts làm mới phiên.
        }
      },
    },
  });
}

/** Người dùng hiện tại nếu đã đăng nhập và nằm trong allowlist, ngược lại null. */
export async function currentUser(): Promise<SessionUser | null> {
  const supabase = await supabaseServer();
  const { data, error } = await supabase.auth.getUser();
  if (error || !data.user?.email) return null;
  if (!isAllowedEmail(data.user.email, parseAllowlist(serverEnv().ALLOWED_EMAILS))) return null;
  return { id: data.user.id, email: data.user.email };
}

/** Dùng ở mọi route API: không có phiên hợp lệ thì 401. */
export async function requireUser(): Promise<SessionUser> {
  const user = await currentUser();
  if (!user) throw new HttpError(401, "unauthenticated", "Phiên đăng nhập đã hết hạn. Đăng nhập lại.");
  return user;
}
