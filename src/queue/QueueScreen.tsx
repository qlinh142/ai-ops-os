import { useCallback, useEffect, useState } from "react";

import { PLATFORM_NAME, api, errorText, isoToLocalInput, localInputToIso, shortTime, type QueueItem } from "../lib/api";
import { STATUS_BADGE } from "../lib/status";

type Load = { kind: "loading" } | { kind: "error"; message: string } | { kind: "ready"; items: QueueItem[]; paused: boolean };

/**
 * P-030 Hàng đợi: bài chờ đăng, đang đăng, cần xử lý, đã đăng 7 ngày qua. Mọi bước đổi trạng thái do lõi quyết định;
 * ở đây chỉ gửi yêu cầu của người dùng và hiển thị kết quả. Tự tải lại mỗi 15 giây.
 */
export function QueueScreen({ onOpenCompose, onEdit }: { onOpenCompose: () => void; onEdit?: (postId: string) => void }) {
  const [load, setLoad] = useState<Load>({ kind: "loading" });
  const [message, setMessage] = useState<{ ok: boolean; text: string } | null>(null);

  const reload = useCallback(
    () =>
      Promise.all([api.queue(), api.paused()]).then(
        ([items, paused]) => setLoad({ kind: "ready", items, paused }),
        (e: unknown) => setLoad({ kind: "error", message: errorText(e) }),
      ),
    [],
  );

  useEffect(() => {
    void reload();
    const t = setInterval(() => void reload(), 15_000);
    return () => clearInterval(t);
  }, [reload]);

  async function act(task: () => Promise<unknown>, ok: string) {
    setMessage(null);
    try {
      await task();
      setMessage({ ok: true, text: ok });
    } catch (e) {
      setMessage({ ok: false, text: errorText(e) });
    }
    await reload();
  }

  if (load.kind === "loading") return <p className="text-mute">Đang tải danh sách bài…</p>;
  if (load.kind === "error") {
    return (
      <div role="alert" className="rounded-card bg-bad-soft p-4 text-bad">
        <p className="font-semibold">Không tải được danh sách bài.</p>
        <p className="mt-1 text-sm">{load.message}</p>
        <button className="mt-3 min-h-11 rounded-lg border border-bad px-4 font-semibold" onClick={() => void reload()}>
          Thử lại
        </button>
      </div>
    );
  }

  const { items, paused } = load;
  const attention = items.filter((i) => i.status === "needs_review" || i.status === "failed" || i.missed);
  const publishing = items.filter((i) => i.status === "publishing");
  const waiting = items.filter((i) => i.status === "scheduled" && !i.missed);
  const done = items.filter((i) => i.status === "published");

  return (
    <section>
      <div className="flex flex-wrap items-center gap-3">
        <h2 className="mr-auto text-xl font-bold">Danh sách bài đã lên lịch</h2>
        <button
          className={`min-h-11 rounded-lg px-4 font-semibold ${paused ? "bg-brand text-white" : "border border-line"}`}
          onClick={() => void act(() => api.setPaused(!paused), paused ? "Đã chạy lại, phần mềm đăng bài theo lịch." : "Đã tạm dừng. Bài đang gửi dở vẫn được làm nốt.")}
        >
          {paused ? "Tiếp tục đăng" : "Tạm dừng"}
        </button>
      </div>
      {paused && (
        <p role="status" className="mt-3 rounded-lg bg-warn-soft p-3 text-sm text-warn">
          Đang tạm dừng: phần mềm không đăng bài nào. Bài trễ quá 15 phút sẽ chuyển sang “lỡ giờ” để bạn chọn giờ mới.
        </p>
      )}
      <p className="mt-2 text-sm text-mute">Phần mềm phải đang chạy (kể cả thu nhỏ ở khay) thì mới đăng đúng giờ. Bài trễ hơn 15 phút không tự đăng.</p>
      {message && (
        <p role={message.ok ? "status" : "alert"} className={`mt-3 rounded-lg p-3 text-sm ${message.ok ? "bg-ok-soft text-ok" : "bg-bad-soft text-bad"}`}>
          {message.text}
        </p>
      )}

      {items.length === 0 ? (
        <div className="mt-6 rounded-card border border-line bg-surface p-6 text-center">
          <p className="font-semibold">Chưa có bài nào được lên lịch.</p>
          <p className="mt-1 text-mute">Dùng Tự xếp lịch ở tab Lịch tuần, hoặc mở Nội dung, sửa bài nháp rồi chọn Đăng ngay hoặc Đặt lịch.</p>
          <button className="mt-4 min-h-11 rounded-lg bg-brand px-5 font-semibold text-white" onClick={onOpenCompose}>
            Mở Nội dung
          </button>
        </div>
      ) : (
        <>
          <Group title="Cần bạn xử lý" items={attention} act={act} onEdit={onEdit} />
          <Group title="Đang đăng" items={publishing} act={act} onEdit={onEdit} />
          <Group title="Chờ đăng" items={waiting} act={act} onEdit={onEdit} />
          <Group title="Đã đăng (7 ngày qua)" items={done} act={act} onEdit={onEdit} />
        </>
      )}
    </section>
  );
}

export type Act = (task: () => Promise<unknown>, ok: string) => Promise<void>;

function Group({ title, items, act, onEdit }: { title: string; items: QueueItem[]; act: Act; onEdit?: (postId: string) => void }) {
  if (items.length === 0) return null;
  return (
    <div className="mt-6">
      <h2 className="text-lg font-semibold">
        {title} <span className="text-mute">({items.length})</span>
      </h2>
      <ul className="mt-2 flex flex-col gap-2">
        {items.map((i) => (
          <Row key={i.target_id} item={i} act={act} onEdit={onEdit} />
        ))}
      </ul>
    </div>
  );
}

export function badge(i: QueueItem) {
  const [cls, label] = STATUS_BADGE[i.missed ? "missed" : i.status];
  return <span className={`rounded-full px-2 py-0.5 text-xs font-semibold ${cls}`}>{label}</span>;
}

export function Row({ item: i, act, onEdit }: { item: QueueItem; act: Act; onEdit?: (postId: string) => void }) {
  const [mode, setMode] = useState<"none" | "time" | "url" | "cancel">("none");
  const [local, setLocal] = useState(isoToLocalInput(i.scheduled_at));
  const [url, setUrl] = useState("");
  const [error, setError] = useState<string | null>(null);

  function pickedIso(): string | null {
    const iso = localInputToIso(local);
    if (!iso) setError("Chọn ngày giờ đăng.");
    return iso;
  }

  return (
    <li className="rounded-card border border-line bg-surface p-3">
      <div className="flex flex-wrap items-center gap-2">
        <span className="font-semibold">{PLATFORM_NAME[i.platform]}</span>
        <span className="text-sm text-mute">· {i.account_name}</span>
        <span className="mr-auto truncate text-sm text-mute">· {i.video_file_name}</span>
        {badge(i)}
      </div>
      <p className="mt-1 line-clamp-1 text-sm">{i.title ?? i.caption}</p>
      <p className="mt-1 text-xs text-mute">
        {i.status === "published" && i.published_at ? `Đăng lúc ${shortTime(i.published_at)}` : i.scheduled_at ? `Giờ đăng ${shortTime(i.scheduled_at)}` : ""}
        {i.external_url && (
          <>
            {" · "}
            <a className="font-semibold text-brand underline" href={i.external_url} target="_blank" rel="noreferrer">
              Xem bài
            </a>
          </>
        )}
      </p>
      {i.error_message && i.status !== "published" && <p className="mt-2 rounded-lg bg-bad-soft p-2 text-sm text-bad">{i.error_message}</p>}
      {i.status === "needs_review" && (
        <p className="mt-2 text-sm">
          Phần mềm không chắc bài đã lên hay chưa. Hãy mở {PLATFORM_NAME[i.platform]} kiểm tra, rồi chọn một trong hai nút dưới. Phần mềm sẽ không tự đăng lại để tránh đăng trùng.
        </p>
      )}

      <div className="mt-2 flex flex-wrap items-center gap-2 text-sm">
        {i.status === "scheduled" && (
          <>
            {i.missed && (
              <button className="min-h-11 rounded-lg bg-brand px-3 font-semibold text-white" onClick={() => void act(() => api.reschedule(i.target_id, new Date().toISOString()), "Đã đưa bài lên đăng ngay.")}>
                Đăng ngay
              </button>
            )}
            {onEdit && (
              <button className="min-h-11 rounded-lg border border-line px-3 font-semibold" onClick={() => onEdit(i.post_id)}>
                Sửa bài
              </button>
            )}
            <button className="min-h-11 rounded-lg border border-line px-3 font-semibold" onClick={() => setMode(mode === "time" ? "none" : "time")}>
              Đổi giờ
            </button>
            <button className="min-h-11 px-3 font-semibold text-bad" onClick={() => setMode(mode === "cancel" ? "none" : "cancel")}>
              Hủy lịch
            </button>
          </>
        )}
        {i.status === "failed" && (
          <>
            <button className="min-h-11 rounded-lg bg-brand px-3 font-semibold text-white" onClick={() => void act(() => api.retry(i.target_id, null), "Đã cho đăng lại ngay.")}>
              Đăng lại ngay
            </button>
            <button className="min-h-11 rounded-lg border border-line px-3 font-semibold" onClick={() => setMode(mode === "time" ? "none" : "time")}>
              Đăng lại vào giờ khác
            </button>
          </>
        )}
        {i.status === "needs_review" && (
          <>
            <button className="min-h-11 rounded-lg border border-line px-3 font-semibold" onClick={() => setMode(mode === "url" ? "none" : "url")}>
              Bài đã lên
            </button>
            <button className="min-h-11 rounded-lg border border-line px-3 font-semibold" onClick={() => void act(() => api.reviewNotPublished(i.target_id, null), "Đã cho đăng lại.")}>
              Chưa lên, đăng lại
            </button>
          </>
        )}
      </div>

      {mode === "time" && (
        <div className="mt-2 flex flex-wrap items-center gap-2">
          <input type="datetime-local" aria-label="Giờ đăng mới" className="min-h-11 rounded-lg border border-line px-3" value={local} onChange={(e) => setLocal(e.target.value)} />
          <button
            className="min-h-11 rounded-lg bg-brand px-3 text-sm font-semibold text-white"
            onClick={() => {
              const at = pickedIso();
              if (!at) return;
              setMode("none");
              void act(() => (i.status === "failed" ? api.retry(i.target_id, at) : api.reschedule(i.target_id, at)), "Đã đổi giờ đăng.");
            }}
          >
            Lưu giờ
          </button>
        </div>
      )}
      {mode === "url" && (
        <div className="mt-2 flex flex-wrap items-center gap-2">
          <input aria-label="Địa chỉ bài đã đăng" className="min-h-11 min-w-72 flex-1 rounded-lg border border-line px-3" placeholder="Dán địa chỉ bài, ví dụ https://youtu.be/…" value={url} onChange={(e) => setUrl(e.target.value)} />
          <button
            className="min-h-11 rounded-lg bg-brand px-3 text-sm font-semibold text-white"
            onClick={() => {
              setMode("none");
              void act(() => api.reviewPublished(i.target_id, url), "Đã ghi nhận bài đã đăng.");
            }}
          >
            Xác nhận
          </button>
        </div>
      )}
      {mode === "cancel" && (
        <div className="mt-2 flex flex-wrap items-center gap-2 text-sm">
          <span className="text-bad">Hủy lịch bài này trên mọi nền tảng chưa đăng? Bài quay về Nội dung (bài nháp).</span>
          <button
            className="min-h-11 rounded-lg bg-bad px-3 font-semibold text-white"
            onClick={() => {
              setMode("none");
              void act(() => api.cancelPost(i.post_id), "Đã hủy lịch, bài quay về Nội dung.");
            }}
          >
            Hủy lịch
          </button>
          <button className="min-h-11 px-3 font-semibold" onClick={() => setMode("none")}>
            Không
          </button>
        </div>
      )}
      {error && mode === "time" && <p className="mt-1 text-sm text-bad">{error}</p>}
    </li>
  );
}
