//! Lệnh Tauri: kiểm đầu vào, gọi lõi, đổi lỗi sang câu tiếng Việt cho giao diện.
//! Không lệnh nào trả token hay secret (TEST-PLAN P0 mục 8).

use ai_ops_core::library::{self, Folder, ScanReport, Video};
use ai_ops_core::{limits, CoreError};
use serde::Serialize;
use tauri::State;

use crate::AppState;

#[derive(Debug, Serialize)]
pub struct CommandError(String);

impl From<CoreError> for CommandError {
    fn from(e: CoreError) -> Self {
        let msg = match e {
            CoreError::NotFound(what) => {
                format!("Không tìm thấy {what}. Kiểm tra thư mục còn tồn tại rồi thử lại.")
            }
            CoreError::Invalid(why) => format!("Dữ liệu không hợp lệ: {why}."),
            CoreError::Conflict => "Trạng thái đã thay đổi. Tải lại để xem trạng thái mới.".into(),
            CoreError::Io(io) => format!("Không đọc được file hoặc thư mục ({io})."),
            other => {
                format!("Có lỗi trong phần mềm: {other}. Thử lại, nếu vẫn lỗi hãy khởi động lại.")
            }
        };
        CommandError(msg)
    }
}

type CmdResult<T> = Result<T, CommandError>;

fn busy() -> CommandError {
    CommandError("Cơ sở dữ liệu bị khóa do lỗi trước đó. Hãy khởi động lại phần mềm.".into())
}

fn lock<'a>(
    state: &'a State<'_, AppState>,
) -> CmdResult<std::sync::MutexGuard<'a, ai_ops_core::db::Connection>> {
    state.db.lock().map_err(|_| busy())
}

#[derive(Debug, Serialize)]
pub struct AppInfo {
    version: String,
    limits_verified_on: String,
}

#[tauri::command]
pub fn app_info(app: tauri::AppHandle) -> AppInfo {
    AppInfo {
        version: app.package_info().version.to_string(),
        limits_verified_on: limits::get().verified_on.clone(),
    }
}

#[tauri::command]
pub fn library_folders(state: State<'_, AppState>) -> CmdResult<Vec<Folder>> {
    Ok(library::list_folders(&*lock(&state)?)?)
}

#[tauri::command]
pub fn library_add_folder(state: State<'_, AppState>, path: String) -> CmdResult<Folder> {
    if path.len() > 1024 {
        return Err(CommandError("Đường dẫn quá dài.".into()));
    }
    Ok(library::add_folder(&*lock(&state)?, &path)?)
}

#[tauri::command]
pub async fn library_scan(state: State<'_, AppState>, folder_id: String) -> CmdResult<ScanReport> {
    if !uuid_like(&folder_id) {
        return Err(CommandError("Mã thư mục không hợp lệ.".into()));
    }
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut conn = db.lock().map_err(|_| busy())?;
        library::scan(&mut conn, &folder_id).map_err(CommandError::from)
    })
    .await
    .map_err(|_| CommandError("Quét thư mục bị gián đoạn. Thử lại.".into()))?
}

#[tauri::command]
pub fn library_videos(state: State<'_, AppState>, query: Option<String>) -> CmdResult<Vec<Video>> {
    let q = query.filter(|q| q.len() <= 200);
    Ok(library::list_videos(&*lock(&state)?, q.as_deref())?)
}

fn uuid_like(s: &str) -> bool {
    s.len() == 36 && s.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}
