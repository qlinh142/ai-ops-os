"use client";

import { useRouter } from "next/navigation";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import { compatAll } from "@/shared/platforms/compat";

import { CompatBadges } from "./compat-badges";
import {
  type DirHandle,
  folderAccessSupported,
  forgetFolder,
  loadFolder,
  type LocalVideo,
  MAX_FILES,
  saveFolder,
  scanFolder,
  sourceKey,
} from "./folder";
import { type LocalMeta, readVideoMeta, uploadLocalFile } from "./upload";

export type CloudCopy = { sourcePath: string | null; sizeBytes: number; sourceModifiedAt: string | null };

type View =
  | { kind: "checking" }
  | { kind: "unsupported" }
  | { kind: "no-folder" }
  | { kind: "needs-permission"; handle: DirHandle }
  | { kind: "scanning"; folderName: string }
  | { kind: "ready"; folderName: string; videos: LocalVideo[]; truncated: boolean }
  | { kind: "error"; message: string };

type Progress = { label: string; percent: number | null } | { error: string } | "done";

function fmtDuration(ms: number | null | undefined): string {
  if (!ms) return "—";
  const s = Math.round(ms / 1000);
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}

function fmtSize(bytes: number): string {
  return bytes >= 1024 ** 3 ? `${(bytes / 1024 ** 3).toFixed(2)} GB` : `${(bytes / 1024 ** 2).toFixed(1)} MB`;
}

const metaKey = (v: LocalVideo) => `${v.path}|${v.size}|${v.lastModified}`;

export function LocalLibrary({ cloudCopies }: { cloudCopies: CloudCopy[] }) {
  const router = useRouter();
  const [view, setView] = useState<View>({ kind: "checking" });
  const [query, setQuery] = useState("");
  const [meta, setMeta] = useState<Record<string, LocalMeta>>({});
  const [progress, setProgress] = useState<Record<string, Progress>>({});
  const reading = useRef(new Set<string>());

  const onCloud = useMemo(() => {
    const set = new Set<string>();
    for (const c of cloudCopies) if (c.sourcePath && c.sourceModifiedAt) set.add(sourceKey(c.sourcePath, c.sizeBytes, c.sourceModifiedAt));
    return set;
  }, [cloudCopies]);

  const scan = useCallback(async (handle: DirHandle) => {
    setView({ kind: "scanning", folderName: handle.name });
    try {
      const { videos, truncated } = await scanFolder(handle);
      setView({ kind: "ready", folderName: handle.name, videos, truncated });
    } catch {
      setView({ kind: "error", message: "Không đọc được thư mục. Thư mục có thể đã bị đổi tên hoặc xóa: chọn lại thư mục kho." });
    }
  }, []);

  // Lần đầu mở trang: tìm thư mục đã chọn trước đó và kiểm quyền đọc.
  useEffect(() => {
    let cancelled = false;
    (async () => {
      if (!folderAccessSupported()) return setView({ kind: "unsupported" });
      const handle = await loadFolder().catch(() => null);
      if (cancelled) return;
      if (!handle) return setView({ kind: "no-folder" });
      const state = await handle.queryPermission({ mode: "read" });
      if (cancelled) return;
      if (state === "granted") await scan(handle);
      else setView({ kind: "needs-permission", handle });
    })();
    return () => {
      cancelled = true;
    };
  }, [scan]);

  // Đọc thời lượng, khung hình dần dần, 3 file một lúc.
  useEffect(() => {
    if (view.kind !== "ready") return;
    let cancelled = false;
    const queue = view.videos.filter((v) => !meta[metaKey(v)] && !reading.current.has(metaKey(v)));
    const worker = async () => {
      for (;;) {
        const next = queue.shift();
        if (!next || cancelled) return;
        reading.current.add(metaKey(next));
        const m = await readVideoMeta(await next.handle.getFile()).catch(() => ({ durationMs: null, width: null, height: null }));
        if (!cancelled) setMeta((prev) => ({ ...prev, [metaKey(next)]: m }));
      }
    };
    void Promise.all([worker(), worker(), worker()]);
    return () => {
      cancelled = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps -- chỉ chạy lại khi danh sách đổi
  }, [view]);

  async function pickFolder() {
    try {
      const handle = await window.showDirectoryPicker!({ id: "video-library", mode: "read" });
      await saveFolder(handle);
      await scan(handle);
    } catch (error) {
      if (error instanceof DOMException && error.name === "AbortError") return; // người dùng bấm Hủy
      setView({ kind: "error", message: "Không mở được thư mục. Thử lại hoặc chọn thư mục khác." });
    }
  }

  async function grant(handle: DirHandle) {
    const state = await handle.requestPermission({ mode: "read" });
    if (state === "granted") await scan(handle);
  }

  async function stage(v: LocalVideo) {
    const key = metaKey(v);
    try {
      const file = await v.handle.getFile();
      const m = meta[key] ?? (await readVideoMeta(file));
      await uploadLocalFile(file, v.path, m, (label, percent) => setProgress((p) => ({ ...p, [key]: { label, percent } })));
      setProgress((p) => ({ ...p, [key]: "done" }));
      router.refresh();
    } catch (error) {
      setProgress((p) => ({ ...p, [key]: { error: error instanceof Error ? error.message : "Không đưa lên được." } }));
    }
  }

  if (view.kind === "checking") return <p className="mt-8 text-sm text-mute">Đang mở kho video…</p>;
  if (view.kind === "unsupported") {
    return (
      <Notice tone="bad" title="Trình duyệt này không mở được thư mục trên máy">
        Mở app bằng Chrome hoặc Edge trên máy tính để dùng kho video trong thư mục.
      </Notice>
    );
  }
  if (view.kind === "no-folder") {
    return (
      <div className="mt-8 rounded-card border border-dashed border-line bg-surface p-10 text-center">
        <p className="font-semibold">Chưa chọn thư mục kho video</p>
        <p className="mt-1 text-sm text-mute">Chọn thư mục chứa video MP4 trên máy. App chỉ đọc, không sửa hay xóa file nào.</p>
        <button type="button" onClick={pickFolder} className="mt-4 h-11 rounded-lg bg-brand px-5 font-semibold text-white">
          Chọn thư mục kho
        </button>
      </div>
    );
  }
  if (view.kind === "needs-permission") {
    return (
      <div className="mt-8 rounded-card border border-line bg-surface p-8 text-center">
        <p className="font-semibold">Cho phép đọc thư mục “{view.handle.name}”</p>
        <p className="mt-1 text-sm text-mute">Trình duyệt cần anh xác nhận lại quyền đọc thư mục kho cho phiên này.</p>
        <button type="button" onClick={() => grant(view.handle)} className="mt-4 h-11 rounded-lg bg-brand px-5 font-semibold text-white">
          Cho phép
        </button>
        <button type="button" onClick={pickFolder} className="ml-2 mt-4 h-11 rounded-lg px-4 text-sm font-medium text-brand">
          Chọn thư mục khác
        </button>
      </div>
    );
  }
  if (view.kind === "scanning") return <p className="mt-8 text-sm text-mute">Đang liệt kê video trong “{view.folderName}”…</p>;
  if (view.kind === "error") {
    return (
      <Notice tone="bad" title="Có lỗi với thư mục kho">
        {view.message}{" "}
        <button type="button" onClick={pickFolder} className="font-semibold underline">
          Chọn thư mục
        </button>
      </Notice>
    );
  }

  const q = query.trim().toLowerCase();
  const shown = q ? view.videos.filter((v) => v.path.toLowerCase().includes(q)) : view.videos;

  return (
    <div className="mt-6">
      <div className="flex flex-wrap items-center gap-3">
        <input
          type="search"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          placeholder="Tìm theo tên video hoặc thư mục con"
          aria-label="Tìm video"
          className="h-11 min-w-64 flex-1 rounded-lg border border-line bg-surface px-3"
        />
        <span className="text-sm text-mute">
          {view.folderName} · {view.videos.length} video
        </span>
        <button type="button" onClick={() => loadFolder().then((h) => h && scan(h))} className="h-11 rounded-lg border border-line px-4 text-sm font-medium">
          Làm mới
        </button>
        <button
          type="button"
          onClick={async () => {
            await forgetFolder();
            await pickFolder();
          }}
          className="h-11 rounded-lg px-3 text-sm font-medium text-brand"
        >
          Đổi thư mục
        </button>
      </div>
      {view.truncated && (
        <p className="mt-3 text-sm text-warn">Thư mục có hơn {MAX_FILES} video; chỉ hiện {MAX_FILES} video mới nhất.</p>
      )}

      {view.videos.length === 0 ? (
        <Notice tone="mute" title="Thư mục này chưa có video MP4">
          Bỏ video .mp4 vào thư mục (hoặc thư mục con) rồi bấm Làm mới.
        </Notice>
      ) : shown.length === 0 ? (
        <p className="mt-6 text-sm text-mute">Không có video nào khớp “{query}”.</p>
      ) : (
        <ul className="mt-4 divide-y divide-line overflow-hidden rounded-card border border-line bg-surface">
          {shown.map((v) => {
            const key = metaKey(v);
            const m = meta[key];
            const p = progress[key];
            const staged = p === "done" || onCloud.has(sourceKey(v.path, v.size, new Date(v.lastModified).toISOString()));
            const busy = typeof p === "object" && "label" in p;
            return (
              <li key={key} className="flex flex-wrap items-center gap-4 p-4">
                <div className="min-w-0 flex-1">
                  <p className="truncate font-semibold" title={v.path}>
                    {v.name}
                  </p>
                  <p className="mt-0.5 truncate text-sm text-mute" title={v.path}>
                    {v.path.includes("/") ? `${v.path.slice(0, v.path.lastIndexOf("/"))} · ` : ""}
                    {fmtDuration(m?.durationMs)} · {m?.width && m.height ? `${m.width}×${m.height}` : "—"} · {fmtSize(v.size)}
                  </p>
                  {m && <CompatBadges compat={compatAll({ ...m, sizeBytes: v.size })} />}
                </div>
                <div className="flex min-w-44 flex-col items-end gap-1 text-right">
                  {staged ? (
                    <span className="rounded-full bg-ok-soft px-3 py-1 text-xs font-semibold text-ok">Đã lên cloud, sẵn sàng đăng</span>
                  ) : (
                    <button
                      type="button"
                      disabled={busy}
                      onClick={() => stage(v)}
                      className="h-10 rounded-lg bg-brand px-4 text-sm font-semibold text-white disabled:opacity-60"
                    >
                      {busy ? "Đang đưa lên…" : "Chọn để đăng"}
                    </button>
                  )}
                  {busy && (
                    <span className="text-xs text-mute" role="status" aria-live="polite">
                      {p.label}
                      {p.percent !== null && ` ${p.percent}%`}
                    </span>
                  )}
                  {typeof p === "object" && "error" in p && (
                    <span className="max-w-56 text-xs text-bad" role="alert">
                      {p.error}
                    </span>
                  )}
                </div>
              </li>
            );
          })}
        </ul>
      )}
    </div>
  );
}

function Notice({ tone, title, children }: { tone: "bad" | "mute"; title: string; children: React.ReactNode }) {
  const style = tone === "bad" ? "bg-bad-soft text-bad" : "border border-dashed border-line bg-surface text-mute";
  return (
    <div className={`mt-8 rounded-card p-6 ${style}`} role={tone === "bad" ? "alert" : undefined}>
      <p className="font-semibold text-ink">{title}</p>
      <p className="mt-1 text-sm">{children}</p>
    </div>
  );
}
