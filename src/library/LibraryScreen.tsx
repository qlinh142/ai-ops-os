import { open } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useState } from "react";

import { api, displayPath, errorText, videoCode, type Folder, type ScanReport, type Video } from "../lib/api";
import { formatBytes, formatDuration, formatShape } from "../lib/format";
import { CompatBadges } from "./CompatBadges";

type Load = { kind: "loading" } | { kind: "error"; message: string } | { kind: "ready"; folders: Folder[]; videos: Video[] };

/** P-010: kho video trong thư mục trên máy. Đủ 4 trạng thái: đang tải, trống, lỗi, có dữ liệu (style.md). */
export function LibraryScreen({ onOpenVideo }: { onOpenVideo?: (v: Video) => void }) {
  const [state, setState] = useState<Load>({ kind: "loading" });
  const [query, setQuery] = useState("");
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [confirmRemove, setConfirmRemove] = useState<string | null>(null);

  async function removeFolder(id: string) {
    setBusy(true);
    try {
      const n = await api.removeFolder(id);
      setNotice(`Đã bỏ thư mục khỏi danh sách (${n} video). File trên máy vẫn còn nguyên.`);
      await reload(query);
    } catch (e) {
      setNotice(errorText(e));
    } finally {
      setConfirmRemove(null);
      setBusy(false);
    }
  }

  const reload = useCallback(async (q: string) => {
    try {
      const [folders, videos] = await Promise.all([api.folders(), api.videos(q)]);
      setState({ kind: "ready", folders, videos });
    } catch (e) {
      setState({ kind: "error", message: errorText(e) });
    }
  }, []);

  useEffect(() => {
    const t = setTimeout(() => void reload(query), 200);
    return () => clearTimeout(t);
  }, [query, reload]);

  async function chooseFolder() {
    const picked = await open({ directory: true, multiple: false, title: "Chọn thư mục chứa video" });
    if (typeof picked !== "string") return;
    setBusy(true);
    setNotice(null);
    try {
      const folder = await api.addFolder(picked);
      setNotice(describeScan(await api.scan(folder.id)));
      await reload(query);
    } catch (e) {
      setNotice(errorText(e));
    } finally {
      setBusy(false);
    }
  }

  async function rescanAll(folders: Folder[]) {
    setBusy(true);
    setNotice(null);
    try {
      const reports = await Promise.all(folders.map((f) => api.scan(f.id)));
      setNotice(describeScan(sumReports(reports)));
      await reload(query);
    } catch (e) {
      setNotice(errorText(e));
    } finally {
      setBusy(false);
    }
  }

  if (state.kind === "loading") return <p className="text-mute">Đang mở kho video…</p>;
  if (state.kind === "error") {
    return (
      <div role="alert" className="rounded-card bg-bad-soft p-4 text-bad">
        <p className="font-semibold">Không mở được kho video.</p>
        <p className="mt-1 text-sm">{state.message}</p>
        <button className="mt-3 min-h-11 rounded-lg border border-bad px-4 font-semibold" onClick={() => void reload(query)}>
          Thử lại
        </button>
      </div>
    );
  }

  const { folders, videos } = state;
  if (folders.length === 0) {
    return (
      <section className="mx-auto max-w-xl rounded-card border border-line bg-surface p-6 text-center">
        <h2 className="text-xl font-bold">Chọn thư mục video</h2>
        <p className="mt-2 text-mute">
          Phần mềm chỉ đọc video MP4 trong thư mục bạn chọn (kể cả thư mục con), không sửa hay di chuyển file.
        </p>
        <button
          className="mt-5 min-h-11 rounded-lg bg-brand px-5 font-semibold text-white disabled:opacity-60"
          onClick={() => void chooseFolder()}
          disabled={busy}
        >
          {busy ? "Đang quét…" : "Chọn thư mục"}
        </button>
        {notice && <p className="mt-3 text-sm text-mute">{notice}</p>}
      </section>
    );
  }

  return (
    <section>
      <div className="flex flex-wrap items-center gap-3">
        <h2 className="mr-auto text-xl font-bold">Thư mục video</h2>
        <input
          type="search"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          placeholder="Tìm theo tên file hoặc mã V-0012"
          aria-label="Tìm video theo tên hoặc mã"
          className="min-h-11 w-64 rounded-lg border border-line bg-surface px-3"
        />
        <button
          className="min-h-11 rounded-lg border border-line bg-surface px-4 font-semibold disabled:opacity-60"
          onClick={() => void rescanAll(folders)}
          disabled={busy}
        >
          {busy ? "Đang quét…" : "Quét lại"}
        </button>
        <button className="min-h-11 rounded-lg px-4 font-semibold text-brand" onClick={() => void chooseFolder()} disabled={busy}>
          Thêm thư mục
        </button>
      </div>
      <ul className="mt-2 flex flex-wrap gap-2 text-sm" aria-label="Thư mục đang theo dõi">
        {folders.map((f) => (
          <li key={f.id} className="flex items-center gap-1 rounded-full border border-line bg-surface py-0.5 pl-3 pr-1 text-mute">
            <span>{displayPath(f.path)}</span>
            {confirmRemove === f.id ? (
              <>
                <button className="min-h-8 rounded-full px-2 font-semibold text-bad" disabled={busy} onClick={() => void removeFolder(f.id)}>
                  Bỏ khỏi danh sách
                </button>
                <button className="min-h-8 rounded-full px-2" onClick={() => setConfirmRemove(null)}>
                  Thôi
                </button>
              </>
            ) : (
              <button
                className="min-h-8 min-w-8 rounded-full px-2 hover:bg-bad-soft hover:text-bad"
                aria-label={`Bỏ thư mục ${displayPath(f.path)}`}
                title="Bỏ thư mục khỏi danh sách (không xóa file trên máy)"
                onClick={() => setConfirmRemove(f.id)}
              >
                ✕
              </button>
            )}
          </li>
        ))}
      </ul>
      {notice && <p className="mt-2 text-sm">{notice}</p>}

      {videos.length === 0 ? (
        <p className="mt-8 text-center text-mute">
          {query ? `Không có video nào tên chứa “${query}”.` : "Chưa thấy video MP4 nào trong thư mục. Thêm video vào thư mục rồi bấm Quét lại."}
        </p>
      ) : (
        <ul className="mt-5 grid gap-4 md:grid-cols-2 xl:grid-cols-3">
          {videos.map((v) => (
            <li key={v.id}>
              <button
                type="button"
                className="block h-full w-full rounded-card border border-line bg-surface p-4 text-left hover:border-brand focus-visible:border-brand"
                onClick={() => onOpenVideo?.(v)}
                title={`${displayPath(v.source_path)}\nBấm để ${v.post ? "mở bài của video này" : "tạo bài mới từ video này"}`}
              >
                <div className="flex items-center gap-2">
                  <span className="flex-none rounded bg-line px-1.5 py-0.5 font-mono text-xs font-semibold text-ink">{videoCode(v.code)}</span>
                  <span className="mr-auto" />
                  <PostChip post={v.post} />
                </div>
                <p className="mt-2 truncate font-semibold">{v.file_name}</p>
                {v.copies > 1 && <p className="text-xs text-warn">Có {v.copies} bản ở các thư mục, chỉ hiện một.</p>}
                <p className="mt-1 text-sm text-mute">
                  {formatDuration(v.duration_ms)} · {formatShape(v.width, v.height)} · {formatBytes(v.size_bytes)}
                </p>
                <CompatBadges compat={v.compat} />
              </button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

/** Trạng thái bài của video, màu theo style.md (xám nháp, info chờ, xanh đã đăng, vàng cần xử lý). */
function PostChip({ post }: { post: Video["post"] }) {
  const [cls, text] = !post
    ? ["border border-dashed border-line text-mute", "Chưa có bài · Tạo bài"]
    : post.state === "draft"
      ? ["bg-line text-mute", "Bài nháp"]
      : post.state === "scheduled"
        ? ["bg-info-soft text-info", `Đã lên lịch · ${post.published}/${post.total} đã đăng`]
        : post.state === "published"
          ? ["bg-ok-soft text-ok", `Đã đăng ${post.published}/${post.total}`]
          : ["bg-warn-soft text-warn", "Cần xử lý"];
  return <span className={`flex-none rounded-full px-2 py-0.5 text-xs font-semibold ${cls}`}>{text}</span>;
}

function sumReports(rs: ScanReport[]): ScanReport {
  return rs.reduce(
    (a, r) => ({
      found: a.found + r.found,
      added: a.added + r.added,
      missing: a.missing + r.missing,
      unreadable: a.unreadable + r.unreadable,
      truncated: a.truncated || r.truncated,
    }),
    { found: 0, added: 0, missing: 0, unreadable: 0, truncated: false },
  );
}

export function describeScan(r: ScanReport): string {
  const parts = [`Thấy ${r.found} video, ${r.added} video mới`];
  if (r.missing) parts.push(`${r.missing} video không còn trong thư mục`);
  if (r.unreadable) parts.push(`${r.unreadable} mục không đọc được`);
  let s = parts.join(", ") + ".";
  if (r.truncated) s += " Thư mục có hơn 3.000 video, chỉ hiện 3.000 video đầu: nên chia nhỏ thư mục.";
  return s;
}
