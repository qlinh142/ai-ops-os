import { open } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useMemo, useState } from "react";

import { isReady } from "../compose/ComposeScreen";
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
import { PostLink } from "../lib/PostLink";
import { DAY, VN, WEEKDAY, dayTime, dm, hhmm, monday, slotIso, vnDay } from "./week";

const SHORT: Record<Platform, string> = { facebook: "FB", instagram: "IG", threads: "TH", youtube: "YT" };

/** Bài đã đăng xong trên mọi nền tảng: 0.0.33 không hiện ở Lịch đăng nữa, xem ở Lịch sử. */
export function doneAll(p: CalPost): boolean {
  return !p.draft && p.targets.length > 0 && p.targets.every((t) => t.status === "published");
}

/** Trạng thái chung của cả bài: lấy trạng thái cần chú ý nhất. */
function overall(p: CalPost): TargetStatus | "draft" {
  if (p.draft) return "draft";
  const order: TargetStatus[] = ["needs_review", "failed", "publishing", "scheduled", "published", "draft"];
  return order.find((s) => p.targets.some((t) => t.status === s)) ?? "scheduled";
}
const STATUS: Record<TargetStatus | "draft", [string, string]> = { ...STATUS_BADGE, failed: ["bg-bad-soft text-bad", "Lỗi"] };

type Load = { kind: "loading" } | { kind: "error"; message: string } | { kind: "ready"; posts: CalPost[]; settings: CalSettings; drafts: Draft[]; now: number };
type Msg = { ok: boolean; text: string } | null;

/**
 * Màn Lịch (UX_GUIDE mục 6): mỗi ngày một cột theo khung giờ; bài giờ lẻ (ví dụ 10:30 từ Excel) hiện đúng giờ.
 * Đầu tuần và đầu ngày ghi sức chứa. Tự xếp lịch là khung trượt bên phải; xem trước hiện trên lịch bằng thẻ
 * viền nét đứt "Dự kiến" và băng báo cố định, chỉ thành lịch thật khi bấm "Đặt lịch N bài".
 */
export function CalendarScreen({
  onOpenCompose,
  onOpenHistory,
  planIds = null,
  onPlanConsumed = () => undefined,
}: {
  onOpenCompose: () => void;
  /** Mở màn Lịch sử (bài đã đăng xong không còn hiện ở đây). */
  onOpenHistory?: () => void;
  /** Bài vừa chọn ở Nội dung (bàn giao): xem trước ngay trên lịch cho đúng các bài này. */
  planIds?: string[] | null;
  onPlanConsumed?: () => void;
}) {
  const [start, setStart] = useState(() => monday(vnDay(Date.now())));
  const [weeks, setWeeks] = useState(1);
  const [load, setLoad] = useState<Load>({ kind: "loading" });
  const [message, setMessage] = useState<Msg>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [adding, setAdding] = useState<{ day: number; time?: string } | null>(null);
  const [drawer, setDrawer] = useState(false);
  // Lịch xem trước: chưa ghi gì vào lịch thật cho tới khi bấm Đặt lịch.
  const [plan, setPlan] = useState<PlanItem[] | null>(null);
  const [skip, setSkip] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState(false);
  // 0.0.35: đưa hàng loạt bài đã lên lịch trong khoảng đang xem về Bài nháp (chủ dự án chốt cách này để sửa hàng loạt).
  const [bulkBack, setBulkBack] = useState(false);

  const end = start + weeks * 7 * DAY;
  const reload = useCallback(
    () =>
      Promise.all([
        api.calendarRange(new Date(start - VN).toISOString(), new Date(end - VN).toISOString()),
        api.calendarSettings(),
        api.drafts().catch(() => [] as Draft[]),
      ]).then(
        ([posts, settings, drafts]) => setLoad({ kind: "ready", posts, settings, drafts, now: Date.now() }),
        (e: unknown) => setLoad({ kind: "error", message: errorText(e) }),
      ),
    [start, end],
  );
  useEffect(() => {
    void reload();
    const t = setInterval(() => void reload(), 30_000);
    return () => clearInterval(t);
  }, [reload]);

  // Bàn giao từ Nội dung: xem trước ngay trên lịch, người dùng chỉ còn kiểm và bấm Đặt lịch.
  useEffect(() => {
    if (!planIds) return;
    api.calendarPlan(false, planIds).then(
      (p) => {
        setPlan(p);
        setSkip(new Set());
      },
      (e: unknown) => setMessage({ ok: false, text: errorText(e) }),
    );
  }, [planIds]);

  // Có lịch xem trước thì cuộn tới băng báo, để không bị khuất dưới khối Cần xử lý.
  const hasPlan = plan !== null;
  useEffect(() => {
    if (hasPlan) document.getElementById("plan-banner")?.scrollIntoView({ block: "start", behavior: "smooth" });
  }, [hasPlan]);

  async function preview(fromTomorrow: boolean, only: string[] | null) {
    setMessage(null);
    setBusy(true);
    try {
      setPlan(await api.calendarPlan(fromTomorrow, only));
      setSkip(new Set());
      setDrawer(false);
    } catch (e) {
      setMessage({ ok: false, text: errorText(e) });
    } finally {
      setBusy(false);
    }
  }

  function closePlan() {
    setPlan(null);
    setSkip(new Set());
    onPlanConsumed();
  }

  const placed = (plan ?? []).filter((p): p is PlanItem & { at: string } => p.at !== null);
  const chosen = placed.filter((p) => !skip.has(p.post_id));
  const toggle = (id: string) => {
    const next = new Set(skip);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    setSkip(next);
  };

  async function apply() {
    setBusy(true);
    setMessage(null);
    try {
      const r = await api.calendarApply(chosen.map((p) => ({ post_id: p.post_id, at: p.at })));
      const text = `Đã đặt lịch ${r.scheduled} bài.` + (r.errors.length ? ` ${r.errors.length} bài chưa đặt được: ${r.errors.slice(0, 3).join("; ")}` : "");
      setMessage({ ok: r.errors.length === 0, text });
      setDrawer(false);
      closePlan();
      await reload();
    } catch (e) {
      setMessage({ ok: false, text: errorText(e) });
    } finally {
      setBusy(false);
    }
  }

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

  const { posts, settings, drafts, now } = load;
  const cap = settings.slots.length;
  const readyIds = drafts.filter(isReady).map((d) => d.id);
  const thisWeek = monday(vnDay(now));
  const outside = chosen.filter((p) => vnDay(Date.parse(p.at)) < start || vnDay(Date.parse(p.at)) >= end).length;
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
      <div className="flex flex-wrap items-center gap-2">
        <button className="min-h-11 rounded-lg border border-line px-3 font-semibold" aria-label="Tuần trước" onClick={() => setStart(start - 7 * DAY)}>
          ‹
        </button>
        <button className="min-h-11 rounded-lg border border-line px-3 font-semibold" aria-label="Tuần sau" onClick={() => setStart(start + 7 * DAY)}>
          ›
        </button>
        <span className="text-lg font-semibold">
          {dm(start)} – {dm(end - DAY)}
        </span>
        {start !== thisWeek && (
          <button className="min-h-11 px-3 text-sm font-semibold underline" onClick={() => setStart(thisWeek)}>
            Tuần này
          </button>
        )}
        <span className="flex gap-1" role="group" aria-label="Số tuần">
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
        <button className="ml-auto min-h-11 rounded-lg border border-line px-4 font-semibold" onClick={() => setBulkBack(true)} title="Hủy lịch nhiều bài cùng lúc để sửa nền tảng hoặc xếp lại giờ">
          Đưa về nháp…
        </button>
        <button className="min-h-11 rounded-lg bg-brand px-4 font-semibold text-white" onClick={() => setDrawer(true)}>
          Tự xếp lịch
        </button>
      </div>

      {plan !== null && (
        <div id="plan-banner" role="status" className="sticky top-0 z-20 mt-3 scroll-mt-12 flex flex-wrap items-center gap-3 rounded-card border-2 border-dashed border-brand bg-brand-soft p-3 text-sm shadow">
          {plan.length === 0 ? (
            <>
              <span className="mr-auto font-semibold">Không có bài nháp nào để xếp.</span>
              <button className="min-h-11 rounded-lg border border-line bg-surface px-3 font-semibold" onClick={onOpenCompose}>
                Mở Nội dung
              </button>
              <button className="min-h-11 px-3 font-semibold" onClick={closePlan}>
                Đóng
              </button>
            </>
          ) : (
            <>
              <span className="mr-auto">
                <b>Đây là lịch xem trước, chưa đặt gì.</b> {chosen.length} bài dự kiến (thẻ viền nét đứt; bấm thẻ để bỏ hoặc lấy lại).
                {plan.length > placed.length && ` ${plan.length - placed.length} bài chưa xếp được, xem ở danh sách.`}
                {outside > 0 && ` ${outside} bài rơi vào tuần sau, bấm › để xem.`}
              </span>
              <button className="min-h-11 rounded-lg border border-line bg-surface px-3 font-semibold" onClick={() => setDrawer(true)}>
                Xem danh sách
              </button>
              <button className="min-h-11 px-3 font-semibold" onClick={closePlan} disabled={busy}>
                Bỏ xem trước
              </button>
              <button className="min-h-11 rounded-lg bg-brand px-4 font-semibold text-white disabled:opacity-50" disabled={busy || chosen.length === 0} onClick={() => void apply()}>
                {busy ? "Đang đặt lịch…" : `Đặt lịch ${chosen.length} bài`}
              </button>
            </>
          )}
        </div>
      )}

      {bulkBack && (
        <BulkBack
          posts={posts}
          from={start}
          to={end}
          onClose={() => setBulkBack(false)}
          onDone={async (text) => {
            setBulkBack(false);
            setMessage({ ok: true, text });
            await reload();
          }}
          onOpenCompose={onOpenCompose}
        />
      )}

      {message && (
        <p role={message.ok ? "status" : "alert"} className={`mt-3 rounded-lg p-3 text-sm ${message.ok ? "bg-ok-soft text-ok" : "bg-bad-soft text-bad"}`}>
          {message.text}
        </p>
      )}

      {posts.filter((p) => !doneAll(p)).length === 0 && plan === null && (
        <div className="mt-3 rounded-card border border-line bg-surface p-4">
          <p className="font-semibold">Chưa có bài nào được lên lịch {weeks === 1 && start === thisWeek ? "tuần này" : `từ ${dm(start)} tới ${dm(end - DAY)}`}.</p>
          <p className="mt-1 text-sm text-mute">
            {readyIds.length > 0 ? `${readyIds.length} bài đang sẵn sàng ở Nội dung.` : "Chưa có bài nháp nào sẵn sàng. Chuẩn bị bài ở Nội dung trước."}
          </p>
          <div className="mt-3 flex flex-wrap gap-2">
            {readyIds.length > 0 ? (
              <button className="min-h-11 rounded-lg bg-brand px-4 font-semibold text-white disabled:opacity-50" disabled={busy} onClick={() => void preview(false, readyIds)}>
                Tự xếp lịch {readyIds.length} bài
              </button>
            ) : (
              <button className="min-h-11 rounded-lg bg-brand px-4 font-semibold text-white" onClick={onOpenCompose}>
                Mở Nội dung
              </button>
            )}
            <button className="min-h-11 rounded-lg border border-line px-4 font-semibold" onClick={() => setAdding({ day: Math.max(vnDay(now), start) })}>
              + Thêm thủ công
            </button>
          </div>
        </div>
      )}

      {Array.from({ length: weeks }, (_, w) => start + w * 7 * DAY).map((ws) => {
        const days = Array.from({ length: 7 }, (_, i) => ws + i * DAY);
        const weekPosts = posts.filter((p) => vnDay(Date.parse(p.at)) >= ws && vnDay(Date.parse(p.at)) < ws + 7 * DAY);
        const inWeek = weekPosts.length;
        const doneInWeek = weekPosts.filter(doneAll).length;
        return (
          <div key={ws} className="mt-4">
            <p className="mb-1 text-sm text-mute">
              {weeks > 1 && <b className="text-ink">Tuần {dm(ws)}: </b>}
              <b className="text-ink">
                {inWeek}/{cap * 7}
              </b>{" "}
              khung đã dùng ({cap} khung mỗi ngày). Bấm bài để sửa, kéo sang ngày khác để đổi ngày (giữ giờ), bấm khung trống để thêm bài.
              {doneInWeek > 0 && (
                <>
                  {" "}
                  {doneInWeek} bài đã đăng xong không hiện ở đây,{" "}
                  {onOpenHistory ? (
                    <button className="font-semibold text-brand underline" onClick={onOpenHistory}>
                      xem ở Lịch sử
                    </button>
                  ) : (
                    "xem ở Lịch sử"
                  )}
                  .
                </>
              )}
            </p>
            <div className="overflow-x-auto rounded-card border border-line bg-surface">
              <div className="grid min-w-[840px] grid-cols-7 text-sm">
                {days.map((d) => {
                  const today = d === vnDay(now);
                  const here = posts.filter((p) => vnDay(Date.parse(p.at)) === d).sort((x, y) => Date.parse(x.at) - Date.parse(y.at));
                  // Bài đã đăng xong mọi nền tảng vẫn tính vào sức chứa ngày nhưng không vẽ thẻ (xem ở Lịch sử).
                  const visible = here.filter((p) => !doneAll(p));
                  const ghosts = placed.filter((p) => vnDay(Date.parse(p.at)) === d);
                  const future = d + DAY - VN > now;
                  // Khung mặc định + giờ thật của bài (giờ lẻ hiện đúng giờ, không ép về khung).
                  const times = [...new Set([...settings.slots, ...visible.map((p) => hhmm(p.at)), ...ghosts.map((p) => hhmm(p.at))])].sort();
                  const plannedHere = ghosts.filter((g) => !skip.has(g.post_id)).length;
                  // Chỗ còn trống: khung giờ chưa qua và chưa có bài (bài giờ lẻ chiếm một chỗ nếu ngày đã đủ bài).
                  const free = Math.max(0, Math.min(cap - here.length, settings.slots.filter((t) => Date.parse(slotIso(d, t)) > now && !here.some((p) => hhmm(p.at) === t)).length));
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
                      <div className="mb-1 px-1 py-1">
                        <p className={`font-semibold ${today ? "text-brand" : ""}`}>
                          {WEEKDAY[new Date(d).getUTCDay()]} {dm(d)}
                          {today && " · Hôm nay"}
                        </p>
                        <p className="text-xs text-mute">
                          {cap > 0 && free > 0 ? `${here.length}/${cap} bài · còn ${free} chỗ` : cap > 0 && future && here.length >= cap ? `${here.length}/${cap} bài · đã đủ` : `${here.length} bài`}
                          {plannedHere > 0 && <span className="font-semibold text-brand"> · +{plannedHere} dự kiến</span>}
                        </p>
                      </div>
                      {times.map((t) => {
                        const real = visible.filter((p) => hhmm(p.at) === t);
                        const ghost = ghosts.filter((p) => hhmm(p.at) === t);
                        if (real.length === 0 && ghost.length === 0) {
                          if (!future || Date.parse(slotIso(d, t)) <= now) return null;
                          return (
                            <button
                              key={t}
                              className="mb-1 flex min-h-9 w-full items-center gap-2 rounded-lg px-2 text-left text-xs text-mute hover:bg-bg hover:text-brand"
                              title={`Thêm bài lúc ${t}`}
                              onClick={() => setAdding({ day: d, time: t })}
                            >
                              <span className="font-semibold">{t}</span> Trống
                            </button>
                          );
                        }
                        return (
                          <div key={t}>
                            {real.map((p) => (
                              <Card
                                key={p.post_id}
                                post={p}
                                now={now}
                                active={selected === p.post_id}
                                onClick={() => setSelected(p.post_id)}
                                onCancel={async () => {
                                  try {
                                    await api.cancelPost(p.post_id);
                                    setMessage({ ok: true, text: `Đã hủy lịch ${prettyName(p.video_file_name)}, bài về Nội dung → Bài nháp.` });
                                    await reload();
                                  } catch (e) {
                                    setMessage({ ok: false, text: errorText(e) });
                                  }
                                }}
                              />
                            ))}
                            {ghost.map((g) => (
                              <Ghost key={g.post_id} item={g} off={skip.has(g.post_id)} onToggle={() => toggle(g.post_id)} />
                            ))}
                          </div>
                        );
                      })}
                      {future && (
                        <button className="mt-auto min-h-11 w-full rounded-lg text-xs text-mute hover:bg-bg hover:text-brand" onClick={() => setAdding({ day: d })}>
                          + Giờ khác
                        </button>
                      )}
                    </div>
                  );
                })}
              </div>
            </div>
          </div>
        );
      })}

      {drawer && (
        <PlanDrawer
          settings={settings}
          only={planIds}
          plan={plan}
          skip={skip}
          busy={busy}
          onToggle={toggle}
          onPreview={(fromTomorrow) => void preview(fromTomorrow, planIds)}
          onApply={() => void apply()}
          onClose={() => setDrawer(false)}
          onSettings={(s) => {
            setLoad({ ...load, settings: s });
            setPlan(null);
          }}
          onOpenCompose={onOpenCompose}
        />
      )}

      {adding && (
        <AddPanel
          day={adding.day}
          time={adding.time}
          slots={settings.slots}
          taken={posts.filter((p) => vnDay(Date.parse(p.at)) === adding.day).map((p) => hhmm(p.at))}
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

/** Bài đưa về nháp được: mọi nền tảng còn đang chờ (chưa nền tảng nào bắt đầu đăng, đăng xong, lỗi hay cần kiểm tra). */
function backable(p: CalPost): boolean {
  return !p.draft && p.targets.length > 0 && p.targets.every((t) => t.status === "scheduled");
}

/**
 * 0.0.35 Đưa về nháp hàng loạt: bài đã lên lịch trong khoảng đang xem (1/2/4 tuần) về Bài nháp. Ở Bài nháp đã có
 * đổi nền tảng hàng loạt và Tự xếp lịch. Mỗi bài gọi `queue_cancel` (cùng lệnh nút 🗑 trên thẻ), lần lượt từng bài.
 */
function BulkBack(props: { posts: CalPost[]; from: number; to: number; onClose: () => void; onDone: (text: string) => Promise<void>; onOpenCompose: () => void }) {
  const inRange = props.posts.filter((p) => vnDay(Date.parse(p.at)) >= props.from && vnDay(Date.parse(p.at)) < props.to && !p.draft);
  const ok = inRange.filter(backable).sort((a, b) => Date.parse(a.at) - Date.parse(b.at));
  const started = inRange.filter((p) => !backable(p) && p.targets.some((t) => t.status === "scheduled")).length;
  const [picked, setPicked] = useState<Set<string>>(() => new Set(ok.map((p) => p.post_id)));
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  async function run() {
    setBusy(true);
    setErr(null);
    let done = 0;
    const fails: string[] = [];
    for (const p of ok.filter((x) => picked.has(x.post_id))) {
      try {
        await api.cancelPost(p.post_id);
        done += 1;
      } catch (e) {
        fails.push(`${prettyName(p.video_file_name)}: ${errorText(e)}`);
      }
    }
    setBusy(false);
    if (fails.length) {
      setErr(`Đã đưa ${done} bài về nháp. ${fails.length} bài không đưa được: ${fails.slice(0, 3).join("; ")}`);
      return;
    }
    await props.onDone(`Đã đưa ${done} bài về Bài nháp. Mở Nội dung → Bài nháp để đổi nền tảng hàng loạt rồi Tự xếp lịch lại.`);
  }

  return (
    <div role="dialog" aria-label="Đưa về nháp" className="mt-3 rounded-card border-2 border-brand bg-surface p-4 text-sm">
      <div className="flex flex-wrap items-center gap-2">
        <h2 className="mr-auto text-base font-semibold">
          Đưa bài đã lên lịch về nháp ({dm(props.from)} – {dm(props.to - DAY)})
        </h2>
        <button className="min-h-11 px-3 font-semibold" onClick={props.onClose} disabled={busy}>
          Đóng
        </button>
      </div>
      <p className="mt-1 text-mute">
        Dùng để sửa hàng loạt: bài về Bài nháp (giữ caption, nền tảng), sau đó đổi nền tảng hàng loạt và Tự xếp lịch lại. Muốn chọn cả tháng thì bấm 4 tuần trước khi mở.
      </p>
      {ok.length === 0 ? (
        <p className="mt-3 rounded-lg bg-brand-soft p-3">Không có bài nào đang chờ đăng trong khoảng này.</p>
      ) : (
        <>
          <div className="mt-3 flex flex-wrap items-center gap-2">
            <label className="flex min-h-11 items-center gap-2 font-semibold">
              <input
                type="checkbox"
                className="h-5 w-5"
                checked={picked.size === ok.length}
                onChange={(e) => setPicked(e.target.checked ? new Set(ok.map((p) => p.post_id)) : new Set())}
              />
              Chọn tất cả {ok.length} bài
            </label>
          </div>
          <ul className="mt-1 max-h-72 overflow-y-auto rounded-lg border border-line" aria-label="Bài sẽ đưa về nháp">
            {ok.map((p) => (
              <li key={p.post_id} className="flex min-h-11 items-center gap-2 border-b border-line px-2 last:border-b-0">
                <input
                  type="checkbox"
                  className="h-5 w-5"
                  aria-label={`Chọn ${prettyName(p.video_file_name)}`}
                  checked={picked.has(p.post_id)}
                  onChange={() => {
                    const n = new Set(picked);
                    if (n.has(p.post_id)) n.delete(p.post_id);
                    else n.add(p.post_id);
                    setPicked(n);
                  }}
                />
                <span className="w-28 flex-none text-mute">{dayTime(p.at)}</span>
                <span className="mr-auto truncate font-semibold">{prettyName(p.video_file_name)}</span>
                <span className="text-xs text-mute">{p.targets.map((t) => SHORT[t.platform]).join(" · ")}</span>
              </li>
            ))}
          </ul>
        </>
      )}
      {started > 0 && <p className="mt-2 text-mute">{started} bài đã bắt đầu đăng trên ít nhất một nền tảng nên không đưa về nháp được (sửa từng bài).</p>}
      {err && (
        <p role="alert" className="mt-2 text-bad">
          {err}
        </p>
      )}
      <div className="mt-3 flex flex-wrap gap-2">
        <button className="min-h-11 rounded-lg bg-brand px-4 font-semibold text-white disabled:opacity-50" disabled={busy || picked.size === 0} onClick={() => void run()}>
          {busy ? "Đang đưa về nháp…" : `Đưa ${picked.size} bài về nháp`}
        </button>
        <button className="min-h-11 rounded-lg border border-line px-4 font-semibold" onClick={props.onOpenCompose} disabled={busy}>
          Mở Bài nháp
        </button>
      </div>
    </div>
  );
}

/** Thẻ xem trước: viền nét đứt, nền nhạt, nhãn "Dự kiến". Không bao giờ trông như bài đã lên lịch. */
function Ghost({ item, off, onToggle }: { item: PlanItem & { at: string }; off: boolean; onToggle: () => void }) {
  return (
    <button
      className={`mb-1 block w-full rounded-lg border-2 border-dashed border-brand/60 bg-brand-soft/30 p-2 text-left ${off ? "opacity-40" : ""}`}
      aria-pressed={!off}
      title={off ? "Đã bỏ khỏi lịch dự kiến. Bấm để lấy lại." : "Bấm để bỏ bài này khỏi lịch dự kiến."}
      onClick={onToggle}
    >
      <span className="flex items-center gap-1 text-xs">
        <b className="text-brand">{hhmm(item.at)}</b>
        <span className="rounded-full border border-dashed border-brand px-1.5 text-[11px] font-semibold text-brand">{off ? "Đã bỏ" : "Dự kiến"}</span>
      </span>
      <span className={`line-clamp-2 text-xs font-semibold text-mute ${off ? "line-through" : ""}`} title={item.video_file_name}>
        {prettyName(item.video_file_name)}
      </span>
    </button>
  );
}
function Card({ post: p, now, active, onClick, onCancel }: { post: CalPost; now: number; active: boolean; onClick: () => void; onCancel: () => Promise<void> }) {
  const [confirm, setConfirm] = useState(false);
  const [busy, setBusy] = useState(false);
  // Chỉ hủy được nền tảng còn chờ đăng (giống nút Hủy lịch trong trang bài); bài đã đăng không xóa được ở đây.
  const canCancel = !p.draft && p.targets.some((t) => t.status === "scheduled");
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
    {canCancel && !confirm && (
      <button
        className="absolute right-1 top-9 flex h-8 w-8 items-center justify-center rounded-md text-mute hover:bg-bad-soft hover:text-bad"
        aria-label={`Hủy lịch ${prettyName(p.video_file_name)}`}
        title="Hủy lịch: bài về Nội dung → Bài nháp, không xóa nội dung"
        onClick={() => setConfirm(true)}
      >
        🗑
      </button>
    )}
    {confirm && (
      <div role="alertdialog" aria-label="Xác nhận hủy lịch" className="mt-1 rounded-lg border border-bad bg-bad-soft p-2 text-xs text-bad">
        <p className="font-semibold">Hủy lịch bài này?</p>
        <p className="mt-0.5">Bài về Bài nháp, nội dung giữ nguyên.{p.targets.some((t) => t.status === "published") ? " Nền tảng đã đăng không bị gỡ." : ""}</p>
        <div className="mt-1 flex gap-1">
          <button
            className="min-h-9 rounded-md bg-bad px-2 font-semibold text-white disabled:opacity-50"
            disabled={busy}
            onClick={() => {
              setBusy(true);
              void onCancel().finally(() => {
                setBusy(false);
                setConfirm(false);
              });
            }}
          >
            {busy ? "Đang hủy…" : "Hủy lịch"}
          </button>
          <button className="min-h-9 rounded-md px-2 font-semibold" disabled={busy} onClick={() => setConfirm(false)}>
            Thôi
          </button>
        </div>
      </div>
    )}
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
                  <PostLink className="underline" url={t.external_url}>
                    Xem bài
                  </PostLink>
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
              {t.status === "published" && t.error_message && <p className="mt-1 rounded-lg bg-warn-soft p-2 text-warn">{t.error_message}</p>}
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
  /** Bấm vào khung trống: điền sẵn giờ đó. */
  time?: string;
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
  const [time, setTime] = useState(() => props.time ?? props.slots.find((t) => !props.taken.includes(t) && Date.parse(slotIso(props.day, t)) > props.now) ?? "09:00");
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

/** Khung trượt Tự xếp lịch: chọn ngày bắt đầu, xem trước trên lịch, danh sách để kiểm; cấu hình ít dùng gập lại. */
function PlanDrawer(props: {
  settings: CalSettings;
  /** Chỉ xếp các bài này (bàn giao từ Nội dung); null = mọi bài nháp. */
  only: string[] | null;
  plan: PlanItem[] | null;
  skip: Set<string>;
  busy: boolean;
  onToggle: (id: string) => void;
  onPreview: (fromTomorrow: boolean) => void;
  onApply: () => void;
  onClose: () => void;
  onSettings: (s: CalSettings) => void;
  onOpenCompose: () => void;
}) {
  const [slots, setSlots] = useState<string[]>(props.settings.slots);
  const [newSlot, setNewSlot] = useState("08:00");
  const [privacy, setPrivacy] = useState<Privacy>(props.settings.youtube_privacy);
  const [fromTomorrow, setFromTomorrow] = useState(false);
  const [msg, setMsg] = useState<Msg>(null);
  const changed = slots.join(",") !== props.settings.slots.join(",") || privacy !== props.settings.youtube_privacy;
  const plan = props.plan;
  const placed = (plan ?? []).filter((p) => p.at !== null);
  const chosen = placed.filter((p) => !props.skip.has(p.post_id));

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
      setMsg({ ok: true, text: `Đã lưu ${s.slots.length} khung giờ mỗi ngày. Bấm Xem trước để xếp lại.` });
    } catch (e) {
      setMsg({ ok: false, text: errorText(e) });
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

  return (
    <div className="fixed inset-0 z-40 flex justify-end bg-ink/20" onClick={props.onClose}>
      <aside
        role="dialog"
        aria-label="Tự xếp lịch"
        className="flex h-full w-full max-w-md flex-col overflow-y-auto bg-surface p-4 text-sm shadow-xl"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center gap-2">
          <h2 className="mr-auto text-lg font-bold">Tự xếp lịch{props.only ? ` ${props.only.length} bài đã chọn` : ""}</h2>
          <button className="min-h-11 px-3 font-semibold" onClick={props.onClose}>
            Đóng
          </button>
        </div>
        <p className="mt-1 text-mute">
          {props.only ? "Các bài bạn chọn ở Nội dung" : "Bài nháp sẵn sàng"} được rải lần lượt vào khung giờ còn trống ({props.settings.slots.join(" · ") || "chưa có khung"}). Bài có Giờ đăng
          trong file giữ giờ đó. Xem trước hiện trên lịch, chưa đặt gì cho tới khi bấm Đặt lịch.
        </p>

        <div className="mt-3 flex flex-wrap items-center gap-3">
          <span className="font-semibold">Bắt đầu từ</span>
          <label className="flex min-h-11 items-center gap-2">
            <input type="radio" checked={!fromTomorrow} onChange={() => setFromTomorrow(false)} /> Hôm nay
          </label>
          <label className="flex min-h-11 items-center gap-2">
            <input type="radio" checked={fromTomorrow} onChange={() => setFromTomorrow(true)} /> Ngày mai
          </label>
        </div>
        <button
          className={`mt-2 min-h-11 rounded-lg px-4 font-semibold disabled:opacity-50 ${plan ? "border border-line" : "bg-brand text-white"}`}
          disabled={props.busy || changed}
          title={changed ? "Lưu khung giờ trước" : undefined}
          onClick={() => props.onPreview(fromTomorrow)}
        >
          {plan ? "Xếp lại và xem trên lịch" : "Xem trước trên lịch"}
        </button>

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
          <div className="mt-3 rounded-lg border-2 border-dashed border-brand/60 p-2">
            <p className="font-semibold">
              Dự kiến: {chosen.length}/{placed.length} bài
              {plan.length > placed.length && <span className="font-normal text-mute"> · {plan.length - placed.length} chưa xếp được</span>}
            </p>
            <ul className="mt-1 flex max-h-[45vh] flex-col divide-y divide-line overflow-y-auto">
              {plan.map((p) => (
                <li key={p.post_id} className={`flex items-center gap-2 py-2 ${p.at && props.skip.has(p.post_id) ? "opacity-50" : ""}`}>
                  <input
                    type="checkbox"
                    className="h-5 w-5 flex-none"
                    aria-label={`Đặt lịch ${p.video_file_name}`}
                    disabled={!p.at}
                    checked={!!p.at && !props.skip.has(p.post_id)}
                    onChange={() => props.onToggle(p.post_id)}
                  />
                  <span className={`w-24 shrink-0 font-semibold ${p.at ? "" : "text-mute"}`}>{p.at ? dayTime(p.at) : "Chưa xếp"}</span>
                  <span className="min-w-0 flex-1">
                    <span className="block truncate font-semibold">{prettyName(p.video_file_name)}</span>
                    <span className="block truncate text-mute">{p.problem ?? (p.planned ? "Giờ lấy từ cột Giờ đăng" : p.caption)}</span>
                  </span>
                </li>
              ))}
            </ul>
            <button className="mt-2 min-h-11 w-full rounded-lg bg-brand px-4 font-semibold text-white disabled:opacity-50" disabled={props.busy || chosen.length === 0} onClick={props.onApply}>
              {props.busy ? "Đang đặt lịch…" : `Đặt lịch ${chosen.length} bài`}
            </button>
            {props.skip.size > 0 && <p className="mt-1 text-mute">Bài bỏ chọn vẫn là bài nháp.</p>}
          </div>
        )}

        <details className="mt-4 rounded-lg border border-line p-3" open={changed || undefined}>
          <summary className="min-h-8 cursor-pointer font-semibold">Khung giờ đăng và chế độ YouTube</summary>
          <div className="mt-2 grid gap-2">
            <span className="flex flex-wrap items-center gap-2">
              {slots.map((t) => (
                <span key={t} className="inline-flex min-h-11 items-center gap-1 rounded-full border border-line bg-surface pl-3 pr-1 font-semibold">
                  {t}
                  <button className="h-9 w-9 rounded-full text-mute hover:bg-bad-soft hover:text-bad" aria-label={`Xóa khung ${t}`} onClick={() => setSlots(slots.filter((x) => x !== t))}>
                    ✕
                  </button>
                </span>
              ))}
              {slots.length === 0 && <span className="text-bad">Chưa có khung giờ nào.</span>}
            </span>
            <span className="flex flex-wrap items-center gap-2">
              <input type="time" step={300} className="min-h-11 rounded-lg border border-line px-3" value={newSlot} onChange={(e) => setNewSlot(e.target.value)} aria-label="Giờ muốn thêm" />
              <button className="min-h-11 rounded-lg border border-line px-3 font-semibold disabled:opacity-50" disabled={slots.includes(newSlot) || slots.length >= 12 || newSlot === ""} onClick={addSlot}>
                + Thêm khung
              </button>
            </span>
            <span className="text-mute">Giờ Việt Nam, tối đa 12 khung. Số khung là số bài tối đa mỗi ngày.</span>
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
            {changed && (
              <button className="min-h-11 rounded-lg border border-brand px-4 font-semibold text-brand" onClick={() => void save()}>
                Lưu khung giờ
              </button>
            )}
          </div>
        </details>

        <details className="mt-2 rounded-lg border border-line p-3">
          <summary className="min-h-8 cursor-pointer font-semibold">? Lên lịch sẵn bằng Excel hoặc nhờ Claude</summary>
          <p className="mt-2 text-mute">
            Tải file mẫu, điền cột Giờ đăng (tự làm hoặc nhờ Claude theo trang "Nhờ Claude lên lịch" trong file), chọn file ở Nội dung, rồi quay lại đây bấm Xem trước. Bài có giờ lẻ (ví dụ
            10:30) giữ đúng giờ đó.
          </p>
          <button className="mt-2 min-h-11 rounded-lg border border-line px-3 font-semibold" onClick={() => void template()}>
            Tải file mẫu lịch đăng
          </button>
        </details>
      </aside>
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
