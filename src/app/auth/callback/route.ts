import { NextResponse } from "next/server";

import { supabaseServer } from "@/server/auth/session";

/** Đích của magic link: đổi mã lấy phiên rồi về Kho video. */
export async function GET(request: Request) {
  const url = new URL(request.url);
  const code = url.searchParams.get("code");
  if (code) {
    const supabase = await supabaseServer();
    const { error } = await supabase.auth.exchangeCodeForSession(code);
    if (!error) return NextResponse.redirect(new URL("/library", url.origin));
  }
  return NextResponse.redirect(new URL("/login?error=link", url.origin));
}
