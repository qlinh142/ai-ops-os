//! Đồng bộ từ Google Drive công khai (0.0.7, ADR-B-13): đọc caption từ Google Sheet, tải video cần đăng
//! (theo link trong Sheet, hoặc tìm theo tên trong thư mục Drive) về thư mục kho trên máy, rồi nhập như Excel.
//!
//! Không giữ khóa DB khi gọi mạng: mỗi bước DB khóa ngắn. Lỗi một video không chặn video khác.
//! Mọi lời gọi Google đi qua trait `DriveApi` (bản thật ở `platforms::gdrive`), test dùng bản giả.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::clock::now_iso;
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
    /// Chờ trước khi thử lại khi Google giới hạn. Bản giả trong test không chờ thật.
    fn pause(&self, secs: u64) {
        std::thread::sleep(std::time::Duration::from_secs(secs));
    }
}

/// Google giới hạn số lần gọi: chờ lần lượt các khoảng này rồi thử lại cùng video. Hết lượt thì
/// dừng tải các video còn lại (gọi tiếp chỉ làm Google chặn lâu hơn); lần đồng bộ sau tải tiếp.
const RATE_LIMIT_WAITS: [u64; 3] = [20, 60, 120];

/// Bản thật: khóa API lấy từ kho bí mật, không lưu ở đây lâu hơn một lần đồng bộ.
pub struct Google {
    pub api_key: String,
}

impl std::fmt::Debug for Google {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Google(khóa đã che)")
    }
}

impl DriveApi for Google {
    fn read_sheet(&self, sheet_id: &str) -> Result<Vec<Tab>> {
        gdrive::read_sheet(&self.api_key, sheet_id)
    }
    fn file_info(&self, id: &str) -> Result<DriveFile> {
        gdrive::file_info(&self.api_key, id)
    }
    fn list_files(&self, folder_id: &str) -> Result<Vec<(String, DriveFile)>> {
        gdrive::list_files(&self.api_key, folder_id)
    }
    fn download(
        &self,
        file: &DriveFile,
        dest: &Path,
        on_progress: &mut dyn FnMut(u64, u64),
    ) -> Result<()> {
        gdrive::download(&self.api_key, file, dest, on_progress)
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
    pub import: ImportReport,
}

#[derive(Debug, Clone, Serialize)]
pub struct DriveSource {
    pub sheet_id: Option<String>,
    pub folder_id: Option<String>,
    pub last_report: Option<SyncReport>,
    /// Tên file Excel trên máy đã chọn ở mục "Caption từ Excel" (dùng khi không dán link file caption).
    pub local_excel: Option<String>,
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
    let (sheet_id, folder_id, report, local): (
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
    ) = conn.query_row(
        "SELECT caption_sheet_id, video_drive_folder_id, drive_last_report, caption_excel_path FROM settings WHERE id = 1",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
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
    })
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
) -> Result<(String, Vec<Grid>)> {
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

fn read_caption_file(
    api: &dyn DriveApi,
    file: &DriveFile,
    tmp_dir: &Path,
) -> Result<(String, Vec<Grid>)> {
    if file.mime_type == gdrive::SHEET_MIME {
        return Ok((file.name.clone(), tabs_to_grids(api.read_sheet(&file.id)?)));
    }
    if file.size_bytes().unwrap_or(0) > 50 * 1024 * 1024 {
        return Err(CoreError::Invalid("file caption lớn hơn 50 MB".into()));
    }
    let tmp = tmp_dir.join(format!(".caption-{}.xlsx", file.id));
    api.download(file, &tmp, &mut |_, _| {})?;
    let grid = excel::read_excel(&tmp);
    let _ = std::fs::remove_file(&tmp);
    Ok((file.name.clone(), vec![grid?]))
}

/// Một lần đồng bộ. `dest_dir`: thư mục trên máy chứa video tải về (được thêm vào kho nếu chưa có).
pub fn sync(
    db: &Mutex<Connection>,
    api: &dyn DriveApi,
    dest_dir: &Path,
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
            return sync_file(db, api, dest_dir, Path::new(&path), on_progress);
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
    let (caption_file, grids) = read_captions(api, src.sheet_id.as_deref(), &listing, dest_dir)?;
    fetch_and_import(
        db,
        api,
        dest_dir,
        &caption_file,
        &grids,
        listing,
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
    let report = fetch_and_import(db, api, dest_dir, &file_name, &[grid], listing, on_progress)?;
    // Cùng file với mục "Caption từ Excel": cập nhật báo cáo ở đó, để khung Excel không còn báo cũ
    // ("không tìm thấy video") sau khi video đã tải về.
    excel::save_result(&lock(db), path, &report.import)?;
    Ok(report)
}

fn fetch_and_import(
    db: &Mutex<Connection>,
    api: &dyn DriveApi,
    dest_dir: &Path,
    caption_file: &str,
    grids: &[Grid],
    listing: Vec<(String, DriveFile)>,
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
        if !to_fetch.iter().any(|f| f.id == file.id) {
            to_fetch.push(file);
        }
    }

    let total = to_fetch.len();
    for (i, file) in to_fetch.iter().enumerate() {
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
                Err(e) if gdrive::is_rate_limited(&e) => match waits.next() {
                    Some(&secs) => {
                        // `bytes` mang số giây chờ để giao diện hiện "chờ … giây".
                        on_progress(tick("cho_google", secs, 0));
                        api.pause(secs);
                    }
                    None => break Err(e),
                },
                other => break other,
            }
        };
        match outcome {
            Ok(()) => report.downloaded.push(file.name.clone()),
            Err(e) if gdrive::is_rate_limited(&e) => {
                report.paused = Some(total - i);
                break;
            }
            Err(e) => err(&mut report, format!("{}: {}", file.name, plain(&e))),
        }
    }

    {
        let mut conn = lock(db);
        library::scan(&mut conn, &folder.id)?;
        report.import = excel::import_grids(&mut conn, caption_file, grids)?;
        conn.execute(
            "UPDATE settings SET drive_last_report = ?1 WHERE id = 1",
            [serde_json::to_string(&report).expect("báo cáo luôn ra JSON")],
        )?;
    }
    Ok(report)
}
