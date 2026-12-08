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
    pub fn parse(s: &str) -> Option<Status> {
        [Draft, Scheduled, Publishing, Published, Failed, NeedsReview]
            .into_iter()
            .find(|x| x.as_str() == s)
    }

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
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    transition_in(&tx, t)?;
    tx.commit()?;
    Ok(())
}

/// Như `transition` nhưng chạy trong giao dịch của người gọi (để gộp nhiều target của một bài).
pub fn transition_in(tx: &Connection, t: Transition<'_>) -> Result<()> {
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
    let changed = tx.execute(&sql, rusqlite::params_from_iter(params))?;
    if changed != 1 {
        return Err(CoreError::Conflict);
    }
    audit::write(
        tx,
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
    Ok(())
}

/// Một target mới cần tạo khi người dùng đặt lịch một bài nháp.
pub struct NewTarget<'a> {
    pub account_id: &'a str,
    pub platform: &'a str,
    pub format: &'a str,
    pub title: Option<&'a str>,
    pub caption: &'a str,
    pub privacy_status: Option<&'a str>,
}

/// Đặt lịch một bài: tạo các target ở `draft` rồi chuyển `draft → scheduled` (người dùng), tất cả trong
/// một giao dịch. Bài đã có target khác `draft` thì `Conflict` (không đặt lịch hai lần, ADR-V1-05).
/// Trả về id các target theo thứ tự `rows`.
pub fn schedule_post(
    conn: &mut Connection,
    post_id: &str,
    scheduled_at: &str,
    rows: &[NewTarget<'_>],
) -> Result<Vec<String>> {
    if rows.is_empty() {
        return Err(CoreError::Invalid("chưa có nền tảng nào".into()));
    }
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let busy: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM post_targets WHERE post_id = ?1 AND status <> 'draft')",
        [post_id],
        |r| r.get(0),
    )?;
    if busy {
        return Err(CoreError::Conflict);
    }
    tx.execute(
        "DELETE FROM post_targets WHERE post_id = ?1 AND status = 'draft'",
        [post_id],
    )?;
    let now = now_iso();
    let mut ids = Vec::with_capacity(rows.len());
    for r in rows {
        let id = crate::db::new_id();
        tx.execute(
            "INSERT INTO post_targets (id, post_id, platform_account_id, platform, format, title, caption,
               privacy_status, status, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'draft', ?9, ?9)",
            (
                &id,
                post_id,
                r.account_id,
                r.platform,
                r.format,
                r.title,
                r.caption,
                r.privacy_status,
                &now,
            ),
        )?;
        transition_in(
            &tx,
            Transition {
                id: &id,
                from: Draft,
                to: Scheduled,
                by: Actor::User,
                patch: vec![(Column::ScheduledAt, Some(scheduled_at.to_string()))],
                reason: None,
            },
        )?;
        ids.push(id);
    }
    tx.commit()?;
    Ok(ids)
}

/// Hủy lịch cả bài: mọi target `scheduled` về `draft` rồi xóa các target `draft` để bài quay lại Soạn bài.
/// Target đã đăng, đang đăng, lỗi hoặc cần xem lại thì giữ nguyên. Trả về số target đã hủy.
pub fn unschedule_post(conn: &mut Connection, post_id: &str) -> Result<usize> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let ids: Vec<String> = {
        let mut st =
            tx.prepare("SELECT id FROM post_targets WHERE post_id = ?1 AND status = 'scheduled'")?;
        let rows = st.query_map([post_id], |r| r.get(0))?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    for id in &ids {
        transition_in(
            &tx,
            Transition {
                id,
                from: Scheduled,
                to: Draft,
                by: Actor::User,
                patch: vec![(Column::ScheduledAt, None)],
                reason: Some("hủy lịch"),
            },
        )?;
    }
    tx.execute(
        "DELETE FROM post_targets WHERE post_id = ?1 AND status = 'draft'",
        [post_id],
    )?;
    tx.commit()?;
    Ok(ids.len())
}

/// Đổi tài khoản (P-040): chuyển các target còn `scheduled` và chưa gọi đăng (`publish_requested_at` rỗng)
/// từ tài khoản cũ sang tài khoản mới cùng nền tảng. Không đổi trạng thái. Target đã gọi đăng, đã đăng,
/// lỗi hoặc cần xem lại thì giữ nguyên tài khoản cũ để không mất dấu chống trùng. Bỏ qua bài đã có target
/// trên tài khoản mới. Gọi trong giao dịch của người gọi. Trả về số target đã chuyển.
pub fn move_scheduled(tx: &Connection, from_account: &str, to_account: &str) -> Result<usize> {
    let ids: Vec<String> = {
        let mut st = tx.prepare(
            "SELECT t.id FROM post_targets t
             WHERE t.platform_account_id = ?1 AND t.status = 'scheduled' AND t.publish_requested_at IS NULL
               AND NOT EXISTS (SELECT 1 FROM post_targets o WHERE o.post_id = t.post_id AND o.platform_account_id = ?2)",
        )?;
        let rows = st.query_map((from_account, to_account), |r| r.get(0))?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    let now = now_iso();
    for id in &ids {
        tx.execute(
            "UPDATE post_targets SET platform_account_id = ?2, updated_at = ?3
             WHERE id = ?1 AND status = 'scheduled' AND publish_requested_at IS NULL",
            (id, to_account, &now),
        )?;
        audit::write(
            tx,
            AuditEntry {
                actor: Actor::User,
                action: "target.account_moved",
                entity_type: "post_target",
                entity_id: Some(id),
                before: Some(serde_json::json!({ "platform_account_id": from_account })),
                after: Some(serde_json::json!({ "platform_account_id": to_account })),
                reason: Some("đổi tài khoản"),
            },
        )?;
    }
    Ok(ids.len())
}

/// Đổi giờ một target còn `scheduled` (không phải bước chuyển trạng thái). Dùng cho bài lỡ giờ.
pub fn reschedule(conn: &mut Connection, id: &str, scheduled_at: &str) -> Result<()> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let before: Option<String> = tx
        .query_row(
            "SELECT scheduled_at FROM post_targets WHERE id = ?1 AND status = 'scheduled'",
            [id],
            |r| r.get(0),
        )
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => CoreError::Conflict,
            e => e.into(),
        })?;
    tx.execute(
        "UPDATE post_targets SET scheduled_at = ?2, updated_at = ?3 WHERE id = ?1 AND status = 'scheduled'",
        (id, scheduled_at, now_iso()),
    )?;
    audit::write(
        &tx,
        AuditEntry {
            actor: Actor::User,
            action: "target.rescheduled",
            entity_type: "post_target",
            entity_id: Some(id),
            before: Some(serde_json::json!({ "scheduled_at": before })),
            after: Some(serde_json::json!({ "scheduled_at": scheduled_at })),
            reason: None,
        },
    )?;
    tx.commit()?;
    Ok(())
}

/// Ghi bước trung gian của target đang `publishing` (không đổi trạng thái).
pub fn record_step(
    conn: &Connection,
    id: &str,
    step: &str,
    upload_id: Option<&str>,
    container_id: Option<&str>,
) -> Result<()> {
    let changed = conn.execute(
        "UPDATE post_targets SET step = ?2,
           external_upload_id = COALESCE(?3, external_upload_id),
           external_container_id = COALESCE(?4, external_container_id),
           updated_at = ?5
         WHERE id = ?1 AND status = 'publishing'",
        (id, step, upload_id, container_id, now_iso()),
    )?;
    if changed != 1 {
        return Err(CoreError::Conflict);
    }
    Ok(())
}

/// Ghi mốc đăng NGAY TRƯỚC lời gọi tạo bài (ADR-V1-05). Chỉ ghi được một lần, khi target đang `publishing`.
pub fn mark_publish_requested(conn: &Connection, id: &str) -> Result<()> {
    let changed = conn.execute(
        "UPDATE post_targets SET publish_requested_at = ?2, updated_at = ?2
         WHERE id = ?1 AND status = 'publishing' AND publish_requested_at IS NULL",
        (id, now_iso()),
    )?;
    if changed != 1 {
        return Err(CoreError::Conflict);
    }
    Ok(())
}

/// Các cột xóa khi người dùng cho đăng lại (failed/needs_review → scheduled).
pub fn reset_columns(scheduled_at: &str) -> Vec<(Column, Option<String>)> {
    vec![
        (Column::ScheduledAt, Some(scheduled_at.to_string())),
        (Column::Step, None),
        (Column::ExternalUploadId, None),
        (Column::ExternalContainerId, None),
        (Column::PublishRequestedAt, None),
        (Column::LastErrorCode, None),
        (Column::LastErrorMessage, None),
        (Column::LockedAt, None),
    ]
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
