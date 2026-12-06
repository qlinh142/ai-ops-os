"use client";

import { useActionState } from "react";

import { type LoginState, requestMagicLink } from "./actions";

const initial: LoginState = { sent: false, error: null };

export default function LoginPage() {
  const [state, action, pending] = useActionState(requestMagicLink, initial);
  return (
    <main className="mx-auto flex min-h-screen max-w-sm flex-col justify-center px-6">
      <h1 className="text-2xl font-bold">Đăng nhập</h1>
      <p className="mt-2 text-sm text-mute">Nhập email để nhận link đăng nhập. Chỉ email được cấp quyền mới vào được.</p>
      {state.sent ? (
        <p className="mt-6 rounded-card bg-brand-soft p-4 text-sm" role="status">
          Nếu email này có quyền, link đăng nhập đã được gửi. Mở hộp thư và bấm vào link.
        </p>
      ) : (
        <form action={action} className="mt-6 space-y-3">
          <label className="block text-sm font-medium" htmlFor="email">
            Email
          </label>
          <input
            id="email"
            name="email"
            type="email"
            required
            autoComplete="email"
            className="h-11 w-full rounded-lg border border-line bg-surface px-3"
          />
          {state.error && (
            <p className="text-sm text-bad" role="alert">
              {state.error}
            </p>
          )}
          <button
            type="submit"
            disabled={pending}
            className="h-11 w-full rounded-lg bg-brand font-semibold text-white disabled:opacity-60"
          >
            {pending ? "Đang gửi…" : "Gửi link đăng nhập"}
          </button>
        </form>
      )}
    </main>
  );
}
