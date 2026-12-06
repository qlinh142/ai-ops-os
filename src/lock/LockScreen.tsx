import { useCallback, useEffect, useRef, useState } from "react";

import { api, errorText, type HelloResult } from "../lib/api";

const MESSAGE: Record<Exclude<HelloResult, "verified" | "unsupported">, string> = {
  canceled: "Chưa mở khóa. Bấm nút để thử lại.",
  not_configured: "Máy chưa bật Windows Hello. Vào Cài đặt Windows > Tài khoản > Tùy chọn đăng nhập, đặt mã PIN rồi thử lại.",
  failed: "Windows Hello không phản hồi. Thử lại, nếu vẫn lỗi hãy khởi động lại máy.",
};

/** P-001 / ADR-B-03: mở phần mềm phải qua Windows Hello. Lõi Rust cũng chặn lệnh khi chưa mở khóa. */
export function LockScreen({ onUnlocked }: { onUnlocked: () => void }) {
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const asked = useRef(false);

  const tryUnlock = useCallback(async () => {
    setBusy(true);
    setMessage(null);
    try {
      const r = await api.unlock();
      if (r === "verified" || r === "unsupported") onUnlocked();
      else setMessage(MESSAGE[r]);
    } catch (e) {
      setMessage(errorText(e));
    } finally {
      setBusy(false);
    }
  }, [onUnlocked]);

  useEffect(() => {
    if (asked.current) return;
    asked.current = true;
    void tryUnlock();
  }, [tryUnlock]);

  return (
    <div className="flex min-h-screen items-center justify-center p-4">
      <section className="w-full max-w-md rounded-card border border-line bg-surface p-6 text-center">
        <h1 className="text-2xl font-bold">Content Publisher đang khóa</h1>
        <p className="mt-2 text-mute">Mở khóa bằng vân tay, khuôn mặt hoặc mã PIN Windows của bạn.</p>
        <button
          className="mt-5 min-h-11 rounded-lg bg-brand px-5 font-semibold text-white disabled:opacity-60"
          onClick={() => void tryUnlock()}
          disabled={busy}
        >
          {busy ? "Đang chờ Windows Hello…" : "Mở khóa bằng Windows Hello"}
        </button>
        {message && (
          <p role="alert" className="mt-4 rounded-lg bg-warn-soft p-3 text-sm text-warn">
            {message}
          </p>
        )}
      </section>
    </div>
  );
}
