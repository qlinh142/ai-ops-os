import { useCallback, useEffect, useMemo, useState } from "react";

import { CompatBadges } from "../library/CompatBadges";
import {
  PLATFORMS,
  PLATFORM_NAME,
  api,
  errorText,
  isoToLocalInput,
  localInputToIso,
  shortTime,
  type Draft,
  type DraftCheck,
  type DraftInput,
  type Platform,
  type Privacy,
  type Video,
  PRIVACY_NAME,
} from "../lib/api";
import { DrivePanel } from "./DrivePanel";
import { ExcelPanel } from "./ExcelPanel";

type Load = { kind: "loading" } | { kind: "error"; message: string } | { kind: "ready"; drafts: Draft[]; videos: Video[] };

const EMPTY: DraftInput = { video_id: "", caption: "", youtube_title: null, platforms: [], planned_at: null };

/**
 * P-020 Soạn bài: chọn video, viết caption chung, chọn nền tảng, lưu nháp. Mọi luật nền tảng kiểm ở lõi
 * (lệnh compose_check); giao diện chỉ hiển thị bộ đếm và lỗi lõi trả về.
 */
export function ComposeScreen({ onOpenLibrary }: { onOpenLibrary: () => void }) {
  const [load, setLoad] = useState<Load>({ kind: "loading" });
  const [editing, setEditing] = useState<{ id: string | null; input: DraftInput } | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const reload = useCallback(
    () =>
      Promise.all([api.drafts(), api.videos("")]).then(
        ([drafts, videos]) => setLoad({ kind: "ready", drafts, videos }),
        (e: unknown) => setLoad({ kind: "error", message: errorText(e) }),
      ),
    [],
  );

  useEffect(() => {
    void reload();
  }, [reload]);

  if (load.kind === "loading") return <p className="text-mute">Đang tải bài nháp…</p>;
  if (load.kind === "error") {
    return (
      <div role="alert" className="rounded-card bg-bad-soft p-4 text-bad">
        <p className="font-semibold">Không tải được bài nháp.</p>
        <p className="mt-1 text-sm">{load.message}</p>
        <button className="mt-3 min-h-11 rounded-lg border border-bad px-4 font-semibold" onClick={() => void reload()}>
          Thử lại
        </button>
      </div>
    );
  }

  if (load.videos.length === 0) {
    return (
      <section>
        <ExcelPanel onImported={() => void reload()} />
        <DrivePanel onImported={() => void reload()} />
        <div className="mx-auto mt-6 max-w-xl rounded-card border border-line bg-surface p-6 text-center">
          <h2 className="text-xl font-bold">Chưa có bài nháp</h2>
          <p className="mt-2 text-mute">
            Lấy video và caption từ file Excel hoặc Google Drive ở hai khung bên trên. Video đã có sẵn trên máy thì thêm thư mục ở tab Thư mục video.
          </p>
          <button className="mt-5 min-h-11 rounded-lg border border-line px-5 font-semibold" onClick={onOpenLibrary}>
            Mở Thư mục video
          </button>
        </div>
      </section>
    );
  }

  return (
    <section>
      <ExcelPanel onImported={() => void reload()} />
      <DrivePanel onImported={() => void reload()} />
      <div className="mt-6 flex flex-wrap items-center gap-3">
        <h2 className="mr-auto text-xl font-bold">Bài nháp ({load.drafts.length})</h2>
        <button
          className="min-h-11 rounded-lg bg-brand px-4 font-semibold text-white"
          onClick={() => {
            setNotice(null);
            setEditing({ id: null, input: { ...EMPTY, video_id: load.videos[0]?.id ?? "" } });
          }}
        >
          Bài mới
        </button>
      </div>
      {notice && (
        <p role="status" className="mt-3 rounded-lg bg-ok-soft p-3 text-sm text-ok">
          {notice}
        </p>
      )}

      <div className="mt-4 grid gap-4 lg:grid-cols-[minmax(0,2fr)_minmax(0,3fr)]">
        <DraftList
          drafts={load.drafts}
          activeId={editing?.id ?? null}
          onOpen={(d) => {
            setNotice(null);
            setEditing({ id: d.id, input: { video_id: d.video_id, caption: d.caption, youtube_title: d.youtube_title, platforms: d.platforms, planned_at: d.planned_at } });
          }}
        />
        {editing ? (
          <Editor
            key={editing.id ?? "new"}
            id={editing.id}
            initial={editing.input}
            videos={load.videos}
            onSaved={(d, msg) => {
              setNotice(msg);
              setEditing({ id: d.id, input: { video_id: d.video_id, caption: d.caption, youtube_title: d.youtube_title, platforms: d.platforms, planned_at: d.planned_at } });
              void reload();
            }}
            onScheduled={(count) => {
              setNotice(`Đã lên lịch ${count} bài. Xem và theo dõi ở mục Lịch đăng bài.`);
              setEditing(null);
              void reload();
            }}
            onDeleted={() => {
              setNotice("Đã xóa bài nháp.");
              setEditing(null);
              void reload();
            }}
            onClose={() => setEditing(null)}
          />
        ) : (
          <div className="flex min-h-48 items-center justify-center rounded-card border border-dashed border-line p-6 text-center text-mute">
            Chọn một bài nháp bên trái để sửa, hoặc bấm “Bài mới”.
          </div>
        )}
      </div>
    </section>
  );
}

function issueSummary(d: Draft) {
  const errors = d.issues.filter((i) => i.level === "error").length;
  const warnings = d.issues.length - errors;
  if (errors) return <span className="rounded-full bg-bad-soft px-2 py-0.5 text-xs font-semibold text-bad">{errors} lỗi</span>;
  if (warnings) return <span className="rounded-full bg-warn-soft px-2 py-0.5 text-xs font-semibold text-warn">{warnings} lưu ý</span>;
  return <span className="rounded-full bg-ok-soft px-2 py-0.5 text-xs font-semibold text-ok">Sẵn sàng</span>;
}

function DraftList({ drafts, activeId, onOpen }: { drafts: Draft[]; activeId: string | null; onOpen: (d: Draft) => void }) {
  if (drafts.length === 0) {
    return (
      <div className="rounded-card border border-line bg-surface p-5 text-mute">
        Chưa có bài nháp. Bấm “Bài mới” hoặc nhập caption từ file Excel.
      </div>
    );
  }
  return (
    <ul className="flex flex-col gap-2" aria-label="Bài nháp">
      {drafts.map((d) => (
        <li key={d.id}>
          <button
            className={`w-full rounded-card border p-3 text-left ${d.id === activeId ? "border-brand bg-brand-soft" : "border-line bg-surface hover:border-brand"}`}
            onClick={() => onOpen(d)}
          >
            <div className="flex items-center gap-2">
              <span className="mr-auto truncate font-semibold">{d.video_file_name || "(không thấy video)"}</span>
              {issueSummary(d)}
            </div>
            <p className="mt-1 line-clamp-2 text-sm text-mute">{d.caption || "(chưa có caption)"}</p>
            <p className="mt-1 text-xs text-mute">
              {d.platforms.map((p) => PLATFORM_NAME[p]).join(", ") || "Chưa chọn nền tảng"}
              {d.source === "excel" && " · từ Excel"}
              {d.planned_at && ` · dự kiến ${shortTime(d.planned_at)}`}
            </p>
          </button>
        </li>
      ))}
    </ul>
  );
}

function Editor(props: {
  id: string | null;
  initial: DraftInput;
  videos: Video[];
  onSaved: (d: Draft, msg: string) => void;
  onDeleted: () => void;
  onScheduled: (count: number) => void;
  onClose: () => void;
}) {
  const [input, setInput] = useState<DraftInput>(props.initial);
  const [plannedLocal, setPlannedLocal] = useState(isoToLocalInput(props.initial.planned_at));
  const [check, setCheck] = useState<DraftCheck | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [query, setQuery] = useState("");
  const [when, setWhen] = useState<"now" | "at">(props.initial.planned_at ? "at" : "now");
  const [privacy, setPrivacy] = useState<Privacy>("public");

  const video = props.videos.find((v) => v.id === input.video_id) ?? null;
  const shown = useMemo(() => {
    const q = query.trim().toLowerCase();
    const list = q ? props.videos.filter((v) => v.file_name.toLowerCase().includes(q)) : props.videos;
    return list.slice(0, 200);
  }, [props.videos, query]);

  // Kiểm ở lõi sau mỗi lần gõ (chờ 250 ms để không gọi liên tục).
  useEffect(() => {
    let alive = true;
    const t = setTimeout(() => {
      api.composeCheck({ ...input, planned_at: null }).then(
        (c) => alive && setCheck(c),
        () => undefined,
      );
    }, 250);
    return () => {
      alive = false;
      clearTimeout(t);
    };
  }, [input]);

  function toggle(p: Platform) {
    setInput((i) => ({ ...i, platforms: i.platforms.includes(p) ? i.platforms.filter((x) => x !== p) : [...i.platforms, p] }));
  }

  async function persist(): Promise<Draft | null> {
    const planned = plannedLocal ? localInputToIso(plannedLocal) : null;
    if (plannedLocal && !planned) {
      setError("Giờ đăng chưa đúng.");
      return null;
    }
    const payload = { ...input, youtube_title: input.youtube_title?.trim() || null, planned_at: planned };
    return props.id ? api.updateDraft(props.id, payload) : api.createDraft(payload);
  }

  async function save() {
    setBusy(true);
    setError(null);
    try {
      const d = await persist();
      if (d) {
        const errors = d.issues.filter((i) => i.level === "error").length;
        props.onSaved(d, errors ? `Đã lưu nháp. Còn ${errors} lỗi cần sửa trước khi đặt lịch.` : "Đã lưu nháp, bài sẵn sàng để đặt lịch.");
      }
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  }

  /** Lưu nháp rồi đưa vào hàng đợi. Lõi kiểm lại luật, tài khoản và giờ; lỗi thì báo, không tạo gì. */
  async function enqueue() {
    setBusy(true);
    setError(null);
    try {
      const d = await persist();
      if (!d) return;
      const at = when === "at" ? d.planned_at : null;
      if (when === "at" && !at) {
        setError("Chọn giờ đăng ở ô “Giờ đăng dự kiến”, hoặc chọn Đăng ngay.");
        return;
      }
      const count = await api.schedule(d.id, at, d.platforms.includes("youtube") ? privacy : null);
      props.onScheduled(count);
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  }

  async function remove() {
    if (!props.id) return;
    setBusy(true);
    try {
      await api.deleteDraft(props.id);
      props.onDeleted();
    } catch (e) {
      setError(errorText(e));
      setBusy(false);
    }
  }

  const generalIssues = check?.issues.filter((i) => i.platform === null) ?? [];

  return (
    <div className="rounded-card border border-line bg-surface p-5">
      <div className="flex items-center gap-2">
        <h2 className="mr-auto text-lg font-semibold">{props.id ? "Sửa bài nháp" : "Bài mới"}</h2>
        <button className="min-h-11 px-3 font-semibold text-brand" onClick={props.onClose}>
          Đóng
        </button>
      </div>

      <label className="mt-3 block text-sm font-semibold" htmlFor="video-search">
        Video
      </label>
      <input
        id="video-search"
        className="mt-1 min-h-11 w-full rounded-lg border border-line px-3"
        placeholder="Tìm theo tên file"
        value={query}
        onChange={(e) => setQuery(e.target.value)}
      />
      <select
        aria-label="Chọn video"
        className="mt-2 min-h-11 w-full rounded-lg border border-line bg-surface px-3"
        value={input.video_id}
        onChange={(e) => setInput((i) => ({ ...i, video_id: e.target.value }))}
      >
        {video && !shown.includes(video) && <option value={video.id}>{video.file_name}</option>}
        {shown.map((v) => (
          <option key={v.id} value={v.id}>
            {v.file_name}
          </option>
        ))}
      </select>
      {video && <CompatBadges compat={video.compat} />}

      <label className="mt-4 block text-sm font-semibold" htmlFor="caption">
        Caption (dùng chung mọi nền tảng)
      </label>
      <textarea
        id="caption"
        rows={7}
        className="mt-1 w-full rounded-lg border border-line p-3"
        value={input.caption}
        onChange={(e) => setInput((i) => ({ ...i, caption: e.target.value }))}
      />
      {check && (
        <p className="mt-1 text-xs text-mute">
          {check.counts.chars} ký tự · {check.counts.hashtags} hashtag · {check.counts.links} link
        </p>
      )}

      <fieldset className="mt-4">
        <legend className="text-sm font-semibold">Nền tảng</legend>
        <div className="mt-2 flex flex-wrap gap-2">
          {PLATFORMS.map((p) => {
            const blocked = video?.compat.find((c) => c.platform === p)?.status === "blocked";
            return (
              <label key={p} className={`flex min-h-11 items-center gap-2 rounded-lg border px-3 ${input.platforms.includes(p) ? "border-brand bg-brand-soft" : "border-line"}`}>
                <input type="checkbox" className="size-5 accent-brand" checked={input.platforms.includes(p)} onChange={() => toggle(p)} />
                {PLATFORM_NAME[p]}
                {blocked && <span className="text-xs text-bad">(video không hợp)</span>}
              </label>
            );
          })}
        </div>
      </fieldset>

      {input.platforms.includes("youtube") && (
        <>
          <label className="mt-4 block text-sm font-semibold" htmlFor="yt-title">
            Tiêu đề YouTube
          </label>
          <input
            id="yt-title"
            className="mt-1 min-h-11 w-full rounded-lg border border-line px-3"
            placeholder={check?.suggested_title ? `Để trống sẽ dùng: ${check.suggested_title}` : "Để trống sẽ lấy dòng đầu caption"}
            value={input.youtube_title ?? ""}
            onChange={(e) => setInput((i) => ({ ...i, youtube_title: e.target.value }))}
          />
        </>
      )}

      <label className="mt-4 block text-sm font-semibold" htmlFor="planned">
        Giờ đăng dự kiến (giờ Việt Nam, tùy chọn)
      </label>
      <input id="planned" type="datetime-local" className="mt-1 min-h-11 rounded-lg border border-line px-3" value={plannedLocal} onChange={(e) => setPlannedLocal(e.target.value)} />
      <p className="mt-1 text-xs text-mute">Dùng khi chọn “Đăng theo giờ” ở dưới.</p>

      {check && check.issues.length > 0 && (
        <ul className="mt-4 flex flex-col gap-1" aria-label="Lỗi và lưu ý">
          {generalIssues.map((i, n) => (
            <li key={`g${n}`} className={`rounded-lg p-2 text-sm ${i.level === "error" ? "bg-bad-soft text-bad" : "bg-warn-soft text-warn"}`}>
              {i.message}
            </li>
          ))}
          {check.issues
            .filter((i) => i.platform !== null)
            .map((i, n) => (
              <li key={n} className={`rounded-lg p-2 text-sm ${i.level === "error" ? "bg-bad-soft text-bad" : "bg-warn-soft text-warn"}`}>
                <strong>{i.platform ? PLATFORM_NAME[i.platform] : ""}:</strong> {i.message}
              </li>
            ))}
        </ul>
      )}
      {check && check.issues.length === 0 && <p className="mt-4 rounded-lg bg-ok-soft p-2 text-sm text-ok">Hợp luật mọi nền tảng đã chọn.</p>}

      {error && (
        <p role="alert" className="mt-3 rounded-lg bg-bad-soft p-3 text-sm text-bad">
          {error}
        </p>
      )}

      <fieldset className="mt-5 rounded-lg border border-line p-3">
        <legend className="px-1 text-sm font-semibold">Lên lịch đăng</legend>
        <div className="flex flex-wrap gap-2">
          {(["now", "at"] as const).map((w) => (
            <label key={w} className={`flex min-h-11 items-center gap-2 rounded-lg border px-3 ${when === w ? "border-brand bg-brand-soft" : "border-line"}`}>
              <input type="radio" name="when" className="size-5 accent-brand" checked={when === w} onChange={() => setWhen(w)} />
              {w === "now" ? "Đăng ngay" : "Đăng theo giờ dự kiến"}
            </label>
          ))}
        </div>
        {input.platforms.includes("youtube") && (
          <label className="mt-3 block text-sm">
            <span className="font-semibold">Hiển thị trên YouTube</span>
            <select className="mt-1 min-h-11 w-full rounded-lg border border-line bg-surface px-3" value={privacy} onChange={(e) => setPrivacy(e.target.value as Privacy)}>
              {(Object.keys(PRIVACY_NAME) as Privacy[]).map((p) => (
                <option key={p} value={p}>
                  {PRIVACY_NAME[p]}
                </option>
              ))}
            </select>
          </label>
        )}
        <button
          className="mt-3 min-h-11 rounded-lg bg-brand px-5 font-semibold text-white disabled:opacity-60"
          disabled={busy || !input.video_id || (check?.issues.some((i) => i.level === "error") ?? true)}
          onClick={() => void enqueue()}
        >
          Lưu và lên lịch
        </button>
        <p className="mt-1 text-xs text-mute">Cần kết nối tài khoản các nền tảng đã chọn ở mục Tài khoản. Hết lỗi thì nút mới bấm được.</p>
      </fieldset>

      <div className="mt-5 flex flex-wrap items-center gap-2">
        <button className="min-h-11 rounded-lg border border-brand px-5 font-semibold text-brand disabled:opacity-60" disabled={busy || !input.video_id} onClick={() => void save()}>
          {busy ? "Đang lưu…" : "Lưu nháp"}
        </button>
        {props.id &&
          (confirmDelete ? (
            <>
              <span className="text-sm text-bad">Xóa bài nháp này?</span>
              <button className="min-h-11 rounded-lg bg-bad px-4 font-semibold text-white" disabled={busy} onClick={() => void remove()}>
                Xóa
              </button>
              <button className="min-h-11 px-3 font-semibold" onClick={() => setConfirmDelete(false)}>
                Hủy
              </button>
            </>
          ) : (
            <button className="min-h-11 px-3 font-semibold text-bad" onClick={() => setConfirmDelete(true)}>
              Xóa bài nháp
            </button>
          ))}
      </div>
    </div>
  );
}
