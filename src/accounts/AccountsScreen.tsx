import { useCallback, useEffect, useState } from "react";

import { PLATFORMS, PLATFORM_NAME, api, errorText, shortTime, type AccountsView, type PageView, type Platform } from "../lib/api";

type Load = { kind: "loading" } | { kind: "error"; message: string } | { kind: "ready"; view: AccountsView };

type Kind = "youtube" | "meta" | "instagram" | "threads";

const IG_DIRECT_HINT = "Đăng nhập Instagram trên trang của Instagram. Cần tài khoản chuyên nghiệp (Business hoặc Creator), không cần Facebook Page.";
const IG_DIRECT_SWITCH = "Đổi tài khoản: đăng xuất Instagram trên trình duyệt trước, rồi bấm Đổi tài khoản. Bài đã lên lịch chưa đăng được chuyển sang tài khoản mới.";

const HINT: Record<Platform, string> = {
  facebook: "Đăng nhập Facebook rồi chọn Page. Instagram chuyên nghiệp gắn với Page được kết nối cùng lúc.",
  instagram: "Kết nối qua nút Kết nối Facebook: chọn Page có gắn tài khoản Instagram chuyên nghiệp.",
  threads: "Đăng nhập Threads trên trang của Threads.",
  youtube: "Đăng nhập Google, chọn tài khoản có kênh YouTube.",
};

const SWITCH_HINT: Record<Platform, string> = {
  youtube: "Đổi tài khoản: chọn tài khoản Google khác ở trang đăng nhập. Bài đã lên lịch chưa đăng được chuyển sang kênh mới.",
  facebook: "Đổi tài khoản: chọn Page khác. Muốn dùng Facebook khác, đăng xuất Facebook trên trình duyệt trước. Bài đã lên lịch chưa đăng được chuyển sang Page mới.",
  instagram: "Instagram đổi cùng Facebook: bấm Đổi tài khoản ở Facebook và chọn Page gắn Instagram muốn dùng.",
  threads: "Đổi tài khoản: đăng xuất Threads trên trình duyệt trước, rồi bấm Đổi tài khoản. Bài đã lên lịch chưa đăng được chuyển sang tài khoản mới.",
};

const NOT_READY: Record<Platform, string> = {
  youtube: "Bản này chưa gắn mã ứng dụng Google. Báo người quản trị phần mềm.",
  facebook: "Chưa thiết lập Meta App cho phần mềm (hướng dẫn phần 5). Thiết lập xong và cài bản mới thì nút Kết nối hiện ra.",
  instagram: "Chưa thiết lập Meta App cho phần mềm (hướng dẫn phần 5). Thiết lập xong và cài bản mới thì nút Kết nối hiện ra.",
  threads: "Chưa thiết lập Meta App cho phần mềm (hướng dẫn phần 5). Thiết lập xong và cài bản mới thì nút Kết nối hiện ra.",
};

const WAITING: Record<Kind, string> = {
  instagram: "Đã mở trang đăng nhập Instagram trên trình duyệt. Đăng nhập tài khoản chuyên nghiệp và bấm Cho phép.",
  youtube: "Đã mở trang đăng nhập Google trên trình duyệt. Chọn tài khoản có kênh YouTube, tick Chọn tất cả rồi bấm Tiếp tục (nếu thấy cảnh báo “Google chưa xác minh ứng dụng”, bấm Tiếp tục).",
  meta: "Đã mở trang đăng nhập Facebook trên trình duyệt. Đăng nhập, chọn Page (và Instagram) muốn cho phép rồi bấm Lưu.",
  threads: "Đã mở trang đăng nhập Threads trên trình duyệt. Đăng nhập và bấm Cho phép.",
};

/** P-040 Tài khoản: kết nối mỗi nền tảng một tài khoản. Đăng nhập trên trang chính thức, phần mềm không hỏi mật khẩu. */
export function AccountsScreen() {
  const [load, setLoad] = useState<Load>({ kind: "loading" });
  const [busy, setBusy] = useState<Kind | null>(null);
  const [pages, setPages] = useState<PageView[] | null>(null);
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

  async function connect(kind: Kind) {
    setBusy(kind);
    setMessage(null);
    setPages(null);
    try {
      if (kind === "youtube") {
        const acc = await api.connectYoutube();
        setMessage({ ok: true, text: `Đã kết nối kênh ${acc.display_name}.` });
      } else if (kind === "instagram") {
        const acc = await api.connectInstagram();
        setMessage({ ok: true, text: `Đã kết nối Instagram ${acc.display_name}.` });
      } else if (kind === "threads") {
        const acc = await api.connectThreads();
        setMessage({ ok: true, text: `Đã kết nối Threads ${acc.display_name}.` });
      } else {
        const list = await api.connectMeta();
        if (list.length === 1 && list[0]) await choose(list[0].page_id);
        else setPages(list);
      }
      await reload();
    } catch (e) {
      setMessage({ ok: false, text: errorText(e) });
    } finally {
      setBusy(null);
    }
  }

  async function choose(pageId: string) {
    setPages(null);
    try {
      const saved = await api.choosePage(pageId);
      setMessage({ ok: true, text: `Đã kết nối ${saved.map((a) => a.display_name).join(" và ")}.` });
      await reload();
    } catch (e) {
      setMessage({ ok: false, text: errorText(e) });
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

  const { accounts, youtube_ready, meta_ready, instagram_ready, instagram_direct, threads_ready } = load.view;
  const ready: Record<Platform, boolean> = { youtube: youtube_ready, facebook: meta_ready, instagram: instagram_ready, threads: threads_ready };
  const hint = (p: Platform) => (p === "instagram" && instagram_direct ? IG_DIRECT_HINT : HINT[p]);
  const switchHint = (p: Platform) => (p === "instagram" && instagram_direct ? IG_DIRECT_SWITCH : SWITCH_HINT[p]);
  const action: Record<Platform, { kind: Kind; label: string } | null> = {
    youtube: { kind: "youtube", label: "Kết nối YouTube" },
    facebook: { kind: "meta", label: "Kết nối Facebook" },
    instagram: instagram_direct ? { kind: "instagram", label: "Kết nối Instagram" } : null,
    threads: { kind: "threads", label: "Kết nối Threads" },
  };
  return (
    <section>
      <h1 className="text-2xl font-bold">Tài khoản</h1>
      <p className="mt-1 text-mute">Mỗi nền tảng kết nối một tài khoản. Bạn đăng nhập trên trang của nền tảng, phần mềm không bao giờ hỏi mật khẩu.</p>
      {busy && (
        <p role="status" className="mt-3 rounded-lg bg-brand-soft p-3 text-sm">
          {WAITING[busy]} Phần mềm chờ tối đa 5 phút.
        </p>
      )}
      {pages && (
        <div className="mt-3 rounded-card border border-brand bg-surface p-4">
          <p className="font-semibold">Chọn Page để đăng bài</p>
          <ul className="mt-2 flex flex-col gap-2">
            {pages.map((p) => (
              <li key={p.page_id}>
                <button className="min-h-11 w-full rounded-lg border border-line px-3 text-left hover:border-brand" onClick={() => void choose(p.page_id)}>
                  <span className="font-semibold">{p.page_name}</span>
                  <span className="ml-2 text-sm text-mute">{p.instagram_username ? `kèm Instagram @${p.instagram_username}` : "chưa gắn Instagram"}</span>
                </button>
              </li>
            ))}
          </ul>
        </div>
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
                    <div className="mt-3 flex flex-wrap items-center gap-3">
                      {(() => {
                        const act = action[p];
                        if (!act || !ready[p]) return null;
                        return (
                          <button
                            className="min-h-11 rounded-lg border border-line px-4 text-sm font-semibold disabled:opacity-60"
                            disabled={busy !== null}
                            onClick={() => void connect(act.kind)}
                          >
                            {busy === act.kind ? "Đang chờ đăng nhập…" : "Đổi tài khoản"}
                          </button>
                        );
                      })()}
                      <button className="min-h-11 px-0 text-sm font-semibold text-bad" onClick={() => setConfirm(acc.id)}>
                        Ngắt kết nối
                      </button>
                    </div>
                  )}
                  <p className="mt-2 text-xs text-mute">{switchHint(p)}</p>
                </>
              ) : (
                <>
                  <p className="mt-2 text-sm text-mute">{hint(p)}</p>
                  {(() => {
                    const act = action[p];
                    if (!ready[p]) return <p className="mt-2 text-sm text-mute">{NOT_READY[p]}</p>;
                    if (!act) return null;
                    return (
                      <button className="mt-3 min-h-11 rounded-lg bg-brand px-4 font-semibold text-white disabled:opacity-60" disabled={busy !== null} onClick={() => void connect(act.kind)}>
                        {busy === act.kind ? "Đang chờ đăng nhập…" : act.label}
                      </button>
                    );
                  })()}
                </>
              )}
            </li>
          );
        })}
      </ul>
    </section>
  );
}
