//! P-030/P-036 Hàng đợi và scheduler, chạy với adapter giả (CLAUDE.md luật 8).
mod common;

use std::sync::{Arc, Mutex};

use ai_ops_core::compat::Platform;
use ai_ops_core::compose::{self, DraftInput};
use ai_ops_core::platforms::fake::{Behavior, FakePublisher};
use ai_ops_core::platforms::{PublishError, Publisher};
use ai_ops_core::targets::Status;
use ai_ops_core::{accounts, queue, scheduler, CoreError};
use rusqlite::Connection;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};

const NOW: OffsetDateTime = datetime!(2026-12-07 01:00 UTC);

fn video(conn: &Connection) -> String {
    let now = ai_ops_core::clock::now_iso();
    let folder = ai_ops_core::db::new_id();
    conn.execute(
        "INSERT INTO library_folders (id, path, added_at) VALUES (?1, ?2, ?3)",
        (&folder, format!("/v/{folder}"), &now),
    )
    .unwrap();
    let id = ai_ops_core::db::new_id();
    conn.execute(
        "INSERT INTO videos (id, folder_id, source_path, file_name, size_bytes, duration_ms, width, height, source_modified_at, first_seen_at, last_seen_at)
         VALUES (?1, ?2, ?3, 'a.mp4', 1000000 + (SELECT COUNT(*) FROM videos), 30000, 1080, 1920, ?4, ?4, ?4)",
        rusqlite::params![id, folder, format!("/v/{id}.mp4"), now],
    )
    .unwrap();
    id
}

fn connect(conn: &Connection, p: Platform) {
    accounts::upsert(
        conn,
        p,
        &format!("ext-{}", p.as_str()),
        "Kênh thử",
        &format!("cp/{}", p.as_str()),
        &[],
        None,
    )
    .unwrap();
}

fn draft(conn: &Connection, platforms: &[Platform]) -> String {
    let v = video(conn);
    compose::create(
        conn,
        &DraftInput {
            video_id: v,
            caption: "Dòng đầu làm tiêu đề\n#noel".into(),
            youtube_title: None,
            platforms: platforms.to_vec(),
            planned_at: None,
        },
        "manual",
    )
    .unwrap()
    .id
}

fn statuses(conn: &Connection) -> Vec<String> {
    let mut st = conn
        .prepare("SELECT status FROM post_targets ORDER BY platform")
        .unwrap();
    st.query_map([], |r| r.get(0))
        .unwrap()
        .map(|r| r.unwrap())
        .collect()
}

fn with(p: Arc<FakePublisher>) -> impl Fn(&str) -> Option<Arc<dyn Publisher>> {
    move |_| Some(p.clone() as Arc<dyn Publisher>)
}

#[test]
fn schedule_needs_connected_account_and_privacy() {
    let mut conn = common::mem();
    let post = draft(&conn, &[Platform::Youtube, Platform::Facebook]);
    connect(&conn, Platform::Youtube);
    let e = queue::schedule(&mut conn, &post, None, Some("public"), NOW).unwrap_err();
    assert!(matches!(e, CoreError::Invalid(m) if m.contains("Facebook")));
    connect(&conn, Platform::Facebook);
    let e = queue::schedule(&mut conn, &post, None, None, NOW).unwrap_err();
    assert!(matches!(e, CoreError::Invalid(m) if m.contains("YouTube")));
    assert!(statuses(&conn).is_empty(), "lỗi thì không tạo target nào");

    let ids = queue::schedule(
        &mut conn,
        &post,
        Some("2026-12-07T02:00:00Z"),
        Some("unlisted"),
        NOW,
    )
    .unwrap();
    assert_eq!(ids.len(), 2);
    assert_eq!(statuses(&conn), vec!["scheduled", "scheduled"]);
    let title: String = conn
        .query_row(
            "SELECT title FROM post_targets WHERE platform = 'youtube'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(title, "Dòng đầu làm tiêu đề");

    // Đặt lịch hai lần bị chặn; bài đã vào hàng đợi không còn trong danh sách nháp, không sửa được.
    assert!(matches!(
        queue::schedule(&mut conn, &post, None, Some("public"), NOW),
        Err(CoreError::Conflict)
    ));
    assert!(compose::list(&conn).unwrap().is_empty());

    // Hủy lịch: bài quay về Soạn bài.
    assert_eq!(queue::cancel(&mut conn, &post).unwrap(), 2);
    assert!(statuses(&conn).is_empty());
    assert_eq!(compose::list(&conn).unwrap().len(), 1);
}

#[test]
fn draft_with_errors_cannot_be_scheduled() {
    let mut conn = common::mem();
    let post = draft(&conn, &[Platform::Threads]);
    connect(&conn, Platform::Threads);
    compose::update(
        &conn,
        &post,
        &DraftInput {
            video_id: compose::get(&conn, &post).unwrap().video_id,
            // 6 link: Threads chỉ nhận 5, là lỗi chặn đặt lịch.
            caption: (0..6)
                .map(|i| format!("https://a{i}.vn"))
                .collect::<Vec<_>>()
                .join(" "),
            youtube_title: None,
            platforms: vec![Platform::Threads],
            planned_at: None,
        },
    )
    .unwrap();
    assert!(
        matches!(queue::schedule(&mut conn, &post, None, None, NOW), Err(CoreError::Invalid(m)) if m.contains("lỗi"))
    );
}

#[test]
fn publishes_due_post_once() {
    let mut conn = common::mem();
    let post = draft(&conn, &[Platform::Youtube]);
    connect(&conn, Platform::Youtube);
    queue::schedule(
        &mut conn,
        &post,
        Some("2026-12-07T01:10:00Z"),
        Some("public"),
        NOW,
    )
    .unwrap();
    let db = Mutex::new(conn);
    let fake = Arc::new(FakePublisher::ok());
    let pick = with(fake.clone());

    assert_eq!(
        scheduler::run_once(&db, NOW, &pick, &|_| {}).unwrap(),
        None,
        "chưa tới giờ"
    );
    let out = scheduler::run_once(&db, NOW + Duration::minutes(10), &pick, &|_| {})
        .unwrap()
        .unwrap();
    assert_eq!(out.status, Status::Published);
    assert!(
        scheduler::run_once(&db, NOW + Duration::minutes(11), &pick, &|_| {})
            .unwrap()
            .is_none()
    );
    assert_eq!(
        fake.publish_calls.load(std::sync::atomic::Ordering::SeqCst),
        1
    );

    let conn = db.lock().unwrap();
    let (ext, attempts): (String, i64) = conn
        .query_row(
            "SELECT external_post_id, (SELECT COUNT(*) FROM publish_attempts WHERE outcome = 'published') FROM post_targets",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert!(ext.starts_with("fake-"));
    assert_eq!(attempts, 1);
    let items = queue::list(&conn, NOW + Duration::minutes(11)).unwrap();
    assert_eq!(items[0].status, Status::Published);
}

#[test]
fn published_with_note_keeps_published_and_shows_note() {
    let mut conn = common::mem();
    let post = draft(&conn, &[Platform::Threads]);
    connect(&conn, Platform::Threads);
    queue::schedule(&mut conn, &post, Some("2026-12-07T01:10:00Z"), None, NOW).unwrap();
    let db = Mutex::new(conn);
    let fake = Arc::new(FakePublisher::new(vec![Behavior::OkWithNote(
        "Bài chính đã lên, bình luận chưa lên.".into(),
    )]));
    let out = scheduler::run_once(
        &db,
        NOW + Duration::minutes(10),
        &with(fake.clone()),
        &|_| {},
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        out.status,
        Status::Published,
        "bài chính đã lên thì vẫn là đã đăng"
    );
    assert_eq!(out.tries, 1, "không đăng lại");
    let conn = db.lock().unwrap();
    let items = queue::list(&conn, NOW + Duration::minutes(11)).unwrap();
    assert_eq!(items[0].status, Status::Published);
    assert_eq!(
        items[0].error_message.as_deref(),
        Some("Bài chính đã lên, bình luận chưa lên.")
    );
}

#[test]
fn transient_errors_retry_only_before_publish_mark() {
    let mut conn = common::mem();
    let post = draft(&conn, &[Platform::Youtube]);
    connect(&conn, Platform::Youtube);
    queue::schedule(&mut conn, &post, None, Some("public"), NOW).unwrap();
    let db = Mutex::new(conn);
    let fake = Arc::new(FakePublisher::new(vec![
        Behavior::FailBefore(PublishError::transient("net", "mất mạng")),
        Behavior::Ok,
    ]));
    let out = scheduler::run_once(&db, NOW, &with(fake.clone()), &|_| {})
        .unwrap()
        .unwrap();
    assert_eq!((out.status, out.tries), (Status::Published, 2));

    // Sau mốc đăng: lỗi tạm thời cũng KHÔNG thử lại, chuyển needs_review.
    let mut conn = common::mem();
    let post = draft(&conn, &[Platform::Youtube]);
    connect(&conn, Platform::Youtube);
    queue::schedule(&mut conn, &post, None, Some("public"), NOW).unwrap();
    let db = Mutex::new(conn);
    let fake = Arc::new(FakePublisher::new(vec![Behavior::FailAfter(
        PublishError::transient("timeout", "hết giờ chờ"),
    )]));
    let out = scheduler::run_once(&db, NOW, &with(fake.clone()), &|_| {})
        .unwrap()
        .unwrap();
    assert_eq!((out.status, out.tries), (Status::NeedsReview, 1));
    assert_eq!(
        fake.publish_calls.load(std::sync::atomic::Ordering::SeqCst),
        1
    );
    assert!(scheduler::run_once(
        &db,
        NOW + Duration::minutes(1),
        &with(fake.clone()),
        &|_| {}
    )
    .unwrap()
    .is_none());

    // Hết lượt thử trước mốc → failed, đăng lại được.
    let mut conn = common::mem();
    let post = draft(&conn, &[Platform::Youtube]);
    connect(&conn, Platform::Youtube);
    queue::schedule(&mut conn, &post, None, Some("public"), NOW).unwrap();
    let db = Mutex::new(conn);
    let fake = Arc::new(FakePublisher::new(vec![Behavior::FailBefore(
        PublishError::transient("net", "mất mạng"),
    )]));
    let out = scheduler::run_once(&db, NOW, &with(fake.clone()), &|_| {})
        .unwrap()
        .unwrap();
    assert_eq!(
        (out.status, out.tries),
        (Status::Failed, scheduler::MAX_TRIES)
    );
    let mut conn = db.lock().unwrap();
    queue::retry(&mut conn, &out.target_id, None, NOW).unwrap();
    let (st, err): (String, Option<String>) = conn
        .query_row(
            "SELECT status, last_error_code FROM post_targets",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!((st.as_str(), err), ("scheduled", None));
}

#[test]
fn definitive_rejection_after_mark_is_failed() {
    let mut conn = common::mem();
    let post = draft(&conn, &[Platform::Youtube]);
    connect(&conn, Platform::Youtube);
    queue::schedule(&mut conn, &post, None, Some("public"), NOW).unwrap();
    let db = Mutex::new(conn);
    let fake = Arc::new(FakePublisher::new(vec![Behavior::FailAfter(
        PublishError::rejected("invalid", "tiêu đề sai"),
    )]));
    let out = scheduler::run_once(&db, NOW, &with(fake), &|_| {})
        .unwrap()
        .unwrap();
    assert_eq!(out.status, Status::Failed);
}

#[test]
fn late_and_paused_posts_are_not_published() {
    let mut conn = common::mem();
    let post = draft(&conn, &[Platform::Youtube]);
    connect(&conn, Platform::Youtube);
    queue::schedule(
        &mut conn,
        &post,
        Some("2026-12-07T01:00:00Z"),
        Some("public"),
        NOW,
    )
    .unwrap();
    queue::set_paused(&conn, true).unwrap();
    let db = Mutex::new(conn);
    let fake = Arc::new(FakePublisher::ok());
    assert!(
        scheduler::run_once(&db, NOW, &with(fake.clone()), &|_| {})
            .unwrap()
            .is_none(),
        "tạm dừng"
    );
    queue::set_paused(&db.lock().unwrap(), false).unwrap();
    let late = NOW + Duration::minutes(16);
    assert!(
        scheduler::run_once(&db, late, &with(fake.clone()), &|_| {})
            .unwrap()
            .is_none(),
        "trễ quá 15 phút"
    );
    assert_eq!(fake.calls.load(std::sync::atomic::Ordering::SeqCst), 0);

    let mut conn = db.lock().unwrap();
    let items = queue::list(&conn, late).unwrap();
    assert!(items[0].missed);
    queue::reschedule(&mut conn, &items[0].target_id, "2026-12-07T02:00:00Z", late).unwrap();
    assert!(!queue::list(&conn, late).unwrap()[0].missed);
}

#[test]
fn no_adapter_or_disconnected_account_fails_without_publishing() {
    let mut conn = common::mem();
    let post = draft(&conn, &[Platform::Facebook]);
    connect(&conn, Platform::Facebook);
    queue::schedule(&mut conn, &post, None, None, NOW).unwrap();
    let db = Mutex::new(conn);
    let out = scheduler::run_once(&db, NOW, &|_| None, &|_| {})
        .unwrap()
        .unwrap();
    assert_eq!(out.status, Status::Failed);

    let mut conn = common::mem();
    let post = draft(&conn, &[Platform::Youtube]);
    connect(&conn, Platform::Youtube);
    queue::schedule(&mut conn, &post, None, Some("private"), NOW).unwrap();
    let acc = accounts::list(&conn).unwrap()[0].id.clone();
    accounts::disable(&conn, &acc).unwrap();
    let db = Mutex::new(conn);
    let fake = Arc::new(FakePublisher::ok());
    let out = scheduler::run_once(&db, NOW, &with(fake.clone()), &|_| {})
        .unwrap()
        .unwrap();
    assert_eq!(out.status, Status::Failed);
    assert_eq!(fake.calls.load(std::sync::atomic::Ordering::SeqCst), 0);
}

#[test]
fn interrupted_publishing_is_recovered_safely() {
    let mut conn = common::mem();
    let a = common::seed_target(&conn, "youtube", "publishing");
    let b = common::seed_target(&conn, "facebook", "publishing");
    conn.execute(
        "UPDATE post_targets SET publish_requested_at = '2026-12-07T00:00:00Z' WHERE id = ?1",
        [&b],
    )
    .unwrap();
    assert_eq!(scheduler::recover_interrupted(&mut conn).unwrap(), 2);
    let st = |id: &str| -> String {
        conn.query_row("SELECT status FROM post_targets WHERE id = ?1", [id], |r| {
            r.get(0)
        })
        .unwrap()
    };
    assert_eq!(st(&a), "failed");
    assert_eq!(st(&b), "needs_review");
}

#[test]
fn needs_review_resolution() {
    let mut conn = common::mem();
    let id = common::seed_target(&conn, "youtube", "needs_review");
    assert!(queue::review_published(&mut conn, &id, "https://evil.vn/x").is_err());
    queue::review_published(&mut conn, &id, "https://youtu.be/abc123").unwrap();
    let (st, url): (String, String) = conn
        .query_row(
            "SELECT status, external_post_id FROM post_targets WHERE id = ?1",
            [&id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(
        (st.as_str(), url.as_str()),
        ("published", "https://youtu.be/abc123")
    );

    let id = common::seed_target(&conn, "facebook", "needs_review");
    queue::review_not_published(&mut conn, &id, None, NOW).unwrap();
    let st: String = conn
        .query_row(
            "SELECT status FROM post_targets WHERE id = ?1",
            [&id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(st, "scheduled");
    let audits: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM audit_log WHERE reason LIKE '%chưa có bài%'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(audits, 1);
}

#[test]
fn switching_account_moves_only_unrequested_scheduled_posts() {
    let mut conn = common::mem();
    connect(&conn, Platform::Youtube);
    let old_id: String = conn
        .query_row("SELECT id FROM platform_accounts", [], |r| r.get(0))
        .unwrap();
    let waiting = draft(&conn, &[Platform::Youtube]);
    let requested = draft(&conn, &[Platform::Youtube]);
    for p in [&waiting, &requested] {
        queue::schedule(
            &mut conn,
            p,
            Some("2026-12-07T02:00:00Z"),
            Some("private"),
            NOW,
        )
        .unwrap();
    }
    // Bài đã gọi đăng (đang publishing, có publish_requested_at) phải giữ tài khoản cũ.
    conn.execute(
        "UPDATE post_targets SET status = 'publishing', publish_requested_at = '2026-12-07T01:00:00Z' WHERE post_id = ?1",
        [&requested],
    )
    .unwrap();

    let new = accounts::upsert(
        &conn,
        Platform::Youtube,
        "ext-khac",
        "Kênh mới",
        "cp/youtube/ext-khac",
        &[],
        None,
    )
    .unwrap();
    let r = accounts::replace_others(&mut conn, &new.id).unwrap();
    assert_eq!(r.credential_keys, vec!["cp/youtube".to_string()]);
    assert_eq!(r.moved_targets, 1);

    let acc_of = |post: &str| -> String {
        conn.query_row(
            "SELECT platform_account_id FROM post_targets WHERE post_id = ?1",
            [post],
            |r| r.get(0),
        )
        .unwrap()
    };
    assert_eq!(acc_of(&waiting), new.id);
    assert_eq!(acc_of(&requested), old_id);
    assert_eq!(
        accounts::enabled_for(&conn, Platform::Youtube)
            .unwrap()
            .unwrap()
            .id,
        new.id
    );
    let enabled: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM platform_accounts WHERE enabled = 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(enabled, 1, "mỗi nền tảng chỉ còn một tài khoản bật");
    let audits: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM audit_log WHERE action IN ('account.replaced', 'target.account_moved')",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(audits, 2);

    // Kết nối lại cùng tài khoản: không có gì để thay.
    assert_eq!(
        accounts::replace_others(&mut conn, &new.id).unwrap(),
        accounts::Replaced::default()
    );
}

/// 0.0.32: mỗi nền tảng một luồng. Luồng của nền tảng nào chỉ nhận target của nền tảng đó,
/// chạy song song thì mỗi target vẫn đăng đúng một lần.
#[test]
fn per_platform_workers_publish_each_target_once() {
    let mut conn = common::mem();
    let post = draft(&conn, &[Platform::Facebook, Platform::Youtube]);
    connect(&conn, Platform::Facebook);
    connect(&conn, Platform::Youtube);
    queue::schedule(
        &mut conn,
        &post,
        Some("2026-12-07T01:00:00Z"),
        Some("public"),
        NOW,
    )
    .unwrap();
    let db = Mutex::new(conn);
    let fake = Arc::new(FakePublisher::ok());
    let pick = with(fake.clone());

    let out = scheduler::run_once_on(&db, NOW, Some("threads"), &pick, &|_| {}).unwrap();
    assert!(out.is_none(), "không có bài Threads");
    let out = scheduler::run_once_on(&db, NOW, Some("facebook"), &pick, &|_| {})
        .unwrap()
        .unwrap();
    assert_eq!(out.status, Status::Published);
    assert_eq!(
        statuses(&db.lock().unwrap()),
        vec!["published".to_string(), "scheduled".to_string()],
        "chỉ Facebook được đăng"
    );

    let db = Arc::new(db);
    let workers: Vec<_> = ["facebook", "instagram", "threads", "youtube"]
        .into_iter()
        .map(|p| {
            let db = db.clone();
            let fake = fake.clone();
            std::thread::spawn(move || {
                let pick = with(fake);
                while scheduler::run_once_on(&db, NOW, Some(p), &pick, &|_| {})
                    .unwrap()
                    .is_some()
                {}
            })
        })
        .collect();
    for w in workers {
        w.join().unwrap();
    }
    assert_eq!(
        statuses(&db.lock().unwrap()),
        vec!["published", "published"]
    );
    assert_eq!(
        fake.publish_calls.load(std::sync::atomic::Ordering::SeqCst),
        2
    );
}
