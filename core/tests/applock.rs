//! P-064: PIN của app và mã khôi phục cấp 2 (TEST-PLAN P0 mục khóa app).
mod common;

use ai_ops_core::applock::{self, Attempt, FREE_ATTEMPTS};
use ai_ops_core::CoreError;
use time::macros::datetime;
use time::Duration;

const PIN: &str = "482915";
const T0: time::OffsetDateTime = datetime!(2026-12-06 15:00:00 UTC);

#[test]
fn setup_once_and_unlock() {
    let mut conn = common::mem();
    assert!(!applock::config(&conn, T0).unwrap().pin_set);
    let code = applock::setup(&mut conn, PIN).unwrap();
    assert_eq!(code.len(), 24);
    assert!(applock::config(&conn, T0).unwrap().pin_set);
    assert!(matches!(
        applock::setup(&mut conn, "735190"),
        Err(CoreError::Conflict)
    ));
    assert_eq!(
        applock::verify_pin(&mut conn, PIN, T0).unwrap(),
        Attempt::Ok { value: () }
    );
}

#[test]
fn only_hashes_are_stored() {
    let mut conn = common::mem();
    let code = applock::setup(&mut conn, PIN).unwrap();
    let (p, r): (String, String) = conn
        .query_row("SELECT pin_hash, recovery_hash FROM settings", [], |x| {
            Ok((x.get(0)?, x.get(1)?))
        })
        .unwrap();
    assert!(p.starts_with("$argon2id$") && r.starts_with("$argon2id$"));
    assert!(!p.contains(PIN));
    assert!(!r.contains(&applock::normalize_recovery(&code)));
    let audit: String = conn
        .query_row(
            "SELECT group_concat(coalesce(after,'') || coalesce(before,'')) FROM audit_log",
            [],
            |x| x.get(0),
        )
        .unwrap_or_default();
    assert!(!audit.contains(PIN));
}

#[test]
fn wrong_pins_block_then_wait_resets() {
    let mut conn = common::mem();
    applock::setup(&mut conn, PIN).unwrap();
    for i in 1..FREE_ATTEMPTS {
        match applock::verify_pin(&mut conn, "000001", T0).unwrap() {
            Attempt::Wrong {
                attempts_left,
                blocked_until: None,
            } => assert_eq!(attempts_left, FREE_ATTEMPTS - i),
            other => panic!("lần {i}: {other:?}"),
        }
    }
    // Lần sai thứ 5: bị chặn 30 giây.
    assert!(matches!(
        applock::verify_pin(&mut conn, "000001", T0).unwrap(),
        Attempt::Wrong {
            attempts_left: 0,
            blocked_until: Some(_)
        }
    ));
    // Đang chặn thì PIN đúng cũng không được thử.
    assert!(matches!(
        applock::verify_pin(&mut conn, PIN, T0 + Duration::seconds(10)).unwrap(),
        Attempt::Blocked { .. }
    ));
    assert!(applock::config(&conn, T0).unwrap().blocked_until.is_some());
    // Hết giờ chờ: PIN đúng mở được và bộ đếm về 0.
    let later = T0 + Duration::seconds(31);
    assert_eq!(
        applock::verify_pin(&mut conn, PIN, later).unwrap(),
        Attempt::Ok { value: () }
    );
    assert!(matches!(
        applock::verify_pin(&mut conn, "000001", later).unwrap(),
        Attempt::Wrong {
            attempts_left: 4,
            blocked_until: None
        }
    ));
}

#[test]
fn block_survives_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("data.db");
    {
        let mut conn = ai_ops_core::db::open(&path).unwrap();
        applock::setup(&mut conn, PIN).unwrap();
        for _ in 0..FREE_ATTEMPTS {
            applock::verify_pin(&mut conn, "000001", T0).unwrap();
        }
    }
    let mut conn = ai_ops_core::db::open(&path).unwrap();
    assert!(matches!(
        applock::verify_pin(&mut conn, PIN, T0).unwrap(),
        Attempt::Blocked { .. }
    ));
}

#[test]
fn recovery_code_resets_pin_once() {
    let mut conn = common::mem();
    let code = applock::setup(&mut conn, PIN).unwrap();
    // Nhập kiểu thường, có khoảng trắng: vẫn nhận.
    let typed = code.to_lowercase().replace('-', " ");
    let next = match applock::reset_with_recovery(&mut conn, &typed, "735190", T0).unwrap() {
        Attempt::Ok { value } => value,
        other => panic!("{other:?}"),
    };
    assert_ne!(next, code);
    assert!(matches!(
        applock::verify_pin(&mut conn, PIN, T0).unwrap(),
        Attempt::Wrong { .. }
    ));
    assert_eq!(
        applock::verify_pin(&mut conn, "735190", T0).unwrap(),
        Attempt::Ok { value: () }
    );
    // Mã cũ hết hiệu lực, mã mới dùng được.
    assert!(matches!(
        applock::reset_with_recovery(&mut conn, &code, "246813", T0).unwrap(),
        Attempt::Wrong { .. }
    ));
    assert!(matches!(
        applock::reset_with_recovery(&mut conn, &next, "246813", T0).unwrap(),
        Attempt::Ok { .. }
    ));
}

#[test]
fn change_pin_and_new_recovery_need_current_pin() {
    let mut conn = common::mem();
    let code = applock::setup(&mut conn, PIN).unwrap();
    assert!(matches!(
        applock::change_pin(&mut conn, "000001", "735190", T0).unwrap(),
        Attempt::Wrong { .. }
    ));
    assert!(
        applock::change_pin(&mut conn, PIN, "123456", T0).is_err(),
        "PIN mới dễ đoán bị từ chối"
    );
    assert_eq!(
        applock::change_pin(&mut conn, PIN, "735190", T0).unwrap(),
        Attempt::Ok { value: () }
    );
    let fresh = match applock::new_recovery(&mut conn, "735190", T0).unwrap() {
        Attempt::Ok { value } => value,
        other => panic!("{other:?}"),
    };
    assert!(matches!(
        applock::reset_with_recovery(&mut conn, &code, "246813", T0).unwrap(),
        Attempt::Wrong { .. }
    ));
    assert!(matches!(
        applock::reset_with_recovery(&mut conn, &fresh, "246813", T0).unwrap(),
        Attempt::Ok { .. }
    ));
}

#[test]
fn verify_before_setup_is_rejected() {
    let mut conn = common::mem();
    assert!(matches!(
        applock::verify_pin(&mut conn, PIN, T0),
        Err(CoreError::Invalid(_))
    ));
}
