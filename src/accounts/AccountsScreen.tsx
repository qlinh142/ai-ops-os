import { useCallback, useEffect, useState } from "react";

import { PLATFORMS, PLATFORM_NAME, api, errorText, shortTime, type AccountsView, type Platform } from "../lib/api";

type Load = { kind: "loading" } | { kind: "error"; message: string } | { kind: "ready"; view: AccountsView };

const LATER: Partial<Record<Platform, string>> = {
  facebook: "Có ở bản 0.0.5",
  instagram: "Có ở bản 0.0.5",
  threads: "Có ở bản 0.0.5",
};

/** P-040 Tài khoản: kết nối mỗi nền tảng một tài khoản. Đăng nhập trên trang chính thức, phần mềm không hỏi mật khẩu. */
export function AccountsScreen() {
  const [load, setLoad] = useState<Load>({ kind: "loading" });
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<{ ok: boolean; text: string } | null>(null);
  const [confirm, setConfirm] = useState<string | null>(null);

  const reload = useCallback(
    () =>
      api.accounts().then(
        (view) => setLoad({ kind: "ready", view }),
        (e: unknown) => setLoad({ kind: "error", message: errorText(e) }),
      ),
    [],
  );
  useEffect(() => {
    void reload();
  }, [reload]);

  async function connectYoutube() {
    setBusy(true);
    setMessage(null);
    try {
      const acc = await api.connectYoutube();
      setMessage({ ok: true, text: `Đã kết nối kênh ${acc.display_name}.` });
      await reload();
    } catch (e) {
      setMessage({ ok: false, text: errorText(e) });
    } finally {
      setBusy(false);
    }
  }

  async function disconnect(id: string) {
    setConfirm(null);
    setMessage(null);
    try {
      await api.disconnectAccount(id);
      setMessage({ ok: true, text: "Đã ngắt kết nối và xóa quyền đã lưu trên máy." });
      await reload();
    } catch (e) {
      setMessage({ ok: false, text: errorText(e) });
    }
  }

  if (load.kind === "loading") return <p className="text-mute">Đang tải tài khoản…</p>;
  if (load.kind === "error") {
    return (
      <div role="alert" className="rounded-card bg-bad-soft p-4 text-bad">
        <p className="font-semibold">Không tải được tài khoản.</p>
        <p className="mt-1 text-sm">{load.message}</p>
        <button className="mt-3 min-h-11 rounded-lg border border-bad px-4 font-semibold" onClick={() => void reload()}>
          Thử lại
        </button>
      </div>
    );
  }

  const { accounts, youtube_ready } = load.view;
  return (
    <section>
      <h1 className="text-2xl font-bold">Tài khoản</h1>
      <p className="mt-1 text-mute">Mỗi nền tảng kết nối một tài khoản. Bạn đăng nhập trên trang của nền tảng, phần mềm không bao giờ hỏi mật khẩu.</p>
      {busy && (
        <p role="status" className="mt-3 rounded-lg bg-brand-soft p-3 text-sm">
          Đã mở trang đăng nhập Google trên trình duyệt. Chọn tài khoản có kênh YouTube và bấm Cho phép (nếu thấy cảnh báo “Google chưa xác minh ứng dụng”, bấm Nâng cao rồi Tiếp tục). Phần mềm chờ tối đa 5 phút.
        </p>
      )}
      {message && (
        <p role={message.ok ? "status" : "alert"} className={`mt-3 rounded-lg p-3 text-sm ${message.ok ? "bg-ok-soft text-ok" : "bg-bad-soft text-bad"}`}>
          {message.text}
        </p>
      )}
      <ul className="mt-4 grid gap-3 md:grid-cols-2">
        {PLATFORMS.map((p) => {
          const acc = accounts.find((a) => a.platform === p && a.enabled);
          return (
            <li key={p} className="rounded-card border border-line bg-surface p-4">
              <div className="flex items-center gap-2">
                <h2 className="mr-auto text-lg font-semibold">{PLATFORM_NAME[p]}</h2>
                {acc ? (
                  <span className="rounded-full bg-ok-soft px-2 py-0.5 text-xs font-semibold text-ok">Đã kết nối</span>
                ) : (
                  <span className="rounded-full bg-line px-2 py-0.5 text-xs font-semibold text-mute">Chưa kết nối</span>
                )}
              </div>
              {acc ? (
                <>
                  <p className="mt-2 font-medium">{acc.display_name}</p>
                  <p className="text-xs text-mute">Kết nối lúc {shortTime(acc.connected_at)}</p>
                  {confirm === acc.id ? (
                    <div className="mt-3 flex flex-wrap items-center gap-2 text-sm">
                      <span className="text-bad">Ngắt kết nối? Bài đã lên lịch cho tài khoản này sẽ không đăng được.</span>
                      <button className="min-h-11 rounded-lg bg-bad px-4 font-semibold text-white" onClick={() => void disconnect(acc.id)}>
                        Ngắt kết nối
                      </button>
                      <button className="min-h-11 px-3 font-semibold" onClick={() => setConfirm(null)}>
                        Hủy
                      </button>
                    </div>
                  ) : (
                    <button className="mt-3 min-h-11 px-0 text-sm font-semibold text-bad" onClick={() => setConfirm(acc.id)}>
                      Ngắt kết nối
                    </button>
                  )}
                </>
              ) : p === "youtube" ? (
                youtube_ready ? (
                  <button className="mt-3 min-h-11 rounded-lg bg-brand px-4 font-semibold text-white disabled:opacity-60" disabled={busy} onClick={() => void connectYoutube()}>
                    {busy ? "Đang chờ đăng nhập…" : "Kết nối YouTube"}
                  </button>
                ) : (
                  <p className="mt-2 text-sm text-mute">Bản này chưa gắn mã ứng dụng Google. Cài bản phát hành mới nhất để kết nối.</p>
                )
              ) : (
                <p className="mt-2 text-sm text-mute">{LATER[p]}</p>
              )}
            </li>
          );
        })}
      </ul>
    </section>
  );
}
