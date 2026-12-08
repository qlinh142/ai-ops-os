//! P-066: đồng bộ an toàn Excel/Sheet ↔ phần mềm (luật bất biến 3).
mod common;

use ai_ops_core::compat::Platform;
use ai_ops_core::compose::{self, DraftInput};
use ai_ops_core::excel::{self, Grid, GridCell, ImportReport};
use ai_ops_core::sync_base::{self, Field};
use rusqlite::Connection;
use time::{Duration, OffsetDateTime};

fn video(conn: &Connection, name: &str) -> String {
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
         VALUES (?1, ?2, ?3, ?4, 1000000 + (SELECT COUNT(*) FROM videos), 30000, 1080, 1920, ?5, ?5, ?5)",
        rusqlite::params![id, folder, format!("/v/{name}"), name, now],
    )
    .unwrap();
    id
}

/// Một trang tính: (tên video, caption, nền tảng, giờ đăng dạng "dd/mm/yyyy HH:MM").
fn sheet(rows: &[(&str, &str, &str, &str)]) -> Vec<Grid> {
    let t = |s: &str| GridCell::text(s, None);
    let mut out = vec![vec![
        t("Tên video"),
        t("Caption"),
        t("Nền tảng"),
        t("Giờ đăng"),
    ]];
    for (n, c, p, at) in rows {
        out.push(vec![t(n), t(c), t(p), t(at)]);
    }
    vec![Grid {
        name: "Sheet1".into(),
        rows: out,
    }]
}

fn sync(conn: &mut Connection, rows: &[(&str, &str, &str, &str)]) -> ImportReport {
    excel::import_grids(conn, "caption.xlsx", &sheet(rows)).unwrap()
}

fn only_draft(conn: &Connection) -> compose::Draft {
    let mut v = compose::list(conn).unwrap();
    assert_eq!(v.len(), 1);
    v.pop().unwrap()
}

fn edit_caption(conn: &Connection, d: &compose::Draft, caption: &str) {
    let input = DraftInput {
        video_id: d.video_id.clone(),
        caption: caption.into(),
        youtube_title: d.youtube_title.clone(),
        platforms: d.platforms.clone(),
        planned_at: d.planned_at.clone(),
    };
    compose::update(conn, &d.id, &input).unwrap();
}

/// "dd/mm/yyyy HH:MM" giờ Việt Nam, sau bây giờ `days` ngày.
fn vn_time(days: i64, hh: u8) -> String {
    let t = OffsetDateTime::now_utc().to_offset(time::UtcOffset::from_hms(7, 0, 0).unwrap())
        + Duration::days(days);
    format!(
        "{:02}/{:02}/{} {hh:02}:00",
        t.day(),
        u8::from(t.month()),
        t.year()
    )
}

#[test]
fn app_edit_survives_resync_when_file_unchanged() {
    let mut conn = common::mem();
    video(&conn, "a.mp4");
    let rows = [("a.mp4", "Caption từ file", "Threads", "")];
    sync(&mut conn, &rows);
    let d = only_draft(&conn);
    edit_caption(&conn, &d, "Caption sửa trong phần mềm");
    let r = sync(&mut conn, &rows);
    assert_eq!((r.updated, r.conflicts), (0, 0), "{r:?}");
    assert_eq!(only_draft(&conn).caption, "Caption sửa trong phần mềm");
}

#[test]
fn file_change_applies_when_app_untouched() {
    let mut conn = common::mem();
    video(&conn, "a.mp4");
    sync(&mut conn, &[("a.mp4", "Bản 1", "Threads", "")]);
    let r = sync(&mut conn, &[("a.mp4", "Bản 2", "Threads", "")]);
    assert_eq!((r.updated, r.conflicts), (1, 0), "{r:?}");
    assert_eq!(only_draft(&conn).caption, "Bản 2");
}

#[test]
fn both_sides_changed_waits_for_user_and_later_sync_does_not_overwrite() {
    let mut conn = common::mem();
    video(&conn, "a.mp4");
    sync(&mut conn, &[("a.mp4", "Bản 1", "Threads", "")]);
    let d = only_draft(&conn);
    edit_caption(&conn, &d, "Sửa trong app");
    let r = sync(&mut conn, &[("a.mp4", "Bản 2", "Threads", "")]);
    assert_eq!((r.updated, r.conflicts), (0, 1), "{r:?}");
    assert_eq!(only_draft(&conn).caption, "Sửa trong app");

    // File đổi tiếp: vẫn giữ bản phần mềm, bản file đang chờ là bản mới nhất.
    let r = sync(&mut conn, &[("a.mp4", "Bản 3", "Threads", "")]);
    assert_eq!((r.updated, r.conflicts), (0, 1), "{r:?}");
    let c = sync_base::list(&conn).unwrap();
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].field, Field::Caption);
    assert_eq!(c[0].app_value.as_deref(), Some("Sửa trong app"));
    assert_eq!(c[0].file_value.as_deref(), Some("Bản 3"));
    assert!(!c[0].scheduled);

    // Chọn bản file: áp dụng, hết xung đột, đồng bộ lại không đổi gì.
    sync_base::resolve(
        &mut conn,
        &d.id,
        Field::Caption,
        true,
        OffsetDateTime::now_utc(),
    )
    .unwrap();
    assert_eq!(only_draft(&conn).caption, "Bản 3");
    assert!(sync_base::list(&conn).unwrap().is_empty());
    let r = sync(&mut conn, &[("a.mp4", "Bản 3", "Threads", "")]);
    assert_eq!((r.updated, r.conflicts, r.unchanged), (0, 0, 1), "{r:?}");
}

#[test]
fn keep_app_version_is_not_asked_again() {
    let mut conn = common::mem();
    video(&conn, "a.mp4");
    sync(&mut conn, &[("a.mp4", "Bản 1", "Threads", "")]);
    let d = only_draft(&conn);
    edit_caption(&conn, &d, "Sửa trong app");
    sync(&mut conn, &[("a.mp4", "Bản 2", "Threads", "")]);
    sync_base::resolve(
        &mut conn,
        &d.id,
        Field::Caption,
        false,
        OffsetDateTime::now_utc(),
    )
    .unwrap();
    let r = sync(&mut conn, &[("a.mp4", "Bản 2", "Threads", "")]);
    assert_eq!((r.updated, r.conflicts), (0, 0), "{r:?}");
    assert_eq!(only_draft(&conn).caption, "Sửa trong app");
}

#[test]
fn file_fixed_to_match_app_closes_conflict() {
    let mut conn = common::mem();
    video(&conn, "a.mp4");
    sync(&mut conn, &[("a.mp4", "Bản 1", "Threads", "")]);
    let d = only_draft(&conn);
    edit_caption(&conn, &d, "Sửa trong app");
    sync(&mut conn, &[("a.mp4", "Bản 2", "Threads", "")]);
    let r = sync(&mut conn, &[("a.mp4", "Sửa trong app", "Threads", "")]);
    assert_eq!(r.conflicts, 0, "{r:?}");
    assert!(sync_base::list(&conn).unwrap().is_empty());
}

#[test]
fn different_fields_merge_without_conflict() {
    let mut conn = common::mem();
    video(&conn, "a.mp4");
    let t1 = vn_time(3, 9);
    sync(&mut conn, &[("a.mp4", "Bản 1", "Threads", &t1)]);
    let d = only_draft(&conn);
    // Phần mềm sửa caption, file sửa giờ: giữ cả hai.
    edit_caption(&conn, &d, "Sửa trong app");
    let t2 = vn_time(4, 19);
    let r = sync(&mut conn, &[("a.mp4", "Bản 1", "Threads", &t2)]);
    assert_eq!((r.updated, r.conflicts), (1, 0), "{r:?}");
    let after = only_draft(&conn);
    assert_eq!(after.caption, "Sửa trong app");
    assert_ne!(after.planned_at, d.planned_at);
}

#[test]
fn apply_to_all_only_touches_same_field() {
    let mut conn = common::mem();
    video(&conn, "a.mp4");
    video(&conn, "b.mp4");
    let t = vn_time(3, 9);
    sync(
        &mut conn,
        &[
            ("a.mp4", "A1", "Threads", ""),
            ("b.mp4", "B1", "Threads", &t),
        ],
    );
    let drafts = compose::list(&conn).unwrap();
    let a = drafts
        .iter()
        .find(|d| d.video_file_name == "a.mp4")
        .unwrap();
    let b = drafts
        .iter()
        .find(|d| d.video_file_name == "b.mp4")
        .unwrap();
    edit_caption(&conn, a, "A sửa");
    // b: phần mềm đổi giờ, file cũng đổi giờ (khác).
    let mut bi = DraftInput {
        video_id: b.video_id.clone(),
        caption: b.caption.clone(),
        youtube_title: b.youtube_title.clone(),
        platforms: b.platforms.clone(),
        planned_at: Some(ai_ops_core::clock::to_iso(
            OffsetDateTime::now_utc() + Duration::days(5),
        )),
    };
    compose::update(&conn, &b.id, &bi).unwrap();
    let t2 = vn_time(6, 9);
    let r = sync(
        &mut conn,
        &[
            ("a.mp4", "A2", "Threads", ""),
            ("b.mp4", "B1", "Threads", &t2),
        ],
    );
    assert_eq!(r.conflicts, 2, "{r:?}");
    let out =
        sync_base::resolve_all(&mut conn, Field::Caption, true, OffsetDateTime::now_utc()).unwrap();
    assert_eq!((out.done, out.failed.len()), (1, 0));
    let left = sync_base::list(&conn).unwrap();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].field, Field::PlannedAt);
    assert_eq!(
        compose::get(&conn, &b.id).unwrap().planned_at,
        bi.planned_at.take()
    );
}

#[test]
fn scheduled_post_moved_in_app_keeps_new_time_on_resync() {
    let mut conn = common::mem();
    video(&conn, "a.mp4");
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
    let rows = [("a.mp4", "Bản 1", "Threads", &*vn_time(3, 9))];
    sync(&mut conn, &rows);
    let d = only_draft(&conn);
    let now = OffsetDateTime::now_utc();
    ai_ops_core::queue::schedule(&mut conn, &d.id, d.planned_at.as_deref(), None, now).unwrap();
    // Kéo bài sang ngày khác trên lịch.
    let moved = ai_ops_core::clock::to_iso(now + Duration::days(5));
    ai_ops_core::calendar::move_post(&mut conn, &d.id, &moved, now).unwrap();
    let r = sync(&mut conn, &rows);
    assert_eq!((r.rescheduled, r.conflicts), (0, 0), "{r:?}");
    let at: String = conn
        .query_row(
            "SELECT scheduled_at FROM post_targets WHERE post_id = ?1",
            [&d.id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(at, moved, "giờ kéo trên lịch không bị file ghi đè");
}

#[test]
fn post_from_before_this_version_asks_once_when_different() {
    let mut conn = common::mem();
    video(&conn, "a.mp4");
    sync(&mut conn, &[("a.mp4", "Bản 1", "Threads", "")]);
    let d = only_draft(&conn);
    edit_caption(&conn, &d, "Sửa trong app");
    // Giả bài tạo trước 0.0.15: chưa có mốc.
    conn.execute("DELETE FROM sync_base", []).unwrap();
    let r = sync(&mut conn, &[("a.mp4", "Bản 2", "Threads", "")]);
    assert_eq!((r.updated, r.conflicts), (0, 1), "{r:?}");
    assert_eq!(only_draft(&conn).caption, "Sửa trong app");
}
