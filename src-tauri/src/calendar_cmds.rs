//! Lệnh Tauri cho màn Lịch và Tự xếp lịch. Kiểm đầu vào rồi gọi `ai_ops_core::calendar`.

use ai_ops_core::calendar::{self, ApplyItem, ApplyReport, CalPost, PlanItem, PostView, Settings};
use ai_ops_core::compose::DraftInput;
use tauri::State;

use crate::commands::{id_ok, lock, require_unlocked, with_db, CmdResult, CommandError};
use crate::AppState;

fn now() -> time::OffsetDateTime {
    time::OffsetDateTime::now_utc()
}

fn time_ok(at: &str) -> CmdResult<()> {
    if at.is_empty() || at.len() > 40 {
        return Err(CommandError("Giờ không hợp lệ.".into()));
    }
    Ok(())
}

#[tauri::command]
pub fn calendar_range(
    state: State<'_, AppState>,
    from: String,
    to: String,
) -> CmdResult<Vec<CalPost>> {
    require_unlocked(&state)?;
    time_ok(&from)?;
    time_ok(&to)?;
    Ok(calendar::range(&*lock(&state)?, &from, &to)?)
}

#[tauri::command]
pub fn calendar_settings(state: State<'_, AppState>) -> CmdResult<Settings> {
    require_unlocked(&state)?;
    Ok(calendar::settings(&*lock(&state)?)?)
}

#[tauri::command]
pub fn calendar_set_settings(
    state: State<'_, AppState>,
    slots: Vec<String>,
    youtube_privacy: String,
) -> CmdResult<Settings> {
    require_unlocked(&state)?;
    if slots.len() > 50 || slots.iter().any(|s| s.len() > 10) || youtube_privacy.len() > 20 {
        return Err(CommandError("Khung giờ không hợp lệ.".into()));
    }
    Ok(calendar::set_settings(
        &*lock(&state)?,
        &slots,
        &youtube_privacy,
    )?)
}

#[tauri::command]
pub fn calendar_plan(
    state: State<'_, AppState>,
    from_tomorrow: bool,
    post_ids: Option<Vec<String>>,
) -> CmdResult<Vec<PlanItem>> {
    require_unlocked(&state)?;
    if post_ids.as_ref().is_some_and(|ids| ids.len() > 1000) {
        return Err(CommandError("Quá nhiều bài trong một lần xếp.".into()));
    }
    Ok(calendar::plan_for(
        &*lock(&state)?,
        now(),
        from_tomorrow,
        post_ids.as_deref(),
    )?)
}

#[tauri::command]
pub async fn calendar_apply(
    state: State<'_, AppState>,
    items: Vec<ApplyItem>,
) -> CmdResult<ApplyReport> {
    require_unlocked(&state)?;
    if items.len() > 1000 {
        return Err(CommandError("Quá nhiều bài trong một lần xếp.".into()));
    }
    for it in &items {
        id_ok(&it.post_id)?;
        time_ok(&it.at)?;
    }
    with_db(&state, move |c| calendar::apply(c, &items, now())).await
}

#[tauri::command]
pub async fn calendar_move_post(
    state: State<'_, AppState>,
    post_id: String,
    at: String,
) -> CmdResult<usize> {
    require_unlocked(&state)?;
    id_ok(&post_id)?;
    time_ok(&at)?;
    with_db(&state, move |c| {
        calendar::move_post(c, &post_id, &at, now())
    })
    .await
}

#[tauri::command]
pub fn calendar_post(state: State<'_, AppState>, post_id: String) -> CmdResult<PostView> {
    require_unlocked(&state)?;
    id_ok(&post_id)?;
    Ok(calendar::post(&*lock(&state)?, &post_id)?)
}

/// Sửa nội dung và giờ của bài đã lên lịch (chưa nền tảng nào bắt đầu đăng).
#[tauri::command]
pub async fn calendar_edit_scheduled(
    state: State<'_, AppState>,
    post_id: String,
    input: DraftInput,
    at: String,
    youtube_privacy: Option<String>,
) -> CmdResult<usize> {
    require_unlocked(&state)?;
    id_ok(&post_id)?;
    time_ok(&at)?;
    if youtube_privacy.as_ref().is_some_and(|p| p.len() > 20) {
        return Err(CommandError("Chế độ YouTube không hợp lệ.".into()));
    }
    with_db(&state, move |c| {
        calendar::edit_scheduled(c, &post_id, &input, &at, youtube_privacy.as_deref(), now())
    })
    .await
}
