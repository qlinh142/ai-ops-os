import { useCallback, useEffect, useState } from "react";

import { PLATFORMS, PLATFORM_NAME, api, errorText, prettyName, shortTime, type Draft, type DraftInput, type Platform, type Video } from "../lib/api";
import { DrivePanel } from "./DrivePanel";
import { Editor } from "./Editor";
import { ExcelPanel } from "./ExcelPanel";
import { RelinkButton } from "./RelinkButton";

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

  // Đồng bộ Drive cũng cập nhật báo cáo của khung Excel (cùng file): báo khung Excel đọc lại.
  const [driveRuns, setDriveRuns] = useState(0);
  const afterDrive = () => {
    setDriveRuns((n) => n + 1);
    void reload();
  };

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
        <ExcelPanel onImported={() => void reload()} refresh={driveRuns} />
        <DrivePanel onImported={afterDrive} />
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

  if (editing) {
    return (
      <section className="mx-auto max-w-3xl">
        {notice && (
          <p role="status" className="mb-3 rounded-lg bg-ok-soft p-3 text-sm text-ok">
            {notice}
          </p>
        )}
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
          onClose={() => {
            setNotice(null);
            setEditing(null);
          }}
        />
      </section>
    );
  }

  return (
    <section>
      <ExcelPanel onImported={() => void reload()} refresh={driveRuns} />
      <DrivePanel onImported={afterDrive} />
      <div className="mt-6 flex flex-wrap items-center gap-3">
        <h2 className="mr-auto text-xl font-bold">Bài nháp ({load.drafts.length})</h2>
        <RelinkButton onDone={() => void reload()} />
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

      <div className="mt-4">
        <DraftList
          drafts={load.drafts}
          onChanged={(msg) => {
            setNotice(msg);
            void reload();
          }}
          onOpen={(d) => {
            setNotice(null);
            setEditing({ id: d.id, input: { video_id: d.video_id, caption: d.caption, youtube_title: d.youtube_title, platforms: d.platforms, planned_at: d.planned_at } });
          }}
        />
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

const SHORT: Record<Platform, string> = { facebook: "FB", instagram: "IG", threads: "Threads", youtube: "YT" };

/**
 * Danh sách bài nháp: tick chọn nhiều bài (hoặc chọn tất cả) để đổi nền tảng một lần; bấm nhãn nền tảng
 * trên từng thẻ để bật/tắt riêng bài đó. Lõi kiểm và báo bài nào không đổi được.
 */
function DraftList({ drafts, onOpen, onChanged }: { drafts: Draft[]; onOpen: (d: Draft) => void; onChanged: (msg: string) => void }) {
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [bulk, setBulk] = useState<Platform[]>([...PLATFORMS]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  if (drafts.length === 0) {
    return (
      <div className="rounded-card border border-line bg-surface p-5 text-mute">
        Chưa có bài nháp. Bấm “Bài mới” hoặc nhập caption từ file Excel.
      </div>
    );
  }

  const ids = drafts.map((d) => d.id);
  const chosen = ids.filter((id) => picked.has(id));
  const allPicked = chosen.length === drafts.length;

  async function apply(target: string[], platforms: Platform[], label: string) {
    setBusy(true);
    setError(null);
    try {
      const r = await api.composeSetPlatforms(target, platforms);
      if (r.errors.length) setError(`${r.errors.length} bài không đổi được: ${r.errors.slice(0, 3).join("; ")}`);
      onChanged(`${label}: đã đổi ${r.updated} bài.`);
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  }

  function toggleOne(d: Draft, p: Platform) {
    const next = d.platforms.includes(p) ? d.platforms.filter((x) => x !== p) : [...d.platforms, p];
    if (next.length === 0) {
      setError("Mỗi bài cần ít nhất một nền tảng.");
      return;
    }
    void apply([d.id], next, `${PLATFORM_NAME[p]} ${d.platforms.includes(p) ? "tắt" : "bật"} cho ${d.video_file_name}`);
  }

  return (
    <div>
      <div className="mb-3 flex flex-wrap items-center gap-3 rounded-card border border-line bg-surface p-3 text-sm">
        <label className="flex min-h-11 items-center gap-2 font-semibold">
          <input
            type="checkbox"
            className="h-5 w-5"
            checked={allPicked}
            onChange={() => setPicked(allPicked ? new Set() : new Set(ids))}
          />
          {chosen.length > 0 ? `Đã chọn ${chosen.length}/${drafts.length} bài` : `Chọn tất cả (${drafts.length})`}
        </label>
        {chosen.length > 0 && (
          <>
            <span className="text-mute">Đăng lên:</span>
            {PLATFORMS.map((p) => (
              <label key={p} className="flex min-h-11 items-center gap-1">
                <input
                  type="checkbox"
                  className="h-5 w-5"
                  checked={bulk.includes(p)}
                  onChange={() => setBulk(bulk.includes(p) ? bulk.filter((x) => x !== p) : [...bulk, p])}
                />
                {PLATFORM_NAME[p]}
              </label>
            ))}
            <button
              className="min-h-11 rounded-lg bg-brand px-3 font-semibold text-white disabled:opacity-50"
              disabled={busy || bulk.length === 0}
              onClick={() => void apply(chosen, bulk, `Nền tảng cho ${chosen.length} bài`).then(() => setPicked(new Set()))}
            >
              Áp dụng cho {chosen.length} bài
            </button>
            <button className="min-h-11 px-2 underline" onClick={() => setPicked(new Set())}>
              Bỏ chọn
            </button>
          </>
        )}
        <span className="basis-full text-mute">
          Bấm nhãn nền tảng trên từng bài để bật/tắt riêng. Lên lịch hàng loạt ở Lịch đăng bài → Tự xếp lịch.
        </span>
      </div>
      {error && (
        <p role="alert" className="mb-3 rounded-lg bg-bad-soft p-3 text-sm text-bad">
          {error}
        </p>
      )}
      <ul className="grid gap-2 md:grid-cols-2" aria-label="Bài nháp">
        {drafts.map((d) => (
          <li key={d.id} className={`flex gap-2 rounded-card border p-3 ${picked.has(d.id) ? "border-brand bg-brand-soft" : "border-line bg-surface"}`}>
            <input
              type="checkbox"
              className="mt-1 h-5 w-5 flex-none"
              aria-label={`Chọn ${d.video_file_name}`}
              checked={picked.has(d.id)}
              onChange={() => {
                const next = new Set(picked);
                if (next.has(d.id)) next.delete(d.id);
                else next.add(d.id);
                setPicked(next);
              }}
            />
            <div className="min-w-0 flex-1">
              <button className="w-full text-left hover:underline" onClick={() => onOpen(d)}>
                <div className="flex items-center gap-2">
                  <span className="mr-auto truncate font-semibold" title={d.video_file_name}>{d.video_file_name ? prettyName(d.video_file_name) : "(không thấy video)"}</span>
                  {issueSummary(d)}
                </div>
                <p className="mt-1 line-clamp-2 text-sm text-mute">{d.caption || "(chưa có caption)"}</p>
              </button>
              <div className="mt-2 flex flex-wrap items-center gap-1 text-xs">
                {PLATFORMS.map((p) => {
                  const on = d.platforms.includes(p);
                  return (
                    <button
                      key={p}
                      aria-pressed={on}
                      title={`${on ? "Tắt" : "Bật"} ${PLATFORM_NAME[p]} cho bài này`}
                      disabled={busy}
                      className={`min-h-8 rounded-full border px-2 font-semibold ${on ? "border-brand bg-brand text-white" : "border-line text-mute line-through"}`}
                      onClick={() => toggleOne(d, p)}
                    >
                      {SHORT[p]}
                    </button>
                  );
                })}
                <span className="ml-1 text-mute">
                  {d.source === "excel" && "từ Excel"}
                  {d.planned_at && ` · dự kiến ${shortTime(d.planned_at)}`}
                </span>
              </div>
            </div>
          </li>
        ))}
      </ul>
    </div>
  );
}
