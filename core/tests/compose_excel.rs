//! P-020 soạn bài, P-014 nhập caption từ Excel.
mod common;

use std::path::Path;

use ai_ops_core::compat::Platform;
use ai_ops_core::compose::{self, DraftInput, Level};
use ai_ops_core::{excel, CoreError};
use rusqlite::Connection;

const FX: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/excel/caption-test.xlsx"
);

/// Thêm video dọc 30 giây hợp mọi nền tảng. Trả id.
fn video(conn: &Connection, name: &str, duration_ms: i64) -> String {
    let now = ai_ops_core::clock::now_iso();
    let folder: Option<String> = conn
        .query_row("SELECT id FROM library_folders LIMIT 1", [], |r| r.get(0))
        .ok();
    let folder = folder.unwrap_or_else(|| {
        let id = ai_ops_core::db::new_id();
        conn.execute(
            "INSERT INTO library_folders (id, path, added_at) VALUES (?1, '/v', ?2)",
            (&id, &now),
        )
        .unwrap();
        id
    });
    let id = ai_ops_core::db::new_id();
    conn.execute(
        "INSERT INTO videos (id, folder_id, source_path, file_name, size_bytes, duration_ms, width, height, source_modified_at, first_seen_at, last_seen_at)
         VALUES (?1, ?2, ?3, ?4, 1000000 + (SELECT COUNT(*) FROM videos), ?5, 1080, 1920, ?6, ?6, ?6)",
        rusqlite::params![id, folder, format!("/v/{name}"), name, duration_ms, now],
    )
    .unwrap();
    id
}

fn input(video_id: &str, caption: &str, platforms: &[Platform]) -> DraftInput {
    DraftInput {
        video_id: video_id.into(),
        caption: caption.into(),
        youtube_title: Some("Tiêu đề".into()),
        platforms: platforms.to_vec(),
        planned_at: None,
    }
}

#[test]
fn create_update_list_delete_draft() {
    let mut conn = common::mem();
    let v = video(&conn, "a.mp4", 30_000);
    let d = compose::create(
        &conn,
        &input(&v, "Xin chào #a", &[Platform::Youtube, Platform::Facebook]),
        "manual",
    )
    .unwrap();
    assert_eq!(
        d.platforms,
        vec![Platform::Facebook, Platform::Youtube],
        "lưu theo thứ tự cố định"
    );
    assert!(d.issues.is_empty(), "{:?}", d.issues);
    assert_eq!(d.counts.hashtags, 1);

    let d2 = compose::update(
        &conn,
        &d.id,
        &input(&v, &"x".repeat(501), &[Platform::Threads]),
    )
    .unwrap();
    assert!(
        d2.issues
            .iter()
            .any(|i| i.platform == Some(Platform::Threads) && i.level == Level::Warning),
        "dài quá 500: báo sẽ chia bình luận"
    );
    assert_eq!(compose::list(&conn).unwrap().len(), 1);

    compose::delete(&mut conn, &d.id).unwrap();
    assert!(compose::list(&conn).unwrap().is_empty());
    assert!(matches!(
        compose::get(&conn, &d.id),
        Err(CoreError::NotFound(_))
    ));
}

#[test]
fn video_compat_flows_into_issues() {
    let conn = common::mem();
    let long = video(&conn, "dai.mp4", 400_000); // 6:40, Threads tối đa 5 phút
    let d = compose::create(&conn, &input(&long, "abc", &[Platform::Threads]), "manual").unwrap();
    assert!(d
        .issues
        .iter()
        .any(|i| i.level == Level::Error && i.message.contains("Threads")));
}

#[test]
fn scheduled_post_cannot_be_edited_or_deleted() {
    let mut conn = common::mem();
    let target = common::seed_target(&conn, "facebook", "scheduled");
    let post: String = conn
        .query_row(
            "SELECT post_id FROM post_targets WHERE id = ?1",
            [&target],
            |r| r.get(0),
        )
        .unwrap();
    let v: String = conn
        .query_row("SELECT video_id FROM posts WHERE id = ?1", [&post], |r| {
            r.get(0)
        })
        .unwrap();
    assert!(matches!(
        compose::update(&conn, &post, &input(&v, "mới", &[Platform::Facebook])),
        Err(CoreError::Conflict)
    ));
    assert!(matches!(
        compose::delete(&mut conn, &post),
        Err(CoreError::Conflict)
    ));
    assert!(
        compose::list(&conn).unwrap().is_empty(),
        "bài đã lên lịch không nằm trong danh sách nháp"
    );
}

#[test]
fn bad_input_is_rejected() {
    let conn = common::mem();
    let v = video(&conn, "a.mp4", 30_000);
    let mut i = input(&v, "abc", &[Platform::Facebook]);
    i.planned_at = Some("ngày mai".into());
    assert!(matches!(
        compose::create(&conn, &i, "manual"),
        Err(CoreError::Invalid(_))
    ));
    assert!(compose::create(
        &conn,
        &input("khong-co", "abc", &[Platform::Facebook]),
        "manual"
    )
    .is_err());
}

#[test]
fn excel_import_creates_then_updates_without_duplicates() {
    let mut conn = common::mem();
    video(&conn, "Review son.mp4", 30_000);
    video(&conn, "unbox.mp4", 30_000);
    video(&conn, "review son 2.mp4", 30_000);

    let r = excel::import(&mut conn, Path::new(FX)).unwrap();
    assert_eq!(r.rows, 5, "{r:?}");
    assert_eq!(r.created, 3);
    assert_eq!(r.missing_videos, vec!["khong-co-video".to_string()]);
    // 0.0.53: ô Nền tảng ghi "tiktok" không còn bị báo "nền tảng không rõ" (TikTok gửi vào hộp thư riêng).
    assert!(!r.notes.iter().any(|n| n.message.contains("tiktok")));
    assert!(r.notes.iter().any(|n| n.message.contains("Giờ đăng")));
    assert!(r
        .notes
        .iter()
        .any(|n| n.message.contains("Thiếu tên video")));

    let drafts = compose::list(&conn).unwrap();
    let son = drafts
        .iter()
        .find(|d| d.video_file_name == "Review son.mp4")
        .unwrap();
    assert_eq!(son.platforms, vec![Platform::Facebook, Platform::Instagram]);
    assert_eq!(son.planned_at.as_deref(), Some("2026-12-07T01:30:00Z"));
    assert_eq!(son.source, "excel");
    let unbox = drafts
        .iter()
        .find(|d| d.video_file_name == "unbox.mp4")
        .unwrap();
    assert_eq!(
        unbox.platforms.len(),
        4,
        "để trống nền tảng = mọi nền tảng video hợp"
    );
    assert_eq!(
        unbox.youtube_title,
        compose::suggest_title(&unbox.caption),
        "tiêu đề YouTube để trống = dòng đầu caption"
    );
    assert_eq!(unbox.planned_at.as_deref(), Some("2026-12-07T05:00:00Z"));

    // Nhập lại cùng file: không tạo trùng.
    let r2 = excel::import(&mut conn, Path::new(FX)).unwrap();
    assert_eq!((r2.created, r2.updated, r2.unchanged), (0, 0, 3));
    assert_eq!(compose::list(&conn).unwrap().len(), 3);
}

#[test]
fn excel_does_not_touch_manual_drafts_and_remembers_file() {
    let mut conn = common::mem();
    let v = video(&conn, "unbox.mp4", 30_000);
    compose::create(
        &conn,
        &input(&v, "tự viết", &[Platform::Facebook]),
        "manual",
    )
    .unwrap();
    let r = excel::set_and_import(&mut conn, Path::new(FX)).unwrap();
    assert_eq!(r.created, 1, "bài tự soạn giữ nguyên, Excel tạo bài riêng");
    assert!(compose::list(&conn)
        .unwrap()
        .iter()
        .any(|d| d.caption == "tự viết"));
    let src = excel::source(&conn).unwrap();
    assert!(src.path.unwrap().ends_with("caption-test.xlsx"));
    assert_eq!(src.last_report.unwrap().created, 1);
    assert!(
        excel::auto_import(&mut conn).unwrap().is_none(),
        "file không đổi thì không nhập lại"
    );
}

#[test]
fn not_an_excel_file() {
    let mut conn = common::mem();
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("x.xlsx");
    std::fs::write(&p, b"khong phai excel").unwrap();
    assert!(matches!(
        excel::import(&mut conn, &p),
        Err(CoreError::Invalid(_))
    ));
}

#[test]
fn template_file_is_valid() {
    let mut conn = common::mem();
    video(&conn, "Review son môi tháng 12.mp4", 30_000);
    let p = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../shared/mau-caption.xlsx"
    ));
    let r = excel::import(&mut conn, p).unwrap();
    assert_eq!(r.rows, 3);
    assert_eq!(r.created, 1);
    assert_eq!(r.missing_videos.len(), 2);
}

/// Định dạng file caption thật của chủ dự án (07/12): cột "Caption", "Tên file video" và các cột phụ
/// (Link Drive, Tên tab, Ghi chú) bị bỏ qua. Dữ liệu trong fixture là dữ liệu giả.
#[test]
fn real_caption_file_format() {
    let fx = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/excel/dinh-dang-that.xlsx"
    );
    let mut conn = common::mem();
    video(&conn, "Clip A.mp4", 30_000);
    video(&conn, "Clip C.mp4", 30_000);

    let r = excel::import(&mut conn, Path::new(fx)).unwrap();
    assert_eq!(r.rows, 4, "{r:?}");
    assert_eq!(r.created, 2, "{r:?}");
    assert!(r.missing_videos.is_empty(), "{r:?}");
    assert!(
        r.notes
            .iter()
            .any(|n| n.row == 3 && n.message.contains("đã có ở dòng 2")),
        "{r:?}"
    );
    assert!(r
        .notes
        .iter()
        .any(|n| n.row == 4 && n.message.contains("Chưa có caption")));
    assert!(r
        .notes
        .iter()
        .any(|n| n.row == 5 && n.message.contains("Thiếu tên video")));

    let drafts = compose::list(&conn).unwrap();
    let a = drafts
        .iter()
        .find(|d| d.video_file_name == "Clip A.mp4")
        .unwrap();
    assert!(
        a.caption.starts_with("Caption A"),
        "dòng trùng sau không ghi đè dòng đầu"
    );

    // Nhập lại: không đổi gì, không lật qua lại giữa hai dòng trùng.
    let r2 = excel::import(&mut conn, Path::new(fx)).unwrap();
    assert_eq!((r2.created, r2.updated, r2.unchanged), (0, 0, 2));
}

#[test]
fn set_platforms_for_many_drafts_skips_scheduled() {
    let mut conn = common::mem();
    let target = common::seed_target(&conn, "facebook", "scheduled");
    let locked: String = conn
        .query_row(
            "SELECT post_id FROM post_targets WHERE id = ?1",
            [&target],
            |r| r.get(0),
        )
        .unwrap();
    let v1 = video(&conn, "a.mp4", 30_000);
    let v2 = video(&conn, "b.mp4", 30_000);
    let all = [
        Platform::Facebook,
        Platform::Instagram,
        Platform::Threads,
        Platform::Youtube,
    ];
    let a = compose::create(&conn, &input(&v1, "a", &all), "manual").unwrap();
    let b = compose::create(&conn, &input(&v2, "b", &all), "manual").unwrap();

    let ids = vec![a.id.clone(), b.id.clone(), locked.clone()];
    let r =
        compose::set_platforms(&mut conn, &ids, &[Platform::Threads, Platform::Youtube]).unwrap();
    assert_eq!(r.updated, 2);
    assert_eq!(r.errors.len(), 1, "bài đã lên lịch được báo lại: {r:?}");
    for id in [&a.id, &b.id] {
        assert_eq!(
            compose::get(&conn, id).unwrap().platforms,
            vec![Platform::Threads, Platform::Youtube]
        );
    }
    assert!(
        compose::set_platforms(&mut conn, &ids, &[]).is_err(),
        "phải còn ít nhất 1 nền tảng"
    );
    assert!(compose::set_platforms(&mut conn, &[], &[Platform::Threads]).is_err());
}

#[test]
fn excel_reimport_skips_videos_already_scheduled_or_published() {
    let mut conn = common::mem();
    video(&conn, "Review son.mp4", 30_000);
    video(&conn, "unbox.mp4", 30_000);
    video(&conn, "review son 2.mp4", 30_000);
    excel::import(&mut conn, Path::new(FX)).unwrap();
    let unbox = compose::list(&conn)
        .unwrap()
        .into_iter()
        .find(|d| d.video_file_name == "unbox.mp4")
        .unwrap();
    ai_ops_core::accounts::upsert(
        &conn,
        Platform::Threads,
        "ext",
        "Kênh",
        "cp/threads",
        &[],
        None,
    )
    .unwrap();
    compose::set_platforms(
        &mut conn,
        std::slice::from_ref(&unbox.id),
        &[Platform::Threads],
    )
    .unwrap();
    let at = ai_ops_core::clock::to_iso(time::OffsetDateTime::now_utc() + time::Duration::days(2));
    ai_ops_core::queue::schedule(
        &mut conn,
        &unbox.id,
        Some(&at),
        None,
        time::OffsetDateTime::now_utc(),
    )
    .unwrap();

    // Nhập lại: bài unbox đã lên lịch nên không tạo nháp mới cho video này (tránh đăng trùng).
    // Cột Nền tảng để trống: giữ Threads đã chọn tay, nội dung không đổi nên bài lịch giữ nguyên.
    let r = excel::import(&mut conn, Path::new(FX)).unwrap();
    assert_eq!((r.created, r.rescheduled, r.unchanged), (0, 0, 3), "{r:?}");
    let same_video: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM posts p JOIN videos v ON v.id = p.video_id WHERE v.file_name = 'unbox.mp4'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(same_video, 1);
}

#[test]
fn excel_warns_about_same_caption_and_same_name() {
    let mut conn = common::mem();
    video(&conn, "Review son.mp4", 30_000);
    video(&conn, "Review son [1AbCdEfGhIjK].mp4", 30_000);
    video(&conn, "unbox.mp4", 30_000);
    let path = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/excel/trung-caption.xlsx"
    ));
    let r = excel::import(&mut conn, path).unwrap();
    assert_eq!(r.created, 2, "caption trùng chỉ cảnh báo: {r:?}");
    assert!(
        r.notes
            .iter()
            .any(|n| n.row == 2 && n.message.contains("Kho có 2 video")),
        "{r:?}"
    );
    assert!(
        r.notes
            .iter()
            .any(|n| n.row == 3 && n.message.contains("Caption giống hệt dòng 2")),
        "{r:?}"
    );
}

#[test]
fn excel_updates_scheduled_but_unpublished_post() {
    let mut conn = common::mem();
    video(&conn, "unbox.mp4", 30_000);
    let fx = |n: &str| {
        format!(
            "{}/tests/fixtures/excel/{n}.xlsx",
            env!("CARGO_MANIFEST_DIR")
        )
    };
    excel::import(&mut conn, Path::new(&fx("lich-v1"))).unwrap();
    let d = compose::list(&conn).unwrap().pop().unwrap();
    ai_ops_core::accounts::upsert(
        &conn,
        Platform::Threads,
        "ext",
        "Kênh",
        "cp/threads",
        &[],
        None,
    )
    .unwrap();
    let at = ai_ops_core::clock::to_iso(time::OffsetDateTime::now_utc() + time::Duration::days(2));
    ai_ops_core::queue::schedule(
        &mut conn,
        &d.id,
        Some(&at),
        None,
        time::OffsetDateTime::now_utc(),
    )
    .unwrap();

    // File sửa caption: bài đã lên lịch được cập nhật, giữ nguyên giờ, vẫn chờ đăng, không tạo bài mới.
    let r = excel::import(&mut conn, Path::new(&fx("lich-v2"))).unwrap();
    assert_eq!(
        (r.rescheduled, r.created, r.already_posted),
        (1, 0, 0),
        "{r:?}"
    );
    let (caption, status, when): (String, String, String) = conn
        .query_row(
            "SELECT caption, status, scheduled_at FROM post_targets WHERE post_id = ?1",
            [&d.id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(
        (caption.as_str(), status.as_str()),
        ("Caption mới #a", "scheduled")
    );
    assert_eq!(when, at);
    let posts: i64 = conn
        .query_row("SELECT COUNT(*) FROM posts", [], |r| r.get(0))
        .unwrap();
    assert_eq!(posts, 1);

    // Nhập lại cùng file: không đổi gì.
    let r = excel::import(&mut conn, Path::new(&fx("lich-v2"))).unwrap();
    assert_eq!((r.rescheduled, r.unchanged), (0, 1), "{r:?}");

    // Đã đăng thì file không sửa được nữa.
    conn.execute(
        "UPDATE post_targets SET status = 'published', external_post_id = 'x' WHERE post_id = ?1",
        [&d.id],
    )
    .unwrap();
    let r = excel::import(&mut conn, Path::new(&fx("lich-v1"))).unwrap();
    assert_eq!((r.rescheduled, r.already_posted), (0, 1), "{r:?}");
}

#[test]
fn excel_does_not_unschedule_when_new_content_cannot_be_scheduled() {
    let mut conn = common::mem();
    video(&conn, "unbox.mp4", 30_000);
    let fx = |n: &str| {
        format!(
            "{}/tests/fixtures/excel/{n}.xlsx",
            env!("CARGO_MANIFEST_DIR")
        )
    };
    excel::import(&mut conn, Path::new(&fx("lich-v1"))).unwrap();
    let d = compose::list(&conn).unwrap().pop().unwrap();
    ai_ops_core::accounts::upsert(
        &conn,
        Platform::Threads,
        "ext",
        "Kênh",
        "cp/threads",
        &[],
        None,
    )
    .unwrap();
    let at = ai_ops_core::clock::to_iso(time::OffsetDateTime::now_utc() + time::Duration::days(2));
    ai_ops_core::queue::schedule(
        &mut conn,
        &d.id,
        Some(&at),
        None,
        time::OffsetDateTime::now_utc(),
    )
    .unwrap();
    // Threads bị tắt: file mới không đặt lại được, bài phải giữ nguyên lịch và nội dung cũ.
    conn.execute("UPDATE platform_accounts SET enabled = 0", [])
        .unwrap();
    let r = excel::import(&mut conn, Path::new(&fx("lich-v2"))).unwrap();
    assert_eq!(r.rescheduled, 0, "{r:?}");
    assert!(
        r.notes
            .iter()
            .any(|n| n.message.contains("giữ nội dung cũ")),
        "{r:?}"
    );
    let (caption, status): (String, String) = conn
        .query_row(
            "SELECT caption, status FROM post_targets WHERE post_id = ?1",
            [&d.id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(
        (caption.as_str(), status.as_str()),
        ("Caption cũ #a", "scheduled")
    );
}

#[test]
fn excel_keeps_platforms_chosen_in_app_when_column_is_empty() {
    let mut conn = common::mem();
    video(&conn, "Review son.mp4", 30_000);
    video(&conn, "unbox.mp4", 30_000);
    video(&conn, "review son 2.mp4", 30_000);
    excel::import(&mut conn, Path::new(FX)).unwrap();
    let unbox = compose::list(&conn)
        .unwrap()
        .into_iter()
        .find(|d| d.video_file_name == "unbox.mp4")
        .unwrap();
    compose::set_platforms(
        &mut conn,
        std::slice::from_ref(&unbox.id),
        &[Platform::Threads],
    )
    .unwrap();
    let r = excel::import(&mut conn, Path::new(FX)).unwrap();
    assert_eq!(r.updated, 0, "{r:?}");
    assert_eq!(
        compose::get(&conn, &unbox.id).unwrap().platforms,
        vec![Platform::Threads]
    );
}

/// 0.0.33: video tải lại thành file mới (cùng tên, cùng dung lượng, cùng thời lượng) thì nhập lại không
/// tạo nháp thứ hai; nháp cũ vẫn được nhận là bài của dòng đó.
#[test]
fn excel_reimport_treats_redownloaded_copy_as_same_video() {
    let mut conn = common::mem();
    let son = video(&conn, "Review son.mp4", 30_000);
    video(&conn, "unbox.mp4", 30_000);
    video(&conn, "review son 2.mp4", 30_000);
    let r = excel::import(&mut conn, Path::new(FX)).unwrap();
    assert_eq!(r.created, 3);

    // Bản tải lại: video mới cùng tên, cùng dung lượng và thời lượng với "Review son.mp4".
    let copy = video(&conn, "Review son.mp4", 30_000);
    conn.execute(
        "UPDATE videos SET size_bytes = (SELECT size_bytes FROM videos WHERE id = ?1), source_path = '/v2/Review son.mp4', source_modified_at = '2099-01-01T00:00:00Z' WHERE id = ?2",
        (&son, &copy),
    )
    .unwrap();
    let r2 = excel::import(&mut conn, Path::new(FX)).unwrap();
    assert_eq!(r2.created, 0, "{r2:?}");
    assert_eq!(compose::list(&conn).unwrap().len(), 3);
}
