//! Lệnh Tauri cho Hàng đợi và Tài khoản. Kiểm đầu vào rồi gọi lõi; không trả token (TEST-PLAN P0 mục 8).

use ai_ops_core::accounts::{self, Account};
use ai_ops_core::queue::{self, Item};
use serde::Serialize;
use tauri::State;

use crate::commands::{id_ok, lock, require_unlocked, with_db, CmdResult, CommandError};
use crate::AppState;

fn now() -> time::OffsetDateTime {
    time::OffsetDateTime::now_utc()
}

fn time_ok(at: &Option<String>) -> CmdResult<()> {
    match at {
        Some(a) if a.len() > 40 => Err(CommandError("Giờ đăng không hợp lệ.".into())),
        _ => Ok(()),
    }
}

#[derive(Serialize)]
pub struct AccountsView {
    accounts: Vec<Account>,
    /// Bản dựng có mã ứng dụng Google chưa (không có thì nút Kết nối YouTube tắt).
    youtube_ready: bool,
    /// Bản dựng kết nối được Facebook chưa (Meta App + cấu hình đăng nhập + hàm đổi mã).
    meta_ready: bool,
    /// Instagram kết nối được chưa (qua Facebook hoặc Instagram Login riêng).
    instagram_ready: bool,
    /// Instagram có nút kết nối riêng (Instagram Login, không cần Page).
    instagram_direct: bool,
    threads_ready: bool,
}

#[tauri::command]
pub fn accounts_list(state: State<'_, AppState>) -> CmdResult<AccountsView> {
    require_unlocked(&state)?;
    let conn = lock(&state)?;
    let ready = crate::publishing::meta_ready();
    Ok(AccountsView {
        accounts: accounts::list(&conn)?,
        youtube_ready: crate::publishing::google_app().is_some(),
        meta_ready: ready.facebook,
        instagram_ready: ready.instagram,
        instagram_direct: crate::publishing::meta_app().is_some_and(|m| m.instagram_ready()),
        threads_ready: ready.threads,
    })
}

/// Mở trình duyệt đăng nhập Google; trả tài khoản khi xong (chờ tối đa 5 phút).
#[tauri::command]
pub async fn account_connect_youtube(state: State<'_, AppState>) -> CmdResult<Account> {
    require_unlocked(&state)?;
    let db = state.db.clone();
    let secrets = state.secrets.clone();
    tauri::async_runtime::spawn_blocking(move || {
        crate::publishing::connect_youtube(&db, secrets.as_ref())
    })
    .await
    .map_err(|_| CommandError("Thao tác bị gián đoạn. Thử lại.".into()))?
    .map_err(CommandError)
}

/// Page để chọn sau khi đăng nhập Facebook (không có token).
#[derive(Serialize)]
pub struct PageView {
    page_id: String,
    page_name: String,
    instagram_username: Option<String>,
}

#[tauri::command]
pub async fn account_connect_meta(state: State<'_, AppState>) -> CmdResult<Vec<PageView>> {
    require_unlocked(&state)?;
    let pages = tauri::async_runtime::spawn_blocking(crate::publishing::connect_meta)
        .await
        .map_err(|_| CommandError("Thao tác bị gián đoạn. Thử lại.".into()))?
        .map_err(CommandError)?;
    let view = pages
        .iter()
        .map(|p| PageView {
            page_id: p.page_id.clone(),
            page_name: p.page_name.clone(),
            instagram_username: p.instagram_username.clone(),
        })
        .collect();
    *state
        .pending_pages
        .lock()
        .map_err(|_| CommandError("Lỗi bộ nhớ tạm. Thử lại.".into()))? = pages;
    Ok(view)
}

#[tauri::command]
pub fn account_choose_page(state: State<'_, AppState>, page_id: String) -> CmdResult<Vec<Account>> {
    require_unlocked(&state)?;
    if page_id.is_empty() || page_id.len() > 40 || !page_id.chars().all(|c| c.is_ascii_digit()) {
        return Err(CommandError("Mã Page không hợp lệ.".into()));
    }
    let choice = {
        let mut pending = state
            .pending_pages
            .lock()
            .map_err(|_| CommandError("Lỗi bộ nhớ tạm. Thử lại.".into()))?;
        let found = pending.iter().find(|p| p.page_id == page_id).cloned();
        pending.clear();
        found.ok_or_else(|| {
            CommandError("Phiên chọn Page đã hết. Bấm Kết nối Facebook lại.".into())
        })?
    };
    crate::publishing::save_page(&state.db, state.secrets.as_ref(), &choice).map_err(CommandError)
}

#[tauri::command]
pub async fn account_connect_threads(state: State<'_, AppState>) -> CmdResult<Account> {
    require_unlocked(&state)?;
    let db = state.db.clone();
    let secrets = state.secrets.clone();
    tauri::async_runtime::spawn_blocking(move || {
        crate::publishing::connect_threads(&db, secrets.as_ref())
    })
    .await
    .map_err(|_| CommandError("Thao tác bị gián đoạn. Thử lại.".into()))?
    .map_err(CommandError)
}

#[tauri::command]
pub fn account_disconnect(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    require_unlocked(&state)?;
    id_ok(&id)?;
    let key = {
        let conn = lock(&state)?;
        accounts::disable(&conn, &id)?
    };
    state.secrets.delete(&key)?;
    Ok(())
}

#[tauri::command]
pub fn queue_list(state: State<'_, AppState>) -> CmdResult<Vec<Item>> {
    require_unlocked(&state)?;
    let conn = lock(&state)?;
    Ok(queue::list(&conn, now())?)
}

#[tauri::command]
pub async fn queue_schedule(
    state: State<'_, AppState>,
    post_id: String,
    at: Option<String>,
    youtube_privacy: Option<String>,
) -> CmdResult<usize> {
    require_unlocked(&state)?;
    id_ok(&post_id)?;
    time_ok(&at)?;
    with_db(&state, move |c| {
        queue::schedule(
            c,
            &post_id,
            at.as_deref(),
            youtube_privacy.as_deref(),
            now(),
        )
        .map(|v| v.len())
    })
    .await
}

#[tauri::command]
pub async fn queue_cancel(state: State<'_, AppState>, post_id: String) -> CmdResult<usize> {
    require_unlocked(&state)?;
    id_ok(&post_id)?;
    with_db(&state, move |c| queue::cancel(c, &post_id)).await
}

#[tauri::command]
pub async fn queue_reschedule(
    state: State<'_, AppState>,
    target_id: String,
    at: String,
) -> CmdResult<()> {
    require_unlocked(&state)?;
    id_ok(&target_id)?;
    time_ok(&Some(at.clone()))?;
    with_db(&state, move |c| {
        queue::reschedule(c, &target_id, &at, now())
    })
    .await
}

#[tauri::command]
pub async fn queue_retry(
    state: State<'_, AppState>,
    target_id: String,
    at: Option<String>,
) -> CmdResult<()> {
    require_unlocked(&state)?;
    id_ok(&target_id)?;
    time_ok(&at)?;
    with_db(&state, move |c| {
        queue::retry(c, &target_id, at.as_deref(), now())
    })
    .await
}

#[tauri::command]
pub async fn queue_review_published(
    state: State<'_, AppState>,
    target_id: String,
    url: String,
) -> CmdResult<()> {
    require_unlocked(&state)?;
    id_ok(&target_id)?;
    if url.len() > 500 {
        return Err(CommandError("Địa chỉ bài quá dài.".into()));
    }
    with_db(&state, move |c| {
        queue::review_published(c, &target_id, &url)
    })
    .await
}

#[tauri::command]
pub async fn queue_review_not_published(
    state: State<'_, AppState>,
    target_id: String,
    at: Option<String>,
) -> CmdResult<()> {
    require_unlocked(&state)?;
    id_ok(&target_id)?;
    time_ok(&at)?;
    with_db(&state, move |c| {
        queue::review_not_published(c, &target_id, at.as_deref(), now())
    })
    .await
}

#[tauri::command]
pub fn queue_paused(state: State<'_, AppState>) -> CmdResult<bool> {
    require_unlocked(&state)?;
    let conn = lock(&state)?;
    Ok(queue::paused(&conn)?)
}

#[tauri::command]
pub fn queue_set_paused(state: State<'_, AppState>, paused: bool) -> CmdResult<bool> {
    require_unlocked(&state)?;
    let conn = lock(&state)?;
    Ok(queue::set_paused(&conn, paused)?)
}

/// Instagram riêng (Instagram Login, không cần Facebook Page). Trả tài khoản, không trả token.
#[tauri::command]
pub async fn account_connect_instagram(state: State<'_, AppState>) -> CmdResult<Account> {
    require_unlocked(&state)?;
    let db = state.db.clone();
    let secrets = state.secrets.clone();
    tauri::async_runtime::spawn_blocking(move || {
        crate::publishing::connect_instagram(&db, secrets.as_ref())
    })
    .await
    .map_err(|_| CommandError("Thao tác bị gián đoạn. Thử lại.".into()))?
    .map_err(CommandError)
}

/// Lịch sử đăng bài (chỉ đọc). Từ khóa tối đa 200 ký tự, trang 100 dòng.
#[tauri::command]
pub fn history_list(
    state: State<'_, AppState>,
    query: String,
    platform: Option<ai_ops_core::compat::Platform>,
    offset: usize,
) -> CmdResult<ai_ops_core::history::Page> {
    require_unlocked(&state)?;
    if query.len() > 800 || offset > 1_000_000 {
        return Err(CommandError("Bộ lọc không hợp lệ.".into()));
    }
    let conn = lock(&state)?;
    Ok(ai_ops_core::history::list(&conn, &query, platform, offset)?)
}

/// Bài cần chọn phiên bản sau đồng bộ (P-066).
#[tauri::command]
pub async fn sync_conflicts(
    state: State<'_, AppState>,
) -> CmdResult<Vec<ai_ops_core::sync_base::Conflict>> {
    require_unlocked(&state)?;
    with_db(&state, |c| ai_ops_core::sync_base::list(c)).await
}

/// Chọn phiên bản cho một trường: `use_file` = lấy bản trong file, không thì giữ bản phần mềm.
#[tauri::command]
pub async fn sync_conflict_resolve(
    state: State<'_, AppState>,
    post_id: String,
    field: ai_ops_core::sync_base::Field,
    use_file: bool,
) -> CmdResult<()> {
    require_unlocked(&state)?;
    id_ok(&post_id)?;
    with_db(&state, move |c| {
        ai_ops_core::sync_base::resolve(c, &post_id, field, use_file, now())
    })
    .await
}

/// "Áp dụng cho tất cả": chỉ các xung đột cùng loại trường.
#[tauri::command]
pub async fn sync_conflict_resolve_all(
    state: State<'_, AppState>,
    field: ai_ops_core::sync_base::Field,
    use_file: bool,
) -> CmdResult<ai_ops_core::sync_base::ResolveAll> {
    require_unlocked(&state)?;
    with_db(&state, move |c| {
        ai_ops_core::sync_base::resolve_all(c, field, use_file, now())
    })
    .await
}
