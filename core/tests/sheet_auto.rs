//! Chế độ tự động theo cột "Trạng thái" (0.0.38), với Google giả: không gọi mạng, không đăng thật.
mod common;

use std::cell::RefCell;
use std::path::Path;
use std::sync::Mutex;

use ai_ops_core::accounts;
use ai_ops_core::clock::parse_iso;
use ai_ops_core::compat::Platform;
use ai_ops_core::compose;
use ai_ops_core::drive_sync::{self, DriveApi};
use ai_ops_core::excel::{row_state, wants_tiktok, RowState};
use ai_ops_core::platforms::gdrive::{Cell, CellWrite, DriveFile, Tab};
use ai_ops_core::sheet_auto;
use ai_ops_core::tiktok;
use ai_ops_core::{CoreError, Result};

const MP4: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/doc-2s-540x960.mp4"
);
const SHEET: &str = "1SheetSheetSheetSheetSheet00";
const IDS: [&str; 5] = [
    "1AaaaAaaaAaaaAaaaAaaaAaaa00",
    "1BbbbBbbbBbbbBbbbBbbbBbbb00",
    "1CcccCcccCcccCcccCcccCccc00",
    "1DdddDdddDdddDdddDdddDddd00",
    "1EeeeEeeeEeeeEeeeEeeeEeee00",
];

fn c(text: &str) -> Cell {
    Cell {
        text: text.into(),
        link: None,
    }
}

#[derive(Default)]
struct Fake {
    /// Ô "Nền tảng" của mọi dòng; `None` = "Threads".
    platform_cell: Option<&'static str>,
    /// 0.0.56: có cột "Ghi chú" với chữ sẵn có của 5 dòng.
    notes: Option<[&'static str; 5]>,
    downloads: RefCell<Vec<String>>,
    writes: RefCell<Vec<(String, String, String)>>,
}

impl DriveApi for Fake {
    fn read_sheet(&self, id: &str) -> Result<Vec<Tab>> {
        assert_eq!(id, SHEET);
        let row = |cap: &str, i: usize, st: &str| {
            let mut r = vec![
                c(cap),
                c(&format!("https://drive.google.com/file/d/{}/view", IDS[i])),
                c(self.platform_cell.unwrap_or("Threads")),
                c(st),
            ];
            if let Some(n) = self.notes {
                r.push(c(n[i]));
            }
            r
        };
        let mut head = vec![
            c("Caption"),
            c("Link video"),
            c("Nền tảng"),
            c("Trạng thái"),
        ];
        if self.notes.is_some() {
            head.push(c("Ghi chú"));
        }
        Ok(vec![Tab {
            title: "Bài".into(),
            rows: vec![
                head,
                row("Bài brand vừa duyệt", 0, "Đăng ngay"),
                row("Bài cũ một", 1, "Lên lịch"),
                row("Bài cũ hai", 2, "lên lịch"),
                row("Bài đã lên rồi", 3, "Đã đăng"),
                row("Bài chưa quyết", 4, ""),
            ],
        }])
    }
    fn file_info(&self, id: &str) -> Result<DriveFile> {
        let (name, mime) = if id == SHEET {
            ("Lịch nội dung", "application/vnd.google-apps.spreadsheet")
        } else {
            ("clip.mp4", "video/mp4")
        };
        Ok(DriveFile {
            id: id.into(),
            name: name.into(),
            mime_type: mime.into(),
            size: Some(std::fs::metadata(MP4).unwrap().len().to_string()),
            modified_time: None,
        })
    }
    fn list_files(&self, _: &str) -> Result<Vec<(String, DriveFile)>> {
        Err(CoreError::Invalid("không có thư mục".into()))
    }
    fn download(&self, f: &DriveFile, dest: &Path, _: &mut dyn FnMut(u64, u64)) -> Result<()> {
        self.downloads.borrow_mut().push(f.id.clone());
        // Mỗi video một dung lượng khác nhau, để không bị coi là cùng nội dung.
        let mut bytes = std::fs::read(MP4)?;
        let pad = 8 + f.id.bytes().map(u32::from).sum::<u32>() % 997;
        bytes.extend_from_slice(&pad.to_be_bytes());
        bytes.extend_from_slice(b"free");
        bytes.extend(std::iter::repeat_n(0u8, pad as usize - 8));
        std::fs::write(dest, bytes)?;
        Ok(())
    }
    fn write_cells(&self, sheet_id: &str, cells: &[CellWrite]) -> Result<()> {
        for x in cells {
            self.writes.borrow_mut().push((
                sheet_id.to_string(),
                format!("{}!{}:{}", x.tab, x.row, x.col),
                x.value.clone(),
            ));
        }
        Ok(())
    }
}

fn setup() -> (Mutex<rusqlite::Connection>, tempfile::TempDir, Fake) {
    let conn = common::mem();
    drive_sync::set_source(
        &conn,
        &format!("https://docs.google.com/spreadsheets/d/{SHEET}/edit"),
        "",
    )
    .unwrap();
    accounts::upsert(
        &conn,
        Platform::Threads,
        "ext",
        "Kênh",
        "cp/threads",
        &[],
        None,
    )
    .unwrap();
    (
        Mutex::new(conn),
        tempfile::tempdir().unwrap(),
        Fake::default(),
    )
}

#[test]
fn status_words_are_read_loosely() {
    assert_eq!(row_state("Đăng ngay"), RowState::Now);
    assert_eq!(row_state("  đăng NGAY "), RowState::Now);
    assert_eq!(row_state("Đã đăng"), RowState::Done);
    assert_eq!(row_state("da dang"), RowState::Done);
    assert_eq!(row_state("Lên lịch"), RowState::Schedule);
    assert_eq!(row_state("len lich"), RowState::Schedule);
    assert_eq!(row_state(""), RowState::Plain);
    assert_eq!(row_state("chờ duyệt"), RowState::Plain);
}

#[test]
fn off_by_default_only_drafts_and_skips_posted_rows() {
    let (db, dir, api) = setup();
    let r = drive_sync::sync(&db, &api, dir.path(), &mut |_| {}).unwrap();
    assert!(r.auto.is_none(), "chưa bật thì không tự đăng: {r:?}");
    assert_eq!(r.import.created, 4, "{r:?}");
    assert_eq!(r.import.marked_done, 1);
    assert!(
        !api.downloads.borrow().contains(&IDS[3].to_string()),
        "dòng Đã đăng không tải video"
    );
    let n: i64 = db
        .lock()
        .unwrap()
        .query_row(
            "SELECT COUNT(*) FROM post_targets WHERE status <> 'draft'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(n, 0);
    assert!(api.writes.borrow().is_empty());
}

#[test]
fn post_now_first_then_plan_the_rest_then_write_back() {
    let (db, dir, api) = setup();
    sheet_auto::set_enabled(&db.lock().unwrap(), true).unwrap();
    let before = time::OffsetDateTime::now_utc();
    let r = drive_sync::sync(&db, &api, dir.path(), &mut |_| {}).unwrap();
    let auto = r.auto.clone().expect("đã bật");
    assert_eq!(auto.posted_now.len(), 1, "{auto:?}");
    assert_eq!(auto.planned.len(), 2, "{auto:?}");
    assert!(auto.errors.is_empty(), "{auto:?}");

    let conn = db.lock().unwrap();
    let drafts = compose::list(&conn).unwrap();
    assert_eq!(drafts.len(), 1, "dòng trống chỉ là bài nháp: {drafts:?}");
    assert_eq!(drafts[0].caption, "Bài chưa quyết");
    let at = |caption: &str| -> time::OffsetDateTime {
        let s: String = conn
            .query_row(
                "SELECT t.scheduled_at FROM post_targets t JOIN posts p ON p.id = t.post_id
                 WHERE p.base_caption = ?1 AND t.status = 'scheduled'",
                [caption],
                |r| r.get(0),
            )
            .unwrap();
        parse_iso(&s).unwrap()
    };
    let now_at = at("Bài brand vừa duyệt");
    assert!(now_at <= time::OffsetDateTime::now_utc(), "đăng ngay");
    let (a, b) = (at("Bài cũ một"), at("Bài cũ hai"));
    for t in [a, b] {
        assert!(
            t - before >= sheet_auto::GAP,
            "cách bài Đăng ngay ít nhất 3 tiếng"
        );
    }
    assert!((a - b).abs() >= sheet_auto::GAP);
    assert!(a < b, "giữ thứ tự dòng trong file");

    // Bài "Đăng ngay" đăng xong trên mọi nền tảng → lần quét sau ghi "Đã đăng" vào đúng ô.
    conn.execute(
        "UPDATE post_targets SET status = 'published', external_post_id = 'x', published_at = scheduled_at
         WHERE post_id = (SELECT id FROM posts WHERE base_caption = 'Bài brand vừa duyệt')",
        [],
    )
    .unwrap();
    drop(conn);
    let r2 = drive_sync::sync(&db, &api, dir.path(), &mut |_| {}).unwrap();
    let auto2 = r2.auto.unwrap();
    assert_eq!(auto2.written, 1, "{auto2:?}");
    assert!(
        auto2.posted_now.is_empty() && auto2.planned.is_empty(),
        "không đăng lại: {auto2:?}"
    );
    assert_eq!(
        *api.writes.borrow(),
        vec![(
            SHEET.to_string(),
            "Bài!2:3".to_string(),
            "Đã đăng".to_string()
        )]
    );
}

#[test]
fn mark_posted_only_writes_status_and_schedules_nothing() {
    let (db, dir, api) = setup();
    drive_sync::sync(&db, &api, dir.path(), &mut |_| {}).unwrap();
    // Đăng bài "Bài cũ một" như trước đây (ngoài chế độ tự động).
    {
        let mut conn = db.lock().unwrap();
        let id: String = conn
            .query_row(
                "SELECT id FROM posts WHERE base_caption = 'Bài cũ một'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        ai_ops_core::queue::schedule(&mut conn, &id, None, None, time::OffsetDateTime::now_utc())
            .unwrap();
        conn.execute(
            "UPDATE post_targets SET status = 'published', external_post_id = 'x' WHERE post_id = ?1",
            [&id],
        )
        .unwrap();
    }
    let n = drive_sync::mark_posted(&db, &api, dir.path()).unwrap();
    assert_eq!(n, 1);
    assert_eq!(
        *api.writes.borrow(),
        vec![(
            SHEET.to_string(),
            "Bài!3:3".to_string(),
            "Đã đăng".to_string()
        )]
    );
    let scheduled: i64 = db
        .lock()
        .unwrap()
        .query_row(
            "SELECT COUNT(*) FROM post_targets WHERE status IN ('scheduled', 'publishing')",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(scheduled, 0, "không đặt lịch hay đăng gì");
}

#[test]
fn empty_platform_cell_uses_the_status_defaults() {
    let (db, dir, _) = setup();
    let api = Fake {
        platform_cell: Some(""),
        ..Default::default()
    };
    {
        let conn = db.lock().unwrap();
        for p in [Platform::Facebook, Platform::Instagram, Platform::Youtube] {
            accounts::upsert(
                &conn,
                p,
                &format!("ext-{}", p.as_str()),
                "Kênh",
                &format!("cp/{}", p.as_str()),
                &[],
                None,
            )
            .unwrap();
        }
        sheet_auto::set_enabled(&conn, true).unwrap();
    }
    let r = drive_sync::sync(&db, &api, dir.path(), &mut |_| {}).unwrap();
    let auto = r.auto.unwrap();
    assert!(auto.errors.is_empty(), "{auto:?}");
    let conn = db.lock().unwrap();
    let platforms = |caption: &str| -> Vec<String> {
        let mut st = conn
            .prepare(
                "SELECT t.platform FROM post_targets t JOIN posts p ON p.id = t.post_id
                 WHERE p.base_caption = ?1 AND t.status <> 'draft' ORDER BY t.platform",
            )
            .unwrap();
        st.query_map([caption], |r| r.get(0))
            .unwrap()
            .map(|x| x.unwrap())
            .collect()
    };
    assert_eq!(
        platforms("Bài brand vừa duyệt"),
        vec!["facebook", "instagram", "youtube"]
    );
    assert_eq!(platforms("Bài cũ một"), vec!["instagram", "youtube"]);
    assert!(
        platforms("Bài chưa quyết").is_empty(),
        "dòng trống không đăng"
    );
}

/// 0.0.43: dòng "Đăng ngay" đã đăng trước đó, còn nền tảng lỗi: không đăng lại, báo rõ nền tảng nào lỗi.
#[test]
fn post_now_row_with_a_failed_platform_is_reported_not_reposted() {
    let (db, dir, _) = setup();
    let api = Fake {
        platform_cell: Some(""),
        ..Default::default()
    };
    {
        let conn = db.lock().unwrap();
        for p in [Platform::Facebook, Platform::Instagram, Platform::Youtube] {
            accounts::upsert(
                &conn,
                p,
                &format!("ext-{}", p.as_str()),
                "Kênh",
                &format!("cp/{}", p.as_str()),
                &[],
                None,
            )
            .unwrap();
        }
        sheet_auto::set_enabled(&conn, true).unwrap();
    }
    let first = drive_sync::sync(&db, &api, dir.path(), &mut |_| {}).unwrap();
    assert_eq!(first.auto.unwrap().posted_now.len(), 1);
    {
        // Giả lập kết quả đăng: Facebook lỗi (quyền hết hạn), hai nền tảng kia đã lên.
        let conn = db.lock().unwrap();
        conn.execute(
            "UPDATE post_targets SET status = CASE platform WHEN 'facebook' THEN 'failed' ELSE 'published' END,
               external_post_id = CASE platform WHEN 'facebook' THEN NULL ELSE 'ext-' || platform END
             WHERE status = 'scheduled' AND post_id IN (SELECT id FROM posts WHERE base_caption = 'Bài brand vừa duyệt')",
            [],
        )
        .unwrap();
    }
    let second = drive_sync::sync(&db, &api, dir.path(), &mut |_| {}).unwrap();
    let auto = second.auto.unwrap();
    assert!(auto.posted_now.is_empty(), "{auto:?}");
    assert_eq!(auto.stuck.len(), 1, "{auto:?}");
    assert!(auto.stuck[0].ends_with(": Facebook lỗi"), "{auto:?}");
    let conn = db.lock().unwrap();
    let open: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM post_targets t JOIN posts p ON p.id = t.post_id
             WHERE p.base_caption = 'Bài brand vừa duyệt' AND t.status IN ('scheduled', 'publishing')",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(open, 0, "không đăng lại bài đã đăng");
}

/// 0.0.53: chưa kết nối TikTok thì dòng "Đăng ngay" chỉ đăng các nền tảng khác; ô ghi TikTok không bị báo lỗi.
#[test]
fn post_now_row_skips_tiktok_when_not_connected() {
    let (db, dir, _) = setup();
    let api = Fake {
        platform_cell: Some("Threads, TikTok"),
        ..Default::default()
    };
    sheet_auto::set_enabled(&db.lock().unwrap(), true).unwrap();
    // Chưa kết nối TikTok: không đưa vào danh sách.
    let r = drive_sync::sync(&db, &api, dir.path(), &mut |_| {}).unwrap();
    let auto = r.auto.unwrap();
    assert_eq!(auto.posted_now.len(), 1, "{auto:?}");
    assert!(auto.tiktok_post_ids.is_empty(), "{auto:?}");
    assert!(
        !r.import.notes.iter().any(|n| n.message.contains("TikTok")),
        "TikTok không bị báo là nền tảng không rõ: {:?}",
        r.import.notes
    );
}

#[test]
fn post_now_row_goes_to_tiktok_when_connected() {
    let (db, dir, _) = setup();
    let api = Fake {
        platform_cell: Some("Threads + TikTok"),
        ..Default::default()
    };
    {
        let conn = db.lock().unwrap();
        sheet_auto::set_enabled(&conn, true).unwrap();
        tiktok::set_account(
            &conn,
            "open-1",
            "Kênh TikTok",
            time::OffsetDateTime::now_utc(),
        )
        .unwrap();
    }
    let r = drive_sync::sync(&db, &api, dir.path(), &mut |_| {}).unwrap();
    let auto = r.auto.unwrap();
    assert_eq!(auto.tiktok_post_ids.len(), 1, "{auto:?}");
    assert_eq!(auto.tiktok_queued, auto.posted_now, "{auto:?}");
    // Lớp ứng dụng gửi qua begin_send như nút bấm tay; lần quét sau không đưa lại (đã có lần gửi).
    {
        let conn = db.lock().unwrap();
        let job = tiktok::begin_send(
            &conn,
            &auto.tiktok_post_ids[0],
            time::OffsetDateTime::now_utc(),
        )
        .unwrap();
        tiktok::finish_send(
            &conn,
            &job.send_id,
            Err("mạng lỗi"),
            time::OffsetDateTime::now_utc(),
        )
        .unwrap();
    }
    let r2 = drive_sync::sync(&db, &api, dir.path(), &mut |_| {}).unwrap();
    let auto2 = r2.auto.unwrap();
    assert!(
        auto2.tiktok_post_ids.is_empty(),
        "lần gửi lỗi không tự gửi lại: {auto2:?}"
    );
}

#[test]
fn post_now_row_without_tiktok_in_platform_cell_is_not_sent() {
    let (db, dir, api) = setup(); // ô Nền tảng: "Threads"
    {
        let conn = db.lock().unwrap();
        sheet_auto::set_enabled(&conn, true).unwrap();
        tiktok::set_account(
            &conn,
            "open-1",
            "Kênh TikTok",
            time::OffsetDateTime::now_utc(),
        )
        .unwrap();
    }
    let r = drive_sync::sync(&db, &api, dir.path(), &mut |_| {}).unwrap();
    let auto = r.auto.unwrap();
    assert_eq!(auto.posted_now.len(), 1, "{auto:?}");
    assert!(auto.tiktok_post_ids.is_empty(), "{auto:?}");
}

#[test]
fn platform_cell_decides_tiktok() {
    assert!(wants_tiktok(""));
    assert!(wants_tiktok("TikTok"));
    assert!(wants_tiktok("Facebook, tik tok"));
    assert!(wants_tiktok("YouTube + TT"));
    assert!(!wants_tiktok("Facebook, Instagram"));
}

#[test]
fn tiktok_result_goes_to_note_column_without_touching_user_notes() {
    let (db, dir, _) = setup();
    let api = Fake {
        platform_cell: Some("Threads + TikTok"),
        notes: Some(["", "nhớ tag brand", "", "", ""]),
        ..Default::default()
    };
    {
        let conn = db.lock().unwrap();
        sheet_auto::set_enabled(&conn, true).unwrap();
        tiktok::set_account(&conn, "open-1", "Kênh", time::OffsetDateTime::now_utc()).unwrap();
    }
    let r = drive_sync::sync(&db, &api, dir.path(), &mut |_| {}).unwrap();
    let auto = r.auto.unwrap();
    assert_eq!(auto.tiktok_post_ids.len(), 1, "{auto:?}");
    // Chưa gửi, video H.264: chưa có gì để ghi ở cột Ghi chú.
    assert!(
        !api.writes.borrow().iter().any(|w| w.1.ends_with(":4")),
        "{:?}",
        api.writes.borrow()
    );
    {
        let conn = db.lock().unwrap();
        let now = time::OffsetDateTime::now_utc();
        let job = tiktok::begin_send(&conn, &auto.tiktok_post_ids[0], now).unwrap();
        tiktok::finish_send(&conn, &job.send_id, Err("mạng lỗi"), now).unwrap();
    }
    api.writes.borrow_mut().clear();
    drive_sync::sync(&db, &api, dir.path(), &mut |_| {}).unwrap();
    let writes = api.writes.borrow();
    let notes: Vec<_> = writes.iter().filter(|w| w.1.ends_with(":4")).collect();
    assert_eq!(notes.len(), 1, "{writes:?}");
    assert_eq!(notes[0].1, "Bài!2:4", "dòng Đăng ngay, cột Ghi chú");
    assert!(
        notes[0].2.starts_with("TikTok lỗi: mạng lỗi"),
        "{:?}",
        notes[0]
    );
}

#[test]
fn fetch_video_by_link_downloads_once_and_adds_to_library() {
    let (db, dir, api) = setup();
    let link = format!("https://drive.google.com/file/d/{}/view", IDS[2]);
    let id = drive_sync::fetch_video(&db, &api, dir.path(), &link, &mut |_, _| {}).unwrap();
    assert_eq!(api.downloads.borrow().len(), 1);
    let again = drive_sync::fetch_video(&db, &api, dir.path(), &link, &mut |_, _| {}).unwrap();
    assert_eq!(id, again, "đã có trong kho thì không tải lại");
    assert_eq!(api.downloads.borrow().len(), 1);
    let bad = drive_sync::fetch_video(
        &db,
        &api,
        dir.path(),
        "https://example.com/x",
        &mut |_, _| {},
    );
    assert!(bad
        .unwrap_err()
        .to_string()
        .contains("link video không hợp lệ"));
    // Không tạo bài nào.
    let posts: i64 = db
        .lock()
        .unwrap()
        .query_row("SELECT COUNT(*) FROM posts", [], |r| r.get(0))
        .unwrap();
    assert_eq!(posts, 0);
}
