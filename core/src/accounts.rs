//! Tài khoản nền tảng đã kết nối (P-040). DB chỉ giữ `credential_key` trỏ vào Windows Credential Manager,
//! không bao giờ giữ token (ADR-B-02).

use rusqlite::{Connection, TransactionBehavior};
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
    /// Tài khoản cá nhân đã đăng nhập khi kết nối (tên Facebook sở hữu Page); None nếu chính là tài khoản đăng.
    pub login_name: Option<String>,
}

const COLS: &str =
    "id, platform, external_account_id, display_name, enabled, credential_key, token_expires_at, connected_at, login_name";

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
        login_name: r.get(8)?,
    })
}

/// Ghi tài khoản cá nhân đã đăng nhập khi kết nối (None: xóa). Gọi ngay sau `upsert`.
pub fn set_login_name(conn: &Connection, id: &str, login_name: Option<&str>) -> Result<()> {
    let name = login_name
        .map(|n| n.trim().chars().take(200).collect::<String>())
        .filter(|n| !n.is_empty());
    conn.execute(
        "UPDATE platform_accounts SET login_name = ?2 WHERE id = ?1",
        (id, name),
    )?;
    Ok(())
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

/// Kết quả đổi tài khoản: khóa token của tài khoản cũ (vỏ xóa khỏi kho bí mật) và số bài đã chuyển.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Replaced {
    pub credential_keys: Vec<String>,
    pub moved_targets: usize,
}

/// Đổi tài khoản (v0.0: mỗi nền tảng một tài khoản). Sau khi kết nối `keep_id`, tắt mọi tài khoản khác
/// đang bật của cùng nền tảng và chuyển bài đã lên lịch (chưa gọi đăng) của chúng sang `keep_id`.
pub fn replace_others(conn: &mut Connection, keep_id: &str) -> Result<Replaced> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let platform: String = tx
        .query_row(
            "SELECT platform FROM platform_accounts WHERE id = ?1 AND enabled = 1",
            [keep_id],
            |r| r.get(0),
        )
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => CoreError::NotFound("tài khoản".into()),
            e => e.into(),
        })?;
    let old: Vec<(String, String)> = {
        let mut st = tx.prepare(
            "SELECT id, credential_key FROM platform_accounts WHERE platform = ?1 AND enabled = 1 AND id <> ?2",
        )?;
        let rows = st.query_map((&platform, keep_id), |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    let mut out = Replaced::default();
    for (id, key) in old {
        tx.execute(
            "UPDATE platform_accounts SET enabled = 0 WHERE id = ?1",
            [&id],
        )?;
        let moved = crate::targets::move_scheduled(&tx, &id, keep_id)?;
        audit::write(
            &tx,
            AuditEntry {
                actor: Actor::User,
                action: "account.replaced",
                entity_type: "platform_account",
                entity_id: Some(&id),
                before: None,
                after: Some(serde_json::json!({ "replaced_by": keep_id, "moved_targets": moved })),
                reason: Some("đổi tài khoản"),
            },
        )?;
        out.moved_targets += moved;
        out.credential_keys.push(key);
    }
    tx.commit()?;
    Ok(out)
}
