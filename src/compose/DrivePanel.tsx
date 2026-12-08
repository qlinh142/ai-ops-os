import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useRef, useState } from "react";

import { api, displayPath, errorText, shortTime, type DriveProgress, type DriveSyncReport, type DriveView } from "../lib/api";
import { ReportView } from "./ExcelPanel";

type State = { kind: "loading" } | { kind: "error"; message: string } | { kind: "ready"; view: DriveView };

const sheetLink = (id: string | null) => (id ? `https://docs.google.com/spreadsheets/d/${id}/edit` : "");
const folderLink = (id: string | null) => (id ? `https://drive.google.com/drive/folders/${id}` : "");

function progressText(p: DriveProgress | null): string {
  if (!p) return "Đang bắt đầu…";
  if (p.stage === "doc_sheet") return "Đang đọc file caption…";
  if (p.stage === "doc_thu_muc") return "Đang xem thư mục Drive…";
  if (p.stage === "cho_google") return `Google đang giới hạn lượt tải, chờ ${p.bytes} giây rồi tải tiếp (video ${p.index}/${p.total})…`;
  const pct = p.size > 0 ? Math.floor((p.bytes / p.size) * 100) : 0;
  return `Đang tải video ${p.index}/${p.total}: ${p.file_name} (${pct}%)`;
}

/**
 * 0.0.7 Caption và video từ Google Drive công khai (ADR-B-13). Lõi đọc Sheet, tải video, nhập caption;
 * ở đây chỉ lưu link, khóa API (gửi một chiều vào kho bí mật) và hiện báo cáo.
 */
export function DrivePanel({ onImported }: { onImported: () => void }) {
  const [state, setState] = useState<State>({ kind: "loading" });
  const [sheet, setSheet] = useState("");
  const [folder, setFolder] = useState("");
  const [key, setKey] = useState("");
  const [editKey, setEditKey] = useState(false);
  const [busy, setBusy] = useState(false);
  const [progress, setProgress] = useState<DriveProgress | null>(null);
  const [message, setMessage] = useState<{ ok: boolean; text: string } | null>(null);
  /** Lần đầu đồng bộ (chưa chọn thư mục, chưa đồng bộ lần nào): hỏi lưu video ở đâu trước. */
  const [askDir, setAskDir] = useState(false);
  const [stopping, setStopping] = useState<"pause" | "cancel" | null>(null);
  const timer = useRef<number | undefined>(undefined);

  function load() {
    api.driveGet().then(
      (view) => {
        setState({ kind: "ready", view });
        setSheet(sheetLink(view.sheet_id));
        setFolder(folderLink(view.folder_id));
      },
      (e: unknown) => setState({ kind: "error", message: errorText(e) }),
    );
  }

  useEffect(() => {
    load();
    return () => window.clearInterval(timer.current);
  }, []);

  // Đồng bộ chạy nền (tự tải lại khi Google hết chặn, hoặc mở lại màn hình giữa lúc đang tải):
  // vẫn hiện tiến độ và nút dừng, xong thì đọc lại báo cáo.
  const background = state.kind === "ready" && state.view.running && !busy;
  useEffect(() => {
    if (!background) return;
    const id = window.setInterval(() => {
      api.driveProgress().then(setProgress, () => undefined);
      api.driveGet().then(
        (view) => {
          if (!view.running) {
            setStopping(null);
            setState({ kind: "ready", view });
            onImported();
          }
        },
        () => undefined,
      );
    }, 1500);
    return () => window.clearInterval(id);
  }, [background, onImported]);

  async function saveKey() {
    setMessage(null);
    try {
      await api.driveSetApiKey(key);
      setKey("");
      setEditKey(false);
      setMessage({
        ok: true,
        text: "Đã lưu khóa API vào Windows Credential Manager.",
      });
      load();
    } catch (e) {
      setMessage({ ok: false, text: errorText(e) });
    }
  }

  async function saveLinks() {
    setMessage(null);
    try {
      await api.driveSetSource(sheet, folder);
      setMessage({ ok: true, text: "Đã lưu link." });
      load();
    } catch (e) {
      setMessage({ ok: false, text: errorText(e) });
    }
  }

  async function setDir(path: string) {
    setMessage(null);
    try {
      await api.driveSetDownloadDir(path);
      setMessage({
        ok: true,
        text: path ? "Đã đổi thư mục tải về. Video đã tải ở thư mục cũ vẫn dùng được, không tải lại." : "Đã về thư mục mặc định.",
      });
      load();
    } catch (e) {
      setMessage({ ok: false, text: errorText(e) });
    }
  }

  async function chooseDir(): Promise<boolean> {
    const picked = await open({
      directory: true,
      multiple: false,
      title: "Chọn thư mục lưu video tải từ Drive",
    });
    if (typeof picked !== "string") return false;
    await setDir(picked);
    return true;
  }

  function startSync() {
    if (view && !view.custom_download_dir && !view.last_report) {
      setAskDir(true);
      return;
    }
    void sync();
  }

  async function stop(cancel: boolean) {
    setStopping(cancel ? "cancel" : "pause");
    try {
      await api.driveStop(cancel);
    } catch (e) {
      setStopping(null);
      setMessage({ ok: false, text: errorText(e) });
    }
  }

  async function sync() {
    setAskDir(false);
    setStopping(null);
    setBusy(true);
    setMessage(null);
    setProgress(null);
    timer.current = window.setInterval(() => {
      api.driveProgress().then(setProgress, () => undefined);
    }, 1000);
    try {
      await api.driveSync();
      onImported();
      load();
    } catch (e) {
      setMessage({ ok: false, text: errorText(e) });
    } finally {
      window.clearInterval(timer.current);
      setBusy(false);
      setStopping(null);
    }
  }

  const view = state.kind === "ready" ? state.view : null;
  const linksChanged = view !== null && (sheet !== sheetLink(view.sheet_id) || folder !== folderLink(view.folder_id));
  const canSync = view !== null && view.has_api_key && !linksChanged && !busy && !view.running;

  return (
    <section className="mt-4 rounded-card border border-line bg-surface p-4" aria-label="Caption và video từ Google Drive">
      <div className="flex flex-wrap items-center gap-2">
        <h2 className="mr-auto font-semibold">Caption và video từ Google Drive</h2>
        <button className="min-h-11 rounded-lg bg-brand px-3 text-sm font-semibold text-white disabled:opacity-50" disabled={!canSync} onClick={startSync}>
          Đồng bộ ngay
        </button>
      </div>

      {askDir && view && (
        <div role="dialog" aria-label="Chọn nơi lưu video" className="mt-3 grid gap-2 rounded-lg border border-line p-3 text-sm">
          <p className="font-semibold">Lưu video tải từ Drive ở đâu?</p>
          <p className="text-mute">
            Phần mềm quét thư mục này trước: video nào đã có sẵn (trùng tên và dung lượng với file trên Drive) thì dùng luôn, không tải lại. Nếu anh/chị đã tự
            tải video về máy, chọn đúng thư mục đó.
          </p>
          <p className="break-all">Mặc định: {displayPath(view.download_dir)}</p>
          <div className="flex flex-wrap gap-2">
            <button
              className="min-h-11 rounded-lg bg-brand px-3 font-semibold text-white"
              onClick={() => {
                void chooseDir().then((ok) => {
                  if (ok) void sync();
                });
              }}
            >
              Chọn thư mục…
            </button>
            <button className="min-h-11 rounded-lg border border-line px-3 font-semibold" onClick={() => void sync()}>
              Dùng thư mục mặc định
            </button>
            <button className="min-h-11 rounded-lg px-3 underline" onClick={() => setAskDir(false)}>
              Huỷ
            </button>
          </div>
        </div>
      )}

      {state.kind === "loading" && <p className="mt-2 text-sm text-mute">Đang đọc cài đặt…</p>}
      {state.kind === "error" && (
        <p role="alert" className="mt-2 text-sm text-bad">
          Không đọc được cài đặt Google Drive: {state.message}
        </p>
      )}

      {view && (
        <div className="mt-3 grid gap-3 text-sm">
          {view.has_api_key && !editKey ? (
            <p>
              <span className="text-ok">Đã có khóa API Google.</span>{" "}
              <button className="underline" onClick={() => setEditKey(true)}>
                Đổi khóa
              </button>
            </p>
          ) : (
            <label className="grid gap-1">
              <span className="font-semibold">Khóa API Google</span>
              <span className="flex gap-2">
                <input
                  type="password"
                  autoComplete="off"
                  className="min-h-11 flex-1 rounded-lg border border-line px-3"
                  value={key}
                  onChange={(e) => setKey(e.target.value)}
                  placeholder="AIza…"
                />
                <button
                  className="min-h-11 rounded-lg border border-line px-3 font-semibold disabled:opacity-50"
                  disabled={key.trim() === ""}
                  onClick={() => void saveKey()}
                >
                  Lưu khóa
                </button>
              </span>
              <span className="text-mute">Khóa được cất trong Windows Credential Manager, không hiện lại ở đây.</span>
            </label>
          )}

          <p>
            <span className="text-mute">Nguồn caption: </span>
            {view.sheet_id
              ? "link file caption trên Drive (bên dưới)"
              : view.local_excel
                ? `file Excel trên máy, ${view.local_excel}. Video tải theo cột Link video.`
                : "chưa có. Chọn file Excel ở khung bên trên, hoặc dán link file caption bên dưới."}
          </p>
          <details open={linksChanged || !!view.sheet_id || !!view.folder_id || !view.local_excel}>
            <summary className="cursor-pointer text-mute underline">Dùng link Google Sheet hoặc thư mục Drive</summary>
            <div className="mt-2 grid gap-3">
              <label className="grid gap-1">
                <span className="font-semibold">Link file caption</span>
                <input
                  className="min-h-11 rounded-lg border border-line px-3"
                  value={sheet}
                  onChange={(e) => setSheet(e.target.value)}
                  placeholder="Link Google Sheet hoặc file .xlsx trên Drive"
                />
                <span className="text-mute">Để trống nếu dùng file Excel trên máy.</span>
              </label>
              <label className="grid gap-1">
                <span className="font-semibold">Link thư mục video (không bắt buộc)</span>
                <input
                  className="min-h-11 rounded-lg border border-line px-3"
                  value={folder}
                  onChange={(e) => setFolder(e.target.value)}
                  placeholder="https://drive.google.com/drive/folders/…"
                />
                <span className="text-mute">Chỉ cần khi có dòng không có link video: phần mềm tìm video theo cột Tên video trong thư mục này.</span>
              </label>
              {linksChanged && (
                <p>
                  <button className="min-h-11 rounded-lg border border-line px-3 font-semibold" onClick={() => void saveLinks()}>
                    Lưu link
                  </button>
                </p>
              )}
              <p className="text-mute">Video trên Drive phải để “Bất kỳ ai có đường liên kết”.</p>
            </div>
          </details>
          <div className="flex flex-wrap items-center gap-2">
            <p className="mr-auto break-all text-mute">
              Video tải về:{" "}
              <button
                className="break-all text-left text-ink underline"
                title="Mở thư mục trong File Explorer"
                onClick={() => {
                  api.driveOpenDir().catch((e: unknown) => setMessage({ ok: false, text: errorText(e) }));
                }}
              >
                {displayPath(view.download_dir)}
              </button>
            </p>
            <button
              className="min-h-11 rounded-lg border border-line px-3 font-semibold"
              onClick={() => {
                api.driveOpenDir().catch((e: unknown) => setMessage({ ok: false, text: errorText(e) }));
              }}
            >
              Mở thư mục
            </button>
            <button
              className="min-h-11 rounded-lg border border-line px-3 font-semibold disabled:opacity-50"
              disabled={busy || view.running}
              onClick={() => void chooseDir()}
              title="Video có sẵn trong thư mục mới (trùng tên và dung lượng) sẽ được dùng luôn, không tải lại"
            >
              Đổi thư mục…
            </button>
            {view.custom_download_dir && (
              <button
                className="min-h-11 rounded-lg px-3 text-sm underline disabled:opacity-50"
                disabled={busy || view.running}
                onClick={() => void setDir("")}
              >
                Về mặc định
              </button>
            )}
          </div>
          <label className="flex min-h-11 items-center gap-2">
            <input
              type="checkbox"
              className="h-5 w-5"
              checked={view.auto_retry}
              onChange={(e) => {
                const on = e.target.checked;
                api.driveSetAutoRetry(on).then(load, (err: unknown) => setMessage({ ok: false, text: errorText(err) }));
              }}
            />
            <span>
              Tự tải tiếp khi Google hết chặn <span className="text-mute">(chờ 15 phút mỗi đợt, lặp lại cho tới khi tải hết)</span>
            </span>
          </label>
        </div>
      )}

      {(busy || background) && (
        <div className="mt-2 flex flex-wrap items-center gap-2 text-sm">
          <p role="status" className="mr-auto">
            {stopping === "pause"
              ? "Đang tải nốt video này rồi dừng…"
              : stopping === "cancel"
                ? "Đang dừng…"
                : `${background ? "Tự tải lại video bị Google chặn. " : ""}${progressText(progress)}`}
          </p>
          <button
            className="min-h-11 rounded-lg border border-line px-3 font-semibold disabled:opacity-50"
            disabled={stopping !== null}
            onClick={() => void stop(false)}
            title="Tải nốt video đang tải rồi dừng. Bấm Đồng bộ ngay để làm tiếp."
          >
            Tạm dừng
          </button>
          <button
            className="min-h-11 rounded-lg border border-line px-3 font-semibold text-bad disabled:opacity-50"
            disabled={stopping === "cancel"}
            onClick={() => void stop(true)}
            title="Cắt ngay video đang tải, bỏ phần tải dở và bỏ lịch tự tải lại."
          >
            Dừng hẳn
          </button>
        </div>
      )}
      {message && (
        <p role={message.ok ? "status" : "alert"} className={message.ok ? "mt-2 text-sm text-ok" : "mt-2 text-sm text-bad"}>
          {message.text}
        </p>
      )}
      {view?.last_report && <SyncView report={view.last_report} retryAt={view.retry_at} retryRound={view.retry_round} auto={view.auto_retry} />}
    </section>
  );
}

/** Số lần liên tiếp không tải thêm được video nào thì thôi tự tải (khớp RETRY_DELAYS_MIN trong lõi). */
const MAX_RETRY = 4;

function SyncView({ report, retryAt, retryRound, auto }: { report: DriveSyncReport; retryAt: string | null; retryRound: number; auto: boolean }) {
  const errors = report.download_errors;
  const reused = report.reused ?? [];
  const blocked = report.retry_later ?? 0;
  return (
    <div className="mt-3 text-sm">
      <p className="text-mute">
        Đồng bộ gần nhất {shortTime(report.synced_at)} ({report.import.file_name}): tải về {report.downloaded.length} video.
      </p>
      {reused.length > 0 && <p className="mt-1 text-ok">{reused.length} video đã có sẵn trên máy (trùng tên và dung lượng), không tải lại.</p>}
      {report.stopped != null && (
        <p role="status" className="mt-2 rounded-lg bg-info-soft p-3">
          {report.cancelled ? "Đã dừng hẳn" : "Đã tạm dừng"}, còn <b>{report.stopped} video</b> chưa tải. Bấm <b>Đồng bộ ngay</b> để tải tiếp phần còn thiếu.
        </p>
      )}
      {blocked > 0 && retryAt && (
        <p role="status" className="mt-2 rounded-lg bg-warn-soft p-3">
          Google tạm chặn, còn <b>{blocked} video</b> chưa tải.{" "}
          {auto ? (
            <>
              Phần mềm tự tải tiếp lúc <b>{shortTime(retryAt)}</b> và cứ thế từng đợt cho tới khi hết (khi phần mềm đang mở, kể cả ẩn dưới khay).
            </>
          ) : (
            <>Tự tải tiếp đang tắt.</>
          )}{" "}
          Bấm <b>Đồng bộ ngay</b> nếu muốn thử luôn.
        </p>
      )}
      {blocked > 0 && !retryAt && !report.cancelled && retryRound > MAX_RETRY && (
        <p role="alert" className="mt-2 rounded-lg bg-warn-soft p-3">
          Đã tự thử {MAX_RETRY} lần liền không tải thêm được video nào, Google vẫn chặn <b>{blocked} video</b>. Thường do video bị tải quá nhiều: đợi một ngày, hoặc tải tay về thư mục video
          rồi bấm <b>Đồng bộ ngay</b> (phần mềm nhận theo tên và dung lượng).
        </p>
      )}
      {errors.length > 0 && (
        <details className="mt-1">
          <summary className="cursor-pointer text-mute underline">{errors.length} video không tải được, xem lý do</summary>
          <ul className="mt-1 list-disc pl-5">
            {errors.map((e) => (
              <li key={e}>{e}</li>
            ))}
          </ul>
        </details>
      )}
      <ReportView report={report.import} title={false} />
    </div>
  );
}
