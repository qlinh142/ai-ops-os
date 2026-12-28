import { shortTime, type AutoReport, type DriveSyncReport, type ImportReport } from "../lib/api";

/** Báo cáo của Nguồn nội dung (tách từ ExcelPanel và DrivePanel cũ khi gộp hai khung ở 0.0.32). */

function summary(r: ImportReport): string {
  const parts = [`${r.created} bài mới`];
  if (r.updated > 0) parts.push(`${r.updated} bài cập nhật`);
  if (r.unchanged > 0) parts.push(`${r.unchanged} không đổi`);
  if (r.rescheduled) parts.push(`${r.rescheduled} bài đã lên lịch được cập nhật theo file`);
  if (r.marked_done) parts.push(`${r.marked_done} dòng ghi "Đã đăng" bỏ qua`);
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

/** Kết quả chế độ tự động: bài đăng ngay, bài tự xếp, ô "Đã đăng" đã ghi. */
export function AutoView({ auto }: { auto: AutoReport }) {
  const stuck = auto.stuck ?? [];
  const tiktok = auto.tiktok_queued ?? [];
  const nothing = auto.posted_now.length === 0 && auto.planned.length === 0 && !auto.moved && !auto.written && auto.errors.length === 0 && !auto.write_error && stuck.length === 0;
  return (
    <div className="mt-2 rounded-lg bg-info-soft p-3">
      <p className="font-semibold">Tự động theo cột Trạng thái</p>
      {nothing && <p className="text-mute">Không có bài mới cần đăng hay xếp lịch.</p>}
      {auto.posted_now.length > 0 && <p className="text-ok">Đăng ngay {auto.posted_now.length} bài: {auto.posted_now.join(", ")}.</p>}
      {tiktok.length > 0 && (
        <p>Đang gửi {tiktok.length} bài vào hộp thư TikTok: {tiktok.join(", ")}. Xem tiến độ ở Hàng đợi.</p>
      )}
      {auto.planned.length > 0 && (
        <details>
          <summary className="cursor-pointer underline">Tự xếp lịch {auto.planned.length} bài</summary>
          <ul className="mt-1 list-disc pl-5">
            {auto.planned.map((p) => {
              const [name, at] = p.split(" → ");
              return <li key={p}>{name}: {at ? shortTime(at) : ""}</li>;
            })}
          </ul>
        </details>
      )}
      {auto.moved ? <p>Dời {auto.moved} bài "Lên lịch" ra xa bài "Đăng ngay" (cách ít nhất 3 tiếng).</p> : null}
      {auto.written ? <p className="text-ok">Đã ghi "Đã đăng" vào {auto.written} dòng trong Sheet.</p> : null}
      {auto.write_error && <p role="alert" className="text-warn">Chưa ghi được "Đã đăng" vào Sheet: {auto.write_error}.</p>}
      {stuck.length > 0 && (
        <div role="alert" className="mt-1 text-warn">
          <p className="font-semibold">{stuck.length} bài "Đăng ngay" đã đăng nhưng còn nền tảng chưa lên (chưa ghi "Đã đăng" vào Sheet):</p>
          <ul className="list-disc pl-5">
            {stuck.map((s) => (
              <li key={s}>{s}</li>
            ))}
          </ul>
          <p>Vào Hàng đợi, sửa lỗi (thường là Tài khoản → Kết nối lại) rồi bấm Đăng lại ngay. Phần mềm không tự đăng lại để tránh đăng trùng.</p>
        </div>
      )}
      {auto.errors.length > 0 && (
        <details>
          <summary className="cursor-pointer text-warn underline">{auto.errors.length} bài chưa đặt được, xem lý do</summary>
          <ul className="mt-1 list-disc pl-5">
            {auto.errors.map((e) => (
              <li key={e}>{e}</li>
            ))}
          </ul>
        </details>
      )}
    </div>
  );
}

/** Số lần liên tiếp không tải thêm được video nào thì thôi tự tải (khớp RETRY_DELAYS_MIN trong lõi). */
const MAX_RETRY = 4;

export function SyncView({ report, retryAt, retryRound, auto }: { report: DriveSyncReport; retryAt: string | null; retryRound: number; auto: boolean }) {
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
      {report.auto && <AutoView auto={report.auto} />}
      <ReportView report={report.import} title={false} />
    </div>
  );
}
