import { useEffect, useState } from "react";

import { PLATFORMS, PLATFORM_NAME, api, errorText, prettyName, shortTime, type HistoryEntry, type HistoryPage, type Platform } from "../lib/api";

type Load = { kind: "loading" } | { kind: "error"; message: string } | { kind: "ready"; page: HistoryPage };

/**
 * Lịch sử đăng bài: mọi bài đã đăng (và bài cần xem lại vì có thể đã lên mạng), mới nhất trước. Chỉ xem, tra cứu
 * khi nhập file Excel mới để biết video nào đã đăng, ở đâu, link nào.
 */
export function HistoryScreen() {
  const [query, setQuery] = useState("");
  const [platform, setPlatform] = useState<Platform | null>(null);
  const [load, setLoad] = useState<Load>({ kind: "loading" });
  const [more, setMore] = useState(false);
  const [nonce, setNonce] = useState(0); // bấm Thử lại thì tải lại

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
      </div>

      {load.kind === "loading" && <p className="mt-4 text-mute">Đang tải lịch sử…</p>}
      {load.kind === "error" && (
        <div role="alert" className="mt-4 rounded-card bg-bad-soft p-4 text-bad">
          <p className="font-semibold">Không tải được lịch sử.</p>
          <p className="mt-1 text-sm">{load.message}</p>
          <button className="mt-3 min-h-11 rounded-lg border border-bad px-4 font-semibold" onClick={() => setNonce((n) => n + 1)}>
            Thử lại
          </button>
        </div>
      )}
      {load.kind === "ready" && load.page.total === 0 && (
        <p className="mt-4 rounded-lg bg-brand-soft p-3 text-sm">
          {query || platform ? "Không có bài nào khớp bộ lọc." : "Chưa có bài nào đã đăng. Bài đăng xong sẽ hiện ở đây kèm link."}
        </p>
      )}
      {load.kind === "ready" && load.page.total > 0 && (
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
        <span className="rounded px-1.5 text-xs font-semibold bg-brand-soft text-brand">{PLATFORM_NAME[e.platform]}</span>
        {e.status === "needs_review" && <span className="rounded-full bg-warn-soft px-2 text-xs font-semibold text-warn">Cần xem lại</span>}
        <span className="ml-auto text-xs text-mute">
          {e.at ? (e.status === "published" ? `Đăng ${shortTime(e.at)}` : `Hẹn ${shortTime(e.at)}`) : ""}
          {" · "}
          {e.account_name}
        </span>
      </div>
      {e.title && e.platform === "youtube" && <p className="mt-1 font-semibold">{e.title}</p>}
      <p className="mt-1 line-clamp-2 whitespace-pre-line text-mute">{e.caption || "(không có caption)"}</p>
      {e.external_url ? (
        <a className="mt-1 inline-block font-semibold text-brand underline" href={e.external_url} target="_blank" rel="noreferrer">
          Xem bài trên {PLATFORM_NAME[e.platform]}
        </a>
      ) : (
        e.status === "needs_review" && <p className="mt-1 text-xs text-warn">Không chắc đã lên mạng chưa. Kiểm tra trên {PLATFORM_NAME[e.platform]} rồi xử lý ở tab Danh sách.</p>
      )}
    </li>
  );
}
