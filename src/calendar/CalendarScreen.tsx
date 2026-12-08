import { open } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useMemo, useState } from "react";

import { Editor } from "../compose/Editor";
import {
  PLATFORM_NAME,
  PRIVACY_NAME,
  api,
  errorText,
  isoToLocalInput,
  localInputToIso,
  prettyName,
  type CalPost,
  type CalSettings,
  type Draft,
  type PlanItem,
  type Platform,
  type PostView,
  type Video,
  type Privacy,
  type TargetStatus,
} from "../lib/api";
import { STATUS_BADGE } from "../lib/status";

const DAY = 86_400_000;
const VN = 7 * 3_600_000;
const WEEKDAY = ["CN", "T2", "T3", "T4", "T5", "T6", "T7"];
const SHORT: Record<Platform, string> = { facebook: "FB", instagram: "IG", threads: "TH", youtube: "YT" };

/** Ngày (giờ Việt Nam) dưới dạng số ms của 00:00 UTC cùng ngày, để cộng trừ ngày cho dễ. */
function vnDay(ms: number): number {
  return Math.floor((ms + VN) / DAY) * DAY;
}
/** Thứ Hai của tuần chứa ngày `day`. */
function monday(day: number): number {
  const wd = new Date(day).getUTCDay();
  return day - ((wd + 6) % 7) * DAY;
}
/** Ngày + "HH:MM" giờ Việt Nam → ISO UTC. */
function slotIso(day: number, hhmm: string): string {
  const [h, m] = hhmm.split(":").map(Number);
  return new Date(day + ((h ?? 0) * 60 + (m ?? 0)) * 60_000 - VN).toISOString().replace(/\.\d{3}Z$/, "Z");
}
function hhmm(iso: string): string {
  const d = new Date(Date.parse(iso) + VN);
  return `${String(d.getUTCHours()).padStart(2, "0")}:${String(d.getUTCMinutes()).padStart(2, "0")}`;
}
function dm(day: number): string {
  const d = new Date(day);
  return `${String(d.getUTCDate()).padStart(2, "0")}/${String(d.getUTCMonth() + 1).padStart(2, "0")}`;
}
function dayTime(iso: string): string {
  return `${WEEKDAY[new Date(vnDay(Date.parse(iso))).getUTCDay()]} ${dm(vnDay(Date.parse(iso)))} ${hhmm(iso)}`;
}

/** Trạng thái chung của cả bài: lấy trạng thái cần chú ý nhất. */
function overall(p: CalPost): TargetStatus | "draft" {
  if (p.draft) return "draft";
  const order: TargetStatus[] = ["needs_review", "failed", "publishing", "scheduled", "published", "draft"];
  return order.find((s) => p.targets.some((t) => t.status === s)) ?? "scheduled";
}
const STATUS: Record<TargetStatus | "draft", [string, string]> = { ...STATUS_BADGE, failed: ["bg-bad-soft text-bad", "Lỗi"] };

type Load = { kind: "loading" } | { kind: "error"; message: string } | { kind: "ready"; posts: CalPost[]; settings: CalSettings; now: number };
type Msg = { ok: boolean; text: string } | null;

/** Màn Lịch: mỗi ngày một ô, bài xếp theo giờ đăng. Kéo bài sang ngày khác (giữ giờ); "+ Thêm" chọn bài nháp và giờ. */
export function CalendarScreen({
  onOpenCompose,
  planIds = null,
  onPlanConsumed = () => undefined,
}: {
  onOpenCompose: () => void;
  /** Bài vừa chọn ở Nội dung (bàn giao): mở sẵn Tự xếp lịch và xem trước cho đúng các bài này. */
  planIds?: string[] | null;
  onPlanConsumed?: () => void;
}) {
  const [start, setStart] = useState(() => monday(vnDay(Date.now())));
  const [weeks, setWeeks] = useState(1);
  const [load, setLoad] = useState<Load>({ kind: "loading" });
  const [message, setMessage] = useState<Msg>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [adding, setAdding] = useState<number | null>(null); // ngày (giờ VN) đang thêm bài
  const [showPlan, setShowPlan] = useState(planIds !== null);

  const end = start + weeks * 7 * DAY;
  const reload = useCallback(
    () =>
      Promise.all([api.calendarRange(new Date(start - VN).toISOString(), new Date(end - VN).toISOString()), api.calendarSettings()]).then(
        ([posts, settings]) => setLoad({ kind: "ready", posts, settings, now: Date.now() }),
        (e: unknown) => setLoad({ kind: "error", message: errorText(e) }),
      ),
    [start, end],
  );
  useEffect(() => {
    void reload();
    const t = setInterval(() => void reload(), 30_000);
    return () => clearInterval(t);
  }, [reload]);

  async function move(postId: string, at: string) {
    setMessage(null);
    try {
      await api.calendarMovePost(postId, at);
      setMessage({ ok: true, text: `Đã chuyển bài sang ${dayTime(at)}.` });
      await reload();
    } catch (e) {
      setMessage({ ok: false, text: errorText(e) });
    }
  }

  if (load.kind === "loading") return <p className="text-mute">Đang tải lịch…</p>;
  if (load.kind === "error") {
    return (
      <div role="alert" className="rounded-card bg-bad-soft p-4 text-bad">
        <p className="font-semibold">Không tải được lịch.</p>
        <p className="mt-1 text-sm">{load.message}</p>
        <button className="mt-3 min-h-11 rounded-lg border border-bad px-4 font-semibold" onClick={() => void reload()}>
          Thử lại
        </button>
      </div>
    );
  }

  const { posts, settings, now } = load;
  const byStatus = (s: TargetStatus | "draft") => posts.filter((p) => overall(p) === s).length;
  let emptySlots = 0;
  for (let d = start; d < end; d += DAY) {
    for (const s of settings.slots) {
      const iso = slotIso(d, s);
      if (Date.parse(iso) > now && !posts.some((p) => p.at === iso)) emptySlots++;
    }
  }
  const sel = posts.find((p) => p.post_id === selected) ?? null;

  if (sel) {
    return (
      <PostPage
        post={sel}
        privacy={settings.youtube_privacy}
        onClose={() => setSelected(null)}
        onDone={async (text) => {
          setSelected(null);
          setMessage({ ok: true, text });
          await reload();
        }}
        onMove={move}
        onChanged={reload}
        setMessage={setMessage}
      />
    );
  }

  return (
    <section>
      <div className="flex flex-wrap items-center gap-3">
        <h2 className="mr-auto text-xl font-bold">Lịch tuần</h2>
        <button
          className={`min-h-11 rounded-lg px-4 font-semibold ${showPlan ? "border border-line" : "bg-brand text-white"}`}
          onClick={() => {
            if (showPlan) onPlanConsumed();
            setShowPlan((v) => !v);
          }}
        >
          {showPlan ? "Đóng Tự xếp lịch" : "Tự xếp lịch"}
        </button>
      </div>

      {showPlan && (
        <PlanPanel
          settings={settings}
          only={planIds}
          onDone={async (text) => {
            setMessage({ ok: true, text });
            setShowPlan(false);
            onPlanConsumed();
            await reload();
          }}
          onSettings={(s) => setLoad({ ...load, settings: s })}
          onOpenCompose={onOpenCompose}
        />
      )}

      <div className="mt-4 flex flex-wrap items-center gap-2">
        <button className="min-h-11 rounded-lg border border-line px-3 font-semibold" aria-label="Tuần trước" onClick={() => setStart(start - 7 * DAY)}>
          ‹
        </button>
        <button className="min-h-11 rounded-lg border border-line px-3 font-semibold" aria-label="Tuần sau" onClick={() => setStart(start + 7 * DAY)}>
          ›
        </button>
        <span className="text-lg font-semibold">
          {dm(start)} – {dm(end - DAY)}
        </span>
        <button className="min-h-11 px-3 text-sm font-semibold underline" onClick={() => setStart(monday(vnDay(Date.now())))}>
          Hôm nay
        </button>
        <span className="ml-auto flex gap-1" role="group" aria-label="Số tuần">
          {[1, 2, 4].map((w) => (
            <button
              key={w}
              className={`min-h-11 rounded-lg px-3 text-sm font-semibold ${weeks === w ? "bg-brand-soft text-brand" : "border border-line"}`}
              onClick={() => setWeeks(w)}
            >
              {w} tuần
            </button>
          ))}
        </span>
      </div>
      <p className="mt-2 text-sm text-mute">
        {byStatus("published")} đã đăng · {byStatus("scheduled")} chờ đăng · {byStatus("draft")} nháp có giờ · {emptySlots} khung giờ còn trống. Bấm vào bài để sửa nội dung và giờ, hoặc kéo sang ngày khác (giữ nguyên giờ).
      </p>

      {message && (
        <p role={message.ok ? "status" : "alert"} className={`mt-3 rounded-lg p-3 text-sm ${message.ok ? "bg-ok-soft text-ok" : "bg-bad-soft text-bad"}`}>
          {message.text}
        </p>
      )}

      {posts.length === 0 && emptySlots > 0 && (
        <p className="mt-3 rounded-lg bg-brand-soft p-3 text-sm">
          Chưa có bài nào trong khoảng này. Bấm <b>Tự xếp lịch</b> để rải bài nháp vào các ngày, hoặc bấm <b>+ Thêm</b> ở một ngày.
        </p>
      )}

      {Array.from({ length: weeks }, (_, w) => start + w * 7 * DAY).map((ws) => {
        const days = Array.from({ length: 7 }, (_, i) => ws + i * DAY);
        return (
          <div key={ws} className="mt-4 overflow-x-auto rounded-card border border-line bg-surface">
            <div className="grid min-w-[840px] grid-cols-7 text-sm">
              {days.map((d) => {
                const today = d === vnDay(now);
                const here = posts.filter((p) => vnDay(Date.parse(p.at)) === d).sort((x, y) => Date.parse(x.at) - Date.parse(y.at));
                const future = d + DAY - VN > now;
                return (
                  <div
                    key={d}
                    className={`flex min-h-48 flex-col border-l border-line p-1 first:border-l-0 ${today ? "bg-brand-soft/40" : ""}`}
                    onDragOver={(e) => future && e.preventDefault()}
                    onDrop={(e) => {
                      const id = e.dataTransfer.getData("text/plain");
                      const p = posts.find((x) => x.post_id === id);
                      if (!p || !future) return;
                      // Kéo sang ngày khác: giữ nguyên giờ đăng, chỉ đổi ngày.
                      const at = slotIso(d, hhmm(p.at));
                      if (Date.parse(at) > now && at !== p.at) void move(id, at);
                    }}
                  >
                    <p className={`mb-1 px-1 py-1 font-semibold ${today ? "text-brand" : ""}`}>
                      {WEEKDAY[new Date(d).getUTCDay()]} {dm(d)}
                      {here.length > 0 && <span className="ml-1 font-normal text-mute">· {here.length} bài</span>}
                    </p>
                    {here.map((p) => (
                      <Card key={p.post_id} post={p} now={now} active={selected === p.post_id} onClick={() => setSelected(p.post_id)} />
                    ))}
                    {future && (
                      <button className="mt-auto min-h-11 w-full rounded-lg text-mute hover:bg-bg hover:text-brand" onClick={() => setAdding(d)}>
                        + Thêm
                      </button>
                    )}
                  </div>
                );
              })}
            </div>
          </div>
        );
      })}

      {adding && (
        <AddPanel
          day={adding}
          slots={settings.slots}
          taken={posts.filter((p) => vnDay(Date.parse(p.at)) === adding).map((p) => hhmm(p.at))}
          now={now}
          privacy={settings.youtube_privacy}
          onClose={() => setAdding(null)}
          onDone={async (text) => {
            setAdding(null);
            setMessage({ ok: true, text });
            await reload();
          }}
          onOpenCompose={onOpenCompose}
        />
      )}
    </section>
  );
}

function Card({ post: p, now, active, onClick }: { post: CalPost; now: number; active: boolean; onClick: () => void }) {
  const st = overall(p);
  // Lỡ giờ: chờ đăng mà đã quá giờ hơn 15 phút (chỉ là cách hiển thị, trạng thái vẫn là chờ đăng).
  const missed = st === "scheduled" && Date.parse(p.at) < now - 15 * 60_000;
  const [cls, label] = missed ? STATUS_BADGE.missed : STATUS[st];
  const draggable = !p.draft && p.targets.some((t) => t.status === "scheduled");
  return (
    <div className="relative mb-1">
    <button
      className={`block w-full rounded-lg border p-2 pr-9 text-left hover:border-brand ${active ? "border-brand" : "border-line"} bg-surface`}
      draggable={draggable}
      onDragStart={(e) => e.dataTransfer.setData("text/plain", p.post_id)}
      onClick={onClick}
      title={draggable ? "Kéo sang ô khác để đổi giờ" : undefined}
    >
      <span className="block text-xs font-bold text-brand">{hhmm(p.at)}</span>
      <span className="line-clamp-2 text-xs font-semibold" title={p.video_file_name}>
        {prettyName(p.video_file_name)}
      </span>
      <span className="mt-0.5 line-clamp-1 text-xs text-mute">{p.caption || "(chưa có caption)"}</span>
      <span className="mt-1 flex flex-wrap items-center gap-1">
        {p.targets.map((t) => (
          <span key={t.target_id} className={`rounded px-1 text-[11px] font-semibold ${STATUS[t.status][0]}`} title={`${PLATFORM_NAME[t.platform]}: ${STATUS[t.status][1]}`}>
            {SHORT[t.platform]}
          </span>
        ))}
        <span className={`rounded-full px-2 text-[11px] font-semibold ${cls}`}>{label}</span>
      </span>
    </button>
    {/* Nút bút: mở màn sửa nội dung của bài (cùng màn với bấm vào thẻ). */}
    <button
      className="absolute right-1 top-1 flex h-8 w-8 items-center justify-center rounded-md text-mute hover:bg-brand-soft hover:text-brand"
      aria-label={`Sửa nội dung ${prettyName(p.video_file_name)}`}
      title="Sửa nội dung"
      onClick={onClick}
    >
      ✎
    </button>
    </div>
  );
}

/** Bấm một bài trên lịch: mở màn sửa nội dung và giờ. Bài đã bắt đầu đăng thì chỉ xem trạng thái và đổi giờ. */
function PostPage(props: {
  post: CalPost;
  privacy: Privacy;
  onClose: () => void;
  onDone: (text: string) => Promise<void>;
  onMove: (postId: string, at: string) => Promise<void>;
  onChanged: () => Promise<void>;
  setMessage: (m: Msg) => void;
}) {
  const [data, setData] = useState<{ view: PostView; videos: Video[]; now: number } | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    Promise.all([api.calendarPost(props.post.post_id), api.videos("")]).then(
      ([view, videos]) => setData({ view, videos, now: Date.now() }),
      (e: unknown) => setError(errorText(e)),
    );
  }, [props.post.post_id]);

  if (error) {
    return (
      <div role="alert" className="rounded-card bg-bad-soft p-4 text-bad">
        <p className="font-semibold">Không mở được bài.</p>
        <p className="mt-1 text-sm">{error}</p>
        <button className="mt-3 min-h-11 rounded-lg border border-bad px-4 font-semibold" onClick={props.onClose}>
          Quay lại lịch
        </button>
      </div>
    );
  }
  if (!data) return <p className="text-mute">Đang mở bài…</p>;
  const { view, videos, now } = data;
  const d = view.draft;
  const initial = { video_id: d.video_id, caption: d.caption, youtube_title: d.youtube_title, platforms: d.platforms, planned_at: d.planned_at };
  const isDraft = view.targets.length === 0;

  if (isDraft || view.content_editable) {
    return (
      <section className="mx-auto max-w-3xl">
        {!isDraft && (
          <ul className="mb-3 flex flex-wrap gap-2 text-sm" aria-label="Trạng thái từng nền tảng">
            {view.targets.map((t) => (
              <li key={t.target_id} className={`rounded-full px-2 py-0.5 font-semibold ${STATUS[t.status][0]}`}>
                {PLATFORM_NAME[t.platform]}: {STATUS[t.status][1]}
              </li>
            ))}
          </ul>
        )}
        {!isDraft && view.at && Date.parse(view.at) < now && (
          <p role="status" className="mb-3 rounded-lg bg-warn-soft p-3 text-sm text-warn">
            Bài đã lỡ giờ ({dayTime(view.at)}). Sửa nội dung rồi chọn giờ mới trước khi lưu, hoặc bấm Đăng ngay.
          </p>
        )}
        {!isDraft && <PostNow post={props.post} onDone={props.onDone} />}
        <Editor
          id={d.id}
          initial={initial}
          videos={videos}
          scheduled={isDraft ? undefined : { postId: d.id, at: view.at, privacy: view.youtube_privacy }}
          defaultPrivacy={props.privacy}
          onSaved={(_, msg) => props.setMessage({ ok: true, text: msg })}
          onScheduled={(count) => void props.onDone(`Đã lưu và lên lịch ${count} nền tảng.`)}
          onDeleted={() => void props.onDone(isDraft ? "Đã xóa bài nháp." : "Đã hủy lịch, bài về Nội dung → Bài nháp.")}
          onClose={props.onClose}
        />
      </section>
    );
  }
  return (
    <section className="mx-auto max-w-3xl">
      <button className="min-h-11 px-2 font-semibold text-brand" onClick={props.onClose}>
        ← Quay lại
      </button>
      <p className="mt-2 rounded-lg bg-warn-soft p-3 text-sm text-warn">
        Bài đã bắt đầu đăng trên ít nhất một nền tảng nên không sửa nội dung được. Bạn vẫn đổi giờ được cho nền tảng còn chờ.
      </p>
      <PostNow post={props.post} onDone={props.onDone} />
      <Detail post={props.post} onClose={props.onClose} onMove={props.onMove} onChanged={props.onChanged} setMessage={props.setMessage} privacy={props.privacy} />
    </section>
  );
}

/**
 * Đăng ngay bài đang chờ lịch: đưa giờ đăng các nền tảng còn chờ về bây giờ, bộ đăng chạy nền nhận trong khoảng
 * nửa phút. Hỏi lại một lần vì đã đăng thì không rút lại được.
 */
function PostNow(props: { post: CalPost; onDone: (text: string) => Promise<void> }) {
  const [confirm, setConfirm] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const waiting = props.post.targets.filter((t) => t.status === "scheduled");
  if (waiting.length === 0) return null;
  const names = waiting.map((t) => PLATFORM_NAME[t.platform]).join(", ");

  async function go() {
    setBusy(true);
    setError(null);
    try {
      await api.calendarMovePost(props.post.post_id, new Date().toISOString());
      await props.onDone(`Đang đăng ngay lên ${names}. Trạng thái cập nhật trên lịch sau ít giây.`);
    } catch (e) {
      setError(errorText(e));
      setBusy(false);
    }
  }

  return (
    <div className="mb-3 flex flex-wrap items-center gap-2 rounded-lg border border-line bg-surface p-3 text-sm">
      {confirm ? (
        <>
          <span className="mr-auto font-semibold">Đăng ngay lên {names}? Đã đăng thì không rút lại được.</span>
          <button className="min-h-11 rounded-lg border border-line px-3 font-semibold" disabled={busy} onClick={() => setConfirm(false)}>
            Thôi
          </button>
          <button className="min-h-11 rounded-lg bg-brand px-3 font-semibold text-white disabled:opacity-50" disabled={busy} onClick={() => void go()}>
            {busy ? "Đang gửi…" : "Đăng ngay"}
          </button>
        </>
      ) : (
        <>
          <span className="mr-auto text-mute">Không muốn chờ lịch? Đăng bài này ngay bây giờ.</span>
          <button className="min-h-11 rounded-lg border border-brand px-3 font-semibold text-brand" onClick={() => setConfirm(true)}>
            Đăng ngay
          </button>
        </>
      )}
      {error && (
        <p role="alert" className="w-full text-bad">
          {error}
        </p>
      )}
    </div>
  );
}

function Detail(props: {
  post: CalPost;
  privacy: Privacy;
  onClose: () => void;
  onMove: (postId: string, at: string) => Promise<void>;
  onChanged: () => Promise<void>;
  setMessage: (m: Msg) => void;
}) {
  const { post: p } = props;
  const [local, setLocal] = useState(isoToLocalInput(p.at));
  const [busy, setBusy] = useState(false);
  const canMove = p.targets.some((t) => t.status === "scheduled");

  async function run(f: () => Promise<unknown>, text: string) {
    setBusy(true);
    props.setMessage(null);
    try {
      await f();
      props.setMessage({ ok: true, text });
      await props.onChanged();
      props.onClose();
    } catch (e) {
      props.setMessage({ ok: false, text: errorText(e) });
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="mt-4 rounded-card border border-brand bg-surface p-4">
      <div className="flex items-start gap-2">
        <div className="mr-auto">
          <p className="font-semibold">{p.video_file_name}</p>
          <p className="text-sm text-mute">{dayTime(p.at)} (giờ Việt Nam)</p>
        </div>
        <button className="min-h-11 px-3 text-sm font-semibold" onClick={props.onClose}>
          Đóng
        </button>
      </div>
      <p className="mt-2 text-sm">{p.caption}</p>
      {p.targets.length > 0 && (
        <ul className="mt-2 flex flex-col gap-2 text-sm">
          {p.targets.map((t) => (
            <li key={t.target_id}>
              <div className="flex flex-wrap items-center gap-2">
                <span className="w-24 font-semibold">{PLATFORM_NAME[t.platform]}</span>
                <span className={`rounded-full px-2 py-0.5 text-xs font-semibold ${STATUS[t.status][0]}`}>{STATUS[t.status][1]}</span>
                {t.external_url && (
                  <a className="underline" href={t.external_url} target="_blank" rel="noreferrer">
                    Xem bài
                  </a>
                )}
                {t.status === "failed" && (
                  <button
                    className="min-h-11 rounded-lg border border-line px-3 font-semibold disabled:opacity-50"
                    disabled={busy}
                    onClick={() => void run(() => api.retry(t.target_id, null), `Đã cho đăng lại ${PLATFORM_NAME[t.platform]} ngay.`)}
                  >
                    Đăng lại ngay
                  </button>
                )}
              </div>
              {(t.status === "failed" || t.status === "needs_review") && (
                <p className={`mt-1 rounded-lg p-2 ${t.status === "failed" ? "bg-bad-soft text-bad" : "bg-warn-soft text-warn"}`}>
                  {t.error_message ?? (t.status === "failed" ? "Đăng lỗi, chưa rõ lý do." : "Không chắc bài đã lên hay chưa.")}
                  {t.status === "needs_review" && " Kiểm tra trên nền tảng rồi xử lý ở khối Cần xử lý đầu màn này. Phần mềm không tự đăng lại để tránh trùng."}
                </p>
              )}
            </li>
          ))}
        </ul>
      )}
      {(canMove || p.draft) && (
        <div className="mt-3 flex flex-wrap items-center gap-2">
          <input type="datetime-local" aria-label="Giờ đăng mới" className="min-h-11 rounded-lg border border-line px-3" value={local} onChange={(e) => setLocal(e.target.value)} />
          {canMove && (
            <button
              className="min-h-11 rounded-lg bg-brand px-4 font-semibold text-white disabled:opacity-50"
              disabled={busy || localInputToIso(local) === null}
              onClick={() => {
                const at = localInputToIso(local);
                if (at) void props.onMove(p.post_id, at).then(props.onClose);
              }}
            >
              Đổi giờ
            </button>
          )}
          {p.draft && (
            <button
              className="min-h-11 rounded-lg bg-brand px-4 font-semibold text-white disabled:opacity-50"
              disabled={busy || localInputToIso(local) === null}
              onClick={() => {
                const at = localInputToIso(local);
                if (at) void run(() => api.schedule(p.post_id, at, props.privacy), `Đã đặt lịch ${dayTime(at)}.`);
              }}
            >
              Đặt lịch giờ này
            </button>
          )}
          {canMove && (
            <button className="min-h-11 px-3 font-semibold text-bad disabled:opacity-50" disabled={busy} onClick={() => void run(() => api.cancelPost(p.post_id), "Đã hủy lịch, bài quay lại Nội dung.")}>
              Hủy lịch
            </button>
          )}
        </div>
      )}
      {p.draft && <p className="mt-2 text-xs text-mute">Bài nháp này có giờ dự kiến (cột Giờ đăng) nhưng chưa đặt lịch. YouTube đăng ở chế độ {PRIVACY_NAME[props.privacy]}.</p>}
    </div>
  );
}

function AddPanel(props: {
  day: number;
  slots: string[];
  taken: string[];
  now: number;
  privacy: Privacy;
  onClose: () => void;
  onDone: (text: string) => Promise<void>;
  onOpenCompose: () => void;
}) {
  const [drafts, setDrafts] = useState<Draft[] | null>(null);
  const [videos, setVideos] = useState<Video[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [editing, setEditing] = useState<Draft | null>(null);
  const [nowFor, setNowFor] = useState<string | null>(null); // bài đang hỏi lại "Đăng ngay"
  // Giờ mặc định: khung giờ còn trống đầu tiên trong ngày (chưa qua), không có thì 09:00.
  const [time, setTime] = useState(() => props.slots.find((t) => !props.taken.includes(t) && Date.parse(slotIso(props.day, t)) > props.now) ?? "09:00");
  const at = slotIso(props.day, time);
  const reloadDrafts = useCallback(() => api.drafts().then(setDrafts, (e: unknown) => setError(errorText(e))), []);
  useEffect(() => {
    void reloadDrafts();
    api.videos("").then(setVideos, () => undefined);
  }, [reloadDrafts]);
  const shown = useMemo(() => {
    const q = query.trim().toLowerCase();
    const list = drafts ?? [];
    return q ? list.filter((d) => d.video_file_name.toLowerCase().includes(q) || d.caption.toLowerCase().includes(q)) : list;
  }, [drafts, query]);
  const isReady = (d: Draft) => !d.issues.some((i) => i.level === "error") && d.platforms.length > 0;

  async function pick(d: Draft) {
    setError(null);
    try {
      if (Date.parse(at) <= props.now) {
        setError("Giờ này đã qua, chọn giờ khác.");
        return;
      }
      await api.schedule(d.id, at, d.platforms.includes("youtube") ? props.privacy : null);
      await props.onDone(`Đã đặt ${prettyName(d.video_file_name)} lúc ${dayTime(at)}.`);
    } catch (e) {
      setError(errorText(e));
    }
  }

  async function postNow(d: Draft) {
    setError(null);
    try {
      await api.schedule(d.id, null, d.platforms.includes("youtube") ? props.privacy : null);
      await props.onDone(`Đang đăng ngay ${prettyName(d.video_file_name)}. Trạng thái cập nhật trên lịch sau ít giây.`);
    } catch (e) {
      setError(errorText(e));
      setNowFor(null);
    }
  }

  // Hộp nổi giữa màn hình: trước đây khung nằm dưới cuối bảng nên bấm "+ Thêm" tưởng không có gì.
  return (
    <div
      className="fixed inset-0 z-50 flex items-start justify-center overflow-y-auto bg-black/40 p-4"
      role="dialog"
      aria-modal="true"
      aria-label={`Chọn nội dung đăng ngày ${dm(props.day)}`}
      onClick={props.onClose}
    >
      <div className="my-4 w-full max-w-3xl rounded-card border border-brand bg-surface p-4 shadow-lg" onClick={(e) => e.stopPropagation()}>
        <div className="flex flex-wrap items-center gap-2">
          <p className="mr-auto font-semibold">
            Đăng ngày {WEEKDAY[new Date(props.day).getUTCDay()]} {dm(props.day)} lúc{" "}
            <input
              type="time"
              step={300}
              className="ml-1 min-h-11 rounded-lg border border-line px-2"
              value={time}
              onChange={(e) => setTime(e.target.value || time)}
              aria-label="Giờ đăng"
              disabled={editing !== null}
            />
          </p>
          <button className="min-h-11 px-3 text-sm font-semibold" onClick={props.onClose}>
            Đóng
          </button>
        </div>
        {error && (
          <p role="alert" className="mt-2 rounded-lg bg-bad-soft p-2 text-sm text-bad">
            {error}
          </p>
        )}

        {editing ? (
          <div className="mt-3">
            {/* Sửa đủ chi tiết (video, caption, tiêu đề YouTube, nền tảng); giờ đăng điền sẵn theo ô đã chọn. */}
            <Editor
              key={editing.id}
              id={editing.id}
              initial={{ video_id: editing.video_id, caption: editing.caption, youtube_title: editing.youtube_title, platforms: editing.platforms, planned_at: at }}
              videos={videos}
              defaultPrivacy={props.privacy}
              onSaved={(d) => {
                setEditing(d);
                void reloadDrafts();
              }}
              onScheduled={(count) => void props.onDone(`Đã lên lịch ${count} nền tảng cho ${prettyName(editing.video_file_name)}.`)}
              onDeleted={() => {
                setEditing(null);
                void reloadDrafts();
              }}
              onClose={() => setEditing(null)}
            />
          </div>
        ) : (
          <>
            {drafts === null && !error && <p className="mt-2 text-sm text-mute">Đang tải danh sách nội dung…</p>}
            {drafts !== null && drafts.length === 0 && (
              <p className="mt-2 text-sm text-mute">
                Chưa có nội dung nháp nào.{" "}
                <button className="font-semibold underline" onClick={props.onOpenCompose}>
                  Mở Nội dung
                </button>
              </p>
            )}
            {drafts !== null && drafts.length > 0 && (
              <>
                <input
                  type="search"
                  className="mt-3 min-h-11 w-full rounded-lg border border-line px-3"
                  placeholder="Tìm theo tên video hoặc caption"
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                  aria-label="Tìm nội dung"
                />
                <p className="mt-2 text-xs text-mute">
                  {drafts.length} nội dung nháp. Bấm <b>Đặt {time}</b> để đặt ngay, hoặc <b>Sửa</b> để chỉnh caption, tiêu đề, nền tảng trước khi đặt.
                </p>
              </>
            )}
            <ul className="mt-2 flex max-h-[60vh] flex-col gap-1 overflow-y-auto">
              {shown.map((d) => {
                const ready = isReady(d);
                const firstError = d.platforms.length === 0 ? "Chưa chọn nền tảng" : d.issues.find((i) => i.level === "error")?.message;
                return (
                  <li key={d.id} className="flex items-center gap-2 rounded-lg border border-line px-3 py-2 text-sm">
                    <button className="min-w-0 flex-1 text-left" onClick={() => setEditing(d)}>
                      <span className="font-semibold">{prettyName(d.video_file_name)}</span>
                      <span className="ml-2 text-mute">{d.platforms.map((p) => SHORT[p]).join(" · ") || "—"}</span>
                      <span className="block truncate text-mute">{d.caption.split("\n")[0] || "(chưa có caption)"}</span>
                      {!ready && <span className="block truncate text-bad">{firstError}</span>}
                    </button>
                    <button className="min-h-11 shrink-0 rounded-lg border border-line px-3 font-semibold hover:border-brand" onClick={() => setEditing(d)}>
                      Sửa
                    </button>
                    {nowFor === d.id ? (
                      <button className="min-h-11 shrink-0 rounded-lg bg-bad px-3 font-semibold text-white" onClick={() => void postNow(d)}>
                        Xác nhận đăng ngay
                      </button>
                    ) : (
                      <button
                        className="min-h-11 shrink-0 rounded-lg border border-brand px-3 font-semibold text-brand disabled:opacity-40"
                        disabled={!ready}
                        title={ready ? "Đăng ngay, không chờ lịch" : "Sửa lỗi trước khi đăng"}
                        onClick={() => setNowFor(d.id)}
                      >
                        Đăng ngay
                      </button>
                    )}
                    <button
                      className="min-h-11 shrink-0 rounded-lg bg-brand px-3 font-semibold text-white disabled:opacity-40"
                      disabled={!ready}
                      title={ready ? undefined : "Sửa lỗi trước khi đặt lịch"}
                      onClick={() => void pick(d)}
                    >
                      Đặt {time}
                    </button>
                  </li>
                );
              })}
            </ul>
          </>
        )}
      </div>
    </div>
  );
}

function PlanPanel(props: {
  settings: CalSettings;
  /** Chỉ xếp các bài này (bàn giao từ Nội dung); null = mọi bài nháp. */
  only: string[] | null;
  onDone: (text: string) => Promise<void>;
  onSettings: (s: CalSettings) => void;
  onOpenCompose: () => void;
}) {
  const [slots, setSlots] = useState<string[]>(props.settings.slots);
  const [newSlot, setNewSlot] = useState("08:00");
  const [skip, setSkip] = useState<Set<string>>(new Set());
  const [privacy, setPrivacy] = useState<Privacy>(props.settings.youtube_privacy);
  const [fromTomorrow, setFromTomorrow] = useState(false);
  const [plan, setPlan] = useState<PlanItem[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<Msg>(null);
  const changed = slots.join(",") !== props.settings.slots.join(",") || privacy !== props.settings.youtube_privacy;

  function addSlot() {
    if (!/^\d{2}:\d{2}$/.test(newSlot) || slots.includes(newSlot) || slots.length >= 12) return;
    setSlots([...slots, newSlot].sort());
  }

  async function save() {
    setMsg(null);
    try {
      const s = await api.calendarSetSettings(slots, privacy);
      props.onSettings(s);
      setSlots(s.slots);
      setPlan(null);
      setMsg({ ok: true, text: `Đã lưu ${s.slots.length} khung giờ mỗi ngày.` });
    } catch (e) {
      setMsg({ ok: false, text: errorText(e) });
    }
  }

  async function preview() {
    setMsg(null);
    setBusy(true);
    try {
      setPlan(await api.calendarPlan(fromTomorrow, props.only));
      setSkip(new Set());
    } catch (e) {
      setMsg({ ok: false, text: errorText(e) });
    } finally {
      setBusy(false);
    }
  }

  async function template() {
    try {
      const dir = await open({ directory: true, multiple: false, title: "Chọn thư mục lưu file mẫu" });
      if (typeof dir !== "string") return;
      const path = await api.excelSaveTemplate(dir);
      setMsg({ ok: true, text: `Đã lưu file mẫu: ${path}. Trang "Nhờ Claude lên lịch" trong file có sẵn câu nhờ Claude điền.` });
    } catch (e) {
      setMsg({ ok: false, text: errorText(e) });
    }
  }

  // Bàn giao từ Nội dung: xem trước ngay cho các bài vừa chọn, người dùng chỉ còn kiểm và bấm Đặt lịch.
  useEffect(() => {
    if (!props.only) return;
    api.calendarPlan(false, props.only).then(setPlan, (e: unknown) => setMsg({ ok: false, text: errorText(e) }));
  }, [props.only]);

  const placed = (plan ?? []).filter((p) => p.at !== null);
  const ok = placed.filter((p) => !skip.has(p.post_id));
  async function apply() {
    setBusy(true);
    setMsg(null);
    try {
      const r = await api.calendarApply(ok.map((p) => ({ post_id: p.post_id, at: p.at as string })));
      const text = `Đã đặt lịch ${r.scheduled} bài.` + (r.errors.length ? ` ${r.errors.length} bài chưa đặt được: ${r.errors.slice(0, 3).join("; ")}` : "");
      if (r.errors.length) setMsg({ ok: false, text });
      else await props.onDone(text);
      if (r.errors.length) setPlan(null);
    } catch (e) {
      setMsg({ ok: false, text: errorText(e) });
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="mt-4 rounded-card border border-line bg-surface p-4 text-sm">
      <p className="font-semibold">Tự xếp lịch{props.only ? ` ${props.only.length} bài bạn vừa chọn ở Nội dung` : ""}</p>
      <p className="mt-1 text-mute">
        Phần mềm lấy bài nháp theo thứ tự trong file Excel, bài có cột Giờ đăng giữ giờ đó, bài khác lấp lần lượt vào các khung giờ còn trống. Xem trước rồi mới đặt lịch.
      </p>
      <p className="mt-1 text-mute">
        Muốn lên lịch sẵn (tự làm hoặc nhờ Claude): tải file mẫu, điền cột Giờ đăng, chọn file ở Nội dung → Caption từ Excel, rồi quay lại đây bấm Xem trước.{" "}
        <button className="font-semibold text-brand underline" onClick={() => void template()}>
          Tải file mẫu lịch đăng
        </button>
      </p>
      <div className="mt-3 grid gap-3 md:grid-cols-2">
        <div className="grid gap-1">
          <span className="font-semibold">Khung giờ đăng mỗi ngày (giờ Việt Nam)</span>
          <span className="flex flex-wrap items-center gap-2">
            {slots.map((t) => (
              <span key={t} className="inline-flex min-h-11 items-center gap-1 rounded-full border border-line bg-surface pl-3 pr-1 font-semibold">
                {t}
                <button
                  className="h-9 w-9 rounded-full text-mute hover:bg-bad-soft hover:text-bad"
                  aria-label={`Xóa khung ${t}`}
                  onClick={(e) => {
                    e.preventDefault();
                    setSlots(slots.filter((x) => x !== t));
                  }}
                >
                  ✕
                </button>
              </span>
            ))}
            {slots.length === 0 && <span className="text-bad">Chưa có khung giờ nào.</span>}
          </span>
          <span className="flex flex-wrap items-center gap-2">
            <input type="time" step={300} className="min-h-11 rounded-lg border border-line px-3" value={newSlot} onChange={(e) => setNewSlot(e.target.value)} aria-label="Giờ muốn thêm" />
            <button
              className="min-h-11 rounded-lg border border-line px-3 font-semibold disabled:opacity-50"
              disabled={slots.includes(newSlot) || slots.length >= 12 || newSlot === ""}
              onClick={(e) => {
                e.preventDefault();
                addSlot();
              }}
            >
              + Thêm khung
            </button>
          </span>
          <span className="text-mute">Tối đa 12 khung. Số khung là số bài tối đa mỗi ngày.</span>
        </div>
        <label className="grid gap-1">
          <span className="font-semibold">YouTube đăng ở chế độ</span>
          <select className="min-h-11 rounded-lg border border-line bg-surface px-3" value={privacy} onChange={(e) => setPrivacy(e.target.value as Privacy)}>
            {(Object.keys(PRIVACY_NAME) as Privacy[]).map((p) => (
              <option key={p} value={p}>
                {PRIVACY_NAME[p]}
              </option>
            ))}
          </select>
        </label>
      </div>
      {changed && (
        <button className="mt-3 min-h-11 rounded-lg border border-line px-4 font-semibold" onClick={() => void save()}>
          Lưu khung giờ
        </button>
      )}
      <div className="mt-3 flex flex-wrap items-center gap-3">
        <span className="font-semibold">Bắt đầu từ</span>
        <label className="flex min-h-11 items-center gap-2">
          <input type="radio" checked={!fromTomorrow} onChange={() => setFromTomorrow(false)} /> Hôm nay
        </label>
        <label className="flex min-h-11 items-center gap-2">
          <input type="radio" checked={fromTomorrow} onChange={() => setFromTomorrow(true)} /> Ngày mai
        </label>
        <button className="min-h-11 rounded-lg border border-line px-4 font-semibold disabled:opacity-50" disabled={busy || changed} onClick={() => void preview()}>
          Xem trước
        </button>
      </div>
      {msg && (
        <p role={msg.ok ? "status" : "alert"} className={`mt-3 rounded-lg p-2 ${msg.ok ? "bg-ok-soft text-ok" : "bg-bad-soft text-bad"}`}>
          {msg.text}
        </p>
      )}
      {plan !== null && plan.length === 0 && (
        <p className="mt-3 text-mute">
          Không có bài nháp nào để xếp.{" "}
          <button className="font-semibold underline" onClick={props.onOpenCompose}>
            Mở Nội dung
          </button>
        </p>
      )}
      {plan !== null && plan.length > 0 && (
        <>
          <label className={`mt-3 flex min-h-11 items-center gap-2 font-semibold ${placed.length === 0 ? "hidden" : ""}`}>
            <input
              type="checkbox"
              className="h-5 w-5"
              checked={skip.size === 0}
              onChange={() => setSkip(skip.size === 0 ? new Set(placed.map((p) => p.post_id)) : new Set())}
            />
            {skip.size === 0 ? `Chọn tất cả (${placed.length} bài xếp được)` : `Đã chọn ${ok.length}/${placed.length} bài`}
          </label>
          <ul className="mt-1 flex max-h-96 flex-col divide-y divide-line overflow-y-auto rounded-lg border border-line">
            {plan.map((p) => (
              <li key={p.post_id} className={`flex items-center gap-3 p-2 ${p.at && skip.has(p.post_id) ? "opacity-50" : ""}`}>
                <input
                  type="checkbox"
                  className="h-5 w-5 flex-none"
                  aria-label={`Đặt lịch ${p.video_file_name}`}
                  disabled={!p.at}
                  checked={!!p.at && !skip.has(p.post_id)}
                  onChange={() => {
                    const next = new Set(skip);
                    if (next.has(p.post_id)) next.delete(p.post_id);
                    else next.add(p.post_id);
                    setSkip(next);
                  }}
                />
                <span className={`w-28 shrink-0 font-semibold ${p.at ? "" : "text-mute"}`}>{p.at ? dayTime(p.at) : "Chưa xếp"}</span>
                <span className="min-w-0 flex-1">
                  <span className="block truncate font-semibold">{prettyName(p.video_file_name)}</span>
                  <span className="block truncate text-mute">{p.problem ?? (p.planned ? "Giờ lấy từ cột Giờ đăng" : p.caption)}</span>
                </span>
              </li>
            ))}
          </ul>
          <button className="mt-3 min-h-11 rounded-lg bg-brand px-4 font-semibold text-white disabled:opacity-50" disabled={busy || ok.length === 0} onClick={() => void apply()}>
            {busy ? "Đang đặt lịch…" : `Đặt lịch ${ok.length} bài`}
          </button>
          {placed.length < plan.length && <span className="ml-3 text-mute">{plan.length - placed.length} bài chưa xếp được, xem lý do ở danh sách.</span>}
          {skip.size > 0 && <span className="ml-3 text-mute">Bài bỏ chọn vẫn là bài nháp.</span>}
        </>
      )}
    </div>
  );
}

/** Mở màn sửa một bài theo id (từ khối Cần xử lý hoặc Danh sách). Bài chưa đăng thì sửa được nội dung và giờ. */
export function EditPostById({ postId, onClose }: { postId: string; onClose: (text?: string) => void }) {
  const [state, setState] = useState<{ post: CalPost; privacy: Privacy } | { error: string } | null>(null);
  const [message, setMessage] = useState<Msg>(null);
  const load = useCallback(
    () =>
      Promise.all([api.calendarPost(postId), api.calendarSettings()]).then(
        ([v, s]) =>
          setState({
            post: { post_id: postId, video_file_name: v.draft.video_file_name, caption: v.draft.caption, at: v.at ?? new Date().toISOString(), draft: v.targets.length === 0, targets: v.targets },
            privacy: s.youtube_privacy,
          }),
        (e: unknown) => setState({ error: errorText(e) }),
      ),
    [postId],
  );
  useEffect(() => {
    void load();
  }, [load]);
  if (state === null) return <p className="text-mute">Đang mở bài…</p>;
  if ("error" in state) {
    return (
      <div role="alert" className="rounded-card bg-bad-soft p-4 text-bad">
        <p className="font-semibold">Không mở được bài.</p>
        <p className="mt-1 text-sm">{state.error}</p>
        <button className="mt-3 min-h-11 rounded-lg border border-bad px-4 font-semibold" onClick={() => onClose()}>
          Quay lại
        </button>
      </div>
    );
  }
  return (
    <>
      {message && (
        <p role={message.ok ? "status" : "alert"} className={`mb-3 rounded-lg p-3 text-sm ${message.ok ? "bg-ok-soft text-ok" : "bg-bad-soft text-bad"}`}>
          {message.text}
        </p>
      )}
      <PostPage
        post={state.post}
        privacy={state.privacy}
        onClose={() => onClose()}
        onDone={async (text) => onClose(text)}
        onMove={async (id, at) => {
          try {
            await api.calendarMovePost(id, at);
            onClose(`Đã chuyển bài sang ${dayTime(at)}.`);
          } catch (e) {
            setMessage({ ok: false, text: errorText(e) });
          }
        }}
        onChanged={load}
        setMessage={setMessage}
      />
    </>
  );
}
