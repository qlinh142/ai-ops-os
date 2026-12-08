//! Lệnh Tauri cho đồng bộ Google Drive công khai (0.0.7). Khóa API chỉ vào kho bí mật của máy,
//! không lệnh nào trả lại khóa (chỉ báo đã có hay chưa).

use std::sync::atomic::Ordering;
use std::sync::Arc;

use ai_ops_core::drive_sync::{self, DriveSource, SyncProgress, SyncReport};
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
    let api_key = state.secrets.get(API_KEY_SECRET)?.ok_or_else(|| {
        CommandError("Chưa có khóa API Google. Dán khóa ở mục Google Drive trước.".into())
    })?;
    let dest = download_dir(&app, &state)?;
    if state.drive_running.swap(true, Ordering::SeqCst) {
        return Err(CommandError("Đang đồng bộ, chờ lần này xong.".into()));
    }
    let db = state.db.clone();
    let progress = state.drive_progress.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let api = drive_sync::Google { api_key };
        drive_sync::sync(&db, &api, &dest, &mut |p| {
            if let Ok(mut slot) = progress.lock() {
                *slot = Some(p);
            }
        })
    })
    .await;
    state.drive_running.store(false, Ordering::SeqCst);
    if let Ok(mut slot) = state.drive_progress.lock() {
        *slot = None;
    }
    result
        .map_err(|_| CommandError("Thao tác bị gián đoạn. Thử lại.".into()))?
        .map_err(|e| CommandError(drive_sync::plain(&e)))
}

pub fn new_progress() -> Arc<std::sync::Mutex<Option<SyncProgress>>> {
    Arc::new(std::sync::Mutex::new(None))
}
