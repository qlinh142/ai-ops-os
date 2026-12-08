//! 0.0.19: video chuyển chỗ thì bài đi theo; chọn lại thư mục để ghép lại video cho bài chưa đăng.
mod common;

use std::path::Path;

use ai_ops_core::compat::Platform;
use ai_ops_core::compose::{self, DraftInput};
use ai_ops_core::{db, library, relink};
use rusqlite::Connection;

const MP4: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/doc-2s-540x960.mp4"
);

fn add_and_scan(conn: &mut Connection, dir: &Path) -> library::ScanReport {
    let f = library::add_folder(conn, &dir.to_string_lossy()).unwrap();
    library::scan(conn, &f.id).unwrap()
}

fn video_named(conn: &Connection, name: &str) -> String {
    conn.query_row(
        "SELECT id FROM videos WHERE file_name = ?1 AND status = 'ready'",
        [name],
        |r| r.get(0),
    )
    .unwrap()
}

fn post_for(conn: &Connection, video_id: &str, caption: &str) -> String {
    compose::create(
        conn,
        &DraftInput {
            video_id: video_id.into(),
            caption: caption.into(),
            youtube_title: None,
            platforms: vec![Platform::Facebook],
            planned_at: None,
        },
        "manual",
    )
    .unwrap()
    .id
}

fn set_target(conn: &Connection, post_id: &str, status: &str) {
    let now = ai_ops_core::clock::now_iso();
    let account = db::new_id();
    conn.execute(
        "INSERT INTO platform_accounts (id, platform, external_account_id, display_name, credential_key, connected_at)
         VALUES (?1, 'facebook', ?2, 'Test', ?3, ?4)",
        (&account, format!("ext-{account}"), format!("k/{account}"), &now),
    )
    .unwrap();
    conn.execute(
        "INSERT INTO post_targets (id, post_id, platform_account_id, platform, format, status, scheduled_at, external_post_id, created_at, updated_at)
         VALUES (?1, ?2, ?3, 'facebook', 'video', ?4, '2030-01-01T02:00:00Z', CASE WHEN ?4 = 'published' THEN 'p1' END, ?5, ?5)",
        (db::new_id(), post_id, &account, status, &now),
    )
    .unwrap();
}

fn video_of(conn: &Connection, post_id: &str) -> (String, String) {
    conn.query_row(
        "SELECT v.id, v.source_path FROM posts p JOIN videos v ON v.id = p.video_id WHERE p.id = ?1",
        [post_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .unwrap()
}

#[test]
fn moved_video_keeps_its_posts() {
    let mut conn = common::mem();
    let old = tempfile::tempdir().unwrap();
    let new = tempfile::tempdir().unwrap();
    std::fs::copy(MP4, old.path().join("Ruza.mp4")).unwrap();
    add_and_scan(&mut conn, old.path());
    let vid = video_named(&conn, "Ruza.mp4");
    let post = post_for(&conn, &vid, "Ruza");
    set_target(&conn, &post, "scheduled");

    // Người dùng chuyển (cắt/dán) video sang thư mục khác đã có trong kho.
    std::fs::rename(old.path().join("Ruza.mp4"), new.path().join("Ruza.mp4")).unwrap();
    assert_eq!(
        relink::missing_videos(&conn).unwrap().len(),
        1,
        "báo sớm khi mất file"
    );
    let r = add_and_scan(&mut conn, new.path());
    assert_eq!((r.moved, r.added), (1, 0), "{r:?}");
    let (id, path) = video_of(&conn, &post);
    assert_eq!(id, vid, "vẫn là video cũ, bài không phải sửa");
    assert!(Path::new(&path).is_file());
    assert!(relink::missing_videos(&conn).unwrap().is_empty());
}

#[test]
fn copy_is_not_treated_as_move() {
    let mut conn = common::mem();
    let old = tempfile::tempdir().unwrap();
    let new = tempfile::tempdir().unwrap();
    std::fs::copy(MP4, old.path().join("Ruza.mp4")).unwrap();
    add_and_scan(&mut conn, old.path());
    let vid = video_named(&conn, "Ruza.mp4");
    std::fs::copy(MP4, new.path().join("Ruza.mp4")).unwrap();
    let r = add_and_scan(&mut conn, new.path());
    assert_eq!((r.moved, r.added), (0, 1));
    let n: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM videos WHERE id = ?1 AND status = 'ready'",
            [&vid],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(n, 1, "bản cũ vẫn còn, không bị đổi");
}

#[test]
fn choose_folder_relinks_unpublished_posts_by_name_and_size() {
    let mut conn = common::mem();
    let old = tempfile::tempdir().unwrap();
    let new = tempfile::tempdir().unwrap();
    std::fs::copy(MP4, old.path().join("Ruza [1AbCdEfGhIjKlMn].mp4")).unwrap();
    std::fs::copy(MP4, old.path().join("Matrix.mp4")).unwrap();
    std::fs::copy(MP4, old.path().join("Da dang.mp4")).unwrap();
    std::fs::write(old.path().join("Sua lai.mp4"), b"ban cu").unwrap();
    add_and_scan(&mut conn, old.path());
    let draft = post_for(
        &conn,
        &video_named(&conn, "Ruza [1AbCdEfGhIjKlMn].mp4"),
        "Ruza nhap",
    );
    let sched = post_for(&conn, &video_named(&conn, "Matrix.mp4"), "Matrix chờ đăng");
    set_target(&conn, &sched, "scheduled");
    let done = post_for(&conn, &video_named(&conn, "Da dang.mp4"), "Đã đăng");
    set_target(&conn, &done, "published");
    let done_video = video_of(&conn, &done).0;
    let edited = post_for(&conn, &video_named(&conn, "Sua lai.mp4"), "Bản sửa");

    // Người dùng gom video về thư mục mới (tên tự đặt, không có mã Drive), xóa chỗ cũ.
    std::fs::copy(MP4, new.path().join("ruza.mp4")).unwrap();
    std::fs::copy(MP4, new.path().join("Matrix.mp4")).unwrap();
    std::fs::copy(MP4, new.path().join("Da dang.mp4")).unwrap();
    std::fs::write(new.path().join("Sua lai.mp4"), b"ban moi dai hon").unwrap();
    for f in std::fs::read_dir(old.path()).unwrap() {
        std::fs::remove_file(f.unwrap().path()).unwrap();
    }

    let dir = new.path().to_string_lossy().into_owned();
    let plan = relink::preview(&mut conn, &dir).unwrap();
    // "Matrix.mp4" giữ nguyên tên: nếu ngày sửa cũng trùng thì lúc quét đã nhận là chuyển chỗ (đếm ở
    // `already`), không thì ghép ở đây. Cách nào bài cũng có video. "ruza.mp4" khác tên file nên phải ghép.
    let matched: Vec<&str> = plan.matched.iter().map(|i| i.post_id.as_str()).collect();
    assert!(matched.contains(&draft.as_str()), "{plan:?}");
    assert_eq!(plan.matched.len() + plan.already, 2, "{plan:?}");
    assert_eq!(
        plan.unmatched.len(),
        1,
        "khác dung lượng thì không ghép: {plan:?}"
    );
    assert_eq!(plan.unmatched[0].post_id, edited);
    assert!(
        !plan.matched.iter().any(|i| i.post_id == done),
        "bài đã đăng không đụng"
    );
    // Xem trước không đổi gì.
    assert!(!Path::new(&video_of(&conn, &draft).1).is_file());

    assert_eq!(relink::apply(&mut conn, &dir).unwrap(), plan.matched.len());
    for p in [&draft, &sched] {
        assert!(Path::new(&video_of(&conn, p).1).is_file());
    }
    assert_eq!(
        video_of(&conn, &done).0,
        done_video,
        "bài đã đăng giữ nguyên video"
    );
    assert!(relink::missing_videos(&conn).unwrap().is_empty());
    // Chạy lại: đã ở thư mục này rồi.
    let again = relink::preview(&mut conn, &dir).unwrap();
    assert!(again.matched.is_empty());
    assert_eq!(again.already, 2);
}
