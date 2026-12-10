import { useCallback, useEffect, useRef, useState } from "react";

import { PLATFORMS, PLATFORM_NAME, api, errorText, prettyName, shortTime, type Draft, type DraftInput, type Platform, type Video } from "../lib/api";
import { Editor } from "./Editor";
import { RelinkButton } from "./RelinkButton";
import { SourcePanel } from "./SourcePanel";

type Load = { kind: "loading" } | { kind: "error"; message: string } | { kind: "ready"; drafts: Draft[]; videos: Video[] };

const EMPTY: DraftInput = { video_id: "", caption: "", youtube_title: null, platforms: [], planned_at: null };

/**
 * P-020 Soạn bài: chọn video, viết caption chung, chọn nền tảng, lưu nháp. Mọi luật nền tảng kiểm ở lõi
 * (lệnh compose_check); giao diện chỉ hiển thị bộ đếm và lỗi lõi trả về.
 */
/** Mở thẳng một bài khi bấm video ở Thư mục video: bài nháp có sẵn, hoặc bài mới cho video đó. */
export type ComposeStart = { draftId: string } | { videoId: string };

export function ComposeScreen({
  onOpenLibrary,
  onSchedule,
  start,
  onBackToVideos,
}: {
  onOpenLibrary: () => void;
  onSchedule: (postIds: string[]) => void;
  start?: ComposeStart | null;
  onBackToVideos?: () => void;
}) {
  const [load, setLoad] = useState<Load>({ kind: "loading" });
  const [editing, setEditing] = useState<{ id: string | null; input: DraftInput } | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  // Bài cần mở ngay khi tải xong (bấm video ở Thư mục video); dùng một lần.
  const startRef = useRef(start ?? null);

  const reload = useCallback(
    () =>
      Promise.all([api.drafts(), api.videos("")]).then(
        ([drafts, videos]) => {
          setLoad({ kind: "ready", drafts, videos });
          const st = startRef.current;
          if (!st) return;
          startRef.current = null;
          if ("draftId" in st) {
            const d = drafts.find((x) => x.id === st.draftId);
            if (d) setEditing({ id: d.id, input: { video_id: d.video_id, caption: d.caption, youtube_title: d.youtube_title, platforms: d.platforms, planned_at: d.planned_at } });
            else setNotice("Không thấy bài nháp của video này, có thể đã được lên lịch.");
          } else {
            setEditing({ id: null, input: { ...EMPTY, video_id: st.videoId } });
          }
        },
        (e: unknown) => setLoad({ kind: "error", message: errorText(e) }),
      ),
    [],
  );

  useEffect(() => {
    void reload();
  }, [reload]);

  const onSourceImported = useCallback(() => void reload(), [reload]);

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
        <SourcePanel onImported={onSourceImported} />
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
          onSaved={(_d, msg) => {
            // Lưu xong về danh sách (yêu cầu 10/12); mở từ Thư mục video thì về Thư mục video.
            setNotice(msg);
            setEditing(null);
            void reload();
            if (start && onBackToVideos) onBackToVideos();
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
            // Mở từ Thư mục video thì quay lại đúng chỗ đó.
            if (start && onBackToVideos) onBackToVideos();
          }}
        />
      </section>
    );
  }

  return (
    <section>
      <SourcePanel onImported={onSourceImported} />
      <div className="mt-6 flex flex-wrap items-center gap-3">
        <h2 className="mr-auto text-xl font-bold">Bài nháp ({load.drafts.length})</h2>
        <RelinkButton onDone={() => void reload()} />
        <button
          className="min-h-11 rounded-lg border border-line px-4 font-semibold"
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
          onSchedule={onSchedule}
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

const SHORT: Record<Platform, string> = { facebook: "FB", instagram: "IG", threads: "Threads", youtube: "YT" };

/** Bài đưa lên lịch được ngay: có nền tảng và không có lỗi (cảnh báo vẫn được). Cùng luật với ô "Sẵn sàng" ở Lịch đăng. */
export const isReady = (d: Draft) => d.platforms.length > 0 && !d.issues.some((i) => i.level === "error");

/** Lỗi chính hiện ngay trên hàng (UX_GUIDE mục 5): "Threads: …", kèm "+N lỗi khác". */
function StatusCell({ d }: { d: Draft }) {
  const errors = d.issues.filter((i) => i.level === "error");
  const warnings = d.issues.filter((i) => i.level === "warning");
  if (d.platforms.length === 0) {
    return <span className="text-xs font-semibold text-warn">⚠ Chưa chọn nền tảng</span>;
  }
  if (errors.length > 0) {
    const first = errors[0];
    return (
      <span className="grid text-xs">
        <span className="font-semibold text-bad">✕ Cần chỉnh sửa</span>
        <span className="text-bad">
          {first?.platform ? `${PLATFORM_NAME[first.platform]}: ` : ""}
          {first?.message}
          {errors.length > 1 && <span className="text-mute"> · +{errors.length - 1} lỗi khác</span>}
        </span>
      </span>
    );
  }
  return (
    <span className="grid text-xs">
      <span className="font-semibold text-ok">✓ Sẵn sàng</span>
      {warnings.length > 0 && (
        <span className="text-warn" title={warnings.map((w) => w.message).join("\n")}>
          {warnings.length} lưu ý
        </span>
      )}
    </span>
  );
}

/**
 * Bài nháp (UX_GUIDE mục 5): hàng ngang, mặc định không chọn bài nào. Nút chính "Tự xếp lịch N bài" chỉ đếm bài
 * hợp lệ (bài đã chọn, hoặc mọi bài nếu chưa chọn) và chuyển thẳng sang Lịch đăng. "Áp dụng thay đổi" (đổi nền tảng
 * hàng loạt) là nút phụ, chỉ bật khi đã đổi gì đó. Bấm nhãn nền tảng trên từng hàng để bật/tắt riêng bài đó.
 */
function DraftList({
  drafts,
  onOpen,
  onChanged,
  onSchedule,
}: {
  drafts: Draft[];
  onOpen: (d: Draft) => void;
  onChanged: (msg: string) => void;
  onSchedule: (postIds: string[]) => void;
}) {
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [bulk, setBulk] = useState<Platform[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [onlyProblems, setOnlyProblems] = useState(false);
  const [confirmDel, setConfirmDel] = useState<string | null>(null);

  if (drafts.length === 0) {
    return (
      <div className="rounded-card border border-line bg-surface p-5 text-mute">
        Chưa có bài nháp. Bấm <b>Đồng bộ ngay</b> ở Nguồn nội dung, hoặc bấm <b>Bài mới</b>.
      </div>
    );
  }

  const ids = drafts.map((d) => d.id);
  const chosen = drafts.filter((d) => picked.has(d.id));
  const allPicked = chosen.length === drafts.length;
  const scope = chosen.length > 0 ? chosen : drafts;
  const ready = scope.filter(isReady);
  const notReady = scope.length - ready.length;
  // Nền tảng chung của các bài đang chọn: ô đánh dấu khi mọi bài đều có nền tảng đó.
  const common = PLATFORMS.filter((p) => chosen.length > 0 && chosen.every((d) => d.platforms.includes(p)));
  const target = bulk ?? common;
  const dirty = bulk !== null && bulk.join(",") !== common.join(",");
  const shown = onlyProblems ? drafts.filter((d) => !isReady(d)) : drafts;

  async function apply(target: string[], platforms: Platform[], label: string) {
    setBusy(true);
    setError(null);
    try {
      const r = await api.composeSetPlatforms(target, platforms);
      if (r.errors.length) setError(`${r.errors.length} bài không đổi được: ${r.errors.slice(0, 3).join("; ")}`);
      onChanged(`${label}: đã cập nhật ${r.updated} bài.`);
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
    void apply([d.id], next, `${PLATFORM_NAME[p]} ${d.platforms.includes(p) ? "tắt" : "bật"} cho ${prettyName(d.video_file_name)}`);
  }

  function pick(next: Set<string>) {
    setPicked(next);
    setBulk(null);
  }

  return (
    <div>
      <div className="sticky top-0 z-10 mb-3 grid gap-2 rounded-card border border-line bg-surface p-3 text-sm">
        <div className="flex flex-wrap items-center gap-3">
          <label className="flex min-h-11 items-center gap-2 font-semibold">
            <input type="checkbox" className="h-5 w-5" checked={allPicked} onChange={() => pick(allPicked ? new Set() : new Set(ids))} />
            {chosen.length}/{drafts.length} đã chọn
          </label>
          {!allPicked && (
            <button className="min-h-11 rounded-lg border border-line px-3 font-semibold" onClick={() => pick(new Set(ids))}>
              Chọn tất cả {drafts.length}
            </button>
          )}
          {chosen.length > 0 && (
            <button className="min-h-11 px-2 underline" onClick={() => pick(new Set())}>
              Bỏ chọn
            </button>
          )}
          <span className="ml-auto flex flex-wrap items-center gap-2">
            {notReady > 0 && (
              <button
                className="min-h-11 rounded-lg px-2 font-semibold text-warn underline"
                onClick={() => setOnlyProblems(!onlyProblems)}
                title="Xem các bài chưa đưa lên lịch được và lý do"
              >
                {onlyProblems ? "Hiện mọi bài" : `${notReady} bài chưa sẵn sàng`}
              </button>
            )}
            <button
              className="min-h-11 rounded-lg bg-brand px-4 font-semibold text-white disabled:opacity-50"
              disabled={busy || ready.length === 0}
              onClick={() => onSchedule(ready.map((d) => d.id))}
              title="Mở Lịch đăng, xem trước giờ đăng cho các bài này rồi mới đặt lịch"
            >
              Tự xếp lịch {ready.length} bài →
            </button>
          </span>
        </div>
        {chosen.length > 0 && (
          <div className="flex flex-wrap items-center gap-3 border-t border-line pt-2">
            <span className="text-mute">Đăng lên:</span>
            {PLATFORMS.map((p) => (
              <label key={p} className="flex min-h-11 items-center gap-1">
                <input
                  type="checkbox"
                  className="h-5 w-5"
                  checked={target.includes(p)}
                  onChange={() => setBulk(target.includes(p) ? target.filter((x) => x !== p) : [...target, p])}
                />
                {PLATFORM_NAME[p]}
              </label>
            ))}
            <button
              className="min-h-11 rounded-lg border border-line px-3 font-semibold disabled:opacity-50"
              disabled={busy || !dirty || target.length === 0}
              onClick={() =>
                void apply(
                  chosen.map((d) => d.id),
                  target,
                  `Nền tảng ${target.map((p) => SHORT[p]).join(", ")} cho ${chosen.length} bài`,
                ).then(() => setBulk(null))
              }
            >
              Áp dụng thay đổi
            </button>
          </div>
        )}
      </div>
      {error && (
        <p role="alert" className="mb-3 rounded-lg bg-bad-soft p-3 text-sm text-bad">
          {error}
        </p>
      )}
      {onlyProblems && <p className="mb-2 text-sm text-mute">Đang hiện {shown.length} bài chưa sẵn sàng. Bấm Sửa để xem và sửa lỗi.</p>}
      <ul className="grid min-w-0 grid-cols-1 gap-2" aria-label="Bài nháp">
        {shown.map((d) => (
          <li
            key={d.id}
            className={`flex min-w-0 flex-wrap items-center gap-3 rounded-card border p-3 ${picked.has(d.id) ? "border-brand bg-brand-soft/40" : "border-line bg-surface"}`}
          >
            <input
              type="checkbox"
              className="h-5 w-5 flex-none"
              aria-label={`Chọn ${d.video_file_name}`}
              checked={picked.has(d.id)}
              onChange={() => {
                const next = new Set(picked);
                if (next.has(d.id)) next.delete(d.id);
                else next.add(d.id);
                pick(next);
              }}
            />
            <button className="min-w-0 flex-1 basis-60 text-left" onClick={() => onOpen(d)}>
              <span className="block truncate font-semibold" title={d.video_file_name}>
                {d.video_file_name ? prettyName(d.video_file_name) : "(không thấy video)"}
              </span>
              <span className="block truncate text-sm text-mute">{d.caption.split("\n")[0] || "(chưa có caption)"}</span>
              <span className="block text-xs text-mute">
                {d.source === "excel" ? "từ Excel" : "tạo tay"}
                {d.planned_at && ` · giờ dự kiến ${shortTime(d.planned_at)}`}
              </span>
            </button>
            <span className="flex flex-wrap gap-1 text-xs">
              {PLATFORMS.map((p) => {
                const on = d.platforms.includes(p);
                return (
                  <button
                    key={p}
                    aria-pressed={on}
                    title={`${on ? "Tắt" : "Bật"} ${PLATFORM_NAME[p]} cho bài này`}
                    disabled={busy}
                    className={`min-h-8 rounded-full border px-2 font-semibold ${on ? "border-line bg-surface text-ink" : "border-dashed border-line text-mute line-through"}`}
                    onClick={() => toggleOne(d, p)}
                  >
                    {SHORT[p]}
                  </button>
                );
              })}
            </span>
            <span className="w-48 flex-none">
              <StatusCell d={d} />
            </span>
            <button className="min-h-11 rounded-lg border border-line px-3 font-semibold" onClick={() => onOpen(d)}>
              Sửa
            </button>
            <button
              className="min-h-11 rounded-lg border border-line px-3 text-bad disabled:opacity-50"
              aria-label={`Xóa bài nháp ${prettyName(d.video_file_name)}`}
              title="Xóa bài nháp"
              disabled={busy}
              onClick={() => setConfirmDel(confirmDel === d.id ? null : d.id)}
            >
              🗑
            </button>
            {confirmDel === d.id && (
              <div role="alertdialog" aria-label="Xác nhận xóa" className="flex w-full flex-wrap items-center gap-2 rounded-lg bg-bad-soft p-2 text-sm">
                <span className="mr-auto text-bad">
                  Xóa bài nháp này? Video trên máy giữ nguyên. {d.source === "excel" && "Dòng trong file vẫn còn: lần đồng bộ sau sẽ tạo lại nếu video chưa có bài khác."}
                </span>
                <button className="min-h-11 rounded-lg px-3 font-semibold" onClick={() => setConfirmDel(null)}>
                  Không
                </button>
                <button
                  className="min-h-11 rounded-lg bg-bad px-3 font-semibold text-white disabled:opacity-50"
                  disabled={busy}
                  onClick={() => {
                    setBusy(true);
                    setError(null);
                    api.deleteDraft(d.id).then(
                      () => {
                        setConfirmDel(null);
                        setBusy(false);
                        onChanged(`Đã xóa bài nháp ${prettyName(d.video_file_name)}.`);
                      },
                      (e: unknown) => {
                        setBusy(false);
                        setError(errorText(e));
                      },
                    );
                  }}
                >
                  Xóa
                </button>
              </div>
            )}
          </li>
        ))}
      </ul>
    </div>
  );
}
