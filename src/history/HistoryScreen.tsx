import { useCallback, useEffect, useState } from "react";

import { DAY, VN, WEEKDAY, dm, hhmm, monday, vnDay } from "../calendar/week";
import { PLATFORMS, PLATFORM_NAME, api, errorText, prettyName, shortTime, type CalPost, type HistoryEntry, type HistoryPage, type Platform } from "../lib/api";
import { PostLink } from "../lib/PostLink";

type Load = { kind: "loading" } | { kind: "error"; message: string } | { kind: "ready"; page: HistoryPage };

/**
 * Lịch sử đăng bài: mọi bài đã đăng, mới nhất trước. Chỉ xem, tra cứu
 * khi nhập file Excel mới để biết video nào đã đăng, ở đâu, link nào.
 */
export function HistoryScreen() {
  const [query, setQuery] = useState("");
  const [platform, setPlatform] = useState<Platform | null>(null);
  const [load, setLoad] = useState<Load>({ kind: "loading" });
  const [more, setMore] = useState(false);
  const [nonce, setNonce] = useState(0); // bấm Thử lại thì tải lại
  // 0.0.33: mặc định xem dạng lịch tuần (chủ dự án chốt), vẫn chuyển được sang danh sách.
  const [view, setView] = useState<"calendar" | "list">("calendar");

  useEffect(() => {
    let alive = true;
    const t = setTimeout(() => {
      api.history(query, platform, 0).then(
        (page) => alive && setLoad({ kind: "ready", page }),
        (e: unknown) => alive && setLoad({ kind: "error", message: errorText(e) }),
      );
    }, 250);
    return () => {
      alive = false;
      clearTimeout(t);
    };
  }, [query, platform, nonce]);

  async function loadMore() {
    if (load.kind !== "ready") return;
    setMore(true);
    try {
      const next = await api.history(query, platform, load.page.entries.length);
      setLoad({ kind: "ready", page: { ...next, entries: [...load.page.entries, ...next.entries] } });
    } catch (e) {
      setLoad({ kind: "error", message: errorText(e) });
    } finally {
      setMore(false);
    }
  }

  const counts = load.kind === "ready" ? new Map(load.page.by_platform) : new Map<Platform, number>();
  const totalPublished = [...counts.values()].reduce((a, b) => a + b, 0);

  return (
    <section>
      <div className="flex flex-wrap items-center gap-2">
        <input
          type="search"
          className="min-h-11 min-w-64 flex-1 rounded-lg border border-line px-3"
          placeholder="Tìm theo tên video, caption, tiêu đề hoặc link"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          aria-label="Tìm trong lịch sử"
        />
        <span className="flex flex-wrap gap-1" role="group" aria-label="Lọc theo nền tảng">
          <button
            className={`min-h-11 rounded-lg px-3 text-sm font-semibold ${platform === null ? "bg-brand-soft text-brand" : "border border-line"}`}
            onClick={() => setPlatform(null)}
          >
            Tất cả{totalPublished > 0 ? ` · ${totalPublished}` : ""}
          </button>
          {PLATFORMS.map((p) => (
            <button
              key={p}
              className={`min-h-11 rounded-lg px-3 text-sm font-semibold ${platform === p ? "bg-brand-soft text-brand" : "border border-line"}`}
              onClick={() => setPlatform(p)}
            >
              {PLATFORM_NAME[p]}
              {counts.get(p) ? ` · ${counts.get(p)}` : ""}
            </button>
          ))}
        </span>
        <span className="flex gap-1" role="group" aria-label="Cách xem">
          {(
            [
              ["calendar", "Lịch"],
              ["list", "Danh sách"],
            ] as const
          ).map(([v, label]) => (
            <button
              key={v}
              className={`min-h-11 rounded-lg px-3 text-sm font-semibold ${view === v ? "bg-brand-soft text-brand" : "border border-line"}`}
              aria-pressed={view === v}
              onClick={() => setView(v)}
            >
              {label}
            </button>
          ))}
        </span>
      </div>

      {view === "calendar" && <HistoryWeek query={query} platform={platform} />}

      {view === "list" && load.kind === "loading" && <p className="mt-4 text-mute">Đang tải lịch sử…</p>}
      {view === "list" && load.kind === "error" && (
        <div role="alert" className="mt-4 rounded-card bg-bad-soft p-4 text-bad">
          <p className="font-semibold">Không tải được lịch sử.</p>
          <p className="mt-1 text-sm">{load.message}</p>
          <button className="mt-3 min-h-11 rounded-lg border border-bad px-4 font-semibold" onClick={() => setNonce((n) => n + 1)}>
            Thử lại
          </button>
        </div>
      )}
      {view === "list" && load.kind === "ready" && load.page.total === 0 && (
        <p className="mt-4 rounded-lg bg-brand-soft p-3 text-sm">
          {query || platform ? "Không có bài nào khớp bộ lọc." : "Chưa có bài nào đã đăng. Bài đăng xong sẽ hiện ở đây kèm link."}
        </p>
      )}
      {view === "list" && load.kind === "ready" && load.page.total > 0 && (
        <>
          <p className="mt-3 text-sm text-mute">
            {load.page.total} bài{query || platform ? " khớp bộ lọc" : ""}, mới nhất trước. Video đã có ở đây sẽ không được đặt lịch lại trên cùng nền tảng.
          </p>
          <ul className="mt-2 flex flex-col gap-2" aria-label="Lịch sử đăng bài">
            {load.page.entries.map((e) => (
              <Row key={e.target_id} e={e} />
            ))}
          </ul>
          {load.page.entries.length < load.page.total && (
            <button className="mt-3 min-h-11 rounded-lg border border-line px-4 font-semibold disabled:opacity-50" disabled={more} onClick={() => void loadMore()}>
              {more ? "Đang tải…" : `Xem thêm (${load.page.total - load.page.entries.length} bài)`}
            </button>
          )}
        </>
      )}
    </section>
  );
}

function Row({ e }: { e: HistoryEntry }) {
  return (
    <li className="rounded-card border border-line bg-surface p-3 text-sm">
      <div className="flex flex-wrap items-center gap-2">
        <span className="font-semibold">{prettyName(e.video_file_name)}</span>
        <span className="rounded px-1.5 text-xs font-semibold bg-line text-ink">{PLATFORM_NAME[e.platform]}</span>
        <span className="ml-auto text-xs text-mute">
          {e.at ? `Đăng ${shortTime(e.at)}` : ""}
          {" · "}
          {e.account_name}
        </span>
      </div>
      {e.title && e.platform === "youtube" && <p className="mt-1 font-semibold">{e.title}</p>}
      <p className="mt-1 line-clamp-2 whitespace-pre-line text-mute">{e.caption || "(không có caption)"}</p>
      {e.external_url && (
        <PostLink className="mt-1 inline-block font-semibold text-brand underline" url={e.external_url}>
          Xem bài trên {PLATFORM_NAME[e.platform]}
        </PostLink>
      )}
    </li>
  );
}

type WeekLoad = { kind: "loading" } | { kind: "error"; message: string } | { kind: "ready"; posts: CalPost[]; now: number };

const fold = (t: string) =>
  t
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .replace(/đ/g, "d")
    .toLowerCase();

/**
 * 0.0.33 Lịch sử dạng lịch tuần: mỗi ngày một cột, mỗi bài một thẻ với các nền tảng đã đăng (bấm để mở bài).
 * Bài đã đăng xong mọi nền tảng không còn hiện ở Lịch đăng, xem ở đây. Chỉ xem, không sửa.
 */
function HistoryWeek({ query, platform }: { query: string; platform: Platform | null }) {
  const [start, setStart] = useState(() => monday(vnDay(Date.now())));
  const [weeks, setWeeks] = useState(1);
  const [load, setLoad] = useState<WeekLoad>({ kind: "loading" });
  const end = start + weeks * 7 * DAY;

  const reload = useCallback(
    () =>
      api.calendarRange(new Date(start - VN).toISOString(), new Date(end - VN).toISOString()).then(
        (posts) => setLoad({ kind: "ready", posts, now: Date.now() }),
        (e: unknown) => setLoad({ kind: "error", message: errorText(e) }),
      ),
    [start, end],
  );
  useEffect(() => {
    void reload();
    const t = setInterval(() => void reload(), 60_000);
    return () => clearInterval(t);
  }, [reload]);

  if (load.kind === "loading") return <p className="mt-4 text-mute">Đang tải lịch sử…</p>;
  if (load.kind === "error") {
    return (
      <div role="alert" className="mt-4 rounded-card bg-bad-soft p-4 text-bad">
        <p className="font-semibold">Không tải được lịch sử.</p>
        <p className="mt-1 text-sm">{load.message}</p>
        <button className="mt-3 min-h-11 rounded-lg border border-bad px-4 font-semibold" onClick={() => void reload()}>
          Thử lại
        </button>
      </div>
    );
  }

  const q = fold(query.trim());
  const posts = load.posts
    .map((p) => ({ ...p, targets: p.targets.filter((t) => t.status === "published" && (platform === null || t.platform === platform)) }))
    .filter((p) => p.targets.length > 0)
    .filter((p) => !q || fold(`${p.video_file_name} ${p.caption} ${p.targets.map((t) => t.external_url ?? "").join(" ")}`).includes(q));
  const thisWeek = monday(vnDay(load.now));

  return (
    <div className="mt-3">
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
        <span className="ml-auto text-sm text-mute">
          {posts.length} bài đã đăng{query || platform ? " khớp bộ lọc" : ""}
        </span>
      </div>
      {posts.length === 0 && (
        <p className="mt-3 rounded-lg bg-brand-soft p-3 text-sm">
          {query || platform ? "Không có bài nào khớp bộ lọc trong khoảng này." : `Chưa có bài nào đã đăng từ ${dm(start)} tới ${dm(end - DAY)}. Bấm ‹ để xem tuần trước.`}
        </p>
      )}
      {Array.from({ length: weeks }, (_, w) => start + w * 7 * DAY).map((ws) => (
        <div key={ws} className="mt-3 overflow-x-auto rounded-card border border-line bg-surface">
          <div className="grid min-w-[840px] grid-cols-7 text-sm">
            {Array.from({ length: 7 }, (_, i) => ws + i * DAY).map((d) => {
              const today = d === vnDay(load.now);
              const here = posts.filter((p) => vnDay(Date.parse(p.at)) === d).sort((x, y) => Date.parse(x.at) - Date.parse(y.at));
              return (
                <div key={d} className={`flex min-h-40 flex-col border-l border-line p-1 first:border-l-0 ${today ? "bg-brand-soft/40" : ""}`}>
                  <div className="mb-1 px-1 py-1">
                    <p className={`font-semibold ${today ? "text-brand" : ""}`}>
                      {WEEKDAY[new Date(d).getUTCDay()]} {dm(d)}
                      {today && " · Hôm nay"}
                    </p>
                    <p className="text-xs text-mute">{here.length} bài</p>
                  </div>
                  {here.map((p) => (
                    <div key={p.post_id} className="mb-1 rounded-lg border border-line bg-ok-soft/40 p-2">
                      <p className="text-xs font-semibold text-ok">{hhmm(p.at)}</p>
                      <p className="line-clamp-2 font-semibold" title={p.video_file_name}>
                        {prettyName(p.video_file_name)}
                      </p>
                      <p className="mt-1 flex flex-wrap gap-1">
                        {p.targets.map((t) =>
                          t.external_url ? (
                            <PostLink key={t.target_id} className="rounded-full border border-line bg-surface px-2 py-0.5 text-xs font-semibold text-brand underline" url={t.external_url}>
                              {PLATFORM_NAME[t.platform]}
                            </PostLink>
                          ) : (
                            <span key={t.target_id} className="rounded-full border border-line bg-surface px-2 py-0.5 text-xs font-semibold">
                              {PLATFORM_NAME[t.platform]}
                            </span>
                          ),
                        )}
                      </p>
                    </div>
                  ))}
                </div>
              );
            })}
          </div>
        </div>
      ))}
      <p className="mt-2 text-xs text-mute">Bấm tên nền tảng để mở bài. Giờ là giờ hẹn đăng (giờ Việt Nam). Video đã có ở đây sẽ không được đặt lịch lại trên cùng nền tảng.</p>
    </div>
  );
}
