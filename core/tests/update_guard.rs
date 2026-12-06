//! D-108: không cài cập nhật khi đang đăng hoặc sắp đến giờ đăng.
mod common;

use ai_ops_core::update_guard::{can_install, Verdict};
use time::{Duration, OffsetDateTime};

#[test]
fn empty_db_can_install() {
    let conn = common::mem();
    assert_eq!(
        can_install(&conn, OffsetDateTime::now_utc()).unwrap(),
        Verdict::Ok
    );
}

#[test]
fn publishing_blocks_install() {
    let conn = common::mem();
    common::seed_target(&conn, "facebook", "publishing");
    assert_eq!(
        can_install(&conn, OffsetDateTime::now_utc()).unwrap(),
        Verdict::Publishing { count: 1 }
    );
}

#[test]
fn scheduled_soon_blocks_but_later_does_not() {
    let conn = common::mem();
    let id = common::seed_target(&conn, "youtube", "scheduled");
    let now = OffsetDateTime::now_utc();
    assert_eq!(
        can_install(&conn, now).unwrap(),
        Verdict::ScheduledSoon { count: 1 }
    );
    conn.execute(
        "UPDATE post_targets SET scheduled_at = ?1 WHERE id = ?2",
        (ai_ops_core::clock::to_iso(now + Duration::hours(2)), &id),
    )
    .unwrap();
    assert_eq!(can_install(&conn, now).unwrap(), Verdict::Ok);
    common::seed_target(&conn, "threads", "draft");
    assert_eq!(can_install(&conn, now).unwrap(), Verdict::Ok);
}
