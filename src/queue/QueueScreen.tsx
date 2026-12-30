import { useCallback, useEffect, useState } from "react";

import { PLATFORM_NAME, api, errorText, isoToLocalInput, localInputToIso, prettyName, shortTime, type QueueItem } from "../lib/api";
import { STATUS_BADGE } from "../lib/status";
import { PostLink } from "../lib/PostLink";
import { TikTokProvider, TikTokSendButton } from "../tiktok/TikTok";

type Load = { kind: "loading" } | { kind: "error"; message: string } | { kind: "ready"; items: QueueItem[]; paused: boolean };

/**
 * P-030 Hàng đợi (0.0.22): bài chưa đăng xong, gom theo bài; bài đã đăng hết nằm ở Lịch sử. Mọi bước đổi trạng thái do lõi quyết định;
 * ở đây chỉ gửi yêu cầu của người dùng và hiển thị kết quả. Tự tải lại mỗi 15 giây.
 */
export function QueueScreen({
  onOpenCompose,
  onEdit,
  onOpenHistory,
}: {
  onOpenCompose: () => void;
  onEdit?: (postId: string) => void;
  onOpenHistory?: () => void;
}) {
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
  // UX_GUIDE mục 7: gom theo bài để nhìn, thao tác vẫn theo từng nền tảng. Bài đã đăng hết thuộc Lịch sử.
  const posts = groupByPost(items).filter((g) => g.some((i) => i.status !== "published"));
  const needs = (g: QueueItem[]) => g.some(isAttention);
  const attention = posts.filter(needs);
  const publishing = posts.filter((g) => !needs(g) && g.some((i) => i.status === "publishing"));
  const waiting = posts.filter((g) => !needs(g) && !g.some((i) => i.status === "publishing"));
  const publishedOnly = groupByPost(items).length - posts.length;

  return (
    <TikTokProvider>
      <section>
      <div className="flex flex-wrap items-center gap-3">
        <p className="mr-auto text-sm text-mute">
          {posts.length} bài chưa đăng xong · mỗi bài một thẻ, bấm từng nền tảng để xử lý riêng.
          {publishedOnly > 0 && (
            <>
              {" "}
              {publishedOnly} bài đã đăng xong{onOpenHistory ? (
                <>
                  {" "}
                  xem ở{" "}
                  <button className="font-semibold text-brand underline" onClick={onOpenHistory}>
                    Lịch sử
                  </button>
                </>
              ) : (
                " xem ở Lịch sử"
              )}
              .
            </>
          )}
        </p>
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
      {message && (
        <p role={message.ok ? "status" : "alert"} className={`mt-3 rounded-lg p-3 text-sm ${message.ok ? "bg-ok-soft text-ok" : "bg-bad-soft text-bad"}`}>
          {message.text}
        </p>
      )}

      {posts.length === 0 ? (
        <div className="mt-6 rounded-card border border-line bg-surface p-6 text-center">
          <p className="font-semibold">Không có bài nào đang chờ đăng.</p>
          <p className="mt-1 text-mute">Chọn bài ở Nội dung rồi bấm Tự xếp lịch, hoặc mở một bài nháp và chọn Đăng ngay hay Đặt lịch.</p>
          <button className="mt-4 min-h-11 rounded-lg bg-brand px-5 font-semibold text-white" onClick={onOpenCompose}>
            Mở Nội dung
          </button>
        </div>
      ) : (
        <>
          <Group title="Cần bạn xử lý" posts={attention} act={act} onEdit={onEdit} />
          <Group title="Đang đăng" posts={publishing} act={act} onEdit={onEdit} />
          <Group title="Chờ đăng" posts={waiting} act={act} onEdit={onEdit} />
        </>
      )}
      </section>
    </TikTokProvider>
  );
}

export type Act = (task: () => Promise<unknown>, ok: string) => Promise<void>;

/** Lượt đăng cần người dùng: lỗi, chưa rõ kết quả, hoặc lỡ giờ. */
export const isAttention = (i: QueueItem) => i.status === "failed" || i.status === "needs_review" || i.missed;

/** Gom các lượt đăng theo bài, giữ thứ tự xuất hiện đầu tiên. */
export function groupByPost(items: QueueItem[]): QueueItem[][] {
  const map = new Map<string, QueueItem[]>();
  for (const i of items) {
    const g = map.get(i.post_id);
    if (g) g.push(i);
    else map.set(i.post_id, [i]);
  }
  return [...map.values()];
}

function Group({ title, posts, act, onEdit }: { title: string; posts: QueueItem[][]; act: Act; onEdit?: (postId: string) => void }) {
  if (posts.length === 0) return null;
  return (
    <div className="mt-6">
      <h2 className="text-lg font-semibold">
        {title} <span className="text-mute">({posts.length} bài)</span>
      </h2>
      <ul className="mt-2 flex flex-col gap-2">
        {posts.map((g) => (
          <PostCard key={g[0]?.post_id} targets={g} act={act} onEdit={onEdit} />
        ))}
      </ul>
    </div>
  );
}

const MARK: Record<string, string> = { published: "✓", scheduled: "◷", publishing: "↻", failed: "✕", needs_review: "⚠", missed: "⚠" };

/**
 * Thẻ một bài: tên, caption, giờ, và mỗi nền tảng một nút trạng thái. Bấm nút nền tảng để mở thao tác riêng nền tảng đó
 * (đăng lại, đổi giờ, xác nhận). Lượt đăng cần xử lý mở sẵn. Không gộp các nền tảng thành một trạng thái chung.
 */
export function PostCard({ targets, act, onEdit }: { targets: QueueItem[]; act: Act; onEdit?: (postId: string) => void }) {
  const [open, setOpen] = useState<Set<string>>(() => new Set(targets.filter(isAttention).map((t) => t.target_id)));
  const [confirmCancel, setConfirmCancel] = useState(false);
  const first = targets[0];
  if (!first) return null;
  const at = targets.find((t) => t.scheduled_at)?.scheduled_at ?? null;
  const cancellable = targets.some((t) => t.status === "scheduled");
  const toggle = (id: string) => {
    const next = new Set(open);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    setOpen(next);
  };
  return (
    <li className="rounded-card border border-line bg-surface p-3">
      <div className="flex flex-wrap items-start gap-3">
        <div className="min-w-0 flex-1">
          <p className="truncate font-semibold" title={first.video_file_name}>
            {prettyName(first.video_file_name)}
          </p>
          <p className="truncate text-sm text-mute">{first.title ?? first.caption}</p>
          {at && <p className="text-xs text-mute">Giờ đăng {shortTime(at)}</p>}
        </div>
        {onEdit && (
          <button className="min-h-11 rounded-lg border border-line px-3 text-sm font-semibold" onClick={() => onEdit(first.post_id)}>
            Sửa bài
          </button>
        )}
        {cancellable && (
          <button className="min-h-11 px-3 text-sm font-semibold text-bad" onClick={() => setConfirmCancel(!confirmCancel)}>
            Hủy lịch
          </button>
        )}
      </div>
      <div className="mt-2 flex flex-wrap gap-2" role="group" aria-label="Nền tảng">
        {targets.map((t) => {
          const key = t.missed ? "missed" : t.status;
          const [cls, label] = STATUS_BADGE[key];
          return (
            <button
              key={t.target_id}
              aria-expanded={open.has(t.target_id)}
              className={`min-h-9 rounded-full px-3 text-sm font-semibold ${cls} ${open.has(t.target_id) ? "ring-2 ring-current" : ""}`}
              title={`${PLATFORM_NAME[t.platform]}: ${label}. Bấm để ${open.has(t.target_id) ? "đóng" : "xem"} thao tác.`}
              onClick={() => toggle(t.target_id)}
            >
              {MARK[key]} {PLATFORM_NAME[t.platform]} · {label}
            </button>
          );
        })}
      </div>
      {confirmCancel && (
        <div className="mt-2 flex flex-wrap items-center gap-2 text-sm">
          <span className="text-bad">Hủy lịch bài này trên mọi nền tảng chưa đăng? Bài quay về Nội dung (bài nháp).</span>
          <button
            className="min-h-11 rounded-lg bg-bad px-3 font-semibold text-white"
            onClick={() => {
              setConfirmCancel(false);
              void act(() => api.cancelPost(first.post_id), "Đã hủy lịch, bài quay về Nội dung.");
            }}
          >
            Hủy lịch
          </button>
          <button className="min-h-11 px-3 font-semibold" onClick={() => setConfirmCancel(false)}>
            Không
          </button>
        </div>
      )}
      <TikTokSendButton postId={first.post_id} caption={first.caption} fileName={first.video_file_name} />
      {open.size > 0 && (
        <ul className="mt-2 flex flex-col gap-2">
          {targets
            .filter((t) => open.has(t.target_id))
            .map((t) => (
              <Row key={t.target_id} item={t} act={act} compact />
            ))}
        </ul>
      )}
    </li>
  );
}

export function badge(i: QueueItem) {
  const [cls, label] = STATUS_BADGE[i.missed ? "missed" : i.status];
  return <span className={`rounded-full px-2 py-0.5 text-xs font-semibold ${cls}`}>{label}</span>;
}

/** Một lượt đăng (một nền tảng). `compact`: nằm trong thẻ bài, nên bỏ tên video, caption và nút cấp bài (Sửa bài, Hủy lịch). */
export function Row({ item: i, act, onEdit, compact = false }: { item: QueueItem; act: Act; onEdit?: (postId: string) => void; compact?: boolean }) {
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
    <li className={compact ? "rounded-lg border border-line bg-bg/50 p-2" : "rounded-card border border-line bg-surface p-3"}>
      <div className="flex flex-wrap items-center gap-2">
        <span className="font-semibold">{PLATFORM_NAME[i.platform]}</span>
        <span className="text-sm text-mute">· {i.account_name}</span>
        {!compact && <span className="truncate text-sm text-mute">· {i.video_file_name}</span>}
        <span className="mr-auto" />
        {!compact && badge(i)}
      </div>
      {!compact && <p className="mt-1 line-clamp-1 text-sm">{i.title ?? i.caption}</p>}
      <p className="mt-1 text-xs text-mute">
        {i.status === "published" && i.published_at ? `Đăng lúc ${shortTime(i.published_at)}` : i.scheduled_at ? `Giờ đăng ${shortTime(i.scheduled_at)}` : ""}
        {i.external_url && (
          <>
            {" · "}
            <PostLink className="font-semibold text-brand underline" url={i.external_url}>
              Xem bài
            </PostLink>
          </>
        )}
      </p>
      {i.error_message && i.status !== "published" && <p className="mt-2 rounded-lg bg-bad-soft p-2 text-sm text-bad">{i.error_message}</p>}
      {i.error_message && i.status === "published" && <p className="mt-2 rounded-lg bg-warn-soft p-2 text-sm text-warn">{i.error_message}</p>}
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
            {onEdit && !compact && (
              <button className="min-h-11 rounded-lg border border-line px-3 font-semibold" onClick={() => onEdit(i.post_id)}>
                Sửa bài
              </button>
            )}
            <button className="min-h-11 rounded-lg border border-line px-3 font-semibold" onClick={() => setMode(mode === "time" ? "none" : "time")}>
              Đổi giờ
            </button>
            {!compact && (
              <button className="min-h-11 px-3 font-semibold text-bad" onClick={() => setMode(mode === "cancel" ? "none" : "cancel")}>
                Hủy lịch
              </button>
            )}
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
