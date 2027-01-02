import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useState,
  type ReactNode,
} from "react";

import {
  api,
  errorText,
  shortTime,
  type TikTokInfo,
  type TikTokSend,
} from "../lib/api";
import { DirectPostPanel } from "./DirectPost";

/** 0.0.44 TikTok gửi vào hộp thư. Thông tin tải một lần cho cả màn, các thẻ bài dùng chung. */
type Ctx = { info: TikTokInfo | null; reload: () => Promise<void> };
const TikTokCtx = createContext<Ctx>({ info: null, reload: async () => {} });

export function TikTokProvider({ children }: { children: ReactNode }) {
  const [info, setInfo] = useState<TikTokInfo | null>(null);
  const reload = useCallback(
    () =>
      api.tiktokGet().then(
        (i) => setInfo(i),
        () => setInfo(null),
      ),
    [],
  );
  useEffect(() => {
    // Hỏi TikTok trạng thái các video đã gửi (đã đăng chưa) rồi mới tải; lỗi mạng thì vẫn tải.
    void api
      .tiktokRefreshStatus()
      .catch(() => null)
      .then(reload);
  }, [reload]);
  return (
    <TikTokCtx.Provider value={{ info, reload }}>{children}</TikTokCtx.Provider>
  );
}

const LABEL: Record<TikTokSend["status"], [string, string]> = {
  uploading: ["bg-info-soft text-ink", "Đang gửi vào TikTok…"],
  sent: ["bg-warn-soft text-warn", "Đã vào hộp thư TikTok, chờ bạn bấm Đăng"],
  posted: ["bg-ok-soft text-ok", "Đã đăng trên TikTok"],
  failed: ["bg-bad-soft text-bad", "Gửi TikTok lỗi"],
};

/** Nút "Gửi vào TikTok" của một bài, kèm trạng thái lần gửi gần nhất và nút chép caption. Ẩn khi chưa kết nối TikTok. */
export function TikTokSendButton({
  postId,
  caption: postCaption = "",
  fileName,
}: {
  postId: string;
  caption?: string;
  fileName?: string;
}) {
  const { info, reload } = useContext(TikTokCtx);
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<{ ok: boolean; text: string } | null>(null);
  const [caption, setCaption] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const [startedAt, setStartedAt] = useState<number | null>(null);
  const [direct, setDirect] = useState(false);
  // 0.0.56: bài đã vào hộp thư hoặc đã đăng: bấm "Gửi lại" hiện ô xác nhận trước khi gửi bản mới.
  const [confirmAgain, setConfirmAgain] = useState(false);
  // 0.0.57: link Drive của video mới (vd. bản xuất lại H.264), để trống thì gửi lại video cũ.
  const [newLink, setNewLink] = useState("");
  const [now, setNow] = useState(() => Date.now());
  const last = info?.sends.find((s) => s.post_id === postId) ?? null;
  // Đang gửi: do bấm ở màn này, hoặc lần gửi trước vẫn chạy ngầm khi người dùng sang màn khác rồi quay lại.
  const uploading = busy || last?.status === "uploading";
  useEffect(() => {
    if (!uploading) return;
    const t = setInterval(() => setNow(Date.now()), 1000);
    // Đọc tiến độ tải lên (đã tải mấy phần) mỗi 3 giây.
    const p = setInterval(() => void reload(), 3000);
    return () => {
      clearInterval(t);
      clearInterval(p);
    };
  }, [uploading, reload]);
  if (!info?.account) return null;
  const since =
    startedAt ??
    (last?.status === "uploading" ? Date.parse(last.updated_at) : null);
  const canSend = !busy && !direct && (!last || last.status === "failed");
  const canSendAgain =
    !busy &&
    !direct &&
    last?.mode === "inbox" &&
    (last.status === "sent" || last.status === "posted");
  const badge =
    last?.mode === "direct" && last.status === "sent"
      ? (["bg-info-soft text-ink", "Đã đăng thẳng, TikTok đang xử lý"] as const)
      : last
        ? LABEL[last.status]
        : null;

  async function send(again = false) {
    setConfirmAgain(false);
    setBusy(true);
    setStartedAt(Date.now());
    setNow(Date.now());
    setMsg(null);
    setCopied(false);
    try {
      const cap = again
        ? await api.tiktokSendAgain(postId, newLink)
        : await api.tiktokSend(postId);
      setNewLink("");
      setCaption(cap);
      setMsg({
        ok: true,
        text: "Đã gửi vào hộp thư TikTok. Mở app TikTok, bấm vào thông báo, dán caption rồi bấm Đăng.",
      });
    } catch (e) {
      setMsg({ ok: false, text: errorText(e) });
    } finally {
      setBusy(false);
      setStartedAt(null);
      await reload();
    }
  }

  const copy = (text: string) =>
    void navigator.clipboard.writeText(text).then(
      () => setCopied(true),
      () => setCopied(false),
    );

  return (
    <div className="mt-2 flex flex-col gap-1 text-sm">
      <div className="flex flex-wrap items-center gap-2">
        {canSend && (
          <button
            className="min-h-11 rounded-lg border border-line px-3 font-semibold disabled:opacity-60"
            disabled={busy}
            onClick={() => void send()}
          >
            {last?.status === "failed"
              ? "Gửi lại vào TikTok"
              : "Gửi vào TikTok"}
          </button>
        )}
        {canSend && info.can_direct && (
          <button
            className="min-h-11 rounded-lg border border-line px-3 font-semibold"
            onClick={() => {
              setMsg(null);
              setDirect(true);
            }}
          >
            Đăng thẳng lên TikTok
          </button>
        )}
        {uploading && (
          <span role="status">
            Đang gửi video vào TikTok…{" "}
            {since && !Number.isNaN(since)
              ? `${Math.max(0, Math.floor((now - since) / 1000))} giây. `
              : ""}
            Video lớn có thể mất vài phút; quá lâu phần mềm tự báo lỗi.
          </span>
        )}
        {!uploading && last && badge && (
          <span
            className={`rounded-full px-2 py-0.5 text-xs font-semibold ${badge[0]}`}
            title={shortTime(last.updated_at)}
          >
            {badge[1]}
          </span>
        )}
        {canSendAgain && !confirmAgain && (
          <button
            className="min-h-11 px-2 font-semibold text-brand"
            onClick={() => {
              setMsg(null);
              setConfirmAgain(true);
            }}
          >
            Gửi lại vào TikTok
          </button>
        )}
        {caption && (
          <button
            className="min-h-11 px-2 font-semibold text-brand"
            onClick={() => copy(caption)}
          >
            {copied ? "Đã chép caption" : "Chép caption"}
          </button>
        )}
      </div>
      {uploading && last?.status === "uploading" && last.error && (
        <p className="text-mute">{last.error}</p>
      )}
      {!busy && last?.status === "failed" && last.error && !msg && (
        <p className="text-bad">{last.error}</p>
      )}
      {confirmAgain && (
        <div
          role="group"
          aria-label="Xác nhận gửi lại vào TikTok"
          className="flex flex-col gap-2 rounded-lg border border-line bg-warn-soft p-3"
        >
          <p>
            {last?.status === "posted"
              ? "Video này đã đăng trên TikTok."
              : "Video này đã nằm trong hộp thư TikTok."}{" "}
            Chỉ gửi lại khi bản trước bị lỗi bên TikTok (vd. màn hình đen, không
            đăng được). Gửi lại sẽ thêm một bản mới vào hộp thư.
          </p>
          <label className="flex flex-col gap-1">
            <span className="font-semibold">
              Link Drive video mới{" "}
              <span className="font-normal text-mute">(không bắt buộc)</span>
            </span>
            <input
              className="min-h-11 rounded-lg border border-line bg-white px-3"
              placeholder="https://drive.google.com/file/d/…"
              value={newLink}
              onChange={(e) => setNewLink(e.target.value)}
            />
            <span className="text-mute">
              Dán link khi đã xuất lại video (vd. bản H.264). Phần mềm tải video
              này về và chỉ gửi lên TikTok, kèm caption của bài; Facebook,
              Instagram, YouTube giữ nguyên. Để trống thì gửi lại video cũ.
            </span>
          </label>
          <div className="flex gap-2">
            <button
              className="min-h-11 rounded-lg bg-brand px-3 font-semibold text-white"
              onClick={() => void send(true)}
            >
              Gửi lại
            </button>
            <button
              className="min-h-11 rounded-lg border border-line px-3 font-semibold"
              onClick={() => {
                setConfirmAgain(false);
                setNewLink("");
              }}
            >
              Thôi
            </button>
          </div>
        </div>
      )}
      {direct && (
        <DirectPostPanel
          postId={postId}
          caption={postCaption}
          fileName={fileName}
          onCancel={() => setDirect(false)}
          onDone={() => {
            setDirect(false);
            setMsg({
              ok: true,
              text: "Đã gửi lên TikTok. TikTok cần vài phút xử lý trước khi video hiện trên kênh.",
            });
            void reload();
          }}
        />
      )}
      {msg && (
        <p
          role={msg.ok ? "status" : "alert"}
          className={msg.ok ? "text-ok" : "text-bad"}
        >
          {msg.text}
        </p>
      )}
    </div>
  );
}

/** Thẻ TikTok trong màn Tài khoản. */
export function TikTokAccountCard() {
  const [info, setInfo] = useState<TikTokInfo | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<{ ok: boolean; text: string } | null>(null);
  const [confirm, setConfirm] = useState(false);
  const [wantDirect, setWantDirect] = useState(false);
  const [sandbox, setSandbox] = useState(false);
  const reload = useCallback(
    () =>
      api.tiktokGet().then(
        (i) => {
          setInfo(i);
          setError(null);
        },
        (e: unknown) => setError(errorText(e)),
      ),
    [],
  );
  useEffect(() => {
    void reload();
  }, [reload]);

  async function connect() {
    setBusy(true);
    setMsg(null);
    try {
      const a = await api.tiktokConnect(wantDirect, sandbox);
      setMsg({ ok: true, text: `Đã kết nối TikTok ${a.name}.` });
      await reload();
    } catch (e) {
      setMsg({ ok: false, text: errorText(e) });
    } finally {
      setBusy(false);
    }
  }

  async function disconnect() {
    setConfirm(false);
    try {
      await api.tiktokDisconnect();
      setMsg({
        ok: true,
        text: "Đã ngắt kết nối TikTok và xóa quyền đã lưu trên máy.",
      });
      await reload();
    } catch (e) {
      setMsg({ ok: false, text: errorText(e) });
    }
  }

  const acc = info?.account ?? null;
  return (
    <section
      className="mt-3 rounded-card border border-line bg-surface p-4"
      aria-label="TikTok"
    >
      <div className="flex items-center gap-2">
        <h2 className="mr-auto text-lg font-semibold">TikTok</h2>
        <span
          className={`rounded-full px-2 py-0.5 text-xs font-semibold ${acc ? "bg-ok-soft text-ok" : "bg-line text-mute"}`}
        >
          {acc ? "Đang hoạt động" : "Chưa kết nối"}
        </span>
      </div>
      <p className="mt-1 text-sm text-mute">
        Gửi video vào hộp thư TikTok: phần mềm tải video lên, bạn mở app TikTok,
        dán caption và bấm Đăng. TikTok cho tối đa {info?.daily_limit ?? 5}{" "}
        video chờ mỗi 24 giờ.
      </p>
      {!info && !error && <p className="mt-2 text-sm text-mute">Đang tải…</p>}
      {error && (
        <div
          role="alert"
          className="mt-2 rounded-lg bg-bad-soft p-2 text-sm text-bad"
        >
          {error}{" "}
          <button
            className="font-semibold underline"
            onClick={() => void reload()}
          >
            Thử lại
          </button>
        </div>
      )}
      {busy && (
        <p role="status" className="mt-2 rounded-lg bg-brand-soft p-2 text-sm">
          Đã mở trang đăng nhập TikTok trên trình duyệt. Đăng nhập và bấm Cho
          phép. Phần mềm chờ tối đa 5 phút.
        </p>
      )}
      {msg && (
        <p
          role={msg.ok ? "status" : "alert"}
          className={`mt-2 rounded-lg p-2 text-sm ${msg.ok ? "bg-ok-soft text-ok" : "bg-bad-soft text-bad"}`}
        >
          {msg.text}
        </p>
      )}
      {info && acc && (
        <>
          <p className="mt-2 font-medium">
            {acc.name || "(TikTok không trả tên)"}
          </p>
          <p className="text-xs text-mute">
            Kết nối lúc {shortTime(acc.connected_at)}
            {info.can_direct ? " · Có quyền đăng thẳng" : ""}
            {info.sandbox ? " · App thử (Sandbox)" : ""}
          </p>
          {confirm ? (
            <div className="mt-3 flex flex-wrap items-center gap-2 text-sm">
              <span className="text-bad">Ngắt kết nối TikTok?</span>
              <button
                className="min-h-11 rounded-lg bg-bad px-4 font-semibold text-white"
                onClick={() => void disconnect()}
              >
                Ngắt kết nối
              </button>
              <button
                className="min-h-11 px-3 font-semibold"
                onClick={() => setConfirm(false)}
              >
                Hủy
              </button>
            </div>
          ) : (
            <div className="mt-3 flex flex-wrap items-center gap-3">
              <button
                className="min-h-11 rounded-lg border border-line px-4 text-sm font-semibold disabled:opacity-60"
                disabled={busy}
                onClick={() => void connect()}
              >
                {busy ? "Đang chờ đăng nhập…" : "Đổi tài khoản"}
              </button>
              <button
                className="min-h-11 text-sm font-semibold text-bad"
                onClick={() => setConfirm(true)}
              >
                Ngắt kết nối
              </button>
            </div>
          )}
          <p className="mt-2 text-xs text-mute">
            Gửi video: mở Hàng đợi hoặc Lịch sử, bấm "Gửi vào TikTok" trên bài.
          </p>
        </>
      )}
      {info && !confirm && (
        <label className="mt-3 flex min-h-9 items-center gap-2 text-sm">
          <input
            type="checkbox"
            checked={wantDirect}
            onChange={(e) => setWantDirect(e.target.checked)}
          />
          Xin thêm quyền đăng thẳng (chỉ bật khi app đã được TikTok duyệt Direct
          Post)
        </label>
      )}
      {info && !confirm && (
        <label className="flex min-h-9 items-center gap-2 text-sm">
          <input
            type="checkbox"
            checked={sandbox}
            onChange={(e) => setSandbox(e.target.checked)}
          />
          Dùng app thử (Sandbox), chỉ để quay video nộp TikTok duyệt
        </label>
      )}
      {info && acc && wantDirect && !info.can_direct && (
        <p className="mt-1 text-xs text-mute">
          Bấm "Đổi tài khoản" để kết nối lại với quyền đăng thẳng.
        </p>
      )}
      {info && !acc && (
        <button
          className="mt-3 min-h-11 rounded-lg bg-brand px-4 font-semibold text-white disabled:opacity-60"
          disabled={busy}
          onClick={() => void connect()}
        >
          {busy ? "Đang chờ đăng nhập…" : "Kết nối TikTok"}
        </button>
      )}
    </section>
  );
}
