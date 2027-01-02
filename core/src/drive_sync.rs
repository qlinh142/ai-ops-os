//! Đồng bộ từ Google Drive công khai (0.0.7, ADR-B-13): đọc caption từ Google Sheet, tải video cần đăng
//! (theo link trong Sheet, hoặc tìm theo tên trong thư mục Drive) về thư mục kho trên máy, rồi nhập như Excel.
//!
//! Không giữ khóa DB khi gọi mạng: mỗi bước DB khóa ngắn. Lỗi một video không chặn video khác.
//! Mọi lời gọi Google đi qua trait `DriveApi` (bản thật ở `platforms::gdrive`), test dùng bản giả.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::clock::{now_iso, parse_iso, to_iso};
use crate::excel::{self, Grid, GridCell, ImportReport};
use crate::library;
use crate::platforms::gdrive::{self, DriveFile, Tab};
use crate::{CoreError, Result};

const MAX_LISTED: usize = 50;

/// Cổng gọi Google, để test thay bằng bản giả.
pub trait DriveApi {
    fn read_sheet(&self, sheet_id: &str) -> Result<Vec<Tab>>;
    fn file_info(&self, id: &str) -> Result<DriveFile>;
    /// Video `.mp4` và file caption (Sheet, .xlsx) trong thư mục và thư mục con.
    fn list_files(&self, folder_id: &str) -> Result<Vec<(String, DriveFile)>>;
    fn download(
        &self,
        file: &DriveFile,
        dest: &Path,
        on_progress: &mut dyn FnMut(u64, u64),
    ) -> Result<()>;
    /// Chờ trước khi thử lại khi Google giới hạn; thôi chờ ngay khi người dùng bấm Dừng.
    /// Bản giả trong test không chờ thật.
    /// Ghi ô vào Google Sheet (cột Trạng thái). Bản giả trong test ghi lại để kiểm.
    fn write_cells(&self, sheet_id: &str, cells: &[gdrive::CellWrite]) -> Result<()> {
        let _ = (sheet_id, cells);
        Err(CoreError::Invalid("không ghi được vào Sheet".into()))
    }
    fn pause(&self, secs: u64, stop: &Stop) {
        for _ in 0..secs {
            if stop.any() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    }
}

/// Người dùng dừng giữa chừng. `pause`: tải nốt video đang tải rồi dừng. `cancel`: cắt ngay video đang
/// tải (bỏ file tạm) và bỏ hẹn tự tải lại. Cả hai giữ video đã tải xong và vẫn nhập caption.
#[derive(Debug, Default)]
pub struct Stop {
    pub pause: AtomicBool,
    pub cancel: AtomicBool,
}

impl Stop {
    pub fn any(&self) -> bool {
        self.pause.load(Ordering::SeqCst) || self.cancel.load(Ordering::SeqCst)
    }
    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }
}

/// Google giới hạn số lần gọi: chờ lần lượt các khoảng này rồi thử lại cùng video. Hết lượt thì
/// dừng tải các video còn lại (gọi tiếp chỉ làm Google chặn lâu hơn); lần đồng bộ sau tải tiếp.
const RATE_LIMIT_WAITS: [u64; 3] = [20, 60, 120];

/// Bản thật: cách xác thực (token đăng nhập hoặc khóa API) lấy từ kho bí mật, không lưu ở đây lâu hơn một
/// lần đồng bộ.
pub struct Google {
    /// Trả cách xác thực còn hạn cho mỗi lần gọi (token đăng nhập được làm mới khi gần hết hạn, nên lần đồng
    /// bộ dài hơn một giờ vẫn chạy).
    pub auth: Box<dyn Fn() -> Result<gdrive::Auth> + Send + Sync>,
    /// Nút Dừng hẳn bật `stop.cancel` thì cắt ngay lần tải đang chạy.
    pub stop: std::sync::Arc<Stop>,
}

impl std::fmt::Debug for Google {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Google(khóa đã che)")
    }
}

impl DriveApi for Google {
    fn write_cells(&self, sheet_id: &str, cells: &[gdrive::CellWrite]) -> Result<()> {
        gdrive::write_cells(&(self.auth)()?, sheet_id, cells)
    }
    fn read_sheet(&self, sheet_id: &str) -> Result<Vec<Tab>> {
        gdrive::read_sheet(&(self.auth)()?, sheet_id)
    }
    fn file_info(&self, id: &str) -> Result<DriveFile> {
        gdrive::file_info(&(self.auth)()?, id)
    }
    fn list_files(&self, folder_id: &str) -> Result<Vec<(String, DriveFile)>> {
        gdrive::list_files(&(self.auth)()?, folder_id)
    }
    fn download(
        &self,
        file: &DriveFile,
        dest: &Path,
        on_progress: &mut dyn FnMut(u64, u64),
    ) -> Result<()> {
        gdrive::download(&(self.auth)()?, file, dest, &self.stop.cancel, on_progress)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncReport {
    pub synced_at: String,
    /// Tên các video vừa tải về.
    pub downloaded: Vec<String>,
    /// Video không tải được, kèm lý do.
    pub download_errors: Vec<String>,
    /// Google giới hạn số lần gọi nên dừng giữa chừng: còn bấy nhiêu video chưa tải, đồng bộ lại sau.
    #[serde(default)]
    pub paused: Option<usize>,
    /// Video đã có sẵn trên máy (trùng tên và dung lượng với file trên Drive), không tải lại.
    #[serde(default)]
    pub reused: Vec<String>,
    /// Người dùng bấm Tạm dừng hoặc Dừng hẳn: còn bấy nhiêu video chưa tải.
    #[serde(default)]
    pub stopped: Option<usize>,
    /// Là Dừng hẳn (không phải Tạm dừng).
    #[serde(default)]
    pub cancelled: bool,
    /// Số video bị Google chặn tạm thời (giới hạn lượt gọi hoặc file bị tải quá nhiều), sẽ tự thử lại.
    #[serde(default)]
    pub retry_later: usize,
    pub import: ImportReport,
    /// Chế độ tự động (cột Trạng thái): bài đăng ngay, bài tự xếp, ô "Đã đăng" đã ghi. `None` khi tắt.
    #[serde(default)]
    pub auto: Option<crate::sheet_auto::AutoReport>,
}

/// Tự đồng bộ lại khi còn video bị Google chặn. Lần nào tải thêm được video thì chờ lại từ đầu (15 phút),
/// cứ thế cho tới khi hết; chỉ giãn dần (1 giờ, 6 giờ, 24 giờ) khi liên tiếp không tải thêm được gì, và
/// thôi hẳn sau 4 lần như vậy.
pub const RETRY_DELAYS_MIN: [i64; 4] = [15, 60, 360, 1440];

#[derive(Debug, Clone, Serialize)]
pub struct DriveSource {
    pub sheet_id: Option<String>,
    pub folder_id: Option<String>,
    pub last_report: Option<SyncReport>,
    /// Tên file Excel trên máy đã chọn ở mục "Caption từ Excel" (dùng khi không dán link file caption).
    pub local_excel: Option<String>,
    /// Lần tự đồng bộ lại tiếp theo (UTC ISO), khi còn video bị Google chặn.
    pub retry_at: Option<String>,
    /// Số lần liên tiếp không tải thêm được video nào mà vẫn bị chặn (0 = không chờ gì).
    pub retry_round: u32,
    /// Người dùng bật tự tải tiếp khi Google hết chặn.
    pub auto_retry: bool,
    /// Giờ quét lại mỗi ngày ("HH:MM" giờ Việt Nam), `None` = tắt.
    pub daily_scan_time: Option<String>,
    /// Lần quét theo lịch gần nhất (UTC ISO).
    pub daily_scan_last: Option<String>,
}

/// Tiến độ cho giao diện: đang tải video thứ `index`/`total`, được `bytes`/`size`.
#[derive(Debug, Clone, Serialize)]
pub struct SyncProgress {
    pub stage: &'static str,
    pub file_name: String,
    pub index: usize,
    pub total: usize,
    pub bytes: u64,
    pub size: u64,
}

pub fn source(conn: &Connection) -> Result<DriveSource> {
    #[allow(clippy::type_complexity)]
    let (sheet_id, folder_id, report, local, retry_at, retry_round, auto_retry): (
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        u32,
        bool,
    ) = conn.query_row(
        "SELECT caption_sheet_id, video_drive_folder_id, drive_last_report, caption_excel_path,
                drive_retry_at, drive_retry_round, drive_auto_retry FROM settings WHERE id = 1",
        [],
        |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
            ))
        },
    )?;
    Ok(DriveSource {
        sheet_id,
        folder_id,
        last_report: report.and_then(|s| serde_json::from_str(&s).ok()),
        local_excel: local.filter(|p| !p.is_empty()).map(|p| {
            Path::new(&p)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or(p)
        }),
        retry_at,
        retry_round,
        auto_retry,
        daily_scan_time: conn.query_row(
            "SELECT daily_scan_time FROM settings WHERE id = 1",
            [],
            |r| r.get(0),
        )?,
        daily_scan_last: conn.query_row(
            "SELECT daily_scan_last FROM settings WHERE id = 1",
            [],
            |r| r.get(0),
        )?,
    })
}

/// Đọc "HH:MM" (00:00–23:59). Sai dạng trả `None`.
pub fn parse_hhmm(s: &str) -> Option<(u8, u8)> {
    let (h, m) = s.trim().split_once(':')?;
    if h.is_empty() || h.len() > 2 || m.len() != 2 {
        return None;
    }
    let (h, m): (u8, u8) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then_some((h, m))
}

/// Đặt giờ quét mỗi ngày. Chuỗi rỗng = tắt. Đặt giờ mới thì tính như vừa quét lúc này, để không quét
/// ngay một mốc đã qua trong ngày; lần đầu là mốc kế tiếp.
pub fn set_daily_scan(conn: &Connection, time: &str, now: time::OffsetDateTime) -> Result<()> {
    if time.trim().is_empty() {
        conn.execute(
            "UPDATE settings SET daily_scan_time = NULL WHERE id = 1",
            [],
        )?;
        return Ok(());
    }
    let (h, m) = parse_hhmm(time)
        .ok_or_else(|| CoreError::Invalid("giờ quét phải dạng HH:MM, ví dụ 07:30".into()))?;
    conn.execute(
        "UPDATE settings SET daily_scan_time = ?1, daily_scan_last = ?2 WHERE id = 1",
        (format!("{h:02}:{m:02}"), to_iso(now)),
    )?;
    Ok(())
}

/// Đã tới mốc quét hằng ngày mà chưa quét. Máy tắt qua mốc thì trả true ngay khi mở lại.
pub fn daily_scan_due(conn: &Connection, now: time::OffsetDateTime) -> Result<bool> {
    let (at, last): (Option<String>, Option<String>) = conn.query_row(
        "SELECT daily_scan_time, daily_scan_last FROM settings WHERE id = 1",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let Some(hm) = at.as_deref().and_then(parse_hhmm) else {
        return Ok(false);
    };
    let due = crate::backup::last_due_at(now, hm);
    Ok(last.and_then(|l| parse_iso(&l)).is_none_or(|l| l < due))
}

/// Ghi đã quét theo lịch (gọi trước khi quét, để lỗi không làm quét lặp mỗi phút).
pub fn mark_daily_scan(conn: &Connection, now: time::OffsetDateTime) -> Result<()> {
    conn.execute(
        "UPDATE settings SET daily_scan_last = ?1 WHERE id = 1",
        [to_iso(now)],
    )?;
    Ok(())
}

/// Bật/tắt tự tải tiếp khi Google hết chặn. Tắt thì giữ giờ hẹn để hiện, nhưng không tự chạy.
pub fn set_auto_retry(conn: &Connection, on: bool) -> Result<()> {
    conn.execute(
        "UPDATE settings SET drive_auto_retry = ?1 WHERE id = 1",
        [on],
    )?;
    Ok(())
}

/// Sau một lần đồng bộ: còn video bị chặn tạm thời thì hẹn lần tự thử lại, không thì xóa hẹn.
/// Người dùng bấm Dừng hẳn thì cũng xóa hẹn (họ tự quyết lúc nào đồng bộ tiếp). Tạm dừng thì giữ hẹn
/// cho video bị chặn như thường.
pub fn plan_retry(conn: &Connection, report: &SyncReport, now: time::OffsetDateTime) -> Result<()> {
    let prev: u32 = conn.query_row(
        "SELECT drive_retry_round FROM settings WHERE id = 1",
        [],
        |r| r.get(0),
    )?;
    let (at, round) = if report.retry_later == 0 || report.cancelled {
        (None, 0)
    } else {
        // Tải thêm được video: còn tiến triển, chờ lại từ mức ngắn nhất.
        let round = if report.downloaded.is_empty() {
            prev + 1
        } else {
            1
        };
        let at = RETRY_DELAYS_MIN
            .get(round as usize - 1)
            .map(|m| to_iso(now + time::Duration::minutes(*m)));
        (at, round.min(RETRY_DELAYS_MIN.len() as u32 + 1))
    };
    conn.execute(
        "UPDATE settings SET drive_retry_at = ?1, drive_retry_round = ?2 WHERE id = 1",
        (&at, round),
    )?;
    Ok(())
}

/// Đã tới giờ tự đồng bộ lại chưa (và người dùng có bật tự tải tiếp).
pub fn retry_due(conn: &Connection, now: time::OffsetDateTime) -> Result<bool> {
    let (at, on): (Option<String>, bool) = conn.query_row(
        "SELECT drive_retry_at, drive_auto_retry FROM settings WHERE id = 1",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    Ok(on && at.and_then(|a| parse_iso(&a)).is_some_and(|a| a <= now))
}

/// Thư mục người dùng chọn cho video tải từ Drive; `None` = dùng thư mục mặc định.
pub fn download_dir(conn: &Connection) -> Result<Option<String>> {
    let dir: Option<String> = conn.query_row(
        "SELECT drive_download_dir FROM settings WHERE id = 1",
        [],
        |r| r.get(0),
    )?;
    Ok(dir.filter(|d| !d.is_empty()))
}

/// Đổi thư mục tải về. Chuỗi rỗng = về mặc định. Thư mục phải là đường dẫn đầy đủ và đã có trên máy.
/// Video đã tải ở thư mục cũ vẫn nằm trong kho; lần đồng bộ sau không tải lại (tìm theo mã Drive).
pub fn set_download_dir(conn: &Connection, path: &str) -> Result<Option<String>> {
    let path = path.trim();
    let value = if path.is_empty() {
        None
    } else {
        let p = Path::new(path);
        if !p.is_absolute() {
            return Err(CoreError::Invalid(
                "cần đường dẫn đầy đủ tới thư mục".into(),
            ));
        }
        if !p.is_dir() {
            return Err(CoreError::NotFound(format!("thư mục {path}")));
        }
        Some(p.canonicalize()?.to_string_lossy().into_owned())
    };
    conn.execute(
        "UPDATE settings SET drive_download_dir = ?1 WHERE id = 1",
        [&value],
    )?;
    Ok(value)
}

/// Lưu link Sheet và link thư mục (để trống = bỏ). Chỉ nhận link Google hợp lệ.
pub fn set_source(conn: &Connection, sheet_link: &str, folder_link: &str) -> Result<DriveSource> {
    let parse = |link: &str, what: &str| -> Result<Option<String>> {
        let link = link.trim();
        if link.is_empty() {
            return Ok(None);
        }
        gdrive::file_id(link).map(Some).ok_or_else(|| {
            CoreError::Invalid(format!(
                "link {what} không phải link Google Drive/Sheets hợp lệ"
            ))
        })
    };
    let sheet = parse(sheet_link, "file caption")?;
    let folder = parse(folder_link, "thư mục video")?;
    if let Some(l) = Some(sheet_link.trim()).filter(|l| !l.is_empty()) {
        if !l.contains("docs.google.com/spreadsheets/") && !l.contains("/file/d/") {
            return Err(CoreError::Invalid(
                "link file caption phải là link Google Sheet hoặc link file .xlsx trên Drive"
                    .into(),
            ));
        }
    }
    if let Some(l) = Some(folder_link.trim()).filter(|l| !l.is_empty()) {
        if !l.contains("/folders/") {
            return Err(CoreError::Invalid(
                "link thư mục video phải là link thư mục Drive".into(),
            ));
        }
    }
    conn.execute(
        "UPDATE settings SET caption_sheet_id = ?1, video_drive_folder_id = ?2 WHERE id = 1",
        (&sheet, &folder),
    )?;
    source(conn)
}

/// Câu báo lỗi cho người dùng, bỏ tiền tố kỹ thuật.
pub fn plain(e: &CoreError) -> String {
    match e {
        CoreError::Invalid(s) | CoreError::NotFound(s) => s.clone(),
        other => other.to_string(),
    }
}

fn lock(db: &Mutex<Connection>) -> std::sync::MutexGuard<'_, Connection> {
    db.lock().unwrap_or_else(|p| p.into_inner())
}

fn tabs_to_grids(tabs: Vec<Tab>) -> Vec<Grid> {
    tabs.into_iter()
        .map(|t| Grid {
            name: t.title,
            rows: t
                .rows
                .into_iter()
                .map(|r| {
                    r.into_iter()
                        .map(|c| GridCell::text(&c.text, c.link))
                        .collect()
                })
                .collect(),
        })
        .collect()
}

fn same_name(a: &str, b: &str) -> bool {
    let strip = |s: &str| {
        let s = s.trim();
        if library::is_mp4_name(s) {
            s[..s.len() - 4].to_lowercase()
        } else {
            s.to_lowercase()
        }
    };
    strip(a) == strip(b)
}

fn in_edit(path: &str) -> bool {
    path.split('/').any(|seg| excel::fold(seg) == "edit")
}

/// Trong danh sách thư mục, chọn file trùng tên. Thư mục có thư mục con tên "Edit" thì chỉ lấy video
/// trong "Edit" (video thô ở "Source" không bao giờ bị tải nhầm); không có "Edit" thì lấy mọi nơi.
fn pick_by_name<'a>(listing: &'a [(String, DriveFile)], name: &str) -> Option<&'a DriveFile> {
    let only_edit = listing.iter().any(|(path, _)| in_edit(path));
    listing
        .iter()
        .filter(|(path, f)| same_name(&f.name, name) && (!only_edit || in_edit(path)))
        .map(|(_, f)| f)
        .next()
}

fn progress(stage: &'static str) -> SyncProgress {
    SyncProgress {
        stage,
        file_name: String::new(),
        index: 0,
        total: 0,
        bytes: 0,
        size: 0,
    }
}

/// Đọc caption: link Sheet riêng nếu có, không thì file caption sửa gần nhất trong thư mục
/// (Google Sheet hoặc .xlsx; ưu tiên file ở thư mục gốc). Trả tên file đã dùng.
fn read_captions(
    api: &dyn DriveApi,
    sheet_id: Option<&str>,
    listing: &[(String, DriveFile)],
    tmp_dir: &Path,
) -> Result<(String, Vec<Grid>, Option<String>)> {
    if let Some(id) = sheet_id {
        // Link file caption dán riêng: có thể là Google Sheet hoặc file .xlsx trên Drive.
        let file = api.file_info(id)?;
        if !gdrive::is_caption_file(&file) {
            return Err(CoreError::Invalid(format!(
                "\"{}\" không phải Google Sheet hay file .xlsx",
                file.name
            )));
        }
        return read_caption_file(api, &file, tmp_dir);
    }
    let mut files: Vec<&(String, DriveFile)> = listing
        .iter()
        .filter(|(_, f)| gdrive::is_caption_file(f))
        .collect();
    // Thư mục gốc trước, rồi file sửa gần nhất (RFC 3339 so chuỗi được).
    files.sort_by(|(pa, a), (pb, b)| {
        pa.is_empty()
            .cmp(&pb.is_empty())
            .reverse()
            .then(b.modified_time.cmp(&a.modified_time))
    });
    let (_, file) = files.first().ok_or_else(|| {
        CoreError::Invalid(
            "không thấy file caption (Google Sheet hoặc .xlsx) trong thư mục Drive".into(),
        )
    })?;
    read_caption_file(api, file, tmp_dir)
}

/// Trả tên file, các tab, và mã Google Sheet (để ghi "Đã đăng"; `None` với file .xlsx).
fn read_caption_file(
    api: &dyn DriveApi,
    file: &DriveFile,
    tmp_dir: &Path,
) -> Result<(String, Vec<Grid>, Option<String>)> {
    if file.mime_type == gdrive::SHEET_MIME {
        return Ok((
            file.name.clone(),
            tabs_to_grids(api.read_sheet(&file.id)?),
            Some(file.id.clone()),
        ));
    }
    if file.size_bytes().unwrap_or(0) > 50 * 1024 * 1024 {
        return Err(CoreError::Invalid("file caption lớn hơn 50 MB".into()));
    }
    let tmp = tmp_dir.join(format!(".caption-{}.xlsx", file.id));
    api.download(file, &tmp, &mut |_, _| {})?;
    let grid = excel::read_excel(&tmp);
    let _ = std::fs::remove_file(&tmp);
    Ok((file.name.clone(), vec![grid?], None))
}

/// Ghi "Đã đăng" vào cột Trạng thái cho mọi dòng có video đã đăng xong (kể cả bài đăng trước khi có cột
/// này). Không nhập, không tải video, không đặt lịch hay đăng gì. Trả số ô đã ghi.
pub fn mark_posted(db: &Mutex<Connection>, api: &dyn DriveApi, tmp_dir: &Path) -> Result<usize> {
    let src = source(&lock(db))?;
    let sheet_id = src.sheet_id.ok_or_else(|| {
        CoreError::Invalid("chỉ ghi được khi file caption là link Google Sheet (bước 2)".into())
    })?;
    let (_, grids, sheet) = read_captions(api, Some(&sheet_id), &[], tmp_dir)?;
    let sheet = sheet.ok_or_else(|| {
        CoreError::Invalid("file caption là .xlsx trên Drive, phần mềm không ghi vào được".into())
    })?;
    let cells = {
        let conn = lock(db);
        let rows = excel::status_rows(&conn, &grids)?;
        if !grids.iter().any(excel::has_status_column) {
            return Err(CoreError::Invalid(
                "file chưa có cột \"Trạng thái\" ở dòng tiêu đề".into(),
            ));
        }
        let mut cells = crate::sheet_auto::done_cells(&conn, &rows)?;
        cells.extend(crate::sheet_auto::note_cells(&conn, &rows)?);
        cells
    };
    api.write_cells(&sheet, &cells)?;
    Ok(cells.len())
}

/// 0.0.57: tải một video theo link Drive (dùng khi gửi lại TikTok với video mới) vào `dest_dir`, thêm vào kho
/// và trả mã video. Video đã có trong kho (theo mã Drive) thì không tải lại. Không đụng bài hay file caption.
pub fn fetch_video(
    db: &Mutex<Connection>,
    api: &dyn DriveApi,
    dest_dir: &Path,
    link: &str,
    on_progress: &mut dyn FnMut(u64, u64),
) -> Result<String> {
    let id = gdrive::file_id(link).ok_or_else(|| {
        CoreError::Invalid("link video không hợp lệ (dán link Google Drive của file video)".into())
    })?;
    if let Some(v) = library::find_by_drive_id(&lock(db), &id)? {
        return Ok(v.id);
    }
    let file = api.file_info(&id)?;
    if !library::is_mp4_name(&file.name) && file.mime_type != "video/mp4" {
        return Err(CoreError::Invalid(format!(
            "{}: không phải video .mp4",
            file.name
        )));
    }
    std::fs::create_dir_all(dest_dir)?;
    let dest = dest_dir.join(library::drive_file_name(&file.name, &file.id));
    if !dest.exists() {
        api.download(&file, &dest, on_progress)?;
    }
    let folder = library::add_folder(&lock(db), &dest_dir.to_string_lossy())?;
    library::scan(&mut lock(db), &folder.id)?;
    library::find_by_drive_id(&lock(db), &id)?
        .map(|v| v.id)
        .ok_or_else(|| CoreError::Invalid("tải xong nhưng không đọc được video".into()))
}

/// Một lần đồng bộ. `dest_dir`: thư mục trên máy chứa video tải về (được thêm vào kho nếu chưa có).
pub fn sync(
    db: &Mutex<Connection>,
    api: &dyn DriveApi,
    dest_dir: &Path,
    on_progress: &mut dyn FnMut(SyncProgress),
) -> Result<SyncReport> {
    sync_with_stop(db, api, dest_dir, &Stop::default(), on_progress)
}

/// Như `sync`, dừng tải khi người dùng bấm Tạm dừng/Dừng hẳn (xem `Stop`). Video đã tải xong vẫn được
/// nhập. Đồng bộ lại thì tải tiếp phần còn thiếu.
pub fn sync_with_stop(
    db: &Mutex<Connection>,
    api: &dyn DriveApi,
    dest_dir: &Path,
    stop: &Stop,
    on_progress: &mut dyn FnMut(SyncProgress),
) -> Result<SyncReport> {
    let src = source(&lock(db))?;
    if src.sheet_id.is_none() {
        // Không dán link file caption: dùng file Excel trên máy đã chọn ở mục "File caption Excel".
        let local: Option<String> = lock(db).query_row(
            "SELECT caption_excel_path FROM settings WHERE id = 1",
            [],
            |r| r.get(0),
        )?;
        if let Some(path) = local.filter(|p| !p.is_empty()) {
            return sync_file(db, api, dest_dir, Path::new(&path), stop, on_progress);
        }
    }
    if src.folder_id.is_none() && src.sheet_id.is_none() {
        return Err(CoreError::Invalid(
            "chưa có file caption: chọn file Excel trên máy ở mục File caption Excel, hoặc dán link file caption".into(),
        ));
    }
    std::fs::create_dir_all(dest_dir)?;
    let listing: Vec<(String, DriveFile)> = match &src.folder_id {
        Some(folder_id) => {
            on_progress(progress("doc_thu_muc"));
            api.list_files(folder_id)?
        }
        None => Vec::new(),
    };
    on_progress(progress("doc_sheet"));
    let (caption_file, grids, sheet) =
        read_captions(api, src.sheet_id.as_deref(), &listing, dest_dir)?;
    fetch_and_import(
        db,
        api,
        dest_dir,
        &caption_file,
        &grids,
        sheet.as_deref(),
        listing,
        stop,
        on_progress,
    )
}

/// Đồng bộ từ file Excel trên máy: đọc caption trong file, tải video theo cột Link video (link Drive
/// công khai) rồi tạo bài nháp. Không cần link file caption hay thư mục Drive; dòng chỉ có tên video
/// thì tìm trong thư mục Drive nếu đã dán link thư mục, không thì tìm trong kho video trên máy.
pub fn sync_file(
    db: &Mutex<Connection>,
    api: &dyn DriveApi,
    dest_dir: &Path,
    path: &Path,
    stop: &Stop,
    on_progress: &mut dyn FnMut(SyncProgress),
) -> Result<SyncReport> {
    let src = source(&lock(db))?;
    on_progress(progress("doc_sheet"));
    let grid = excel::read_excel(path)?;
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let listing: Vec<(String, DriveFile)> = match &src.folder_id {
        Some(folder_id) => {
            on_progress(progress("doc_thu_muc"));
            api.list_files(folder_id)?
        }
        None => Vec::new(),
    };
    let report = fetch_and_import(
        db,
        api,
        dest_dir,
        &file_name,
        &[grid],
        None,
        listing,
        stop,
        on_progress,
    )?;
    // Cùng file với mục "Caption từ Excel": cập nhật báo cáo ở đó, để khung Excel không còn báo cũ
    // ("không tìm thấy video") sau khi video đã tải về.
    excel::save_result(&lock(db), path, &report.import)?;
    Ok(report)
}

#[allow(clippy::too_many_arguments)]
fn fetch_and_import(
    db: &Mutex<Connection>,
    api: &dyn DriveApi,
    dest_dir: &Path,
    caption_file: &str,
    grids: &[Grid],
    sheet: Option<&str>,
    listing: Vec<(String, DriveFile)>,
    stop: &Stop,
    on_progress: &mut dyn FnMut(SyncProgress),
) -> Result<SyncReport> {
    std::fs::create_dir_all(dest_dir)?;
    let mut report = SyncReport {
        synced_at: now_iso(),
        ..Default::default()
    };
    let err = |report: &mut SyncReport, m: String| {
        if report.download_errors.len() < MAX_LISTED {
            report.download_errors.push(m);
        }
    };
    let videos: Vec<(String, DriveFile)> = listing
        .into_iter()
        .filter(|(_, f)| library::is_mp4_name(&f.name))
        .collect();
    let wanted = excel::wanted(grids);
    let folder = library::add_folder(&lock(db), &dest_dir.to_string_lossy())?;
    // Quét thư mục trước khi tính video thiếu: video đã có sẵn ở đây (lần trước dừng giữa chừng, hoặc
    // người dùng chuyển file từ thư mục cũ sang) được nhận theo mã Drive trong tên file, không tải lại.
    library::scan(&mut lock(db), &folder.id)?;

    // Xác định video cần tải (chưa có trong kho).
    let mut to_fetch: Vec<DriveFile> = Vec::new();
    for w in &wanted {
        let have = {
            let conn = lock(db);
            match (&w.drive_id, &w.name) {
                (Some(id), _) => library::find_by_drive_id(&conn, id)?.is_some(),
                (None, Some(n)) => library::find_by_name(&conn, n)?.is_some(),
                (None, None) => true,
            }
        };
        if have {
            continue;
        }
        let file = match (&w.drive_id, &w.name) {
            (Some(id), _) => match api.file_info(id) {
                Ok(f) => f,
                Err(e) => {
                    if gdrive::is_temporary(&e) {
                        report.retry_later += 1;
                    }
                    let who = w.name.clone().unwrap_or_else(|| format!("link {id}"));
                    err(&mut report, format!("{who}: {}", plain(&e)));
                    continue;
                }
            },
            (None, Some(name)) => match pick_by_name(&videos, name) {
                Some(f) => f.clone(),
                None => continue, // báo ở phần nhập: "video chưa có"
            },
            (None, None) => continue,
        };
        if !library::is_mp4_name(&file.name) && file.mime_type != "video/mp4" {
            err(
                &mut report,
                format!("{}: không phải video .mp4, bỏ qua.", file.name),
            );
            continue;
        }
        // Video người dùng tự tải hoặc tự chép vào máy (tên không có mã Drive): trùng tên và dung lượng
        // thì nhận luôn, không tải thêm bản nữa.
        if let Some(size) = file.size_bytes() {
            if library::adopt_same_file(&lock(db), &file.name, size, &file.id)?.is_some() {
                if !report.reused.contains(&file.name) {
                    report.reused.push(file.name.clone());
                }
                continue;
            }
        }
        if !to_fetch.iter().any(|f| f.id == file.id) {
            to_fetch.push(file);
        }
    }

    let total = to_fetch.len();
    for (i, file) in to_fetch.iter().enumerate() {
        if stop.any() {
            report.stopped = Some(total - i);
            report.cancelled = stop.cancelled();
            break;
        }
        let dest: PathBuf = dest_dir.join(library::drive_file_name(&file.name, &file.id));
        if dest.exists() {
            continue; // đã tải ở lần trước, chỉ chưa quét
        }
        let size = file.size_bytes().unwrap_or(0);
        let tick = |stage: &'static str, bytes: u64, size: u64| SyncProgress {
            stage,
            file_name: file.name.clone(),
            index: i + 1,
            total,
            bytes,
            size,
        };
        on_progress(tick("tai_video", 0, size));
        let mut waits = RATE_LIMIT_WAITS.iter();
        let outcome = loop {
            let got = api.download(file, &dest, &mut |b, s| {
                on_progress(tick("tai_video", b, s))
            });
            match got {
                Err(e) if gdrive::is_rate_limited(&e) && !stop.any() => match waits.next() {
                    Some(&secs) => {
                        // `bytes` mang số giây chờ để giao diện hiện "chờ … giây".
                        on_progress(tick("cho_google", secs, 0));
                        api.pause(secs, stop);
                    }
                    None => break Err(e),
                },
                other => break other,
            }
        };
        match outcome {
            Ok(()) => report.downloaded.push(file.name.clone()),
            Err(_) if stop.any() => {
                report.stopped = Some(total - i);
                report.cancelled = stop.cancelled();
                break;
            }
            Err(e) if gdrive::is_rate_limited(&e) => {
                report.paused = Some(total - i);
                report.retry_later += total - i;
                break;
            }
            Err(e) => {
                if gdrive::is_temporary(&e) {
                    report.retry_later += 1;
                }
                err(&mut report, format!("{}: {}", file.name, plain(&e)))
            }
        }
    }

    let mut cells = Vec::new();
    {
        let mut conn = lock(db);
        library::scan(&mut conn, &folder.id)?;
        report.import = excel::import_grids(&mut conn, caption_file, grids)?;
        let now = time::OffsetDateTime::now_utc();
        plan_retry(&conn, &report, now)?;
        if crate::sheet_auto::enabled(&conn)? {
            report.auto = Some(crate::sheet_auto::run(
                &mut conn,
                &report.import.sheet_rows,
                now,
            )?);
            cells = crate::sheet_auto::done_cells(&conn, &report.import.sheet_rows)?;
            cells.extend(crate::sheet_auto::note_cells(
                &conn,
                &report.import.sheet_rows,
            )?);
        }
    }
    // Ghi "Đã đăng" sau khi nhả khóa DB, để lệnh gọi mạng không chặn việc đăng bài.
    if let (Some(auto), false) = (report.auto.as_mut(), cells.is_empty()) {
        match sheet {
            Some(id) => match api.write_cells(id, &cells) {
                Ok(()) => auto.written = cells.len(),
                Err(e) => auto.write_error = Some(plain(&e)),
            },
            None => {
                auto.write_error = Some(
                    "file caption không phải Google Sheet, phần mềm không ghi \"Đã đăng\" được"
                        .into(),
                )
            }
        }
    }
    lock(db).execute(
        "UPDATE settings SET drive_last_report = ?1 WHERE id = 1",
        [serde_json::to_string(&report).expect("báo cáo luôn ra JSON")],
    )?;
    Ok(report)
}
