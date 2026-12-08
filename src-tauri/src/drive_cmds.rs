//! Lệnh Tauri cho đồng bộ Google Drive công khai (0.0.7). Khóa API chỉ vào kho bí mật của máy,
//! không lệnh nào trả lại khóa (chỉ báo đã có hay chưa).

use std::sync::atomic::Ordering;
use std::sync::Arc;

use ai_ops_core::drive_sync::{self, DriveSource, Stop, SyncProgress, SyncReport};
use ai_ops_core::platforms::gdrive::API_KEY_SECRET;
use serde::Serialize;
use tauri::{Manager, State};

use crate::commands::{lock, require_unlocked, CmdResult, CommandError};
use crate::AppState;

#[derive(Serialize)]
pub struct DriveView {
    #[serde(flatten)]
    source: DriveSource,
    has_api_key: bool,
    running: bool,
    /// Thư mục trên máy chứa video tải về.
    download_dir: String,
    /// Người dùng đã tự chọn thư mục (không phải mặc định).
    custom_download_dir: bool,
}

/// Thư mục chứa video tải về: thư mục người dùng chọn, nếu không thì Videos\Content Publisher - Drive.
fn download_dir(
    app: &tauri::AppHandle,
    state: &State<'_, AppState>,
) -> CmdResult<std::path::PathBuf> {
    if let Some(dir) = drive_sync::download_dir(&*lock(state)?)? {
        return Ok(dir.into());
    }
    Ok(default_download_dir(app, state))
}

fn default_download_dir(app: &tauri::AppHandle, state: &AppState) -> std::path::PathBuf {
    app.path()
        .video_dir()
        .map(|d| d.join("Content Publisher - Drive"))
        .unwrap_or_else(|_| state.data_dir.join("video-drive"))
}

#[tauri::command]
pub fn drive_get(app: tauri::AppHandle, state: State<'_, AppState>) -> CmdResult<DriveView> {
    require_unlocked(&state)?;
    let source = drive_sync::source(&*lock(&state)?)?;
    Ok(DriveView {
        source,
        has_api_key: state.secrets.get(API_KEY_SECRET)?.is_some(),
        running: state.drive_running.load(Ordering::SeqCst),
        download_dir: download_dir(&app, &state)?.to_string_lossy().into_owned(),
        custom_download_dir: drive_sync::download_dir(&*lock(&state)?)?.is_some(),
    })
}

/// Đổi thư mục chứa video tải từ Drive. Chuỗi rỗng = về mặc định. Không đổi khi đang đồng bộ.
#[tauri::command]
pub fn drive_set_download_dir(state: State<'_, AppState>, path: String) -> CmdResult<()> {
    require_unlocked(&state)?;
    if path.len() > 1024 {
        return Err(CommandError("Đường dẫn quá dài.".into()));
    }
    if state.drive_running.load(Ordering::SeqCst) {
        return Err(CommandError(
            "Đang đồng bộ, chờ lần này xong rồi đổi thư mục.".into(),
        ));
    }
    drive_sync::set_download_dir(&*lock(&state)?, &path)?;
    Ok(())
}

/// Khóa API Google: 20–200 ký tự chữ, số, `-`, `_`. Chuỗi rỗng thì xóa khóa.
#[tauri::command]
pub fn drive_set_api_key(state: State<'_, AppState>, key: String) -> CmdResult<()> {
    require_unlocked(&state)?;
    let key = key.trim();
    if key.is_empty() {
        state.secrets.delete(API_KEY_SECRET)?;
        return Ok(());
    }
    let ok = (20..=200).contains(&key.len())
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !ok {
        return Err(CommandError(
            "Khóa API không đúng dạng. Chép lại khóa trong Google Cloud (bắt đầu bằng AIza)."
                .into(),
        ));
    }
    state.secrets.set(API_KEY_SECRET, key)?;
    Ok(())
}

#[tauri::command]
pub fn drive_set_source(
    state: State<'_, AppState>,
    sheet_link: String,
    folder_link: String,
) -> CmdResult<DriveSource> {
    require_unlocked(&state)?;
    if sheet_link.len() > 500 || folder_link.len() > 500 {
        return Err(CommandError("Link quá dài.".into()));
    }
    Ok(drive_sync::set_source(
        &*lock(&state)?,
        &sheet_link,
        &folder_link,
    )?)
}

#[tauri::command]
pub fn drive_progress(state: State<'_, AppState>) -> CmdResult<Option<SyncProgress>> {
    require_unlocked(&state)?;
    Ok(state
        .drive_progress
        .lock()
        .map(|p| p.clone())
        .unwrap_or_default())
}

/// Đồng bộ một lần: đọc Sheet, tải video còn thiếu, nhập caption. Chạy trên luồng riêng; giao diện hỏi
/// `drive_progress` để hiện tiến độ. Hai lần bấm cùng lúc thì lần sau bị từ chối.
#[tauri::command]
pub async fn drive_sync(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> CmdResult<SyncReport> {
    require_unlocked(&state)?;
    tauri::async_runtime::spawn_blocking(move || run_sync(&app))
        .await
        .map_err(|_| CommandError("Thao tác bị gián đoạn. Thử lại.".into()))?
}

/// Mở thư mục chứa video tải về trong File Explorer. Chỉ mở đúng thư mục đã lưu trong cài đặt (không nhận
/// đường dẫn từ giao diện), nên không cần mở thêm quyền trong capabilities.
#[tauri::command]
pub fn drive_open_dir(app: tauri::AppHandle, state: State<'_, AppState>) -> CmdResult<()> {
    require_unlocked(&state)?;
    let dir = download_dir(&app, &state)?;
    std::fs::create_dir_all(&dir)
        .map_err(|_| CommandError("Không tạo được thư mục tải về.".into()))?;
    #[cfg(windows)]
    let opener = "explorer";
    #[cfg(target_os = "macos")]
    let opener = "open";
    #[cfg(all(unix, not(target_os = "macos")))]
    let opener = "xdg-open";
    std::process::Command::new(opener)
        .arg(&dir)
        .spawn()
        .map_err(|_| CommandError("Không mở được thư mục.".into()))?;
    Ok(())
}

/// Bật/tắt tự tải tiếp video bị Google chặn.
#[tauri::command]
pub fn drive_set_auto_retry(state: State<'_, AppState>, on: bool) -> CmdResult<()> {
    require_unlocked(&state)?;
    drive_sync::set_auto_retry(&*lock(&state)?, on)?;
    Ok(())
}

/// Tạm dừng (`cancel` = false: tải nốt video đang tải rồi dừng) hoặc Dừng hẳn (cắt ngay).
/// Không có lần đồng bộ nào đang chạy thì không làm gì.
#[tauri::command]
pub fn drive_stop(state: State<'_, AppState>, cancel: bool) -> CmdResult<()> {
    require_unlocked(&state)?;
    if let Some(stop) = state
        .drive_stop
        .lock()
        .map_err(|_| CommandError("Thử lại.".into()))?
        .as_ref()
    {
        let flag = if cancel { &stop.cancel } else { &stop.pause };
        flag.store(true, Ordering::SeqCst);
    }
    Ok(())
}

/// Thân một lần đồng bộ, chạy chặn (gọi trên luồng riêng). Dùng chung cho nút bấm và lần tự tải lại.
fn run_sync(app: &tauri::AppHandle) -> CmdResult<SyncReport> {
    let state = app.state::<AppState>();
    let api_key = state.secrets.get(API_KEY_SECRET)?.ok_or_else(|| {
        CommandError("Chưa có khóa API Google. Dán khóa ở mục Google Drive trước.".into())
    })?;
    let dest = download_dir(app, &state)?;
    if state.drive_running.swap(true, Ordering::SeqCst) {
        return Err(CommandError("Đang đồng bộ, chờ lần này xong.".into()));
    }
    let stop = Arc::new(Stop::default());
    if let Ok(mut slot) = state.drive_stop.lock() {
        *slot = Some(stop.clone());
    }
    let progress = state.drive_progress.clone();
    let api = drive_sync::Google {
        api_key,
        stop: stop.clone(),
    };
    let result = drive_sync::sync_with_stop(&state.db, &api, &dest, &stop, &mut |p| {
        if let Ok(mut slot) = progress.lock() {
            *slot = Some(p);
        }
    });
    if let Ok(mut slot) = state.drive_stop.lock() {
        *slot = None;
    }
    if let Ok(mut slot) = state.drive_progress.lock() {
        *slot = None;
    }
    state.drive_running.store(false, Ordering::SeqCst);
    result.map_err(|e| CommandError(drive_sync::plain(&e)))
}

/// Tự đồng bộ lại khi tới giờ hẹn (còn video bị Google chặn). Kiểm mỗi phút, chỉ khi phần mềm đang mở
/// và không có lần đồng bộ nào đang chạy. Không cần mở khóa: chỉ tải video và tạo bài nháp, không đăng.
pub fn spawn_retry(app: tauri::AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(60));
        let state = app.state::<AppState>();
        if state.drive_running.load(Ordering::SeqCst) {
            continue;
        }
        let due = match state.db.lock() {
            Ok(conn) => {
                drive_sync::retry_due(&conn, time::OffsetDateTime::now_utc()).unwrap_or(false)
            }
            Err(_) => false,
        };
        if due {
            match run_sync(&app) {
                Ok(r) => eprintln!(
                    "tự tải lại video Drive: tải được {}, còn {} bị chặn",
                    r.downloaded.len(),
                    r.retry_later
                ),
                Err(e) => eprintln!("tự tải lại video Drive thất bại: {}", e.0),
            }
        }
    });
}

pub fn new_progress() -> Arc<std::sync::Mutex<Option<SyncProgress>>> {
    Arc::new(std::sync::Mutex::new(None))
}
