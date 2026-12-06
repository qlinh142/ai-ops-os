//! Khi nào được cài bản cập nhật (D-108). Cài đặt sẽ tắt phần mềm vài chục giây, nên không cài khi
//! đang có bài đăng dở hoặc sắp đến giờ đăng, để không rơi vào trạng thái `needs_review` không cần thiết.

use rusqlite::Connection;
use time::{Duration, OffsetDateTime};

use crate::clock::to_iso;
use crate::Result;

/// Không cài nếu có bài đặt lịch trong khoảng này tính từ bây giờ.
pub const QUIET_BEFORE_SCHEDULED: Duration = Duration::minutes(15);

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Verdict {
    Ok,
    Publishing { count: i64 },
    ScheduledSoon { count: i64 },
}

pub fn can_install(conn: &Connection, now: OffsetDateTime) -> Result<Verdict> {
    let publishing: i64 = conn.query_row(
        "SELECT COUNT(*) FROM post_targets WHERE status = 'publishing'",
        [],
        |r| r.get(0),
    )?;
    if publishing > 0 {
        return Ok(Verdict::Publishing { count: publishing });
    }
    let soon: i64 = conn.query_row(
        "SELECT COUNT(*) FROM post_targets WHERE status = 'scheduled' AND scheduled_at <= ?1",
        [to_iso(now + QUIET_BEFORE_SCHEDULED)],
        |r| r.get(0),
    )?;
    if soon > 0 {
        return Ok(Verdict::ScheduledSoon { count: soon });
    }
    Ok(Verdict::Ok)
}
