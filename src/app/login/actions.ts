"use server";

import { z } from "zod";

import { isAllowedEmail, parseAllowlist } from "@/server/auth/allowlist";
import { supabaseServer } from "@/server/auth/session";
import { serverEnv } from "@/server/env";

export type LoginState = { sent: boolean; error: string | null };

/**
 * Gửi magic link. Email ngoài allowlist không được gửi link, nhưng thông báo trả về
 * giống hệt để không lộ ai nằm trong danh sách.
 */
export async function requestMagicLink(_prev: LoginState, form: FormData): Promise<LoginState> {
  const parsed = z.email().safeParse(String(form.get("email") ?? "").trim());
  if (!parsed.success) return { sent: false, error: "Email chưa đúng định dạng." };
  const env = serverEnv();
  if (isAllowedEmail(parsed.data, parseAllowlist(env.ALLOWED_EMAILS))) {
    const supabase = await supabaseServer();
    const { error } = await supabase.auth.signInWithOtp({
      email: parsed.data,
      options: { emailRedirectTo: `${env.APP_BASE_URL}/auth/callback`, shouldCreateUser: true },
    });
    if (error) return { sent: false, error: "Chưa gửi được link đăng nhập. Thử lại sau ít phút." };
  }
  return { sent: true, error: null };
}
