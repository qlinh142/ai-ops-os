import { useCallback, useEffect, useState } from "react";

import {
  PLATFORM_NAME,
  api,
  errorText,
  prettyName,
  shortTime,
  type Account,
  type Draft,
  type MissingVideo,
  type Platform,
  type QueueItem,
  type SyncConflict,
  type SyncField,
} from "../lib/api";
import { accountProblems, show, vnDay } from "../lib/operator";
import { RelinkButton } from "../compose/RelinkButton";
import { Row, type Act } from "../queue/QueueScreen";

type Data = {
  items: QueueItem[];
  paused: boolean;
  accounts: Account[];
  conflicts: SyncConflict[];
  drafts: Draft[];
  missingVideos: MissingVideo[];
  now: number;
};
type Load =
  | { kind: "loading" }
  | { kind: "error"; message: string }
  | { kind: "ready"; data: Data };
type Msg = { ok: boolean; text: string } | null;

/**
 * P-067 màn điều hành ở đầu màn Lịch. Thứ tự ưu tiên: sự cố hệ thống (tạm dừng, tài khoản) > Cần xử lý > Hôm nay.
 * "Cần xử lý" chỉ là tổng hợp (lỗi, cần kiểm tra, lỡ giờ, cần chọn phiên bản), không có trạng thái riêng.
 * Mọi thay đổi gọi lõi; ở đây chỉ hiển thị và gửi yêu cầu.
 */
export function OperatorPanel({
  onOpenAccounts,
  onChanged,
  onEdit,
}: {
  onOpenAccounts: () => void;
  onChanged: () => void;
  /** Mở màn sửa bài (bài chưa đăng: sửa nội dung và giờ). */
  onEdit: (postId: string) => void;
}) {
  const [load, setLoad] = useState<Load>({ kind: "loading" });
  const [msg, setMsg] = useState<Msg>(null);

  const reload = useCallback(
    () =>
      Promise.all([
        api.queue(),
        api.paused(),
        api.accounts(),
        api.syncConflicts(),
        api.drafts(),
        api.videosMissing(),
      ]).then(
        ([items, paused, acc, conflicts, drafts, missingVideos]) =>
          setLoad({
            kind: "ready",
            data: { items, paused, accounts: acc.accounts, conflicts, drafts, missingVideos, now: Date.now() },
          }),
        (e: unknown) => setLoad({ kind: "error", message: errorText(e) }),
      ),
    [],
  );
  useEffect(() => {
    void reload();
    const t = setInterval(() => void reload(), 15_000);
    return () => clearInterval(t);
  }, [reload]);

  const act: Act = async (task, ok) => {
    setMsg(null);
    try {
      await task();
      setMsg({ ok: true, text: ok });
    } catch (e) {
      setMsg({ ok: false, text: errorText(e) });
    }
    await reload();
    onChanged();
  };

  if (load.kind === "loading")
    return (
      <p className="mt-3 text-sm text-mute">
        Đang kiểm tra tình trạng đăng bài…
      </p>
    );
  if (load.kind === "error") {
    return (
      <div
        role="alert"
        className="mt-3 rounded-card bg-bad-soft p-3 text-sm text-bad"
      >
        <p className="font-semibold">Không tải được tình trạng đăng bài.</p>
        <p className="mt-1">{load.message}</p>
        <button
          className="mt-2 min-h-11 rounded-lg border border-bad px-4 font-semibold"
          onClick={() => void reload()}
        >
          Thử lại
        </button>
      </div>
    );
  }

  const { items, paused, accounts, conflicts, drafts, missingVideos, now } = load.data;
  const today = vnDay(now);
  const enabled = accounts.filter((a) => a.enabled);
  const { bad, soon } = accountProblems(accounts, now);
  const missed = items.filter((i) => i.missed);
  const failed = items.filter((i) => i.status === "failed");
  const review = items.filter((i) => i.status === "needs_review");
  const upcoming = items.flatMap((i) =>
    i.status === "scheduled" && !i.missed && i.scheduled_at ? [{ ...i, at: i.scheduled_at }] : [],
  );
  const waitingPosts = new Set(upcoming.map((i) => i.post_id)).size;
  const todayUpcoming = new Set(
    upcoming.filter((i) => vnDay(i.at) === today).map((i) => i.post_id),
  ).size;
  const todayDone = new Set(
    items
      .filter(
        (i) =>
          i.status === "published" &&
          i.published_at &&
          vnDay(i.published_at) === today,
      )
      .map((i) => i.post_id),
  ).size;
  const ready = drafts.filter(
    (d) => d.platforms.length > 0 && !d.issues.some((x) => x.level === "error"),
  ).length;
  const conflictPosts = new Set(conflicts.map((c) => c.post_id)).size;
  const attention =
    new Set([...missed, ...failed, ...review, ...missingVideos].map((i) => i.post_id)).size +
    conflictPosts;
  const next = [...upcoming].sort((a, b) => a.at.localeCompare(b.at))[0];
  const nextPlatforms = next
    ? upcoming
        .filter((i) => i.post_id === next.post_id)
        .map((i) => PLATFORM_NAME[i.platform as Platform] ?? i.platform)
    : [];

  return (
    <div className="mt-3 flex flex-col gap-3">
      {/* 1. Sự cố hệ thống: luôn đứng đầu. */}
      {paused ? (
        <div
          role="alert"
          className="flex flex-wrap items-center gap-3 rounded-card border border-warn bg-warn-soft p-3 text-warn"
        >
          <div className="mr-auto">
            <p className="font-semibold">Đăng bài đang tạm dừng</p>
            <p className="text-sm">
              {waitingPosts > 0
                ? `${waitingPosts} bài vẫn giữ lịch nhưng sẽ không được đăng.`
                : "Không bài nào được đăng cho tới khi bấm Tiếp tục."}
            </p>
          </div>
          <button
            className="min-h-11 rounded-lg bg-brand px-4 font-semibold text-white"
            onClick={() =>
              void act(
                () => api.setPaused(false),
                "Đã tiếp tục, phần mềm đăng bài theo lịch.",
              )
            }
          >
            Tiếp tục
          </button>
        </div>
      ) : (
        <div className="flex flex-wrap items-center gap-3 rounded-card border border-line bg-surface p-3 text-sm">
          <span className="font-semibold text-ok">
            ● Bộ đăng đang hoạt động
          </span>
          <span className="text-mute">
            Tài khoản: {enabled.length - bad.length}/{enabled.length} bình
            thường
          </span>
          <button
            className="ml-auto min-h-11 rounded-lg border border-line px-3 font-semibold"
            onClick={() =>
              void act(
                () => api.setPaused(true),
                "Đã tạm dừng. Bài đang gửi dở vẫn được làm nốt.",
              )
            }
          >
            Tạm dừng
          </button>
        </div>
      )}
      {(bad.length > 0 || soon.length > 0 || enabled.length === 0) && (
        <div
          role="alert"
          className={`flex flex-wrap items-center gap-3 rounded-card p-3 text-sm ${bad.length > 0 || enabled.length === 0 ? "bg-bad-soft text-bad" : "bg-warn-soft text-warn"}`}
        >
          <span className="mr-auto">
            {enabled.length === 0
              ? "Chưa kết nối tài khoản nào, bài sẽ không đăng được."
              : bad.length > 0
                ? `${bad.join(", ")} hết hạn đăng nhập, bài lên nền tảng này sẽ lỗi. Cần kết nối lại.`
                : `${soon.join(", ")} sắp hết hạn đăng nhập (dưới 7 ngày). Nên kết nối lại sớm.`}
          </span>
          <button
            className="min-h-11 rounded-lg border border-current px-3 font-semibold"
            onClick={onOpenAccounts}
          >
            Mở Tài khoản
          </button>
        </div>
      )}
      {msg && (
        <p
          role={msg.ok ? "status" : "alert"}
          className={`rounded-lg p-3 text-sm ${msg.ok ? "bg-ok-soft text-ok" : "bg-bad-soft text-bad"}`}
        >
          {msg.text}
        </p>
      )}

      {/* 2. Cần xử lý. */}
      {attention > 0 && (
        <section
          className="rounded-card border border-bad/40 bg-surface p-3"
          aria-label="Cần xử lý"
        >
          <h2 className="text-lg font-bold text-bad">
            Cần xử lý ({attention})
          </h2>
          {missingVideos.length > 0 && (
            <MissingFiles
              items={missingVideos}
              onEdit={onEdit}
              onRelinked={() => {
                void reload();
                onChanged();
              }}
            />
          )}
          {missed.length > 0 && <Missed items={missed} act={act} onEdit={onEdit} />}
          {failed.length > 0 && (
            <Group
              title={`Đăng lỗi (${failed.length})`}
              hint="Bài chưa lên mạng. Xem lý do, sửa nếu cần rồi đăng lại."
              items={failed}
              act={act}
              onEdit={onEdit}
            />
          )}
          {review.length > 0 && (
            <Group
              title={`Chưa rõ kết quả (${review.length})`}
              hint="Phần mềm không chắc bài đã lên hay chưa nên không tự đăng lại. Mở nền tảng kiểm tra rồi chọn."
              items={review}
              act={act}
            />
          )}
          {conflicts.length > 0 && <Conflicts items={conflicts} act={act} />}
        </section>
      )}

      {/* 3. Hôm nay. */}
      <section
        className="rounded-card border border-line bg-surface p-3 text-sm"
        aria-label="Hôm nay"
      >
        <div className="flex flex-wrap items-baseline gap-x-6 gap-y-1">
          <h2 className="font-bold">Hôm nay</h2>
          <span>
            Sắp đăng <strong>{todayUpcoming}</strong>
          </span>
          <span>
            Đã đăng <strong>{todayDone}</strong>
          </span>
          <span>
            Sẵn sàng xếp lịch <strong>{ready}</strong>
          </span>
          <span className={attention > 0 ? "font-semibold text-bad" : ""}>
            Cần xử lý <strong>{attention}</strong>
          </span>
        </div>
        <p className="mt-1 text-mute">
          {next ? (
            <>
              Bài tiếp theo:{" "}
              <strong className="text-ink">{shortTime(next.at)}</strong> ·{" "}
              {prettyName(next.video_file_name)} · {nextPlatforms.join(", ")}
            </>
          ) : (
            "Chưa có bài nào chờ đăng."
          )}
        </p>
      </section>
    </div>
  );
}

function Group({
  title,
  hint,
  items,
  act,
  onEdit,
}: {
  title: string;
  hint: string;
  items: QueueItem[];
  act: Act;
  onEdit?: (postId: string) => void;
}) {
  return (
    <div className="mt-3">
      <h3 className="font-semibold">{title}</h3>
      <p className="text-sm text-mute">{hint}</p>
      <ul className="mt-2 flex flex-col gap-2">
        {items.map((i) => (
          <Row key={i.target_id} item={i} act={act} onEdit={onEdit} />
        ))}
      </ul>
    </div>
  );
}

/** Bài lỡ giờ (máy tắt hoặc tạm dừng quá 15 phút): đăng tất cả ngay (xác nhận 2 bước) hoặc xếp lại từng bài. */
function Missed({ items, act, onEdit }: { items: QueueItem[]; act: Act; onEdit: (postId: string) => void }) {
  const [confirm, setConfirm] = useState(false);
  const [open, setOpen] = useState(items.length <= 3);
  const posts = new Set(items.map((i) => i.post_id)).size;
  return (
    <div className="mt-3">
      <h3 className="font-semibold">Lỡ giờ ({posts} bài)</h3>
      <p className="text-sm text-mute">
        Quá giờ hơn 15 phút mà chưa đăng (thường do máy tắt). Phần mềm không tự
        đăng, bạn chọn đăng ngay hoặc giờ mới.
      </p>
      <div className="mt-2 flex flex-wrap items-center gap-2 text-sm">
        {confirm ? (
          <>
            <span className="font-semibold">
              Đăng ngay {posts} bài ({items.length} lượt đăng)?
            </span>
            <button
              className="min-h-11 rounded-lg bg-brand px-4 font-semibold text-white"
              onClick={() => {
                setConfirm(false);
                const at = new Date().toISOString();
                void act(async () => {
                  for (const i of items) await api.reschedule(i.target_id, at);
                }, `Đã đưa ${posts} bài lên đăng ngay.`);
              }}
            >
              Đăng ngay
            </button>
            <button
              className="min-h-11 px-3 font-semibold"
              onClick={() => setConfirm(false)}
            >
              Thôi
            </button>
          </>
        ) : (
          <button
            className="min-h-11 rounded-lg bg-brand px-4 font-semibold text-white"
            onClick={() => setConfirm(true)}
          >
            Đăng tất cả ngay
          </button>
        )}
        <button
          className="min-h-11 rounded-lg border border-line px-3 font-semibold"
          onClick={() => setOpen(!open)}
        >
          {open ? "Thu gọn" : "Xếp lại từng bài"}
        </button>
      </div>
      {open && (
        <ul className="mt-2 flex flex-col gap-2">
          {items.map((i) => (
            <Row key={i.target_id} item={i} act={act} onEdit={onEdit} />
          ))}
        </ul>
      )}
    </div>
  );
}

/** P-066: bài bị sửa ở cả file và phần mềm. "Áp dụng cho tất cả" chỉ trong cùng loại trường. */
function Conflicts({ items, act }: { items: SyncConflict[]; act: Act }) {
  const byField = new Map<SyncField, SyncConflict[]>();
  for (const c of items)
    byField.set(c.field, [...(byField.get(c.field) ?? []), c]);
  const posts = new Set(items.map((c) => c.post_id)).size;
  return (
    <div className="mt-3">
      <h3 className="font-semibold">Cần chọn phiên bản ({posts} bài)</h3>
      <p className="text-sm text-mute">
        Bạn đã sửa trong phần mềm và file cũng đổi. Trong lúc chưa chọn, bài giữ
        bản trong phần mềm.
      </p>
      {[...byField.entries()].map(([field, list]) => {
        const label = list[0]?.field_label ?? "";
        return (
          <div key={field} className="mt-2">
            {list.length > 1 && (
              <div className="flex flex-wrap items-center gap-2 text-sm">
                <span className="font-semibold">
                  {list.length} bài khác {label}:
                </span>
                <button
                  className="min-h-11 rounded-lg border border-line px-3 font-semibold"
                  onClick={() =>
                    void act(
                      () => api.resolveConflictAll(field, false),
                      `Đã giữ ${label} trong phần mềm cho ${list.length} bài.`,
                    )
                  }
                >
                  Giữ bản phần mềm cho cả {list.length}
                </button>
                <button
                  className="min-h-11 rounded-lg border border-line px-3 font-semibold"
                  onClick={() =>
                    void act(
                      () => resolveAll(field, list.length),
                      `Đã dùng ${label} từ file.`,
                    )
                  }
                >
                  Dùng bản file cho cả {list.length}
                </button>
              </div>
            )}
            <ul className="mt-2 flex flex-col gap-2">
              {list.map((c) => (
                <li
                  key={`${c.post_id}-${c.field}`}
                  className="rounded-card border border-warn/50 p-3 text-sm"
                >
                  <p className="font-semibold">
                    {prettyName(c.video_file_name)}{" "}
                    <span className="font-normal text-mute">
                      · {c.field_label}
                      {c.scheduled ? " · đã lên lịch" : ""}
                    </span>
                  </p>
                  <div className="mt-2 grid gap-2 md:grid-cols-2">
                    <div className="rounded-lg bg-bg p-2">
                      <p className="text-xs font-semibold text-mute">
                        Trong phần mềm (đang dùng)
                      </p>
                      <p className="mt-1 line-clamp-4 whitespace-pre-line">
                        {show(c, c.app_value)}
                      </p>
                    </div>
                    <div className="rounded-lg bg-bg p-2">
                      <p className="text-xs font-semibold text-mute">
                        Trong file
                      </p>
                      <p className="mt-1 line-clamp-4 whitespace-pre-line">
                        {show(c, c.file_value)}
                      </p>
                    </div>
                  </div>
                  <div className="mt-2 flex flex-wrap gap-2">
                    <button
                      className="min-h-11 rounded-lg border border-line px-3 font-semibold"
                      onClick={() =>
                        void act(
                          () => api.resolveConflict(c.post_id, c.field, false),
                          "Đã giữ bản trong phần mềm.",
                        )
                      }
                    >
                      Giữ bản phần mềm
                    </button>
                    <button
                      className="min-h-11 rounded-lg border border-line px-3 font-semibold"
                      onClick={() =>
                        void act(
                          () => api.resolveConflict(c.post_id, c.field, true),
                          c.scheduled
                            ? "Đã dùng bản file và đặt lại lịch."
                            : "Đã dùng bản file.",
                        )
                      }
                    >
                      Dùng bản file
                    </button>
                  </div>
                </li>
              ))}
            </ul>
          </div>
        );
      })}
    </div>
  );
}

async function resolveAll(field: SyncField, n: number) {
  const r = await api.resolveConflictAll(field, true);
  if (r.failed.length > 0) {
    throw new Error(
      `Đã áp dụng ${r.done}/${n} bài. Chưa được: ${r.failed.slice(0, 3).join("; ")}${r.failed.length > 3 ? "…" : ""}`,
    );
  }
}

/** 0.0.19: bài chờ đăng mà file video không còn trên máy. Báo trước giờ đăng để kịp chọn lại. */
function MissingFiles({
  items,
  onEdit,
  onRelinked,
}: {
  items: MissingVideo[];
  onEdit: (postId: string) => void;
  onRelinked: () => void;
}) {
  return (
    <div className="mt-3">
      <h3 className="font-semibold">Không thấy file video ({items.length})</h3>
      <p className="text-sm text-mute">
        Video đã bị chuyển, đổi tên hoặc xóa. Tới giờ bài sẽ không đăng được. Chọn thư mục đang chứa video để ghép lại
        tất cả, hoặc sửa từng bài để chọn video khác.
      </p>
      <div className="mt-2">
        <RelinkButton onDone={onRelinked} label="Chọn thư mục chứa video…" />
      </div>
      <ul className="mt-2 divide-y divide-line text-sm">
        {items.map((m) => (
          <li key={m.post_id} className="flex flex-wrap items-center gap-2 py-2">
            <span className="mr-auto">
              <b>{shortTime(m.scheduled_at)}</b> · {m.video_file_name} · <span className="text-mute">{m.caption}</span>
            </span>
            <button className="min-h-11 rounded-lg border border-line px-3 font-semibold" onClick={() => onEdit(m.post_id)}>
              Sửa bài
            </button>
          </li>
        ))}
      </ul>
    </div>
  );
}
