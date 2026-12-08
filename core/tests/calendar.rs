//! Màn Lịch và Tự xếp lịch, chạy trên DB tạm (không gọi nền tảng thật).
mod common;

use ai_ops_core::calendar::{self, ApplyItem};
use ai_ops_core::compat::Platform;
use ai_ops_core::compose::{self, DraftInput};
use ai_ops_core::{accounts, CoreError};
use rusqlite::Connection;
use time::macros::datetime;
use time::OffsetDateTime;

/// 10:00 sáng 08/12 giờ Việt Nam.
const NOW: OffsetDateTime = datetime!(2026-12-08 03:00 UTC);

fn video(conn: &Connection, name: &str) -> String {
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
         VALUES (?1, ?2, ?3, ?4, 1000000 + (SELECT COUNT(*) FROM videos), 30000, 1080, 1920, ?5, ?5, ?5)",
        rusqlite::params![id, folder, format!("/v/{id}.mp4"), name, now],
    )
    .unwrap();
    id
}

fn draft(conn: &Connection, name: &str, platforms: &[Platform], planned: Option<&str>) -> String {
    let v = video(conn, name);
    compose::create(
        conn,
        &DraftInput {
            video_id: v,
            caption: format!("{name} dòng đầu\n#noel"),
            youtube_title: None,
            platforms: platforms.to_vec(),
            planned_at: planned.map(String::from),
        },
        "excel",
    )
    .unwrap()
    .id
}

fn connect(conn: &Connection, p: Platform) {
    accounts::upsert(
        conn,
        p,
        &format!("ext-{}", p.as_str()),
        "Kênh",
        &format!("cp/{}", p.as_str()),
        &[],
        None,
    )
    .unwrap();
}

#[test]
fn settings_are_checked_and_sorted() {
    let conn = common::mem();
    let s = calendar::settings(&conn).unwrap();
    assert_eq!(s.slots, vec!["09:00", "12:00", "19:00"]);
    assert_eq!(s.youtube_privacy, "public");
    let s = calendar::set_settings(
        &conn,
        &["20:30".into(), "8:00".into(), "08:00".into()],
        "private",
    )
    .unwrap();
    assert_eq!(s.slots, vec!["08:00", "20:30"]);
    assert_eq!(s.youtube_privacy, "private");
    assert!(matches!(
        calendar::set_settings(&conn, &[], "public"),
        Err(CoreError::Invalid(_))
    ));
    assert!(matches!(
        calendar::set_settings(&conn, &["25:00".into()], "public"),
        Err(CoreError::Invalid(_))
    ));
    assert!(matches!(
        calendar::set_settings(&conn, &["09:00".into()], "ai cũng xem"),
        Err(CoreError::Invalid(_))
    ));
    let many: Vec<String> = (0..13).map(|h| format!("{h:02}:00")).collect();
    assert!(matches!(
        calendar::set_settings(&conn, &many, "public"),
        Err(CoreError::Invalid(_))
    ));
}

#[test]
fn plan_fills_free_slots_in_row_order_and_apply_schedules() {
    let mut conn = common::mem();
    connect(&conn, Platform::Youtube);
    let a = draft(&conn, "A.mp4", &[Platform::Youtube], None);
    // B có Giờ đăng trong Excel: 19:00 hôm nay (12:00 UTC) giữ nguyên, nên A không lấy ô đó.
    let b = draft(
        &conn,
        "B.mp4",
        &[Platform::Youtube],
        Some("2026-12-08T12:00:00Z"),
    );
    let c = draft(&conn, "C.mp4", &[Platform::Facebook], None);
    let d = draft(&conn, "D.mp4", &[Platform::Youtube], None);

    let plan = calendar::plan(&conn, NOW, false).unwrap();
    let at = |id: &str| plan.iter().find(|p| p.post_id == id).unwrap().clone();
    // 10:00 rồi: ô 09:00 hôm nay đã qua; 12:00 hôm nay = 05:00 UTC.
    assert_eq!(at(&a).at.as_deref(), Some("2026-12-08T05:00:00Z"));
    assert!(at(&b).planned);
    assert_eq!(at(&b).at.as_deref(), Some("2026-12-08T12:00:00Z"));
    assert_eq!(
        at(&c).problem.as_deref(),
        Some("Chưa kết nối Facebook: kết nối ở Tài khoản, hoặc bỏ Facebook khỏi bài ở Nội dung")
    );
    assert_eq!(at(&c).at, None);
    assert_eq!(
        at(&d).at.as_deref(),
        Some("2026-12-09T02:00:00Z"),
        "09:00 ngày mai"
    );

    let from_tomorrow = calendar::plan(&conn, NOW, true).unwrap();
    assert_eq!(
        from_tomorrow
            .iter()
            .find(|p| p.post_id == a)
            .unwrap()
            .at
            .as_deref(),
        Some("2026-12-09T02:00:00Z")
    );

    let items: Vec<ApplyItem> = plan
        .iter()
        .filter_map(|p| {
            p.at.clone().map(|at| ApplyItem {
                post_id: p.post_id.clone(),
                at,
            })
        })
        .collect();
    let r = calendar::apply(&mut conn, &items, NOW).unwrap();
    assert_eq!(r.scheduled, 3, "{r:?}");
    assert!(r.errors.is_empty());

    // Xếp lại: chỉ còn C (chưa kết nối), ô đã có bài không bị dùng lại.
    let again = calendar::plan(&conn, NOW, false).unwrap();
    assert_eq!(again.len(), 1);
    connect(&conn, Platform::Facebook);
    let again = calendar::plan(&conn, NOW, false).unwrap();
    assert_eq!(
        again[0].at.as_deref(),
        Some("2026-12-09T05:00:00Z"),
        "12:00 ngày mai, ô trống đầu tiên"
    );

    // Lịch tuần: 3 bài đã đặt theo giờ, cộng bài nháp có giờ dự kiến.
    let e = draft(
        &conn,
        "E.mp4",
        &[Platform::Youtube],
        Some("2026-12-10T12:00:00Z"),
    );
    let week = calendar::range(&conn, "2026-12-07T17:00:00Z", "2026-12-14T17:00:00Z").unwrap();
    let names: Vec<&str> = week.iter().map(|p| p.video_file_name.as_str()).collect();
    assert_eq!(names, vec!["A.mp4", "B.mp4", "D.mp4", "E.mp4"]);
    assert!(!week[0].draft && week[0].targets.len() == 1);
    assert!(week[3].draft && week[3].post_id == e);

    // Đổi giờ cả bài.
    assert_eq!(
        calendar::move_post(&mut conn, &a, "2026-12-11T05:00:00Z", NOW).unwrap(),
        1
    );
    let week = calendar::range(&conn, "2026-12-07T17:00:00Z", "2026-12-14T17:00:00Z").unwrap();
    assert_eq!(week.last().unwrap().post_id, a);
    assert!(matches!(
        calendar::move_post(&mut conn, &e, "2026-12-11T05:00:00Z", NOW),
        Err(CoreError::Invalid(_))
    ));
    assert!(matches!(
        calendar::range(&conn, "2026-12-01T00:00:00Z", "2027-03-01T00:00:00Z"),
        Err(CoreError::Invalid(_))
    ));
}

#[test]
fn edit_scheduled_post_content_and_time() {
    let mut conn = common::mem();
    connect(&conn, Platform::Youtube);
    let a = draft(&conn, "A.mp4", &[Platform::Youtube], None);
    ai_ops_core::queue::schedule(
        &mut conn,
        &a,
        Some("2026-12-09T02:00:00Z"),
        Some("private"),
        NOW,
    )
    .unwrap();

    let v = calendar::post(&conn, &a).unwrap();
    assert!(v.content_editable);
    assert_eq!(v.at.as_deref(), Some("2026-12-09T02:00:00Z"));
    assert_eq!(v.youtube_privacy.as_deref(), Some("private"));

    let mut input = DraftInput {
        video_id: v.draft.video_id.clone(),
        caption: "Caption mới\n#moi".into(),
        youtube_title: Some("Tiêu đề mới".into()),
        platforms: vec![Platform::Youtube],
        planned_at: None,
    };
    assert_eq!(
        calendar::edit_scheduled(
            &mut conn,
            &a,
            &input,
            "2026-12-10T05:00:00Z",
            Some("public"),
            NOW
        )
        .unwrap(),
        1
    );
    let v = calendar::post(&conn, &a).unwrap();
    assert_eq!(v.at.as_deref(), Some("2026-12-10T05:00:00Z"));
    assert_eq!(v.youtube_privacy.as_deref(), Some("public"));
    assert_eq!(v.draft.caption, "Caption mới\n#moi");
    let title: String = conn
        .query_row(
            "SELECT title FROM post_targets WHERE post_id = ?1",
            [&a],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(title, "Tiêu đề mới");

    // Đã gọi đăng: không sửa nội dung được nữa.
    conn.execute(
        "UPDATE post_targets SET status = 'publishing', publish_requested_at = '2026-12-10T05:00:00Z' WHERE post_id = ?1",
        [&a],
    )
    .unwrap();
    assert!(!calendar::post(&conn, &a).unwrap().content_editable);
    input.caption = "Lần nữa".into();
    assert!(matches!(
        calendar::edit_scheduled(
            &mut conn,
            &a,
            &input,
            "2026-12-11T05:00:00Z",
            Some("public"),
            NOW
        ),
        Err(CoreError::Invalid(_))
    ));
}

#[test]
fn same_video_cannot_be_scheduled_twice_on_same_platform() {
    let mut conn = common::mem();
    connect(&conn, Platform::Youtube);
    connect(&conn, Platform::Threads);
    let a = draft(&conn, "A.mp4", &[Platform::Youtube], None);
    let video_id = compose::get(&conn, &a).unwrap().video_id;
    // Bài thứ hai cùng video (ví dụ nhập lại Excel bản cũ hoặc soạn tay).
    let b = compose::create(
        &conn,
        &DraftInput {
            video_id: video_id.clone(),
            caption: "Lần hai\n#noel".into(),
            youtube_title: None,
            platforms: vec![Platform::Youtube, Platform::Threads],
            planned_at: None,
        },
        "manual",
    )
    .unwrap()
    .id;
    ai_ops_core::queue::schedule(
        &mut conn,
        &a,
        Some("2026-12-09T02:00:00Z"),
        Some("public"),
        NOW,
    )
    .unwrap();

    let err = ai_ops_core::queue::schedule(
        &mut conn,
        &b,
        Some("2026-12-10T02:00:00Z"),
        Some("public"),
        NOW,
    )
    .unwrap_err();
    assert!(err.to_string().contains("trùng"), "{err}");
    let plan = calendar::plan(&conn, NOW, false).unwrap();
    let item = plan.iter().find(|i| i.post_id == b).unwrap();
    assert!(
        item.problem.as_deref().unwrap_or("").contains("YouTube"),
        "{item:?}"
    );
    assert!(item.at.is_none());

    // Bỏ YouTube khỏi bài hai thì đăng Threads được (nền tảng khác không trùng).
    let mut input = DraftInput {
        video_id,
        caption: "Lần hai\n#noel".into(),
        youtube_title: None,
        platforms: vec![Platform::Threads],
        planned_at: None,
    };
    compose::update(&conn, &b, &input).unwrap();
    ai_ops_core::queue::schedule(&mut conn, &b, Some("2026-12-10T02:00:00Z"), None, NOW).unwrap();

    // Sửa bài đã lên lịch (rút lịch rồi đặt lại chính nó) không bị coi là trùng với chính nó.
    input.caption = "Lần hai sửa\n#noel".into();
    calendar::edit_scheduled(&mut conn, &b, &input, "2026-12-11T02:00:00Z", None, NOW).unwrap();
}

#[test]
fn renamed_or_copied_video_counts_as_same_content() {
    let mut conn = common::mem();
    connect(&conn, Platform::Youtube);
    let a = draft(&conn, "Review son.mp4", &[Platform::Youtube], None);
    let b = draft(&conn, "Review son - Copy.mp4", &[Platform::Youtube], None);
    // Bản chép: cùng dung lượng, cùng thời lượng với video của bài A.
    conn.execute(
        "UPDATE videos SET size_bytes = (SELECT v.size_bytes FROM videos v JOIN posts p ON p.video_id = v.id WHERE p.id = ?1)
         WHERE id = (SELECT video_id FROM posts WHERE id = ?2)",
        (&a, &b),
    )
    .unwrap();
    ai_ops_core::queue::schedule(
        &mut conn,
        &a,
        Some("2026-12-09T02:00:00Z"),
        Some("public"),
        NOW,
    )
    .unwrap();
    let err = ai_ops_core::queue::schedule(
        &mut conn,
        &b,
        Some("2026-12-10T02:00:00Z"),
        Some("public"),
        NOW,
    )
    .unwrap_err();
    assert!(err.to_string().contains("trùng"), "{err}");
}

#[test]
fn plan_for_only_the_chosen_drafts() {
    let conn = common::mem();
    connect(&conn, Platform::Youtube);
    let a = draft(&conn, "A.mp4", &[Platform::Youtube], None);
    let b = draft(&conn, "B.mp4", &[Platform::Youtube], None);
    let only = vec![b.clone()];
    let plan = calendar::plan_for(&conn, NOW, false, Some(&only)).unwrap();
    assert_eq!(plan.len(), 1);
    assert_eq!(plan[0].post_id, b);
    // B lấy ô trống đầu tiên (12:00 hôm nay), không phải ô sau A.
    assert_eq!(plan[0].at.as_deref(), Some("2026-12-08T05:00:00Z"));
    assert_eq!(calendar::plan(&conn, NOW, false).unwrap().len(), 2, "{a}");
}
