//! Tài khoản nền tảng đã kết nối (P-040). DB chỉ giữ `credential_key` trỏ vào Windows Credential Manager,
//! không bao giờ giữ token (ADR-B-02).

use rusqlite::Connection;
use serde::Serialize;

use crate::audit::{self, Actor, AuditEntry};
use crate::clock::now_iso;
use crate::compat::Platform;
use crate::{CoreError, Result};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Account {
    pub id: String,
    pub platform: String,
    pub external_account_id: String,
    pub display_name: String,
    pub enabled: bool,
    #[serde(skip)]
    pub credential_key: String,
    pub token_expires_at: Option<String>,
    pub connected_at: String,
}

const COLS: &str =
    "id, platform, external_account_id, display_name, enabled, credential_key, token_expires_at, connected_at";

fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Account> {
    Ok(Account {
        id: r.get(0)?,
        platform: r.get(1)?,
        external_account_id: r.get(2)?,
        display_name: r.get(3)?,
        enabled: r.get::<_, i64>(4)? == 1,
        credential_key: r.get(5)?,
        token_expires_at: r.get(6)?,
        connected_at: r.get(7)?,
    })
}

pub fn list(conn: &Connection) -> Result<Vec<Account>> {
    let mut st = conn.prepare(&format!(
        "SELECT {COLS} FROM platform_accounts ORDER BY platform, display_name"
    ))?;
    let out = st.query_map([], row)?.collect::<rusqlite::Result<_>>()?;
    Ok(out)
}

/// Tài khoản đang bật của một nền tảng (v0.0: mỗi nền tảng một tài khoản).
pub fn enabled_for(conn: &Connection, platform: Platform) -> Result<Option<Account>> {
    let mut st = conn.prepare(&format!(
        "SELECT {COLS} FROM platform_accounts WHERE platform = ?1 AND enabled = 1 ORDER BY connected_at DESC LIMIT 1"
    ))?;
    let mut rows = st.query_map([platform.as_str()], row)?;
    Ok(rows.next().transpose()?)
}

/// Thêm hoặc cập nhật tài khoản sau khi kết nối xong (token đã nằm trong kho bí mật dưới `credential_key`).
pub fn upsert(
    conn: &Connection,
    platform: Platform,
    external_account_id: &str,
    display_name: &str,
    credential_key: &str,
    scopes: &[String],
    token_expires_at: Option<&str>,
) -> Result<Account> {
    if external_account_id.is_empty() || external_account_id.len() > 200 {
        return Err(CoreError::Invalid("mã tài khoản không hợp lệ".into()));
    }
    let name: String = display_name.chars().take(200).collect();
    let now = now_iso();
    let scopes = serde_json::to_string(scopes).expect("mảng chuỗi luôn ra JSON");
    conn.execute(
        "INSERT INTO platform_accounts (id, platform, external_account_id, display_name, enabled, scopes,
           credential_key, token_expires_at, connected_at)
         VALUES (?1, ?2, ?3, ?4, 1, ?5, ?6, ?7, ?8)
         ON CONFLICT (platform, external_account_id) DO UPDATE SET display_name = excluded.display_name,
           enabled = 1, scopes = excluded.scopes, credential_key = excluded.credential_key,
           token_expires_at = excluded.token_expires_at, connected_at = excluded.connected_at",
        (
            crate::db::new_id(),
            platform.as_str(),
            external_account_id,
            &name,
            &scopes,
            credential_key,
            token_expires_at,
            &now,
        ),
    )?;
    let acc = conn.query_row(
        &format!(
            "SELECT {COLS} FROM platform_accounts WHERE platform = ?1 AND external_account_id = ?2"
        ),
        (platform.as_str(), external_account_id),
        row,
    )?;
    audit::write(
        conn,
        AuditEntry {
            actor: Actor::User,
            action: "account.connected",
            entity_type: "platform_account",
            entity_id: Some(&acc.id),
            before: None,
            after: Some(
                serde_json::json!({ "platform": acc.platform, "display_name": acc.display_name }),
            ),
            reason: None,
        },
    )?;
    Ok(acc)
}

/// Ngắt kết nối: tắt tài khoản (giữ dòng vì lịch sử bài đăng trỏ tới). Bài đã lên lịch của tài khoản này
/// sẽ không đăng được và hiện lỗi; người dùng hủy hoặc kết nối lại. Trả về `credential_key` để vỏ xóa token.
pub fn disable(conn: &Connection, id: &str) -> Result<String> {
    let key: String = conn
        .query_row(
            "SELECT credential_key FROM platform_accounts WHERE id = ?1",
            [id],
            |r| r.get(0),
        )
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => CoreError::NotFound("tài khoản".into()),
            e => e.into(),
        })?;
    conn.execute(
        "UPDATE platform_accounts SET enabled = 0 WHERE id = ?1",
        [id],
    )?;
    audit::write(
        conn,
        AuditEntry {
            actor: Actor::User,
            action: "account.disconnected",
            entity_type: "platform_account",
            entity_id: Some(id),
            before: None,
            after: None,
            reason: None,
        },
    )?;
    Ok(key)
}
