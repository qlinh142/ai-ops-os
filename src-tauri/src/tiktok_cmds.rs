//! TikTok (gửi vào hộp thư). Token ở Windows Credential Manager, không lệnh nào trả token (CLAUDE.md luật 6).
//! Client secret chỉ nằm ở hàm đổi mã trên cloud; phần mềm chỉ có Client key (không bí mật).

use std::sync::{Arc, Mutex};

use ai_ops_core::db::Connection;
use ai_ops_core::platforms::tiktok::{self as api, SendStatus, Tokens};
use ai_ops_core::platforms::youtube::agent;
use ai_ops_core::platforms::SecretStore;
use ai_ops_core::tiktok::{self, Account, SendView};
use serde::Serialize;
use tauri::State;

use crate::commands::{id_ok, lock, require_unlocked, CmdResult, CommandError};
use crate::publishing::{
    bind, query_param, wait_callback, FAIL_TEXT, FAIL_TITLE, OK_TEXT, OK_TITLE,
};
use crate::AppState;

/// Client key Production (TikTok duyệt 30/12/2026). Không bí mật. Muốn dựng bản thử Sandbox thì đặt
/// CP_TIKTOK_CLIENT_KEY lúc build; hàm đổi mã trên cloud phải dùng cùng key và secret.
const PRODUCTION_CLIENT_KEY: &str = "aw9yffzavzkhc3m5";

fn client_key() -> &'static str {
    option_env!("CP_TIKTOK_CLIENT_KEY")
        .map(str::trim)
        .filter(|k| !k.is_empty())
        .unwrap_or(PRODUCTION_CLIENT_KEY)
}

fn exchange_base() -> Result<String, String> {
    crate::publishing::meta_app()
        .map(|m| m.exchange_url)
        .ok_or_else(|| "Bản dựng này chưa có hàm đổi mã trên cloud.".to_string())
}

fn gone() -> CommandError {
    CommandError("Thao tác bị gián đoạn. Thử lại.".into())
}

fn db_err() -> String {
    "Cơ sở dữ liệu bị khóa.".to_string()
}

#[derive(Serialize)]
pub struct TikTokInfo {
    pub account: Option<Account>,
    pub sends: Vec<SendView>,
    pub daily_limit: i64,
}

#[tauri::command]
pub fn tiktok_get(state: State<'_, AppState>) -> CmdResult<TikTokInfo> {
    require_unlocked(&state)?;
    let conn = lock(&state)?;
    Ok(TikTokInfo {
        account: tiktok::account(&conn)?,
        sends: tiktok::latest_sends(&conn)?,
        daily_limit: tiktok::MAX_PENDING_PER_DAY,
    })
}

/// Đăng nhập TikTok trên trình duyệt (PKCE), đổi mã qua cloud, lưu token vào kho bí mật.
fn connect(db: &Mutex<Connection>, store: &dyn SecretStore) -> Result<Account, String> {
    let base = exchange_base()?;
    let (listener, port) = bind()?;
    let redirect = api::redirect_uri(port);
    let (verifier, challenge) = api::pkce();
    let state = api::new_state();
    let url = api::auth_url(client_key(), &redirect, &challenge, &state);
    let code = wait_callback(listener, api::CALLBACK_PATH, &url, |q| {
        if query_param(q, "state").as_deref() != Some(state.as_str()) {
            return (
                Err("Phiên đăng nhập không khớp. Thử lại.".into()),
                FAIL_TITLE,
                FAIL_TEXT,
            );
        }
        match query_param(q, "code") {
            Some(c) if !c.is_empty() => (Ok(c), OK_TITLE, OK_TEXT),
            _ => (
                Err("TikTok chưa cho phép (bạn đã bấm Hủy trên trang TikTok).".into()),
                FAIL_TITLE,
                FAIL_TEXT,
            ),
        }
    })?;
    let a = agent(None);
    let now = time::OffsetDateTime::now_utc();
    let tokens = api::exchange(&a, &base, &code, &verifier, &redirect, now.unix_timestamp())
        .map_err(|e| e.message)?;
    let name = api::display_name(&a, &tokens.access_token).unwrap_or_default();
    let json = serde_json::to_string(&tokens).map_err(|e| e.to_string())?;
    store
        .set(&tiktok::credential_key(&tokens.open_id), &json)
        .map_err(|e| e.to_string())?;
    let conn = db.lock().map_err(|_| db_err())?;
    if let Some(old) = tiktok::account(&conn).map_err(|e| e.to_string())? {
        if old.open_id != tokens.open_id {
            let _ = store.delete(&tiktok::credential_key(&old.open_id));
        }
    }
    tiktok::set_account(&conn, &tokens.open_id, &name, now).map_err(|e| e.to_string())?;
    tiktok::account(&conn)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Không lưu được tài khoản.".to_string())
}

#[tauri::command]
pub async fn tiktok_connect(state: State<'_, AppState>) -> CmdResult<Account> {
    require_unlocked(&state)?;
    let db = state.db.clone();
    let secrets = state.secrets.clone();
    tauri::async_runtime::spawn_blocking(move || connect(&db, secrets.as_ref()))
        .await
        .map_err(|_| gone())?
        .map_err(CommandError)
}

#[tauri::command]
pub fn tiktok_disconnect(state: State<'_, AppState>) -> CmdResult<()> {
    require_unlocked(&state)?;
    let old = {
        let conn = lock(&state)?;
        tiktok::clear_account(&conn)?
    };
    if let Some(open_id) = old {
        state.secrets.delete(&tiktok::credential_key(&open_id))?;
    }
    Ok(())
}

/// Token còn hạn (tự làm mới và lưu lại khi gần hết hạn).
fn fresh_token(store: &dyn SecretStore, open_id: &str) -> Result<String, String> {
    let key = tiktok::credential_key(open_id);
    let raw = store
        .get(&key)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Mất token TikTok. Vào Tài khoản → Kết nối TikTok lại.".to_string())?;
    let t: Tokens =
        serde_json::from_str(&raw).map_err(|_| "Token TikTok hỏng. Kết nối lại.".to_string())?;
    let now = time::OffsetDateTime::now_utc().unix_timestamp();
    if !t.needs_refresh(now) {
        return Ok(t.access_token);
    }
    if t.refresh_expires_at <= now {
        return Err(
            "Kết nối TikTok đã hết hạn (1 năm). Vào Tài khoản → Kết nối TikTok lại.".into(),
        );
    }
    let n = api::refresh(&agent(None), &exchange_base()?, &t, now).map_err(|e| e.message)?;
    let json = serde_json::to_string(&n).map_err(|e| e.to_string())?;
    store.set(&key, &json).map_err(|e| e.to_string())?;
    Ok(n.access_token)
}

/// Gửi video của bài vào hộp thư TikTok. Trả caption để giao diện chép sẵn cho người dùng dán trong TikTok.
fn send(db: &Mutex<Connection>, store: &dyn SecretStore, post_id: &str) -> Result<String, String> {
    let job = {
        let conn = db.lock().map_err(|_| db_err())?;
        tiktok::begin_send(&conn, post_id, time::OffsetDateTime::now_utc())
            .map_err(|e| e.to_string())?
    };
    let result = fresh_token(store, &job.open_id).and_then(|tok| {
        let mut progress = |text: String| {
            if let Ok(conn) = db.lock() {
                let _ = tiktok::set_progress(&conn, &job.send_id, &text);
            }
        };
        let cloud = exchange_base().ok();
        api::send_to_inbox(
            &tok,
            &job.video_path,
            job.video_size,
            "video/mp4",
            cloud.as_deref(),
            &mut progress,
        )
        .map_err(|e| e.message)
    });
    let conn = db.lock().map_err(|_| db_err())?;
    let now = time::OffsetDateTime::now_utc();
    match &result {
        Ok(pid) => tiktok::finish_send(&conn, &job.send_id, Ok(pid), now),
        Err(e) => tiktok::finish_send(&conn, &job.send_id, Err(e), now),
    }
    .map_err(|e| e.to_string())?;
    result.map(|_| job.caption)
}

/// Chế độ tự động (0.0.53): gửi lần lượt các bài "Đăng ngay" vào hộp thư TikTok, trên luồng riêng để không
/// giữ lần đồng bộ. Mỗi bài đi qua `send` như nút bấm tay, nên chống gửi trùng và giới hạn 24 giờ giữ nguyên.
/// Lỗi được ghi ở dòng gửi (thẻ bài trong Hàng đợi hiện lý do, người dùng bấm gửi lại); không tự gửi lại.
pub fn auto_send(db: Arc<Mutex<Connection>>, store: Arc<dyn SecretStore>, post_ids: Vec<String>) {
    if post_ids.is_empty() {
        return;
    }
    std::thread::spawn(move || {
        for id in post_ids {
            match send(&db, store.as_ref(), &id) {
                Ok(_) => eprintln!("tự gửi TikTok: đã vào hộp thư"),
                Err(e) => eprintln!("tự gửi TikTok thất bại: {e}"),
            }
        }
    });
}

#[tauri::command]
pub async fn tiktok_send(state: State<'_, AppState>, post_id: String) -> CmdResult<String> {
    require_unlocked(&state)?;
    id_ok(&post_id)?;
    let db = state.db.clone();
    let secrets = state.secrets.clone();
    tauri::async_runtime::spawn_blocking(move || send(&db, secrets.as_ref(), &post_id))
        .await
        .map_err(|_| gone())?
        .map_err(CommandError)
}

/// Hỏi TikTok các video đã vào hộp thư: người dùng đã đăng chưa, hay TikTok báo lỗi. Lỗi mạng thì bỏ qua lần này.
fn refresh_status(db: &Mutex<Connection>, store: &dyn SecretStore) -> Result<(), String> {
    let (acc, open) = {
        let conn = db.lock().map_err(|_| db_err())?;
        let now = time::OffsetDateTime::now_utc();
        (
            tiktok::account(&conn).map_err(|e| e.to_string())?,
            tiktok::open_sends(&conn, now).map_err(|e| e.to_string())?,
        )
    };
    let (Some(acc), false) = (acc, open.is_empty()) else {
        return Ok(());
    };
    let tok = fresh_token(store, &acc.open_id)?;
    for (send_id, publish_id) in open.into_iter().take(20) {
        let Ok(st) = api::fetch_status(&tok, &publish_id) else {
            continue;
        };
        let conn = db.lock().map_err(|_| db_err())?;
        let now = time::OffsetDateTime::now_utc();
        let r = match st {
            SendStatus::Posted => tiktok::mark_status(&conn, &send_id, true, None, now),
            SendStatus::Failed(why) => tiktok::mark_status(&conn, &send_id, false, Some(&why), now),
            SendStatus::Processing | SendStatus::InInbox => Ok(()),
        };
        r.map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub async fn tiktok_refresh_status(state: State<'_, AppState>) -> CmdResult<()> {
    require_unlocked(&state)?;
    let db: Arc<Mutex<Connection>> = state.db.clone();
    let secrets = state.secrets.clone();
    tauri::async_runtime::spawn_blocking(move || refresh_status(&db, secrets.as_ref()))
        .await
        .map_err(|_| gone())?
        .map_err(CommandError)
}
