//! TEST-PLAN P0 mục 3 và 4: state machine trên SQLite thật và ràng buộc DB.
mod common;

use ai_ops_core::audit::Actor;
use ai_ops_core::targets::{transition, Column, Status, Transition};
use ai_ops_core::CoreError;
use common::{mem, seed_target, status_of};

fn t(id: &str, from: Status, to: Status, by: Actor) -> Transition<'_> {
    Transition {
        id,
        from,
        to,
        by,
        patch: vec![],
        reason: None,
    }
}

#[test]
fn migration_is_idempotent() {
    let conn = mem();
    ai_ops_core::db::migrate(&conn).unwrap();
    let n: i64 = conn
        .query_row("SELECT COUNT(*) FROM schema_migrations", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 10);
    let settings: i64 = conn
        .query_row("SELECT COUNT(*) FROM settings", [], |r| r.get(0))
        .unwrap();
    assert_eq!(settings, 1);
}

#[test]
fn legal_transition_updates_status_and_writes_audit() {
    let mut conn = mem();
    let id = seed_target(&conn, "facebook", "scheduled");
    transition(
        &mut conn,
        t(&id, Status::Scheduled, Status::Publishing, Actor::System),
    )
    .unwrap();
    assert_eq!(status_of(&conn, &id), "publishing");
    let audits: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM audit_log WHERE entity_id = ?1 AND action = 'target.transition'",
            [&id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(audits, 1);
}

#[test]
fn stale_from_status_is_conflict_and_changes_nothing() {
    let mut conn = mem();
    let id = seed_target(&conn, "facebook", "scheduled");
    transition(
        &mut conn,
        t(&id, Status::Scheduled, Status::Publishing, Actor::System),
    )
    .unwrap();
    // Vòng lặp thứ hai đọc trạng thái cũ và thử lấy cùng target: phải bị từ chối.
    let err = transition(
        &mut conn,
        t(&id, Status::Scheduled, Status::Publishing, Actor::System),
    )
    .unwrap_err();
    assert!(matches!(err, CoreError::Conflict));
    assert_eq!(status_of(&conn, &id), "publishing");
}

#[test]
fn illegal_transition_is_rejected_before_touching_db() {
    let mut conn = mem();
    let id = seed_target(&conn, "facebook", "needs_review");
    let err = transition(
        &mut conn,
        t(&id, Status::NeedsReview, Status::Scheduled, Actor::System),
    )
    .unwrap_err();
    assert!(matches!(err, CoreError::IllegalTransition { .. }));
    assert_eq!(status_of(&conn, &id), "needs_review");
}

#[test]
fn published_requires_external_post_id() {
    let mut conn = mem();
    let id = seed_target(&conn, "facebook", "publishing");
    let err = transition(
        &mut conn,
        t(&id, Status::Publishing, Status::Published, Actor::System),
    )
    .unwrap_err();
    assert!(matches!(err, CoreError::Db(_)), "{err:?}");
    let mut ok = t(&id, Status::Publishing, Status::Published, Actor::System);
    ok.patch = vec![
        (Column::ExternalPostId, Some("123".into())),
        (Column::PublishedAt, Some("2026-12-06T08:00:00Z".into())),
    ];
    transition(&mut conn, ok).unwrap();
    assert_eq!(status_of(&conn, &id), "published");
}

#[test]
fn duplicate_patch_column_is_rejected() {
    let mut conn = mem();
    let id = seed_target(&conn, "facebook", "publishing");
    let mut bad = t(&id, Status::Publishing, Status::Failed, Actor::System);
    bad.patch = vec![
        (Column::LastErrorCode, Some("a".into())),
        (Column::LastErrorCode, Some("b".into())),
    ];
    assert!(matches!(
        transition(&mut conn, bad),
        Err(CoreError::Invalid(_))
    ));
}

#[test]
fn db_constraints_block_bad_rows() {
    let conn = mem();
    let id = seed_target(&conn, "youtube", "draft");
    // YouTube rời draft mà không có chế độ riêng tư.
    assert!(conn
        .execute("UPDATE post_targets SET status='scheduled', scheduled_at='2026-12-06T08:00:00Z', privacy_status=NULL WHERE id=?1", [&id])
        .is_err());
    // scheduled không có giờ.
    let fb = seed_target(&conn, "facebook", "draft");
    assert!(conn
        .execute(
            "UPDATE post_targets SET status='scheduled', scheduled_at=NULL WHERE id=?1",
            [&fb]
        )
        .is_err());
    // Nền tảng không khớp tài khoản.
    assert!(conn
        .execute(
            "UPDATE post_targets SET platform='threads' WHERE id=?1",
            [&fb]
        )
        .is_err());
}

#[test]
fn audit_log_is_append_only() {
    let mut conn = mem();
    let id = seed_target(&conn, "facebook", "scheduled");
    transition(
        &mut conn,
        t(&id, Status::Scheduled, Status::Draft, Actor::User),
    )
    .unwrap();
    assert!(conn.execute("UPDATE audit_log SET action='x'", []).is_err());
    assert!(conn.execute("DELETE FROM audit_log", []).is_err());
}

#[test]
fn two_connections_claim_once() {
    // TEST-PLAN P0 mục 1 ở mức lõi: hai kết nối (như hai vòng lặp) cùng lấy một target, chỉ một bên thắng.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("data.db");
    let mut a = ai_ops_core::db::open(&path).unwrap();
    let id = seed_target(&a, "facebook", "scheduled");
    let mut b = ai_ops_core::db::open(&path).unwrap();
    let id2 = id.clone();
    let h = std::thread::spawn(move || {
        transition(
            &mut b,
            t(&id2, Status::Scheduled, Status::Publishing, Actor::System),
        )
        .is_ok()
    });
    let mine = transition(
        &mut a,
        t(&id, Status::Scheduled, Status::Publishing, Actor::System),
    )
    .is_ok();
    let theirs = h.join().unwrap();
    assert!(
        mine ^ theirs,
        "đúng một bên thắng: mine={mine} theirs={theirs}"
    );
}
