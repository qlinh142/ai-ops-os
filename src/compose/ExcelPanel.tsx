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
      const dir = await open({ directory: true, multiple: false, title: "Chọn thư mục lưu file mẫu" });
      if (typeof dir !== "string") return;
      const path = await api.excelSaveTemplate(dir);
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
      <details className="mt-2 text-sm">
        <summary className="cursor-pointer font-semibold text-brand">Quy tắc để không đăng trùng</summary>
        <ol className="mt-1 list-decimal space-y-1 pl-5 text-mute">
          <li>
            <b>Bắt buộc:</b> luôn điền cột Link video (link Google Drive). Phần mềm khớp theo link, tên file đặt thế nào cũng không lỗi và không gây đăng trùng.
          </li>
          <li>Mỗi video chỉ một dòng. Muốn đăng lại video cũ thì tạo bài tay ở Nội dung.</li>
          <li>Giữ nguyên dòng video đã đăng. Bài đã lên lịch nhưng chưa đăng: sửa trong file là phần mềm cập nhật (giữ giờ, trừ khi đổi cột Giờ đăng). Bài đã đăng thì bỏ qua, kể cả bản đổi tên hay chép thêm.</li>
          <li>Caption mỗi dòng viết khác nhau, nhất là dòng đầu. Phần mềm cảnh báo caption giống hệt dòng khác hoặc bài đã đăng.</li>
        </ol>
      </details>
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
  const parts = [`${r.created} bài mới`];
  if (r.updated > 0) parts.push(`${r.updated} bài cập nhật`);
  if (r.unchanged > 0) parts.push(`${r.unchanged} không đổi`);
  if (r.rescheduled) parts.push(`${r.rescheduled} bài đã lên lịch được cập nhật theo file`);
  if (r.already_posted) parts.push(`${r.already_posted} bỏ qua vì video đã đăng hoặc đang đăng (chống đăng trùng)`);
  return `Đọc ${r.rows} dòng: ${parts.join(", ")}.`;
}

/** Báo cáo nhập gọn: một dòng tóm tắt, chi tiết từng dòng gập lại để màn hình không rối. */
export function ReportView({ report, title = true }: { report: ImportReport; title?: boolean }) {
  const missing = report.missing_videos;
  const issues = missing.length + report.notes.length;
  return (
    <div className="mt-3 text-sm">
      <p className="text-mute">
        {title && <>Lần nhập gần nhất {shortTime(report.imported_at)} ({report.file_name}). </>}
        {summary(report)}
        {missing.length > 0 && <> {missing.length} dòng chưa có video trên máy.</>}
      </p>
      {report.conflicts ? (
        <p role="status" className="mt-1 rounded-lg bg-warn-soft p-2 text-warn">
          {report.conflicts} bài cần chọn phiên bản: bạn đã sửa trong phần mềm và file cũng đổi. Bài đang giữ bản trong phần mềm. Chọn ở màn Lịch đăng bài, khối Cần xử lý.
        </p>
      ) : null}
      {issues > 0 && (
        <details className="mt-1">
          <summary className="cursor-pointer text-mute underline">Xem {issues} dòng cần kiểm tra</summary>
          {missing.length > 0 && (
            <div className="mt-2">
              <p className="font-semibold">Chưa có video (chưa tải về, hoặc tên trong Excel khác tên file):</p>
              <ul className="mt-1 list-disc pl-5">
                {missing.map((name) => (
                  <li key={name}>{name}</li>
                ))}
              </ul>
            </div>
          )}
          {report.notes.length > 0 && (
            <ul className="mt-2 list-disc pl-5 text-mute">
              {report.notes.map((n) => (
                <li key={`${n.row}-${n.message}`}>
                  Dòng {n.row}: {n.message}
                </li>
              ))}
            </ul>
          )}
        </details>
      )}
    </div>
  );
}
