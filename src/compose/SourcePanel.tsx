import { useEffect, useRef, useState } from "react";

import { api, errorText, shortTime, type DriveProgress, type DriveView, type ExcelSource, type ImportReport } from "../lib/api";
import { DrivePanel } from "./DrivePanel";
import { ExcelPanel } from "./ExcelPanel";

type Load = { kind: "loading" } | { kind: "error"; message: string } | { kind: "ready"; excel: ExcelSource; drive: DriveView };

function progressText(p: DriveProgress | null): string {
  if (!p) return "Đang bắt đầu…";
  if (p.stage === "doc_sheet") return "Đang đọc file caption…";
  if (p.stage === "doc_thu_muc") return "Đang xem thư mục Drive…";
  if (p.stage === "cho_google") return `Google đang giới hạn lượt tải, chờ ${p.bytes} giây (video ${p.index}/${p.total})…`;
  const pct = p.size > 0 ? Math.floor((p.bytes / p.size) * 100) : 0;
  return `Đang tải video ${p.index}/${p.total}: ${p.file_name} (${pct}%)`;
}

/** Báo cáo nhập mới nhất giữa khung Excel và lần đồng bộ Drive. */
function latest(excel: ExcelSource, drive: DriveView): { at: string; report: ImportReport } | null {
  const a = excel.last_report ? { at: excel.last_report.imported_at, report: excel.last_report } : null;
  const b = drive.last_report ? { at: drive.last_report.synced_at, report: drive.last_report.import } : null;
  if (!a) return b;
  if (!b) return a;
  return Date.parse(b.at) >= Date.parse(a.at) ? b : a;
}

const fileName = (p: string) => p.split(/[\\/]/).pop() ?? p;

/**
 * 0.0.20 Nguồn nội dung (UX_GUIDE mục 5): một khối gọn thay cho hai thẻ Excel và Drive. Đã thiết lập thì chỉ
 * hiện file, trạng thái Drive, lần đồng bộ gần nhất, một dòng số liệu và [Đồng bộ ngay] [Chi tiết]. Thư mục video,
 * khóa API, link Sheet nằm trong Chi tiết (hai khung cũ, giữ nguyên chức năng).
 */
export function SourcePanel({ onImported }: { onImported: () => void }) {
  const [load, setLoad] = useState<Load>({ kind: "loading" });
  const [details, setDetails] = useState(false);
  const [busy, setBusy] = useState(false);
  const [progress, setProgress] = useState<DriveProgress | null>(null);
  const [stopping, setStopping] = useState<"pause" | "cancel" | null>(null);
  const [msg, setMsg] = useState<{ ok: boolean; text: string } | null>(null);
  const [refresh, setRefresh] = useState(0);
  const timer = useRef<number | undefined>(undefined);

  function reload() {
    Promise.all([api.excelSource(), api.driveGet()]).then(
      ([excel, drive]) => setLoad({ kind: "ready", excel, drive }),
      (e: unknown) => setLoad({ kind: "error", message: errorText(e) }),
    );
  }
  useEffect(() => {
    reload();
    return () => window.clearInterval(timer.current);
  }, []);

  const running = load.kind === "ready" && load.drive.running;
  // Đồng bộ đang chạy nền (tự tải tiếp, hoặc bấm ở Chi tiết): vẫn hiện tiến độ ở đây.
  useEffect(() => {
    if (!running || busy) return;
    const id = window.setInterval(() => {
      api.driveProgress().then(setProgress, () => undefined);
      api.driveGet().then((drive) => {
        if (!drive.running) {
          setStopping(null);
          reload();
          setRefresh((n) => n + 1);
          onImported();
        }
      }, () => undefined);
    }, 1500);
    return () => window.clearInterval(id);
  }, [running, busy, onImported]);

  if (load.kind === "loading") return <p className="mt-2 text-sm text-mute">Đang đọc nguồn nội dung…</p>;
  if (load.kind === "error") {
    return (
      <div role="alert" className="mt-2 rounded-card bg-bad-soft p-3 text-sm text-bad">
        <p className="font-semibold">Không đọc được nguồn nội dung.</p>
        <p className="mt-1">{load.message}</p>
        <button className="mt-2 min-h-11 rounded-lg border border-bad px-4 font-semibold" onClick={reload}>
          Thử lại
        </button>
      </div>
    );
  }

  const { excel, drive } = load;
  const file = drive.sheet_id ? "Google Sheet (link trong Chi tiết)" : excel.path ? fileName(excel.path) : null;
  const viaDrive = drive.has_api_key && (drive.sheet_id !== null || drive.local_excel !== null);
  const last = latest(excel, drive);
  const r = last?.report;
  const checks = r ? r.missing_videos.length + r.notes.length : 0;
  const blocked = drive.last_report?.retry_later ?? 0;
  const setup = file === null;
  const showDetails = details || setup;

  async function sync() {
    setBusy(true);
    setMsg(null);
    setStopping(null);
    setProgress(null);
    try {
      if (viaDrive) {
        timer.current = window.setInterval(() => {
          api.driveProgress().then(setProgress, () => undefined);
        }, 1000);
        await api.driveSync();
      } else {
        await api.excelReimport();
      }
      onImported();
    } catch (e) {
      setMsg({ ok: false, text: errorText(e) });
    } finally {
      window.clearInterval(timer.current);
      setBusy(false);
      setStopping(null);
      reload();
      setRefresh((n) => n + 1);
    }
  }

  async function stop(cancel: boolean) {
    setStopping(cancel ? "cancel" : "pause");
    try {
      await api.driveStop(cancel);
    } catch (e) {
      setStopping(null);
      setMsg({ ok: false, text: errorText(e) });
    }
  }

  return (
    <section className="rounded-card border border-line bg-surface p-4 text-sm" aria-label="Nguồn nội dung">
      <div className="flex flex-wrap items-center gap-2">
        <h2 className="mr-auto text-base font-semibold">Nguồn nội dung</h2>
        {!setup && (
          <button
            className="min-h-11 rounded-lg bg-brand px-4 font-semibold text-white disabled:opacity-50"
            disabled={busy || running}
            onClick={() => void sync()}
            title={viaDrive ? "Đọc lại file, tải video còn thiếu từ Google Drive, cập nhật bài nháp" : "Đọc lại file Excel, cập nhật bài nháp"}
          >
            Đồng bộ ngay
          </button>
        )}
        <button className="min-h-11 rounded-lg border border-line px-3 font-semibold" aria-expanded={showDetails} onClick={() => setDetails(!details)} disabled={setup}>
          {showDetails && !setup ? "Thu gọn" : "Chi tiết"}
        </button>
      </div>

      {setup ? (
        <p className="mt-2 text-mute">Chưa có file nội dung. Chọn file Excel (hoặc dán link Google Sheet) ở bên dưới. Mỗi dòng: caption và link video trên Google Drive.</p>
      ) : (
        <div className="mt-2 grid gap-1">
          <p>
            <span className="text-mute">File: </span>
            <b className="break-all">{file}</b>
            <span className="text-mute"> · Google Drive: </span>
            {drive.has_api_key ? <span className="font-semibold text-ok">✓ Sẵn sàng</span> : <span className="text-warn">chưa có khóa API (mở Chi tiết)</span>}
            {last && (
              <>
                <span className="text-mute"> · Đồng bộ gần nhất: </span>
                {shortTime(last.at)}
              </>
            )}
          </p>
          {r && (
            <p className="text-mute">
              <b className="text-ink">{r.created}</b> mới · <b className="text-ink">{r.unchanged + r.updated}</b> không đổi hoặc đã cập nhật ·{" "}
              <b className={r.missing_videos.length ? "text-warn" : "text-ink"}>{r.missing_videos.length}</b> thiếu video ·{" "}
              <b className={checks ? "text-warn" : "text-ink"}>{checks}</b> cần kiểm tra
              {r.conflicts ? (
                <>
                  {" "}
                  · <b className="text-warn">{r.conflicts}</b> cần chọn phiên bản (ở Lịch đăng → Cần xử lý)
                </>
              ) : null}
            </p>
          )}
          {blocked > 0 && (
            <p className="text-warn">
              Google tạm chặn {blocked} video.{" "}
              {drive.retry_at && drive.auto_retry ? `Tự tải tiếp lúc ${shortTime(drive.retry_at)}.` : "Bấm Đồng bộ ngay để thử lại."}
            </p>
          )}
        </div>
      )}

      {(busy || running) && (
        <div className="mt-2 flex flex-wrap items-center gap-2">
          <p role="status" className="mr-auto">
            {stopping === "pause" ? "Đang tải nốt video này rồi dừng…" : stopping === "cancel" ? "Đang dừng…" : viaDrive || running ? progressText(progress) : "Đang đọc file…"}
          </p>
          {(viaDrive || running) && (
            <>
              <button className="min-h-11 rounded-lg border border-line px-3 font-semibold disabled:opacity-50" disabled={stopping !== null} onClick={() => void stop(false)}>
                Tạm dừng
              </button>
              <button className="min-h-11 rounded-lg border border-line px-3 font-semibold text-bad disabled:opacity-50" disabled={stopping === "cancel"} onClick={() => void stop(true)}>
                Dừng hẳn
              </button>
            </>
          )}
        </div>
      )}
      {msg && (
        <p role={msg.ok ? "status" : "alert"} className={`mt-2 ${msg.ok ? "text-ok" : "text-bad"}`}>
          {msg.text}
        </p>
      )}

      {showDetails && (
        <div className="mt-2 border-t border-line pt-2">
          <ExcelPanel
            refresh={refresh}
            onImported={() => {
              reload();
              onImported();
            }}
          />
          <DrivePanel
            key={refresh}
            onImported={() => {
              reload();
              onImported();
            }}
          />
        </div>
      )}
    </section>
  );
}
