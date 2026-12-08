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

  async function saveKey() {
    setMessage(null);
    try {
      await api.driveSetApiKey(key);
      setKey("");
      setEditKey(false);
      setMessage({ ok: true, text: "Đã lưu khóa API vào Windows Credential Manager." });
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
      setMessage({ ok: true, text: path ? "Đã đổi thư mục tải về. Video đã tải ở thư mục cũ vẫn dùng được, không tải lại." : "Đã về thư mục mặc định." });
      load();
    } catch (e) {
      setMessage({ ok: false, text: errorText(e) });
    }
  }

  async function chooseDir() {
    const picked = await open({ directory: true, multiple: false, title: "Chọn thư mục lưu video tải từ Drive" });
    if (typeof picked === "string") await setDir(picked);
  }

  async function sync() {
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
    }
  }

  const view = state.kind === "ready" ? state.view : null;
  const linksChanged = view !== null && (sheet !== sheetLink(view.sheet_id) || folder !== folderLink(view.folder_id));
  const canSync = view !== null && view.has_api_key && !linksChanged && !busy && !view.running;

  return (
    <section className="mt-4 rounded-card border border-line bg-surface p-4" aria-label="Caption và video từ Google Drive">
      <div className="flex flex-wrap items-center gap-2">
        <h2 className="mr-auto font-semibold">Caption và video từ Google Drive</h2>
        <button
          className="min-h-11 rounded-lg bg-brand px-3 text-sm font-semibold text-white disabled:opacity-50"
          disabled={!canSync}
          onClick={() => void sync()}
        >
          Đồng bộ ngay
        </button>
      </div>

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
                <button className="min-h-11 rounded-lg border border-line px-3 font-semibold disabled:opacity-50" disabled={key.trim() === ""} onClick={() => void saveKey()}>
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
                <input className="min-h-11 rounded-lg border border-line px-3" value={sheet} onChange={(e) => setSheet(e.target.value)} placeholder="Link Google Sheet hoặc file .xlsx trên Drive" />
                <span className="text-mute">Để trống nếu dùng file Excel trên máy.</span>
              </label>
              <label className="grid gap-1">
                <span className="font-semibold">Link thư mục video (không bắt buộc)</span>
                <input className="min-h-11 rounded-lg border border-line px-3" value={folder} onChange={(e) => setFolder(e.target.value)} placeholder="https://drive.google.com/drive/folders/…" />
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
            <p className="mr-auto break-all text-mute">Video tải về: {displayPath(view.download_dir)}</p>
            <button
              className="min-h-11 rounded-lg border border-line px-3 font-semibold disabled:opacity-50"
              disabled={busy || view.running}
              onClick={() => void chooseDir()}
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
        </div>
      )}

      {busy && (
        <p role="status" className="mt-2 text-sm">
          {progressText(progress)}
        </p>
      )}
      {message && (
        <p role={message.ok ? "status" : "alert"} className={message.ok ? "mt-2 text-sm text-ok" : "mt-2 text-sm text-bad"}>
          {message.text}
        </p>
      )}
      {view?.last_report && <SyncView report={view.last_report} />}
    </section>
  );
}

function SyncView({ report }: { report: DriveSyncReport }) {
  const errors = report.download_errors;
  return (
    <div className="mt-3 text-sm">
      <p className="text-mute">
        Đồng bộ gần nhất {shortTime(report.synced_at)} ({report.import.file_name}): tải về {report.downloaded.length} video.
      </p>
      {report.paused != null && (
        <p role="status" className="mt-2 rounded-lg bg-warn-soft p-3">
          Google tạm giới hạn lượt tải nên phần mềm dừng lại, còn <b>{report.paused} video</b> chưa tải. Đợi khoảng 15 đến 30 phút rồi bấm
          <b> Đồng bộ ngay</b>: phần mềm chỉ tải phần còn thiếu.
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
