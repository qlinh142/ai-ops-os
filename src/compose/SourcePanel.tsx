import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useRef, useState } from "react";

import { api, displayPath, errorText, shortTime, type DriveProgress, type DriveView, type ExcelSource, type ImportReport } from "../lib/api";
import { ReportView, SyncView } from "./SourceReport";

type Load = { kind: "loading" } | { kind: "error"; message: string } | { kind: "ready"; excel: ExcelSource; drive: DriveView };
type Msg = { ok: boolean; text: string } | null;

const sheetLink = (id: string | null) => (id ? `https://docs.google.com/spreadsheets/d/${id}/edit` : "");
const folderLink = (id: string | null) => (id ? `https://drive.google.com/drive/folders/${id}` : "");
const fileName = (p: string) => p.split(/[\\/]/).pop() ?? p;

function progressText(p: DriveProgress | null): string {
  if (!p) return "Đang bắt đầu…";
  if (p.stage === "doc_sheet") return "Đang đọc file caption…";
  if (p.stage === "doc_thu_muc") return "Đang xem thư mục Drive…";
  if (p.stage === "cho_google") return `Google đang giới hạn lượt tải, chờ ${p.bytes} giây (video ${p.index}/${p.total})…`;
  const pct = p.size > 0 ? Math.floor((p.bytes / p.size) * 100) : 0;
  return `Đang tải video ${p.index}/${p.total}: ${p.file_name} (${pct}%)`;
}

/** Báo cáo nhập mới nhất giữa lần nhập file (không tải video) và lần đồng bộ Drive. */
function latest(excel: ExcelSource, drive: DriveView): { at: string; report: ImportReport; viaDrive: boolean } | null {
  const a = excel.last_report ? { at: excel.last_report.imported_at, report: excel.last_report, viaDrive: false } : null;
  const b = drive.last_report ? { at: drive.last_report.synced_at, report: drive.last_report.import, viaDrive: true } : null;
  if (!a) return b;
  if (!b) return a;
  return Date.parse(b.at) >= Date.parse(a.at) ? b : a;
}

/**
 * 0.0.32 Nguồn nội dung: một khung duy nhất thay cho hai khung "Caption từ Excel" và "Caption và video từ Google Drive"
 * (trùng việc nhau). Luồng: 1 khóa API Google → 2 file caption (Excel trên máy hoặc link Google Sheet) → 3 thư mục
 * video tải về → 4 tự tải tiếp. Có khóa API thì mọi lần nhập đều đọc caption và tải video còn thiếu.
 * Mọi việc đọc file, tải video, chống trùng nằm ở lõi; ở đây chỉ gọi lệnh và hiển thị.
 */
export function SourcePanel({ onImported }: { onImported: () => void }) {
  const [load, setLoad] = useState<Load>({ kind: "loading" });
  const [details, setDetails] = useState(false);
  /** Danh sách mở ngay dưới dòng tóm tắt khi bấm vào số "thiếu video" hoặc "cần kiểm tra". */
  const [peek, setPeek] = useState<"missing" | "checks" | null>(null);
  const [busy, setBusy] = useState(false);
  const [progress, setProgress] = useState<DriveProgress | null>(null);
  const [stopping, setStopping] = useState<"pause" | "cancel" | null>(null);
  const [msg, setMsg] = useState<Msg>(null);
  const [key, setKey] = useState("");
  const [editKey, setEditKey] = useState(false);
  const [sheet, setSheet] = useState("");
  const [scanAt, setScanAt] = useState("07:00");
  const [folder, setFolder] = useState("");
  /** Lần đầu đồng bộ (chưa chọn thư mục, chưa đồng bộ lần nào): hỏi lưu video ở đâu trước. */
  const [askDir, setAskDir] = useState(false);
  const [driveRun, setDriveRun] = useState(false);
  const timer = useRef<number | undefined>(undefined);

  function reload() {
    Promise.all([api.excelSource(), api.driveGet()]).then(
      ([excel, drive]) => {
        setLoad({ kind: "ready", excel, drive });
        setSheet(sheetLink(drive.sheet_id));
        setFolder(folderLink(drive.folder_id));
        if (drive.daily_scan_time) setScanAt(drive.daily_scan_time);
      },
      (e: unknown) => setLoad({ kind: "error", message: errorText(e) }),
    );
  }
  useEffect(() => {
    reload();
    return () => window.clearInterval(timer.current);
  }, []);

  const running = load.kind === "ready" && load.drive.running;
  // Đồng bộ đang chạy nền (tự tải tiếp khi Google hết chặn): vẫn hiện tiến độ, xong thì đọc lại báo cáo.
  useEffect(() => {
    if (!running || busy) return;
    const id = window.setInterval(() => {
      api.driveProgress().then(setProgress, () => undefined);
      api.driveGet().then((drive) => {
        if (!drive.running) {
          setStopping(null);
          reload();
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
  const hasFile = drive.sheet_id !== null || excel.path !== null || drive.folder_id !== null;
  const file = drive.sheet_id ? "Google Sheet" : excel.path ? fileName(excel.path) : drive.folder_id ? "file caption mới nhất trong thư mục Drive" : null;
  // Đọc được Google: đã đăng nhập Google, hoặc còn khóa API kiểu cũ.
  const canRead = drive.google_email !== null || drive.has_api_key;
  const viaDrive = canRead && hasFile;
  const last = latest(excel, drive);
  const r = last?.report;
  const checks = r ? r.missing_videos.length + r.notes.length : 0;
  const blocked = drive.last_report?.retry_later ?? 0;
  const setup = !canRead || !hasFile;
  const showDetails = details || setup;
  const linksChanged = sheet !== sheetLink(drive.sheet_id) || folder !== folderLink(drive.folder_id);
  const working = busy || running;

  /** Đọc file caption; có khóa API thì tải luôn video còn thiếu. */
  async function sync(skipAsk = false, forceDrive = false) {
    const drv = viaDrive || forceDrive;
    if (drv && !skipAsk && !drive.custom_download_dir && !drive.last_report) {
      setAskDir(true);
      return;
    }
    setAskDir(false);
    setDriveRun(drv);
    setBusy(true);
    setMsg(null);
    setStopping(null);
    setProgress(null);
    try {
      if (drv) {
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

  async function act(task: () => Promise<unknown>, ok: string) {
    setMsg(null);
    try {
      await task();
      setMsg({ ok: true, text: ok });
      reload();
    } catch (e) {
      setMsg({ ok: false, text: errorText(e) });
    }
  }

  async function chooseExcel() {
    const picked = await open({
      multiple: false,
      directory: false,
      title: "Chọn file Excel caption",
      filters: [{ name: "Bảng tính", extensions: ["xlsx", "xls", "ods"] }],
    });
    if (typeof picked !== "string") return;
    setBusy(true);
    setMsg(null);
    try {
      // Link Sheet được ưu tiên ở lõi: chọn file trên máy thì bỏ link Sheet để không đọc nhầm nguồn.
      if (drive.sheet_id) await api.driveSetSource("", folderLink(drive.folder_id));
      await api.excelChoose(picked);
      onImported();
    } catch (e) {
      setMsg({ ok: false, text: errorText(e) });
      setBusy(false);
      reload();
      return;
    }
    setBusy(false);
    // Đọc được Google: đọc lại và tải video còn thiếu ngay, không bắt bấm thêm.
    if (canRead) {
      const fresh = await api.driveGet().catch(() => drive);
      setLoad({ kind: "ready", excel, drive: fresh });
      await syncAfterChoose(fresh);
    } else {
      reload();
    }
  }

  async function syncAfterChoose(fresh: DriveView) {
    if (!fresh.custom_download_dir && !fresh.last_report) {
      reload();
      setAskDir(true);
      return;
    }
    await sync(true, true);
  }

  async function chooseDir(): Promise<boolean> {
    const picked = await open({ directory: true, multiple: false, title: "Chọn thư mục lưu video tải từ Drive" });
    if (typeof picked !== "string") return false;
    await act(() => api.driveSetDownloadDir(picked), "Đã đổi thư mục tải về. Video đã tải ở thư mục cũ vẫn dùng được, không tải lại.");
    return true;
  }

  const step = "grid gap-2 border-t border-line pt-3";
  const num = (n: number, done: boolean) => (
    <span className={`mr-2 inline-flex h-6 w-6 items-center justify-center rounded-full text-xs font-bold ${done ? "bg-ok-soft text-ok" : "bg-line text-ink"}`}>{done ? "✓" : n}</span>
  );

  return (
    <section className="rounded-card border border-line bg-surface p-4 text-sm" aria-label="Nguồn nội dung">
      <div className="flex flex-wrap items-center gap-2">
        <h2 className="mr-auto text-base font-semibold">Nguồn nội dung</h2>
        {hasFile && (
          <button
            className="min-h-11 rounded-lg bg-brand px-4 font-semibold text-white disabled:opacity-50"
            disabled={working || linksChanged}
            onClick={() => void sync()}
            title={viaDrive ? "Đọc lại file caption, tải video còn thiếu từ Google Drive, cập nhật bài nháp" : "Đọc lại file Excel, cập nhật bài nháp"}
          >
            Đồng bộ ngay
          </button>
        )}
        {!setup && (
          <button className="min-h-11 rounded-lg border border-line px-3 font-semibold" aria-expanded={showDetails} onClick={() => setDetails(!details)}>
            {showDetails ? "Thu gọn" : "Cài đặt"}
          </button>
        )}
      </div>

      {hasFile && (
        <div className="mt-2 grid gap-1">
          <p>
            <span className="text-mute">File: </span>
            <b className="break-all">{file}</b>
            <span className="text-mute"> · Tải video từ Drive: </span>
            {canRead ? <span className="font-semibold text-ok">✓ Bật</span> : <span className="text-warn">chưa đăng nhập Google (bước 1)</span>}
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
              {r.missing_videos.length ? (
                <button className="underline decoration-dotted" aria-expanded={peek === "missing"} onClick={() => setPeek(peek === "missing" ? null : "missing")}>
                  <b className="text-warn">{r.missing_videos.length}</b> thiếu video
                </button>
              ) : (
                <>
                  <b className="text-ink">0</b> thiếu video
                </>
              )}{" "}
              ·{" "}
              {checks ? (
                <button className="underline decoration-dotted" aria-expanded={peek === "checks"} onClick={() => setPeek(peek === "checks" ? null : "checks")}>
                  <b className="text-warn">{checks}</b> cần kiểm tra
                </button>
              ) : (
                <>
                  <b className="text-ink">0</b> cần kiểm tra
                </>
              )}
              {r.conflicts ? (
                <>
                  {" "}
                  · <b className="text-warn">{r.conflicts}</b> cần chọn phiên bản (ở Lịch đăng → Cần xử lý)
                </>
              ) : null}
            </p>
          )}
          {r && peek && (
            <div role="region" aria-label={peek === "missing" ? "Dòng thiếu video" : "Dòng cần kiểm tra"} className="rounded-lg bg-warn-soft p-3 text-sm">
              <div className="flex items-start justify-between gap-2">
                <p className="font-semibold">{peek === "missing" ? "Dòng chưa có video trên máy" : "Dòng cần kiểm tra"}</p>
                <button className="text-mute underline" onClick={() => setPeek(null)}>
                  Đóng
                </button>
              </div>
              {r.missing_videos.length > 0 && (
                <>
                  {peek === "checks" && <p className="mt-1 font-semibold">Chưa có video (chưa tải về, hoặc tên trong file khác tên video):</p>}
                  <ul className="mt-1 list-disc pl-5">
                    {r.missing_videos.map((name) => (
                      <li key={name}>{name}</li>
                    ))}
                  </ul>
                  {(drive.last_report?.download_errors.length ?? 0) > 0 && (
                    <ul className="mt-1 list-disc pl-5 text-warn">
                      {drive.last_report?.download_errors.map((e) => (
                        <li key={e}>{e}</li>
                      ))}
                    </ul>
                  )}
                </>
              )}
              {peek === "checks" && r.notes.length > 0 && (
                <ul className="mt-2 list-disc pl-5 text-mute">
                  {r.notes.map((n) => (
                    <li key={`${n.row}-${n.message}`}>
                      Dòng {n.row}: {n.message}
                    </li>
                  ))}
                </ul>
              )}
            </div>
          )}
          {blocked > 0 && (
            <p className="text-warn">
              Google tạm chặn {blocked} video.{" "}
              {drive.retry_at && drive.auto_retry ? `Tự tải tiếp lúc ${shortTime(drive.retry_at)}.` : "Bấm Đồng bộ ngay để thử lại."}
            </p>
          )}
        </div>
      )}

      {askDir && (
        <div role="dialog" aria-label="Chọn nơi lưu video" className="mt-3 grid gap-2 rounded-lg border border-line p-3">
          <p className="font-semibold">Lưu video tải từ Drive ở đâu?</p>
          <p className="text-mute">
            Phần mềm xem thư mục này trước: video nào đã có (trùng tên và dung lượng với file trên Drive) thì dùng luôn, không tải lại. Nếu đã tự tải video về máy, chọn đúng
            thư mục đó.
          </p>
          <p className="break-all">Mặc định: {displayPath(drive.download_dir)}</p>
          <div className="flex flex-wrap gap-2">
            <button
              className="min-h-11 rounded-lg bg-brand px-3 font-semibold text-white"
              onClick={() => {
                void chooseDir().then((ok) => {
                  if (ok) void sync(true, canRead);
                });
              }}
            >
              Chọn thư mục…
            </button>
            <button className="min-h-11 rounded-lg border border-line px-3 font-semibold" onClick={() => void sync(true, canRead)}>
              Dùng thư mục mặc định
            </button>
            <button className="min-h-11 rounded-lg px-3 underline" onClick={() => setAskDir(false)}>
              Huỷ
            </button>
          </div>
        </div>
      )}

      {working && (
        <div className="mt-2 flex flex-wrap items-center gap-2">
          <p role="status" className="mr-auto">
            {stopping === "pause"
              ? "Đang tải nốt video này rồi dừng…"
              : stopping === "cancel"
                ? "Đang dừng…"
                : driveRun || running
                  ? `${running && !busy ? "Tự tải lại video bị Google chặn. " : ""}${progressText(progress)}`
                  : "Đang đọc file…"}
          </p>
          {((busy && driveRun) || running) && (
            <>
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
        <div className="mt-3 grid gap-3">
          {setup && <p className="text-mute">Làm lần lượt 4 bước. Xong bước 2 là phần mềm đọc caption, tạo bài nháp và tải video về máy.</p>}

          <div className={step}>
            <p className="font-semibold">
              {num(1, canRead)}Đăng nhập Google <span className="font-normal text-mute">(để đọc Google Sheet và tải video Drive)</span>
            </p>
            {drive.google_email ? (
              <p>
                <span className="text-ok">✓ Đã đăng nhập: </span>
                <b className="break-all">{drive.google_email}</b>{" "}
                <button className="underline" disabled={working} onClick={() => void act(() => api.driveGoogleLogout(), "Đã đăng xuất Google khỏi Nguồn nội dung.")}>
                  Đăng xuất
                </button>
              </p>
            ) : (
              <>
                <div className="flex flex-wrap items-center gap-2">
                  <button
                    className="min-h-11 rounded-lg bg-brand px-3 font-semibold text-white disabled:opacity-50"
                    disabled={working}
                    onClick={() =>
                      void (async () => {
                        setBusy(true);
                        await act(async () => {
                          setMsg({ ok: true, text: "Đang mở trình duyệt. Đăng nhập Google rồi bấm Cho phép, sau đó quay lại đây." });
                          await api.driveGoogleLogin();
                        }, "Đã đăng nhập Google.");
                        setBusy(false);
                      })()
                    }
                  >
                    Đăng nhập Google
                  </button>
                  <span className="text-mute">Phần mềm xin quyền xem Drive (không sửa hay xóa file Drive) và quyền sửa Google Sheet để ghi "Đã đăng" vào cột Trạng thái.</span>
                </div>
                {drive.has_api_key && !editKey && (
                  <p className="text-mute">
                    Đang dùng khóa API (chỉ đọc được file công khai).{" "}
                    <button className="underline" onClick={() => setEditKey(true)}>
                      Đổi khóa
                    </button>
                  </p>
                )}
                {!drive.has_api_key && !editKey && (
                  <p>
                    <button className="text-mute underline" onClick={() => setEditKey(true)}>
                      Dùng khóa API thay cho đăng nhập
                    </button>
                  </p>
                )}
                {editKey && (
                  <div className="flex gap-2">
                    <input
                      type="password"
                      autoComplete="off"
                      aria-label="Khóa API Google"
                      className="min-h-11 flex-1 rounded-lg border border-line px-3"
                      value={key}
                      onChange={(e) => setKey(e.target.value)}
                      placeholder="AIza…"
                    />
                    <button
                      className="min-h-11 rounded-lg border border-line px-3 font-semibold disabled:opacity-50"
                      disabled={key.trim() === ""}
                      onClick={() =>
                        void act(async () => {
                          await api.driveSetApiKey(key);
                          setKey("");
                          setEditKey(false);
                        }, "Đã lưu khóa API vào Windows Credential Manager.")
                      }
                    >
                      Lưu khóa
                    </button>
                  </div>
                )}
              </>
            )}
          </div>

          <div className={step}>
            <p className="font-semibold">{num(2, hasFile)}File caption</p>
            <p>
              <span className="text-mute">Đang dùng: </span>
              {drive.sheet_id ? "link Google Sheet bên dưới" : excel.path ? <span className="break-all">{displayPath(excel.path)}</span> : "chưa có"}
            </p>
            <div className="flex flex-wrap items-center gap-2">
              <button className="min-h-11 rounded-lg bg-brand px-3 font-semibold text-white disabled:opacity-50" disabled={working} onClick={() => void chooseExcel()}>
                {excel.path && !drive.sheet_id ? "Đổi file Excel…" : "Chọn file Excel trên máy…"}
              </button>
              <span className="text-mute">hoặc dán link Google Sheet:</span>
            </div>
            <div className="flex gap-2">
              <input
                aria-label="Link Google Sheet"
                className="min-h-11 flex-1 rounded-lg border border-line px-3"
                value={sheet}
                onChange={(e) => setSheet(e.target.value)}
                placeholder="https://docs.google.com/spreadsheets/d/…"
              />
              {linksChanged && (
                <button
                  className="min-h-11 rounded-lg border border-line px-3 font-semibold"
                  onClick={() => void act(() => api.driveSetSource(sheet, folder), sheet.trim() ? "Đã lưu link. Bấm Đồng bộ ngay để đọc." : "Đã bỏ link Sheet.")}
                >
                  Lưu link
                </button>
              )}
            </div>
            <p className="text-mute">
              Cột cần có: <b>Caption</b> và <b>Link video</b> (link Google Drive mà tài khoản Google đã đăng nhập xem được; nếu dùng khóa API thì file phải để “Bất kỳ ai có đường liên kết”). Cột thêm nếu muốn: Tên video, Hashtag, Tiêu đề YouTube,
              Nền tảng, Giờ đăng (dạng 07/12/2026 08:30), Trạng thái (“Đăng ngay”, “Lên lịch”, “Đã đăng” hoặc để trống; dùng với chế độ tự đăng ở bước 4). Ghi chú (không bắt buộc; phần mềm ghi kết quả gửi TikTok vào đây, không đè chữ bạn tự viết). Dòng tiêu đề là dòng đầu có chữ “Caption”.
            </p>
            <details>
              <summary className="cursor-pointer text-mute underline">Quy tắc để không đăng trùng</summary>
              <ol className="mt-1 list-decimal space-y-1 pl-5 text-mute">
                <li>
                  <b>Bắt buộc:</b> luôn điền cột Link video. Phần mềm khớp theo link, tên file đặt thế nào cũng không gây đăng trùng.
                </li>
                <li>Mỗi video chỉ một dòng. Muốn đăng lại video cũ thì tạo bài tay ở Nội dung.</li>
                <li>Giữ nguyên dòng video đã đăng. Bài đã lên lịch nhưng chưa đăng: sửa trong file là phần mềm cập nhật (giữ giờ, trừ khi đổi cột Giờ đăng). Bài đã đăng thì bỏ qua.</li>
                <li>Caption mỗi dòng viết khác nhau, nhất là dòng đầu. Phần mềm cảnh báo caption giống hệt dòng khác hoặc bài đã đăng.</li>
              </ol>
            </details>
            <details open={!!drive.folder_id}>
              <summary className="cursor-pointer text-mute underline">Nâng cao: link thư mục video trên Drive</summary>
              <div className="mt-2 grid gap-1">
                <input
                  aria-label="Link thư mục video trên Drive"
                  className="min-h-11 rounded-lg border border-line px-3"
                  value={folder}
                  onChange={(e) => setFolder(e.target.value)}
                  placeholder="https://drive.google.com/drive/folders/…"
                />
                <span className="text-mute">Chỉ cần khi có dòng không có link video: phần mềm tìm video theo cột Tên video trong thư mục này. Đổi xong bấm Lưu link ở trên.</span>
              </div>
            </details>
          </div>

          <div className={step}>
            <p className="font-semibold">{num(3, true)}Thư mục video tải về</p>
            <div className="flex flex-wrap items-center gap-2">
              <button
                className="mr-auto break-all text-left underline"
                title="Mở thư mục trong File Explorer"
                onClick={() => {
                  api.driveOpenDir().catch((e: unknown) => setMsg({ ok: false, text: errorText(e) }));
                }}
              >
                {displayPath(drive.download_dir)}
              </button>
              <button
                className="min-h-11 rounded-lg border border-line px-3 font-semibold disabled:opacity-50"
                disabled={working}
                onClick={() => void chooseDir()}
                title="Video có sẵn trong thư mục mới (trùng tên và dung lượng) sẽ được dùng luôn, không tải lại"
              >
                Đổi thư mục…
              </button>
              {drive.custom_download_dir && (
                <button className="min-h-11 rounded-lg px-3 underline disabled:opacity-50" disabled={working} onClick={() => void act(() => api.driveSetDownloadDir(""), "Đã về thư mục mặc định.")}>
                  Về mặc định
                </button>
              )}
            </div>
            <p className="text-mute">Thư mục này tự có trong Kho video. Video đã có (trùng tên và dung lượng) không tải lại.</p>
          </div>

          <div className={step}>
            <p className="font-semibold">{num(4, drive.auto_retry || drive.daily_scan_time !== null || drive.sheet_auto)}Tự động</p>
            <label className="flex min-h-11 items-start gap-2 rounded-lg border border-line p-3">
              <input
                type="checkbox"
                className="mt-0.5 h-5 w-5"
                checked={drive.sheet_auto}
                disabled={!canRead}
                onChange={(e) =>
                  void act(
                    () => api.driveSetSheetAuto(e.target.checked),
                    e.target.checked ? "Đã bật tự đăng theo cột Trạng thái. Phần mềm quét trong 1 phút tới." : "Đã tắt tự đăng theo cột Trạng thái.",
                  )
                }
              />
              <span>
                <b>Tự đăng theo cột "Trạng thái"</b> <span className="text-mute">(quét file 10 phút/lần)</span>
                <span className="mt-1 block text-mute">
                  Dòng ghi <b>Đăng ngay</b>: đăng ngay lên Facebook, Instagram, YouTube, và gửi video vào hộp thư TikTok nếu đã kết nối TikTok (bạn mở app TikTok để bấm Đăng; cột Nền tảng có ghi mà không có TikTok thì không gửi). Dòng ghi <b>Lên lịch</b>: tự xếp lên Instagram, YouTube vào khung giờ đăng,
                  tối đa 2 bài/ngày, cách bài khác ít nhất 3 tiếng. Cột Nền tảng của dòng có ghi thì theo cột đó. Video không hợp nền tảng nào thì bỏ nền tảng đó. Dòng để trống: chỉ tạo bài nháp, không tự đăng. Đăng xong trên mọi nền tảng thì phần mềm ghi <b>Đã đăng</b> vào cột
                  Trạng thái (chỉ với Google Sheet). Video đã đăng thì không bao giờ đăng lại.
                </span>
                {drive.sheet_auto && <span className="mt-1 block font-semibold text-warn">Đang bật: phần mềm tự đăng bài mà không hỏi lại. Máy phải bật và phần mềm phải mở (ẩn dưới khay cũng được).</span>}
                {!canRead && <span className="mt-1 block text-mute">Đăng nhập Google ở bước 1 để bật.</span>}
              </span>
            </label>
            <div className="flex flex-wrap items-center gap-2">
              <button
                className="min-h-11 rounded-lg border border-line px-3 font-semibold disabled:opacity-50"
                disabled={!drive.google_email || !drive.sheet_id || busy}
                onClick={() =>
                  void (async () => {
                    setBusy(true);
                    setMsg(null);
                    try {
                      const n = await api.driveMarkPosted();
                      setMsg({ ok: true, text: n > 0 ? `Đã ghi "Đã đăng" vào ${n} dòng trong Sheet.` : "Không có dòng nào cần ghi: các video đã đăng đều đã ghi rồi." });
                    } catch (e) {
                      setMsg({ ok: false, text: errorText(e) });
                    }
                    setBusy(false);
                  })()
                }
              >
                Ghi "Đã đăng" vào Sheet
              </button>
              <span className="text-mute">cho các video đã đăng xong (cả bài trong Lịch sử). Chỉ ghi cột Trạng thái, không đặt lịch hay đăng gì.</span>
            </div>
            <div className="flex flex-wrap items-center gap-2">
              <span>Quét lại nguồn mỗi ngày lúc</span>
              <input
                type="time"
                aria-label="Giờ quét mỗi ngày"
                className="min-h-11 rounded-lg border border-line px-3"
                value={scanAt}
                onChange={(e) => setScanAt(e.target.value)}
              />
              <button
                className="min-h-11 rounded-lg border border-line px-3 font-semibold disabled:opacity-50"
                disabled={scanAt === "" || scanAt === drive.daily_scan_time}
                onClick={() => void act(() => api.driveSetDailyScan(scanAt), `Đã đặt quét mỗi ngày lúc ${scanAt}.`)}
              >
                {drive.daily_scan_time ? "Đổi giờ" : "Bật"}
              </button>
              {drive.daily_scan_time && (
                <button className="underline" onClick={() => void act(() => api.driveSetDailyScan(""), "Đã tắt quét hằng ngày.")}>
                  Tắt
                </button>
              )}
            </div>
            <p className="text-mute">
              {drive.daily_scan_time ? (
                <>
                  <span className="font-semibold text-ok">✓ Đang bật lúc {drive.daily_scan_time}</span>
                  {drive.daily_scan_last && <> · lần gần nhất {shortTime(drive.daily_scan_last)}</>}.{" "}
                </>
              ) : (
                "Đang tắt. "
              )}
              Tới giờ, phần mềm đọc lại file caption, tạo hoặc cập nhật bài nháp và tải video còn thiếu (giống bấm Đồng bộ ngay). Không đăng bài nào. Máy tắt lúc tới giờ thì quét ngay khi mở lại.
            </p>
            <label className="flex min-h-11 items-center gap-2">
              <input
                type="checkbox"
                className="h-5 w-5"
                checked={drive.auto_retry}
                onChange={(e) => void act(() => api.driveSetAutoRetry(e.target.checked), e.target.checked ? "Đã bật tự tải tiếp." : "Đã tắt tự tải tiếp.")}
              />
              <span>
                Google chặn tạm thì tự tải tiếp <span className="text-mute">(chờ 15 phút mỗi đợt, tới khi tải hết; khi phần mềm đang mở, kể cả ẩn dưới khay)</span>
              </span>
            </label>
            <p className="text-mute">File Excel trên máy đổi nội dung thì phần mềm tự đọc lại caption trong vòng 10 phút. Video mới trong file được tải khi bấm Đồng bộ ngay hoặc tới giờ quét hằng ngày.</p>
          </div>
        </div>
      )}

      {last && (
        <div className="mt-2 border-t border-line pt-2">
          {last.viaDrive && drive.last_report ? (
            <SyncView report={drive.last_report} retryAt={drive.retry_at} retryRound={drive.retry_round} auto={drive.auto_retry} />
          ) : (
            <ReportView report={last.report} />
          )}
        </div>
      )}
    </section>
  );
}
