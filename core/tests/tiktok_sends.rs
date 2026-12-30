//! TikTok gửi vào hộp thư: chống gửi trùng, giới hạn 5 video/24 giờ, ghi kết quả. Không gọi mạng (luật 8).
mod common;

use ai_ops_core::compat::Platform;
use ai_ops_core::compose::{self, DraftInput};
use ai_ops_core::tiktok;
use rusqlite::Connection;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};

const NOW: OffsetDateTime = datetime!(2026-12-23 05:00 UTC);

fn post(conn: &Connection, size: i64) -> String {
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
         VALUES (?1, ?2, ?3, 'a.mp4', ?4, 30000, 1080, 1920, ?5, ?5, ?5)",
        rusqlite::params![id, folder, format!("/v/{id}.mp4"), size, now],
    )
    .unwrap();
    compose::create(
        conn,
        &DraftInput {
            video_id: id,
            caption: "Caption TikTok".into(),
            youtube_title: None,
            platforms: vec![Platform::Instagram],
            planned_at: None,
        },
        "manual",
    )
    .unwrap()
    .id
}

#[test]
fn needs_account_then_records_send_and_blocks_duplicates() {
    let conn = common::mem();
    let p = post(&conn, 2_000_000);
    assert!(tiktok::begin_send(&conn, &p, NOW).is_err(), "chưa kết nối");
    tiktok::set_account(&conn, "open-1", "Nàng thử", NOW).unwrap();
    assert_eq!(tiktok::account(&conn).unwrap().unwrap().name, "Nàng thử");

    let job = tiktok::begin_send(&conn, &p, NOW).unwrap();
    assert_eq!(job.caption, "Caption TikTok");
    assert_eq!(job.video_size, 2_000_000);
    // Đang gửi: bấm lại bị chặn.
    let e = tiktok::begin_send(&conn, &p, NOW).unwrap_err().to_string();
    assert!(e.contains("đang được gửi"), "{e}");
    tiktok::finish_send(&conn, &job.send_id, Ok("v_inbox~1"), NOW).unwrap();
    let e = tiktok::begin_send(&conn, &p, NOW).unwrap_err().to_string();
    assert!(e.contains("hộp thư"), "{e}");
    // Bản chép cùng nội dung (cùng dung lượng, cùng thời lượng) cũng bị chặn.
    let copy = post(&conn, 2_000_000);
    assert!(tiktok::begin_send(&conn, &copy, NOW).is_err());

    let views = tiktok::latest_sends(&conn).unwrap();
    assert_eq!(views.len(), 1);
    assert_eq!(views[0].status, "sent");
    assert_eq!(tiktok::open_sends(&conn, NOW).unwrap().len(), 1);
    tiktok::mark_status(&conn, &views[0].id, true, None, NOW).unwrap();
    assert_eq!(tiktok::latest_sends(&conn).unwrap()[0].status, "posted");
}

#[test]
fn failed_send_can_be_retried_and_stale_upload_expires() {
    let conn = common::mem();
    tiktok::set_account(&conn, "open-1", "A", NOW).unwrap();
    let p = post(&conn, 3_000_000);
    let job = tiktok::begin_send(&conn, &p, NOW).unwrap();
    tiktok::finish_send(&conn, &job.send_id, Err("mạng"), NOW).unwrap();
    let again = tiktok::begin_send(&conn, &p, NOW).unwrap();
    // Kẹt "uploading" hơn 2 giờ (phần mềm tắt giữa chừng): lần sau gửi được.
    let later = NOW + Duration::hours(3);
    let third = tiktok::begin_send(&conn, &p, later).unwrap();
    assert_ne!(again.send_id, third.send_id);
    assert!(
        tiktok::finish_send(&conn, &again.send_id, Ok("x"), later).is_err(),
        "dòng cũ đã thành lỗi"
    );
}

#[test]
fn at_most_five_pending_per_day() {
    let conn = common::mem();
    tiktok::set_account(&conn, "open-1", "A", NOW).unwrap();
    for i in 0..5 {
        let p = post(&conn, 4_000_000 + i);
        let j = tiktok::begin_send(&conn, &p, NOW).unwrap();
        tiktok::finish_send(&conn, &j.send_id, Ok("id"), NOW).unwrap();
    }
    let sixth = post(&conn, 5_000_000);
    let e = tiktok::begin_send(&conn, &sixth, NOW)
        .unwrap_err()
        .to_string();
    assert!(e.contains("5 video"), "{e}");
    // Sau 24 giờ gửi tiếp được.
    assert!(tiktok::begin_send(&conn, &sixth, NOW + Duration::hours(25)).is_ok());
    assert!(tiktok::clear_account(&conn).unwrap().is_some());
    assert!(tiktok::account(&conn).unwrap().is_none());
}

#[test]
fn interrupted_upload_is_retryable_after_restart() {
    let conn = common::mem();
    tiktok::set_account(&conn, "open-1", "A", NOW).unwrap();
    let p = post(&conn, 6_000_000);
    let job = tiktok::begin_send(&conn, &p, NOW).unwrap();
    assert!(tiktok::begin_send(&conn, &p, NOW).is_err(), "đang gửi");
    assert_eq!(tiktok::fail_interrupted(&conn, NOW).unwrap(), 1);
    let again = tiktok::begin_send(&conn, &p, NOW).unwrap();
    assert_ne!(job.send_id, again.send_id);
    let v = tiktok::latest_sends(&conn).unwrap();
    assert_eq!(v[0].status, "uploading");
}

#[test]
fn progress_shows_while_uploading_and_is_cleared_when_done() {
    let conn = common::mem();
    tiktok::set_account(&conn, "open-1", "A", NOW).unwrap();
    let p = post(&conn, 6_000_000);
    let job = tiktok::begin_send(&conn, &p, NOW).unwrap();
    tiktok::set_progress(&conn, &job.send_id, "Đã tải 3/21 phần.").unwrap();
    let v = tiktok::latest_sends(&conn).unwrap();
    assert_eq!(v[0].error.as_deref(), Some("Đã tải 3/21 phần."));
    tiktok::finish_send(&conn, &job.send_id, Ok("pub-1"), NOW).unwrap();
    // Xong rồi thì tiến độ không ghi đè được nữa.
    tiktok::set_progress(&conn, &job.send_id, "Đã tải 4/21 phần.").unwrap();
    let v = tiktok::latest_sends(&conn).unwrap();
    assert_eq!(v[0].status, "sent");
    assert_eq!(v[0].error, None);
}

#[test]
fn direct_post_skips_inbox_limit_but_still_blocks_duplicates() {
    let conn = common::mem();
    tiktok::set_account(&conn, "open-1", "A", NOW).unwrap();
    for i in 0..5 {
        let p = post(&conn, 7_000_000 + i);
        let j = tiktok::begin_send(&conn, &p, NOW).unwrap();
        tiktok::finish_send(&conn, &j.send_id, Ok("id"), NOW).unwrap();
    }
    // Hộp thư đã đủ 5 video chờ, nhưng đăng thẳng không qua hộp thư nên vẫn được.
    let p = post(&conn, 8_000_000);
    let j = tiktok::begin_send_mode(&conn, &p, NOW, tiktok::Mode::Direct).unwrap();
    assert_eq!(j.caption, "Caption TikTok");
    tiktok::finish_send(&conn, &j.send_id, Ok("v_pub~1"), NOW).unwrap();
    let v = tiktok::latest_sends(&conn).unwrap();
    let mine = v.iter().find(|s| s.post_id == p).unwrap();
    assert_eq!(mine.mode, "direct");
    // Đã đăng thẳng thì không gửi lại, kể cả vào hộp thư.
    assert!(tiktok::begin_send(&conn, &p, NOW + Duration::days(2)).is_err());
    assert!(tiktok::begin_send_mode(&conn, &p, NOW, tiktok::Mode::Direct).is_err());
    // Dòng cũ (gửi hộp thư) mang mode inbox.
    assert!(v
        .iter()
        .filter(|s| s.post_id != p)
        .all(|s| s.mode == "inbox"));
}
