//! Scheduler trong phần mềm (ADR-B-04). Mỗi lượt lấy MỘT target đến giờ, đăng tuần tự.
//! Luật chống đăng trùng (CLAUDE.md luật 4, ADR-V1-05):
//! - Thử lại tự động chỉ khi lỗi tạm thời VÀ `publish_requested_at` còn trống, tối đa `MAX_TRIES` lần.
//! - Sau mốc đăng: lỗi không rõ → `needs_review`, không bao giờ tự đăng lại.
//! - Trễ hơn 15 phút: không tự đăng (bài hiện "lỡ giờ" ở Hàng đợi).
//!
//! Không giữ khóa DB trong lúc gọi nền tảng.

use std::sync::{Arc, Mutex, MutexGuard};

use rusqlite::Connection;
use serde::Serialize;
use time::OffsetDateTime;

use crate::audit::Actor;
use crate::clock::{now_iso, to_iso};
use crate::platforms::{Job, Progress, PublishError, Published, Publisher, Step};
use crate::queue::{self, LATE_LIMIT};
use crate::targets::{self, outcome_for_error, Column, Status, Transition};
use crate::{CoreError, Result};

pub const MAX_TRIES: u32 = 3;
const ERROR_MESSAGE_MAX: usize = 500;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Outcome {
    pub target_id: String,
    pub status: Status,
    pub tries: u32,
}

fn guard(db: &Mutex<Connection>) -> Result<MutexGuard<'_, Connection>> {
    db.lock()
        .map_err(|_| CoreError::Invalid("khóa dữ liệu bị hỏng".into()))
}

/// Gọi khi mở phần mềm: target kẹt ở `publishing` do phần mềm tắt giữa chừng.
/// Chưa tới mốc đăng → `failed` (đăng lại an toàn); đã tới mốc → `needs_review`.
pub fn recover_interrupted(conn: &mut Connection) -> Result<usize> {
    let rows: Vec<(String, bool)> = {
        let mut st = conn.prepare(
            "SELECT id, publish_requested_at IS NOT NULL FROM post_targets WHERE status = 'publishing'",
        )?;
        let r = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        r.collect::<rusqlite::Result<_>>()?
    };
    for (id, requested) in &rows {
        let to = outcome_for_error(*requested, false);
        targets::transition(
            conn,
            Transition {
                id,
                from: Status::Publishing,
                to,
                by: Actor::System,
                patch: vec![
                    (Column::LastErrorCode, Some("interrupted".into())),
                    (
                        Column::LastErrorMessage,
                        Some(if *requested {
                            "Phần mềm tắt lúc đang đăng. Hãy kiểm tra trên nền tảng xem bài đã lên chưa.".into()
                        } else {
                            "Phần mềm tắt trước khi gửi bài. Chưa có bài trên nền tảng, có thể đăng lại.".into()
                        }),
                    ),
                    (Column::LockedAt, None),
                ],
                reason: Some("phần mềm tắt giữa chừng"),
            },
        )?;
    }
    Ok(rows.len())
}

/// Target đến giờ sớm nhất, chưa trễ quá 15 phút. Tạm dừng thì không có.
pub fn next_due(conn: &Connection, now: OffsetDateTime) -> Result<Option<String>> {
    next_due_on(conn, now, None)
}

/// Như `next_due`, chỉ lấy target của một nền tảng (`None` = mọi nền tảng). 0.0.32: mỗi nền tảng một luồng đăng.
pub fn next_due_on(
    conn: &Connection,
    now: OffsetDateTime,
    platform: Option<&str>,
) -> Result<Option<String>> {
    if queue::paused(conn)? {
        return Ok(None);
    }
    let mut st = conn.prepare(
        "SELECT id FROM post_targets WHERE status = 'scheduled' AND scheduled_at <= ?1 AND scheduled_at >= ?2
         AND (?3 IS NULL OR platform = ?3)
         ORDER BY scheduled_at LIMIT 1",
    )?;
    let mut rows = st.query_map(
        rusqlite::params![to_iso(now), to_iso(now - LATE_LIMIT), platform],
        |r| r.get::<_, String>(0),
    )?;
    Ok(rows.next().transpose()?)
}

/// Giờ của target chờ gần nhất (để vỏ biết khi nào thức dậy), bỏ qua bài lỡ giờ.
pub fn next_wake(conn: &Connection, now: OffsetDateTime) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT MIN(scheduled_at) FROM post_targets WHERE status = 'scheduled' AND scheduled_at >= ?1",
            [to_iso(now - LATE_LIMIT)],
            |r| r.get(0),
        )
        .unwrap_or(None))
}

fn load_job(conn: &Connection, id: &str) -> Result<(Job, bool)> {
    conn.query_row(
        "SELECT t.id, t.platform, a.external_account_id, a.credential_key, t.format, v.source_path, v.size_bytes,
                t.title, COALESCE(t.caption, ''), t.privacy_status, t.external_upload_id, t.external_container_id,
                a.enabled = 1 AND v.status = 'ready'
         FROM post_targets t
         JOIN platform_accounts a ON a.id = t.platform_account_id
         JOIN posts p ON p.id = t.post_id
         JOIN videos v ON v.id = p.video_id
         WHERE t.id = ?1",
        [id],
        |r| {
            Ok((
                Job {
                    target_id: r.get(0)?,
                    platform: r.get(1)?,
                    account_external_id: r.get(2)?,
                    credential_key: r.get(3)?,
                    format: r.get(4)?,
                    video_path: r.get(5)?,
                    video_size: r.get::<_, i64>(6)? as u64,
                    title: r.get(7)?,
                    caption: r.get(8)?,
                    privacy_status: r.get(9)?,
                    external_upload_id: r.get(10)?,
                    external_container_id: r.get(11)?,
                },
                r.get(12)?,
            ))
        },
    )
    .map_err(CoreError::from)
}

struct DbProgress<'a> {
    db: &'a Mutex<Connection>,
    id: &'a str,
    requested: bool,
}

impl Progress for DbProgress<'_> {
    fn step(
        &mut self,
        step: Step,
        upload_id: Option<&str>,
        container_id: Option<&str>,
    ) -> Result<()> {
        let conn = guard(self.db)?;
        targets::record_step(&conn, self.id, step.as_str(), upload_id, container_id)
    }
    fn mark_publish_requested(&mut self) -> Result<()> {
        let conn = guard(self.db)?;
        targets::mark_publish_requested(&conn, self.id)?;
        self.requested = true;
        Ok(())
    }
}

fn short(msg: &str) -> String {
    msg.chars().take(ERROR_MESSAGE_MAX).collect()
}

/// Một lượt: nhận target đến giờ, đăng, ghi kết quả. Trả None nếu không có gì để đăng.
/// `publisher_for(platform)` trả adapter; `backoff(lần)` chờ giữa các lần thử lại (test truyền hàm rỗng).
pub fn run_once(
    db: &Mutex<Connection>,
    now: OffsetDateTime,
    publisher_for: &dyn Fn(&str) -> Option<Arc<dyn Publisher>>,
    backoff: &dyn Fn(u32),
) -> Result<Option<Outcome>> {
    run_once_on(db, now, None, publisher_for, backoff)
}

/// Một lượt cho một nền tảng (`None` = mọi nền tảng). Các luồng khác nền tảng chạy song song an toàn:
/// mỗi target chỉ được nhận một lần (scheduled → publishing trong cùng khóa DB), mốc đăng và luật
/// không đăng lại vẫn giữ nguyên cho từng target.
pub fn run_once_on(
    db: &Mutex<Connection>,
    now: OffsetDateTime,
    platform: Option<&str>,
    publisher_for: &dyn Fn(&str) -> Option<Arc<dyn Publisher>>,
    backoff: &dyn Fn(u32),
) -> Result<Option<Outcome>> {
    // 1. Nhận việc: scheduled → publishing trong giao dịch, rồi nhả khóa.
    let (job, usable, attempt_id) = {
        let mut conn = guard(db)?;
        let Some(id) = next_due_on(&conn, now, platform)? else {
            return Ok(None);
        };
        let (job, usable) = load_job(&conn, &id)?;
        targets::transition(
            &mut conn,
            Transition {
                id: &id,
                from: Status::Scheduled,
                to: Status::Publishing,
                by: Actor::System,
                patch: vec![(Column::LockedAt, Some(now_iso())), (Column::Step, None)],
                reason: None,
            },
        )?;
        let attempt_id = crate::db::new_id();
        conn.execute(
            "INSERT INTO publish_attempts (id, target_id, started_at) VALUES (?1, ?2, ?3)",
            (&attempt_id, &id, now_iso()),
        )?;
        (job, usable, attempt_id)
    };

    // 2. Gọi nền tảng, không giữ khóa DB.
    let mut progress = DbProgress {
        db,
        id: &job.target_id,
        requested: false,
    };
    let mut tries = 0;
    let result: std::result::Result<Published, PublishError> = if !usable {
        Err(PublishError::rejected(
            "not_usable",
            "Tài khoản đã ngắt kết nối hoặc không thấy file video trên máy.",
        ))
    } else if let Some(p) = publisher_for(&job.platform) {
        loop {
            tries += 1;
            match p.publish(&job, &mut progress) {
                Err(e) if e.transient && !progress.requested && tries < MAX_TRIES => backoff(tries),
                r => break r,
            }
        }
    } else {
        Err(PublishError::rejected(
            "no_adapter",
            "Bản này chưa đăng được lên nền tảng này.",
        ))
    };

    // 3. Ghi kết quả.
    let mut conn = guard(db)?;
    let (to, patch, outcome) = match &result {
        Ok(p) => {
            let mut patch = vec![
                (Column::ExternalPostId, Some(p.external_post_id.clone())),
                (Column::ExternalUrl, p.external_url.clone()),
                (Column::PublishedAt, Some(now_iso())),
                (Column::Step, Some("published".into())),
                (Column::LockedAt, None),
            ];
            // Bài đã lên nhưng còn việc người dùng cần làm tay: ghi vào cột lỗi để giao diện hiện cảnh báo.
            if let Some(n) = &p.note {
                patch.push((Column::LastErrorCode, Some("published_with_note".into())));
                patch.push((Column::LastErrorMessage, Some(short(n))));
            }
            (Status::Published, patch, "published")
        }
        Err(e) => {
            let to = outcome_for_error(progress.requested, e.definitive);
            (
                to,
                vec![
                    (Column::LastErrorCode, Some(short(&e.code))),
                    (Column::LastErrorMessage, Some(short(&e.message))),
                    (Column::LockedAt, None),
                ],
                if to == Status::Failed {
                    "failed"
                } else {
                    "needs_review"
                },
            )
        }
    };
    targets::transition(
        &mut conn,
        Transition {
            id: &job.target_id,
            from: Status::Publishing,
            to,
            by: Actor::System,
            patch,
            reason: None,
        },
    )?;
    conn.execute(
        "UPDATE publish_attempts SET finished_at = ?2, outcome = ?3 WHERE id = ?1",
        (&attempt_id, now_iso(), outcome),
    )?;
    Ok(Some(Outcome {
        target_id: job.target_id.clone(),
        status: to,
        tries,
    }))
}
