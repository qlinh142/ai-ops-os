//! D-104: sao lưu mỗi ngày giữ 7 bản, khôi phục qua bước đặt sẵn.
mod common;

use ai_ops_core::{backup, db};
use common::{seed_target, status_of};
use time::macros::datetime;
use time::Duration;

#[test]
fn daily_backup_keeps_seven_newest() {
    let dir = tempfile::tempdir().unwrap();
    let conn = db::open(&dir.path().join("data.db")).unwrap();
    let bdir = dir.path().join("backups");
    let start = datetime!(2026-12-01 08:00:00 UTC);
    assert!(backup::needs_daily(&bdir, start).unwrap());
    for day in 0..10 {
        let now = start + Duration::days(day);
        assert!(backup::needs_daily(&bdir, now).unwrap());
        backup::backup_now(&conn, &bdir, now).unwrap();
        assert!(
            !backup::needs_daily(&bdir, now + Duration::hours(3)).unwrap(),
            "đã sao lưu trong ngày"
        );
    }
    let files = backup::list(&bdir).unwrap();
    assert_eq!(files.len(), backup::KEEP);
    assert!(files[0].ends_with("data-20261210-080000.db"));
    assert!(files[6].ends_with("data-20261204-080000.db"));
}

/// 0.0.33: sao lưu lúc 23:50 giờ Việt Nam (16:50 UTC); máy tắt qua đêm thì lưu ngay lần mở sau.
#[test]
fn backup_is_due_at_end_of_day_vietnam_time() {
    let dir = tempfile::tempdir().unwrap();
    let conn = db::open(&dir.path().join("data.db")).unwrap();
    let bdir = dir.path().join("backups");
    // Sáng 10/12 (giờ VN) có một bản.
    backup::backup_now(&conn, &bdir, datetime!(2026-12-10 01:00:00 UTC)).unwrap();
    assert!(
        !backup::needs_daily(&bdir, datetime!(2026-12-10 16:49:00 UTC)).unwrap(),
        "23:49 VN chưa tới giờ"
    );
    assert!(
        backup::needs_daily(&bdir, datetime!(2026-12-10 16:50:00 UTC)).unwrap(),
        "23:50 VN tới giờ"
    );
    backup::backup_now(&conn, &bdir, datetime!(2026-12-10 16:55:00 UTC)).unwrap();
    assert!(
        !backup::needs_daily(&bdir, datetime!(2026-12-11 08:00:00 UTC)).unwrap(),
        "đã có bản cuối ngày 10/12"
    );
    // Máy tắt tối 11/12, mở sáng 12/12: lưu ngay.
    assert!(backup::needs_daily(&bdir, datetime!(2026-12-12 01:00:00 UTC)).unwrap());
    assert_eq!(
        backup::last_due(datetime!(2026-12-12 01:00:00 UTC)),
        datetime!(2026-12-11 16:50:00 UTC)
    );
}

#[test]
fn restore_brings_back_old_state_and_keeps_previous_file() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data.db");
    let bdir = dir.path().join("backups");
    let id;
    let snap;
    {
        let conn = db::open(&data).unwrap();
        id = seed_target(&conn, "facebook", "draft");
        snap = backup::backup_now(&conn, &bdir, datetime!(2026-12-06 08:00:00 UTC)).unwrap();
        conn.execute("DELETE FROM post_targets WHERE id = ?1", [&id])
            .unwrap();
        backup::stage_restore(&data, &snap).unwrap();
    }
    assert!(backup::apply_pending_restore(&data).unwrap());
    assert!(
        !backup::apply_pending_restore(&data).unwrap(),
        "chỉ áp một lần"
    );
    assert!(data.with_extension("db.before-restore").exists());
    let conn = db::open(&data).unwrap();
    assert_eq!(status_of(&conn, &id), "draft");
}

#[test]
fn restore_rejects_foreign_or_corrupt_files() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data.db");
    let foreign = dir.path().join("khac.db");
    rusqlite::Connection::open(&foreign)
        .unwrap()
        .execute_batch("CREATE TABLE x(a);")
        .unwrap();
    assert!(backup::stage_restore(&data, &foreign).is_err());
    let junk = dir.path().join("rac.db");
    std::fs::write(&junk, b"khong phai sqlite").unwrap();
    assert!(backup::stage_restore(&data, &junk).is_err());
    assert!(!backup::apply_pending_restore(&data).unwrap());
}
