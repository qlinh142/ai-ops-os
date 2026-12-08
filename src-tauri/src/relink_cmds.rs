//! Lệnh Tauri cho ghép lại video (0.0.19). Nghiệp vụ ở `ai_ops_core::relink`.

use ai_ops_core::relink::{self, MissingVideo, RelinkPlan};
use tauri::State;

use crate::commands::{lock, require_unlocked, with_db, CmdResult, CommandError};
use crate::AppState;

fn check_path(path: &str) -> CmdResult<()> {
    if path.trim().is_empty() || path.len() > 1024 {
        return Err(CommandError("Đường dẫn thư mục không hợp lệ.".into()));
    }
    Ok(())
}

/// Quét thư mục và cho biết bài chưa đăng nào sẽ được ghép sang video trong thư mục. Chưa đổi gì.
#[tauri::command]
pub async fn relink_preview(state: State<'_, AppState>, path: String) -> CmdResult<RelinkPlan> {
    require_unlocked(&state)?;
    check_path(&path)?;
    with_db(&state, move |c| relink::preview(c, &path)).await
}

/// Đổi video cho các bài ghép được (tính lại ngay lúc bấm). Trả số bài đã đổi.
#[tauri::command]
pub async fn relink_apply(state: State<'_, AppState>, path: String) -> CmdResult<usize> {
    require_unlocked(&state)?;
    check_path(&path)?;
    with_db(&state, move |c| relink::apply(c, &path)).await
}

/// Bài chờ đăng mà file video không còn trên máy.
#[tauri::command]
pub fn videos_missing(state: State<'_, AppState>) -> CmdResult<Vec<MissingVideo>> {
    require_unlocked(&state)?;
    Ok(relink::missing_videos(&*lock(&state)?)?)
}
