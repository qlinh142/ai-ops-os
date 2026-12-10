import { useEffect, useMemo, useState } from "react";

import { CompatBadges } from "../library/CompatBadges";
import {
  PLATFORMS,
  PLATFORM_NAME,
  PRIVACY_NAME,
  api,
  errorText,
  isoToLocalInput,
  localInputToIso,
  type Draft,
  type DraftCheck,
  type DraftInput,
  type Platform,
  type Privacy,
  type Video,
} from "../lib/api";

/** Bài đã lên lịch đang mở để sửa (từ màn Lịch). */
export type ScheduledEdit = { postId: string; at: string | null; privacy: Privacy | null };

/**
 * Màn sửa bài dùng chung cho Nội dung (bài nháp) và Lịch đăng bài (bài nháp có giờ, bài đã lên lịch chưa đăng).
 * Mọi luật nền tảng kiểm ở lõi; giao diện chỉ hiện bộ đếm và lỗi lõi trả về.
 */
export function Editor(props: {
  id: string | null;
  initial: DraftInput;
  videos: Video[];
  /** Có giá trị khi sửa bài đã lên lịch: lưu thì đặt lại lịch với nội dung và giờ mới. */
  scheduled?: ScheduledEdit;
  defaultPrivacy?: Privacy;
  onSaved: (d: Draft, msg: string) => void;
  onDeleted: () => void;
  onScheduled: (count: number) => void;
  onClose: () => void;
}) {
  const [input, setInput] = useState<DraftInput>(props.initial);
  const sched = props.scheduled ?? null;
  const [plannedLocal, setPlannedLocal] = useState(isoToLocalInput(sched ? sched.at : props.initial.planned_at));
  const [check, setCheck] = useState<DraftCheck | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [query, setQuery] = useState("");
  const [when, setWhen] = useState<"now" | "at">(props.initial.planned_at ? "at" : "now");
  const [privacy, setPrivacy] = useState<Privacy>(sched?.privacy ?? props.defaultPrivacy ?? "public");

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
        setError("Chọn giờ đăng, hoặc chọn Đăng ngay.");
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

  /** Bài đã lên lịch: lưu nội dung và giờ mới, lõi rút lịch cũ rồi đặt lại. */
  async function saveScheduled() {
    if (!sched) return;
    const at = localInputToIso(plannedLocal);
    if (!at) {
      setError("Chọn giờ đăng.");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const payload = { ...input, youtube_title: input.youtube_title?.trim() || null, planned_at: at };
      const count = await api.calendarEditScheduled(sched.postId, payload, at, input.platforms.includes("youtube") ? privacy : null);
      props.onScheduled(count);
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  }

  async function unschedule() {
    if (!sched) return;
    setBusy(true);
    try {
      await api.cancelPost(sched.postId);
      props.onDeleted();
    } catch (e) {
      setError(errorText(e));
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
  const errorIssue = check?.issues.find((i) => i.level === "error");
  const firstError = errorIssue ? `${errorIssue.platform ? `${PLATFORM_NAME[errorIssue.platform]}: ` : ""}${errorIssue.message}` : null;

  return (
    <div className="rounded-card border border-line bg-surface p-5">
      {/* Thanh quay lại dính đầu màn: cuộn xuống cuối bài vẫn bấm được. */}
      <div className="sticky top-0 z-10 -mx-5 -mt-5 flex items-center gap-2 rounded-t-card border-b border-line bg-surface px-5 py-2">
        <button
          className="flex min-h-11 items-center gap-2 rounded-lg border-2 border-brand bg-surface px-4 text-base font-bold text-brand hover:bg-brand hover:text-white"
          onClick={props.onClose}
        >
          <span aria-hidden className="text-xl leading-none">←</span> Quay lại danh sách
        </button>
        <h2 className="mr-auto text-lg font-semibold">{sched ? "Sửa bài đã lên lịch" : props.id ? "Sửa bài nháp" : "Bài mới"}</h2>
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
        {input.video_id !== "" && !video && (
          <option value={input.video_id} disabled>
            Chọn video…
          </option>
        )}
        {shown.map((v) => (
          <option key={v.id} value={v.id}>
            {v.file_name}
          </option>
        ))}
      </select>
      {input.video_id !== "" && !video && (
        <p role="alert" className="mt-1 text-sm text-bad">
          Video cũ của bài không còn trên máy (đã chuyển, đổi tên hoặc xóa). Chọn lại video ở trên.
        </p>
      )}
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
        {(() => {
          // 0.0.32: video không hợp Reels (dài hơn 90 giây, hoặc không dọc 9:16) thì báo rõ trước khi lên lịch.
          const fb = video?.compat.find((c) => c.platform === "facebook");
          if (!input.platforms.includes("facebook") || !fb || fb.format !== "video" || fb.reasons.length === 0) return null;
          return (
            <p role="note" className="mt-2 rounded-lg bg-info-soft p-2 text-sm">
              Facebook: {fb.reasons[0]} Không phải Reels.
            </p>
          );
        })()}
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

      {sched && (
        <>
          <label className="mt-4 block text-sm font-semibold" htmlFor="planned">
            Giờ đăng (giờ Việt Nam)
          </label>
          <input id="planned" type="datetime-local" className="mt-1 min-h-11 rounded-lg border border-line px-3" value={plannedLocal} onChange={(e) => setPlannedLocal(e.target.value)} />
        </>
      )}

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

      {sched ? (
        <div className="mt-5 rounded-lg border border-line p-3">
          {input.platforms.includes("youtube") && (
            <label className="block text-sm">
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
          <div className="mt-3 flex flex-wrap items-center gap-2">
            <button
              className="min-h-11 rounded-lg bg-brand px-5 font-semibold text-white disabled:opacity-60"
              disabled={busy || !input.video_id || (check?.issues.some((i) => i.level === "error") ?? true)}
              onClick={() => void saveScheduled()}
            >
              {busy ? "Đang lưu…" : "Lưu thay đổi"}
            </button>
            <button className="min-h-11 px-3 font-semibold text-bad disabled:opacity-60" disabled={busy} onClick={() => void unschedule()}>
              Hủy lịch, đưa về bài nháp
            </button>
          </div>
          <p className="mt-1 text-xs text-mute">Lưu thì lịch cũ được thay bằng nội dung và giờ mới trên mọi nền tảng đã chọn.</p>
        </div>
      ) : (
        <>
      <fieldset className="mt-5 rounded-lg border border-line p-3">
        <legend className="px-1 text-sm font-semibold">Lên lịch đăng</legend>
        <div className="flex flex-wrap gap-2">
          {(["now", "at"] as const).map((w) => (
            <label key={w} className={`flex min-h-11 items-center gap-2 rounded-lg border px-3 ${when === w ? "border-brand bg-brand-soft" : "border-line"}`}>
              <input type="radio" name="when" className="size-5 accent-brand" checked={when === w} onChange={() => setWhen(w)} />
              {w === "now" ? "Đăng ngay" : "Đặt lịch"}
            </label>
          ))}
        </div>
        {when === "at" && (
          <>
            <label className="mt-3 block text-sm font-semibold" htmlFor="planned">
              Giờ đăng (giờ Việt Nam)
            </label>
            <input id="planned" type="datetime-local" className="mt-1 min-h-11 rounded-lg border border-line px-3" value={plannedLocal} onChange={(e) => setPlannedLocal(e.target.value)} />
          </>
        )}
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
          {busy ? "Đang lưu…" : when === "now" ? "Đăng ngay" : "Đặt lịch"}
        </button>
        {firstError ? (
          <p className="mt-1 text-xs text-bad">Chưa bấm được: {firstError}</p>
        ) : (
          <p className="mt-1 text-xs text-mute">Cần kết nối tài khoản các nền tảng đã chọn ở mục Tài khoản.</p>
        )}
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
        </>
      )}
    </div>
  );
}
