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
    fn list_videos(&self, folder_id: &str) -> Result<Vec<(String, DriveFile)>>;
    fn download(
        &self,
        file: &DriveFile,
        dest: &Path,
        on_progress: &mut dyn FnMut(u64, u64),
    ) -> Result<()>;
}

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
    fn list_videos(&self, folder_id: &str) -> Result<Vec<(String, DriveFile)>> {
        gdrive::list_videos(&self.api_key, folder_id)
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
    pub import: ImportReport,
}

#[derive(Debug, Clone, Serialize)]
pub struct DriveSource {
    pub sheet_id: Option<String>,
    pub folder_id: Option<String>,
    pub last_report: Option<SyncReport>,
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
    let (sheet_id, folder_id, report): (Option<String>, Option<String>, Option<String>) = conn
        .query_row(
            "SELECT caption_sheet_id, video_drive_folder_id, drive_last_report FROM settings WHERE id = 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
    Ok(DriveSource {
        sheet_id,
        folder_id,
        last_report: report.and_then(|s| serde_json::from_str(&s).ok()),
    })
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
    let sheet = parse(sheet_link, "file kịch bản")?;
    let folder = parse(folder_link, "thư mục video")?;
    if let Some(l) = Some(sheet_link.trim()).filter(|l| !l.is_empty()) {
        if !l.contains("docs.google.com/spreadsheets/") {
            return Err(CoreError::Invalid(
                "link file kịch bản phải là link Google Sheets".into(),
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

/// Một lần đồng bộ. `dest_dir`: thư mục trên máy chứa video tải về (được thêm vào kho nếu chưa có).
pub fn sync(
    db: &Mutex<Connection>,
    api: &dyn DriveApi,
    dest_dir: &Path,
    on_progress: &mut dyn FnMut(SyncProgress),
) -> Result<SyncReport> {
    let src = source(&lock(db))?;
    let sheet_id = src
        .sheet_id
        .ok_or_else(|| CoreError::Invalid("chưa dán link file kịch bản (Google Sheet)".into()))?;
    on_progress(SyncProgress {
        stage: "doc_sheet",
        file_name: String::new(),
        index: 0,
        total: 0,
        bytes: 0,
        size: 0,
    });
    let grids = tabs_to_grids(api.read_sheet(&sheet_id)?);
    let wanted = excel::wanted(&grids);

    std::fs::create_dir_all(dest_dir)?;
    let folder = library::add_folder(&lock(db), &dest_dir.to_string_lossy())?;

    // Xác định video cần tải (chưa có trong kho).
    let mut listing: Option<Vec<(String, DriveFile)>> = None;
    let mut report = SyncReport {
        synced_at: now_iso(),
        ..Default::default()
    };
    let err = |report: &mut SyncReport, m: String| {
        if report.download_errors.len() < MAX_LISTED {
            report.download_errors.push(m);
        }
    };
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
            (None, Some(name)) => {
                let Some(folder_id) = &src.folder_id else {
                    continue;
                };
                if listing.is_none() {
                    on_progress(SyncProgress {
                        stage: "doc_thu_muc",
                        file_name: String::new(),
                        index: 0,
                        total: 0,
                        bytes: 0,
                        size: 0,
                    });
                    listing = Some(match api.list_videos(folder_id) {
                        Ok(l) => l,
                        Err(e) => {
                            err(&mut report, format!("Thư mục video: {}", plain(&e)));
                            Vec::new()
                        }
                    });
                }
                match pick_by_name(listing.as_deref().unwrap_or_default(), name) {
                    Some(f) => f.clone(),
                    None => continue, // báo ở phần nhập: "video chưa có"
                }
            }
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
        let name = file.name.clone();
        let mut progress = |bytes: u64, size: u64| {
            on_progress(SyncProgress {
                stage: "tai_video",
                file_name: name.clone(),
                index: i + 1,
                total,
                bytes,
                size,
            })
        };
        progress(0, size);
        match api.download(file, &dest, &mut progress) {
            Ok(()) => report.downloaded.push(file.name.clone()),
            Err(e) => err(&mut report, format!("{}: {}", file.name, plain(&e))),
        }
    }

    {
        let mut conn = lock(db);
        library::scan(&mut conn, &folder.id)?;
        report.import = excel::import_grids(&mut conn, "Google Sheet", &grids)?;
        conn.execute(
            "UPDATE settings SET drive_last_report = ?1 WHERE id = 1",
            [serde_json::to_string(&report).expect("báo cáo luôn ra JSON")],
        )?;
    }
    Ok(report)
}
