//! Nhật ký thao tác, chỉ thêm (trigger trong migration chặn sửa và xóa).

use rusqlite::Connection;

use crate::clock::now_iso;
use crate::Result;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Actor {
    User,
    System,
}

impl Actor {
    pub fn as_str(self) -> &'static str {
        match self {
            Actor::User => "user",
            Actor::System => "system",
        }
    }
}

pub struct AuditEntry<'a> {
    pub actor: Actor,
    pub action: &'a str,
    pub entity_type: &'a str,
    pub entity_id: Option<&'a str>,
    pub before: Option<serde_json::Value>,
    pub after: Option<serde_json::Value>,
    pub reason: Option<&'a str>,
}

pub fn write(conn: &Connection, e: AuditEntry<'_>) -> Result<()> {
    conn.execute(
        "INSERT INTO audit_log (actor, action, entity_type, entity_id, before, after, reason, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        (
            e.actor.as_str(),
            e.action,
            e.entity_type,
            e.entity_id,
            e.before.map(|v| v.to_string()),
            e.after.map(|v| v.to_string()),
            e.reason,
            now_iso(),
        ),
    )?;
    Ok(())
}
