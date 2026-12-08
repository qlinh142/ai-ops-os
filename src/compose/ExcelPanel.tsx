import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useState } from "react";

import { api, displayPath, errorText, shortTime, type ExcelSource, type ImportReport } from "../lib/api";

type State = { kind: "loading" } | { kind: "error"; message: string } | { kind: "ready"; source: ExcelSource };

/**
 * P-014 Nhập caption từ Excel: chọn file theo mẫu, phần mềm tự nhập lại khi file đổi (lõi kiểm mỗi 10 phút).
 * Mọi việc đọc file, khớp tên video, đổi giờ đều ở lõi; ở đây chỉ hiển thị báo cáo lõi trả về.
 */
export function ExcelPanel({ onImported, refresh = 0 }: { onImported: () => void; refresh?: number }) {
  const [state, setState] = useState<State>({ kind: "loading" });
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<{ ok: boolean; text: string } | null>(null);

  function load() {
    api.excelSource().then(
      (source) => setState({ kind: "ready", source }),
      (e: unknown) => setState({ kind: "error", message: errorText(e) }),
    );
  }

  useEffect(load, [refresh]);

  async function run(task: () => Promise<ImportReport>) {
    setBusy(true);
    setMessage(null);
    try {
      await task(); // báo cáo hiện ở khung "Lần nhập gần nhất" sau khi tải lại
      onImported();
      load();
    } catch (e) {
      setMessage({ ok: false, text: errorText(e) });
    } finally {
      setBusy(false);
    }
  }

  async function choose() {
    const picked = await open({
      multiple: false,
      directory: false,
      title: "Chọn file Excel caption",
      filters: [{ name: "Bảng tính", extensions: ["xlsx", "xls", "ods"] }],
    });
    if (typeof picked === "string") await run(() => api.excelChoose(picked));
  }

  async function template() {
    setMessage(null);
    try {
      const path = await api.excelSaveTemplate();
      setMessage({ ok: true, text: `Đã lưu file mẫu: ${path}` });
    } catch (e) {
      setMessage({ ok: false, text: errorText(e) });
    }
  }

  const report = state.kind === "ready" ? state.source.last_report : null;
  const path = state.kind === "ready" ? state.source.path : null;

  return (
    <section className="mt-4 rounded-card border border-line bg-surface p-4" aria-label="Nhập caption từ Excel">
      <div className="flex flex-wrap items-center gap-2">
        <h2 className="mr-auto font-semibold">Caption từ Excel</h2>
        <button className="min-h-11 rounded-lg border border-line px-3 text-sm font-semibold" onClick={() => void template()}>
          Tải file mẫu
        </button>
        {path && (
          <button className="min-h-11 rounded-lg border border-line px-3 text-sm font-semibold disabled:opacity-50" disabled={busy} onClick={() => void run(api.excelReimport)}>
            Nhập lại
          </button>
        )}
        <button className="min-h-11 rounded-lg bg-brand px-3 text-sm font-semibold text-white disabled:opacity-50" disabled={busy} onClick={() => void choose()}>
          {path ? "Đổi file…" : "Chọn file Excel…"}
        </button>
      </div>

      {state.kind === "loading" && <p className="mt-2 text-sm text-mute">Đang đọc cài đặt…</p>}
      {state.kind === "error" && (
        <p role="alert" className="mt-2 text-sm text-bad">
          Không đọc được cài đặt Excel: {state.message}
        </p>
      )}
      {state.kind === "ready" && !path && (
        <p className="mt-2 text-sm text-mute">
          Chưa chọn file. Tải file mẫu, điền tên video và caption, rồi chọn file đó. Phần mềm tự nhập lại khi bạn sửa file.
        </p>
      )}
      {path && (
        <p className="mt-2 break-all text-sm">
          <span className="text-mute">File: </span>
          {displayPath(path)}
        </p>
      )}
      {busy && <p className="mt-2 text-sm text-mute">Đang nhập…</p>}
      {message && (
        <p role={message.ok ? "status" : "alert"} className={message.ok ? "mt-2 text-sm text-ok" : "mt-2 text-sm text-bad"}>
          {message.text}
        </p>
      )}
      {report && <ReportView report={report} />}
    </section>
  );
}

function summary(r: ImportReport): string {
  return `Đã nhập ${r.rows} dòng: ${r.created} bài mới, ${r.updated} bài cập nhật, ${r.unchanged} không đổi.`;
}

export function ReportView({ report }: { report: ImportReport }) {
  return (
    <div className="mt-3 text-sm">
      <p className="text-mute">
        Lần nhập gần nhất {shortTime(report.imported_at)} ({report.file_name}). {summary(report)}
      </p>
      {report.missing_videos.length > 0 && (
        <div className="mt-2 rounded-lg bg-warn-soft p-3">
          <p className="font-semibold">Không tìm thấy {report.missing_videos.length} video trong Thư mục video:</p>
          <ul className="mt-1 list-disc pl-5">
            {report.missing_videos.slice(0, 10).map((name) => (
              <li key={name}>{name}</li>
            ))}
          </ul>
          {report.missing_videos.length > 10 && <p className="mt-1">…và {report.missing_videos.length - 10} video khác.</p>}
          <p className="mt-1">Kiểm tra tên trong cột Tên video, hoặc quét lại ở tab Thư mục video.</p>
        </div>
      )}
      {report.notes.length > 0 && (
        <ul className="mt-2 list-disc pl-5 text-mute">
          {report.notes.slice(0, 10).map((n) => (
            <li key={`${n.row}-${n.message}`}>
              Dòng {n.row}: {n.message}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
