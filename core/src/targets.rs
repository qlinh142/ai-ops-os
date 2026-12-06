//! Vòng đời `post_targets` (docs/DATABASE_SCHEMA.md). Mọi bước chuyển phải đi qua đây.
//! Chống đăng trùng (ADR-V1-05): khi `publish_requested_at` đã có giá trị, lỗi không rõ
//! dẫn tới `needs_review`, không bao giờ tự quay lại `scheduled`.

use rusqlite::{types::Value, Connection, TransactionBehavior};
use serde::{Deserialize, Serialize};

use crate::audit::{self, Actor, AuditEntry};
use crate::clock::now_iso;
use crate::{CoreError, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Draft,
    Scheduled,
    Publishing,
    Published,
    Failed,
    NeedsReview,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Draft => "draft",
            Status::Scheduled => "scheduled",
            Status::Publishing => "publishing",
            Status::Published => "published",
            Status::Failed => "failed",
            Status::NeedsReview => "needs_review",
        }
    }
}

use Status::*;

/// 9 bước chuyển hợp lệ, khớp bảng trong DATABASE_SCHEMA.md.
pub const TRANSITIONS: [(Status, Status, Actor); 9] = [
    (Draft, Scheduled, Actor::User),
    (Scheduled, Draft, Actor::User),
    (Scheduled, Publishing, Actor::System),
    (Publishing, Published, Actor::System),
    (Publishing, Failed, Actor::System),
    (Publishing, NeedsReview, Actor::System),
    (Failed, Scheduled, Actor::User),
    (NeedsReview, Published, Actor::User),
    (NeedsReview, Scheduled, Actor::User),
];

pub fn can_transition(from: Status, to: Status, by: Actor) -> bool {
    TRANSITIONS
        .iter()
        .any(|&(f, t, b)| f == from && t == to && b == by)
}

/// Kết quả khi adapter báo lỗi. Sau mốc đăng, chỉ khi nền tảng từ chối rõ ràng mới được `failed`
/// (vì `failed` cho phép thử lại); còn lại là `needs_review`.
pub fn outcome_for_error(publish_requested: bool, definitive_rejection: bool) -> Status {
    if !publish_requested || definitive_rejection {
        Failed
    } else {
        NeedsReview
    }
}

/// Các cột được phép đổi cùng bước chuyển. Dùng enum để danh sách cho phép được trình biên dịch kiểm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Column {
    ScheduledAt,
    Step,
    ExternalUploadId,
    ExternalContainerId,
    PublishRequestedAt,
    ExternalPostId,
    ExternalUrl,
    PublishedAt,
    LastErrorCode,
    LastErrorMessage,
    LockedAt,
    ReviewNote,
}

impl Column {
    fn name(self) -> &'static str {
        match self {
            Column::ScheduledAt => "scheduled_at",
            Column::Step => "step",
            Column::ExternalUploadId => "external_upload_id",
            Column::ExternalContainerId => "external_container_id",
            Column::PublishRequestedAt => "publish_requested_at",
            Column::ExternalPostId => "external_post_id",
            Column::ExternalUrl => "external_url",
            Column::PublishedAt => "published_at",
            Column::LastErrorCode => "last_error_code",
            Column::LastErrorMessage => "last_error_message",
            Column::LockedAt => "locked_at",
            Column::ReviewNote => "review_note",
        }
    }
}

pub struct Transition<'a> {
    pub id: &'a str,
    pub from: Status,
    pub to: Status,
    pub by: Actor,
    pub patch: Vec<(Column, Option<String>)>,
    pub reason: Option<&'a str>,
}

/// Đổi trạng thái có điều kiện trong giao dịch `BEGIN IMMEDIATE`:
/// `UPDATE … WHERE id = ? AND status = ?`. Đổi 0 dòng nghĩa là trạng thái đã khác → `Conflict`.
/// Ghi `audit_log` trong cùng giao dịch.
pub fn transition(conn: &mut Connection, t: Transition<'_>) -> Result<()> {
    if !can_transition(t.from, t.to, t.by) {
        return Err(CoreError::IllegalTransition {
            from: t.from.as_str().into(),
            to: t.to.as_str().into(),
        });
    }
    let mut sets = vec!["status = ?3".to_string(), "updated_at = ?4".to_string()];
    let mut params: Vec<Value> = vec![
        t.id.to_string().into(),
        t.from.as_str().to_string().into(),
        t.to.as_str().to_string().into(),
        now_iso().into(),
    ];
    for (i, (col, val)) in t.patch.iter().enumerate() {
        if t.patch[..i].iter().any(|(c, _)| c == col) {
            return Err(CoreError::Invalid(format!("cột {} bị lặp", col.name())));
        }
        sets.push(format!("{} = ?{}", col.name(), i + 5));
        params.push(val.clone().map(Value::from).unwrap_or(Value::Null));
    }
    let sql = format!(
        "UPDATE post_targets SET {} WHERE id = ?1 AND status = ?2",
        sets.join(", ")
    );

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let changed = tx.execute(&sql, rusqlite::params_from_iter(params))?;
    if changed != 1 {
        return Err(CoreError::Conflict);
    }
    audit::write(
        &tx,
        AuditEntry {
            actor: t.by,
            action: "target.transition",
            entity_type: "post_target",
            entity_id: Some(t.id),
            before: Some(serde_json::json!({ "status": t.from.as_str() })),
            after: Some(serde_json::json!({ "status": t.to.as_str() })),
            reason: t.reason,
        },
    )?;
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Status; 6] = [Draft, Scheduled, Publishing, Published, Failed, NeedsReview];

    #[test]
    fn exactly_nine_rules_and_nothing_else() {
        let mut allowed = 0;
        for from in ALL {
            for to in ALL {
                for by in [Actor::User, Actor::System] {
                    if can_transition(from, to, by) {
                        allowed += 1;
                    }
                }
            }
        }
        assert_eq!(allowed, 9);
        assert!(!can_transition(Published, Scheduled, Actor::User));
        assert!(
            !can_transition(NeedsReview, Scheduled, Actor::System),
            "hệ thống không được tự đăng lại"
        );
        assert!(!can_transition(Scheduled, Publishing, Actor::User));
    }

    #[test]
    fn errors_after_publish_mark_go_to_review() {
        assert_eq!(outcome_for_error(false, false), Failed);
        assert_eq!(outcome_for_error(false, true), Failed);
        assert_eq!(outcome_for_error(true, false), NeedsReview);
        assert_eq!(outcome_for_error(true, true), Failed);
    }
}
