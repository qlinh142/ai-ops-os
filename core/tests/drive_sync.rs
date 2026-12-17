//! Đồng bộ từ Google Drive công khai với Google giả: không gọi mạng, không đụng tài khoản thật.
mod common;

use std::cell::RefCell;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::Mutex;

use ai_ops_core::compose;
use ai_ops_core::drive_sync::{self, DriveApi};
use ai_ops_core::library;
use ai_ops_core::platforms::gdrive::{Cell, DriveFile, Tab, RATE_LIMITED};
use ai_ops_core::{CoreError, Result};

const MP4: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/doc-2s-540x960.mp4"
);
const XLSX: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/excel/thu-muc-drive.xlsx"
);
const ID_RUZA: &str = "1ZV2xJglPrnKYxWsUzyKxDsyiPkx86qX7";
const ID_EDIT: &str = "1EditEditEditEditEditEdit00";
const ID_SOURCE: &str = "1SourceSourceSourceSource00";
const ID_GONE: &str = "1GoneGoneGoneGoneGoneGone00";
const ID_PDF: &str = "1PdfPdfPdfPdfPdfPdfPdfPdf00";

fn c(text: &str) -> Cell {
    Cell {
        text: text.into(),
        link: text.starts_with("http").then(|| text.to_string()),
    }
}

fn file(id: &str, name: &str, mime: &str) -> DriveFile {
    DriveFile {
        id: id.into(),
        name: name.into(),
        mime_type: mime.into(),
        size: Some(std::fs::metadata(MP4).unwrap().len().to_string()),
        modified_time: None,
    }
}

#[derive(Default)]
struct FakeGoogle {
    downloads: RefCell<Vec<String>>,
    listed: RefCell<usize>,
    /// Số lần tải tiếp theo bị Google giới hạn (403).
    limited: RefCell<usize>,
    pauses: RefCell<Vec<u64>>,
}

impl DriveApi for FakeGoogle {
    fn read_sheet(&self, sheet_id: &str) -> Result<Vec<Tab>> {
        assert_eq!(sheet_id, "1SheetSheetSheetSheetSheet00");
        Ok(vec![
            Tab {
                title: "Check in RUZA".into(),
                rows: vec![vec![c("Kịch bản: cảnh 1 ...")], vec![c("Caption nháp")]],
            },
            Tab {
                title: "Đã đăng TikTok".into(),
                rows: vec![
                    vec![
                        c("Caption"),
                        c("Link Drive video"),
                        c("Tên tab (kịch bản)"),
                        c("Tên file video"),
                    ],
                    vec![
                        c("Shopping cùng RUZA #a"),
                        c(&format!("https://drive.google.com/file/d/{ID_RUZA}/view")),
                        c("Check in RUZA"),
                        c("Ruza.mp4"),
                    ],
                    vec![c("Matrix event"), c(""), c("Matrix"), c("Matrix Event")],
                    vec![c("Chỉ có bản thô"), c(""), c("Raw"), c("Raw only.mp4")],
                    vec![
                        c("Video đã xóa"),
                        c(&format!("https://drive.google.com/file/d/{ID_GONE}/view")),
                        c(""),
                        c(""),
                    ],
                    vec![
                        c("Nhầm file pdf"),
                        c(&format!("https://drive.google.com/file/d/{ID_PDF}/view")),
                        c(""),
                        c("brief.pdf"),
                    ],
                ],
            },
        ])
    }
    fn file_info(&self, id: &str) -> Result<DriveFile> {
        match id {
            "1SheetSheetSheetSheetSheet00" => Ok(file(
                id,
                "Kịch bản chung",
                "application/vnd.google-apps.spreadsheet",
            )),
            ID_RUZA => Ok(file(id, "Ruza.mp4", "video/mp4")),
            ID_PDF => Ok(file(id, "brief.pdf", "application/pdf")),
            _ => Err(CoreError::Invalid("Không mở được link (mã 404)".into())),
        }
    }
    fn list_files(&self, folder_id: &str) -> Result<Vec<(String, DriveFile)>> {
        assert_eq!(folder_id, "1FolderFolderFolderFolder00");
        *self.listed.borrow_mut() += 1;
        Ok(vec![
            (
                "Matrix/Source".into(),
                file(ID_SOURCE, "Matrix Event.mp4", "video/mp4"),
            ),
            (
                "Matrix/Edit".into(),
                file(ID_EDIT, "matrix event.MP4", "video/mp4"),
            ),
        ])
    }
    fn download(
        &self,
        f: &DriveFile,
        dest: &Path,
        on_progress: &mut dyn FnMut(u64, u64),
    ) -> Result<()> {
        if *self.limited.borrow() > 0 {
            *self.limited.borrow_mut() -= 1;
            return Err(CoreError::Invalid(format!("{RATE_LIMITED} (mã 403)")));
        }
        self.downloads.borrow_mut().push(f.id.clone());
        copy_fixture(f, dest)?;
        let n = f.size_bytes().unwrap();
        on_progress(n, n);
        Ok(())
    }
    fn pause(&self, secs: u64, _: &drive_sync::Stop) {
        self.pauses.borrow_mut().push(secs);
    }
}

/// Chép file mẫu; video thêm một hộp `free` dài theo mã Drive để mỗi video có dung lượng riêng
/// (0.0.33: nhập file coi hai video cùng dung lượng là một video).
fn copy_fixture(f: &DriveFile, dest: &Path) -> std::io::Result<()> {
    if f.name.ends_with(".xlsx") {
        std::fs::copy(XLSX, dest)?;
        return Ok(());
    }
    let mut bytes = std::fs::read(MP4)?;
    let pad = 8 + f.id.bytes().map(u32::from).sum::<u32>() % 997;
    bytes.extend_from_slice(&pad.to_be_bytes());
    bytes.extend_from_slice(b"free");
    bytes.extend(std::iter::repeat_n(0u8, pad as usize - 8));
    std::fs::write(dest, bytes)
}

#[test]
fn sync_downloads_by_link_and_by_name_then_imports() {
    let conn = common::mem();
    let src = drive_sync::set_source(
        &conn,
        "https://docs.google.com/spreadsheets/d/1SheetSheetSheetSheetSheet00/edit?usp=drivesdk",
        "https://drive.google.com/drive/folders/1FolderFolderFolderFolder00?usp=sharing",
    )
    .unwrap();
    assert!(src.sheet_id.is_some() && src.folder_id.is_some());
    let db = Mutex::new(conn);
    let dir = tempfile::tempdir().unwrap();
    let api = FakeGoogle::default();
    let mut steps = Vec::new();

    let r = drive_sync::sync(&db, &api, dir.path(), &mut |p| steps.push(p.stage)).unwrap();
    assert_eq!(
        *api.downloads.borrow(),
        vec![ID_RUZA.to_string(), ID_EDIT.to_string()]
    );
    assert_eq!(r.downloaded.len(), 2, "{r:?}");
    assert_eq!(r.download_errors.len(), 2, "{r:?}");
    assert!(r.download_errors.iter().any(|e| e.contains("404")));
    assert!(r
        .download_errors
        .iter()
        .any(|e| e.contains("không phải video")));
    assert_eq!(r.import.created, 2, "{r:?}");
    assert!(
        r.import
            .missing_videos
            .contains(&"Raw only.mp4".to_string()),
        "video chỉ có ở Source không bị tải: {r:?}"
    );
    assert!(steps.contains(&"tai_video"));
    assert!(dir.path().join(format!("Ruza [{ID_RUZA}].mp4")).exists());
    assert!(
        dir.path()
            .join(format!("matrix event [{ID_EDIT}].mp4"))
            .exists(),
        "chọn bản trong thư mục Edit, không lấy Source"
    );

    let drafts = compose::list(&db.lock().unwrap()).unwrap();
    let ruza = drafts
        .iter()
        .find(|d| d.caption.starts_with("Shopping"))
        .unwrap();
    assert!(ruza.video_file_name.contains(ID_RUZA));
    assert!(drafts.iter().any(|d| d.caption == "Matrix event"));

    // Lần sau: video đã có trong kho thì không tải lại, nhập lại không đổi gì.
    let r2 = drive_sync::sync(&db, &api, dir.path(), &mut |_| {}).unwrap();
    assert_eq!(api.downloads.borrow().len(), 2);
    assert!(r2.downloaded.is_empty());
    assert_eq!(
        (r2.import.created, r2.import.updated, r2.import.unchanged),
        (0, 0, 2)
    );
    assert!(drive_sync::source(&db.lock().unwrap())
        .unwrap()
        .last_report
        .is_some());
}

#[test]
fn source_links_are_checked() {
    let conn = common::mem();
    assert!(drive_sync::set_source(
        &conn,
        "https://evil.example/spreadsheets/d/1SheetSheetSheetSheetSheet00",
        ""
    )
    .is_err());
    assert!(
        drive_sync::set_source(
            &conn,
            "https://drive.google.com/drive/folders/1FolderFolderFolderFolder00",
            ""
        )
        .is_err(),
        "link thư mục không được dùng làm file kịch bản"
    );
    let s = drive_sync::set_source(&conn, "", "").unwrap();
    assert!(s.sheet_id.is_none() && s.folder_id.is_none());
    let db = Mutex::new(conn);
    let dir = tempfile::tempdir().unwrap();
    assert!(drive_sync::sync(&db, &FakeGoogle::default(), dir.path(), &mut |_| {}).is_err());
}

/// Cách đơn giản (07/12): một thư mục chứa video hoàn chỉnh và file Excel caption (Tên video, Caption,
/// Hashtag, Title). Chỉ dán link thư mục; phần mềm tự tìm file caption mới nhất.
struct FolderOnly {
    downloads: RefCell<Vec<String>>,
}

impl DriveApi for FolderOnly {
    fn read_sheet(&self, _: &str) -> Result<Vec<Tab>> {
        panic!("không có Google Sheet trong thư mục này")
    }
    fn file_info(&self, _: &str) -> Result<DriveFile> {
        panic!("không có link video")
    }
    fn list_files(&self, _: &str) -> Result<Vec<(String, DriveFile)>> {
        let mut old = file(
            "1OldCaptionOldCaption00",
            "caption cu.xlsx",
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        );
        old.modified_time = Some("2026-12-01T00:00:00Z".into());
        let mut new = file(
            "1NewCaptionNewCaption00",
            "caption.xlsx",
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        );
        new.modified_time = Some("2026-12-07T00:00:00Z".into());
        Ok(vec![
            (String::new(), old),
            (String::new(), new),
            (String::new(), file(ID_RUZA, "Ruza.mp4", "video/mp4")),
            (
                "Tháng 12".into(),
                file(ID_EDIT, "Matrix Event.mp4", "video/mp4"),
            ),
        ])
    }
    fn download(&self, f: &DriveFile, dest: &Path, _: &mut dyn FnMut(u64, u64)) -> Result<()> {
        self.downloads.borrow_mut().push(f.id.clone());
        copy_fixture(f, dest)?;
        Ok(())
    }
}

#[test]
fn one_folder_with_videos_and_excel() {
    let conn = common::mem();
    drive_sync::set_source(
        &conn,
        "",
        "https://drive.google.com/drive/folders/1FolderFolderFolderFolder00",
    )
    .unwrap();
    let db = Mutex::new(conn);
    let dir = tempfile::tempdir().unwrap();
    let api = FolderOnly {
        downloads: RefCell::new(Vec::new()),
    };
    let r = drive_sync::sync(&db, &api, dir.path(), &mut |_| {}).unwrap();
    assert_eq!(
        *api.downloads.borrow(),
        vec![
            "1NewCaptionNewCaption00".to_string(),
            ID_RUZA.to_string(),
            ID_EDIT.to_string()
        ],
        "đọc file caption mới nhất, tải 2 video có trong file"
    );
    assert_eq!(r.import.file_name, "caption.xlsx");
    assert_eq!(r.import.created, 2, "{r:?}");
    assert_eq!(r.import.missing_videos, vec!["Chua up.mp4".to_string()]);
    assert!(
        !dir.path()
            .join(".caption-1NewCaptionNewCaption00.xlsx")
            .exists(),
        "file caption tạm đã xóa"
    );

    let drafts = compose::list(&db.lock().unwrap()).unwrap();
    let ruza = drafts
        .iter()
        .find(|d| d.caption.starts_with("Shopping"))
        .unwrap();
    assert_eq!(ruza.caption, "Shopping cùng RUZA\n\n#NangThuVaThich #RUZA");
    assert_eq!(ruza.youtube_title.as_deref(), Some("Check in RUZA"));
    let matrix = drafts
        .iter()
        .find(|d| d.caption.starts_with("Matrix"))
        .unwrap();
    assert_eq!(matrix.caption, "Matrix event\n\n#matrix");
}

/// Dán link file caption .xlsx riêng (đổi được) cùng link thư mục video cố định.
#[test]
fn caption_link_to_xlsx_on_drive() {
    struct XlsxLink;
    impl DriveApi for XlsxLink {
        fn read_sheet(&self, _: &str) -> Result<Vec<Tab>> {
            panic!("file .xlsx không đọc qua Sheets API")
        }
        fn file_info(&self, id: &str) -> Result<DriveFile> {
            assert_eq!(id, "1XlsxXlsxXlsxXlsxXlsx000");
            Ok(file(
                id,
                "caption thang 12.xlsx",
                "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            ))
        }
        fn list_files(&self, _: &str) -> Result<Vec<(String, DriveFile)>> {
            Ok(vec![(
                String::new(),
                file(ID_RUZA, "Ruza.mp4", "video/mp4"),
            )])
        }
        fn download(&self, f: &DriveFile, dest: &Path, _: &mut dyn FnMut(u64, u64)) -> Result<()> {
            copy_fixture(f, dest)?;
            Ok(())
        }
    }
    let conn = common::mem();
    // Mở .xlsx trên Drive bằng trình duyệt cho ra link docs.google.com/spreadsheets/d/<mã>/edit?rtpof=true
    drive_sync::set_source(
        &conn,
        "https://docs.google.com/spreadsheets/d/1XlsxXlsxXlsxXlsxXlsx000/edit?usp=sharing&ouid=1&rtpof=true&sd=true",
        "https://drive.google.com/drive/folders/1FolderFolderFolderFolder00",
    )
    .unwrap();
    assert!(drive_sync::set_source(
        &conn,
        "https://drive.google.com/file/d/1XlsxXlsxXlsxXlsxXlsx000/view",
        ""
    )
    .is_ok());
    drive_sync::set_source(
        &conn,
        "https://drive.google.com/file/d/1XlsxXlsxXlsxXlsxXlsx000/view?usp=sharing",
        "https://drive.google.com/drive/folders/1FolderFolderFolderFolder00",
    )
    .unwrap();
    let db = Mutex::new(conn);
    let dir = tempfile::tempdir().unwrap();
    let r = drive_sync::sync(&db, &XlsxLink, dir.path(), &mut |_| {}).unwrap();
    assert_eq!(r.import.file_name, "caption thang 12.xlsx");
    assert_eq!(r.downloaded, vec!["Ruza.mp4".to_string()]);
    assert_eq!(r.import.created, 1);
}

/// Chỉ dán link file caption (mọi dòng có link video), không có link thư mục.
#[test]
fn caption_link_only() {
    let conn = common::mem();
    drive_sync::set_source(
        &conn,
        "https://docs.google.com/spreadsheets/d/1SheetSheetSheetSheetSheet00/edit",
        "",
    )
    .unwrap();
    let db = Mutex::new(conn);
    let dir = tempfile::tempdir().unwrap();
    let api = FakeGoogle::default();
    let r = drive_sync::sync(&db, &api, dir.path(), &mut |_| {}).unwrap();
    assert_eq!(
        *api.listed.borrow(),
        0,
        "không có thư mục thì không liệt kê"
    );
    assert_eq!(r.downloaded, vec!["Ruza.mp4".to_string()], "tải theo link");
    assert_eq!(r.import.created, 1, "{r:?}");
}

#[test]
fn local_excel_with_drive_links() {
    let conn = common::mem();
    let xlsx = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/excel/tren-may-link-drive.xlsx"
    );
    conn.execute(
        "UPDATE settings SET caption_excel_path = ?1 WHERE id = 1",
        [xlsx],
    )
    .unwrap();
    let db = Mutex::new(conn);
    let dir = tempfile::tempdir().unwrap();
    let api = FakeGoogle::default();
    let r = drive_sync::sync(&db, &api, dir.path(), &mut |_| {}).unwrap();
    assert_eq!(*api.listed.borrow(), 0);
    assert_eq!(*api.downloads.borrow(), vec![ID_RUZA.to_string()]);
    assert_eq!(r.import.created, 1, "{r:?}");
    let drafts = compose::list(&db.lock().unwrap()).unwrap();
    assert!(
        drafts[0].caption.contains("#ruza"),
        "{:?}",
        drafts[0].caption
    );

    // Lần hai: video đã có, không tải lại.
    let r = drive_sync::sync(&db, &api, dir.path(), &mut |_| {}).unwrap();
    assert!(r.downloaded.is_empty());
    assert_eq!(api.downloads.borrow().len(), 1);
}

#[test]
fn nothing_to_sync_says_what_to_do() {
    let db = Mutex::new(common::mem());
    let dir = tempfile::tempdir().unwrap();
    let e = drive_sync::sync(&db, &FakeGoogle::default(), dir.path(), &mut |_| {}).unwrap_err();
    assert!(drive_sync::plain(&e).contains("chọn file Excel trên máy"));
}

#[test]
fn download_dir_is_checked_and_resettable() {
    let conn = common::mem();
    assert_eq!(
        drive_sync::download_dir(&conn).unwrap(),
        None,
        "mặc định chưa chọn"
    );
    assert!(
        drive_sync::set_download_dir(&conn, "tuong-doi").is_err(),
        "phải là đường dẫn đầy đủ"
    );
    let tmp = std::env::temp_dir().join(format!("cp-drive-dir-{}", std::process::id()));
    assert!(
        drive_sync::set_download_dir(&conn, &tmp.to_string_lossy()).is_err(),
        "thư mục chưa có"
    );
    std::fs::create_dir_all(&tmp).unwrap();
    let saved = drive_sync::set_download_dir(&conn, &tmp.to_string_lossy()).unwrap();
    assert_eq!(
        saved,
        Some(tmp.canonicalize().unwrap().to_string_lossy().into_owned())
    );
    assert_eq!(drive_sync::download_dir(&conn).unwrap(), saved);
    assert_eq!(drive_sync::set_download_dir(&conn, "  ").unwrap(), None);
    assert_eq!(
        drive_sync::download_dir(&conn).unwrap(),
        None,
        "chuỗi rỗng về mặc định"
    );
    std::fs::remove_dir_all(&tmp).unwrap();
}

#[test]
fn files_moved_into_new_folder_are_not_downloaded_again() {
    let conn = common::mem();
    drive_sync::set_source(
        &conn,
        "https://docs.google.com/spreadsheets/d/1SheetSheetSheetSheetSheet00/edit",
        "https://drive.google.com/drive/folders/1FolderFolderFolderFolder00",
    )
    .unwrap();
    let db = Mutex::new(conn);
    // Người dùng tự chuyển video đã tải (tên giữ mã Drive) sang thư mục mới trước khi đồng bộ.
    let dir = tempfile::tempdir().unwrap();
    std::fs::copy(MP4, dir.path().join(format!("Ruza [{ID_RUZA}].mp4"))).unwrap();
    let api = FakeGoogle::default();
    let r = drive_sync::sync(&db, &api, dir.path(), &mut |_| {}).unwrap();
    assert_eq!(*api.downloads.borrow(), vec![ID_EDIT.to_string()], "{r:?}");
    let drafts = compose::list(&db.lock().unwrap()).unwrap();
    assert!(drafts.iter().any(|d| d.video_file_name.contains(ID_RUZA)));
}

fn synced_source() -> Mutex<rusqlite::Connection> {
    let conn = common::mem();
    drive_sync::set_source(
        &conn,
        "https://docs.google.com/spreadsheets/d/1SheetSheetSheetSheetSheet00/edit",
        "https://drive.google.com/drive/folders/1FolderFolderFolderFolder00",
    )
    .unwrap();
    Mutex::new(conn)
}

#[test]
fn rate_limit_waits_then_retries_same_video() {
    let db = synced_source();
    let dir = tempfile::tempdir().unwrap();
    let api = FakeGoogle::default();
    *api.limited.borrow_mut() = 2;
    let mut waited = Vec::new();
    let r = drive_sync::sync(&db, &api, dir.path(), &mut |p| {
        if p.stage == "cho_google" {
            waited.push(p.bytes)
        }
    })
    .unwrap();
    assert_eq!(*api.pauses.borrow(), vec![20, 60]);
    assert_eq!(waited, vec![20, 60], "giao diện được báo đang chờ");
    assert_eq!(r.downloaded.len(), 2, "{r:?}");
    assert_eq!(r.paused, None);
}

#[test]
fn rate_limit_that_persists_stops_and_reports_remaining() {
    let db = synced_source();
    let dir = tempfile::tempdir().unwrap();
    let api = FakeGoogle::default();
    *api.limited.borrow_mut() = 100;
    let r = drive_sync::sync(&db, &api, dir.path(), &mut |_| {}).unwrap();
    assert_eq!(
        *api.pauses.borrow(),
        vec![20, 60, 120],
        "chờ 3 lần rồi thôi"
    );
    assert!(api.downloads.borrow().is_empty());
    assert_eq!(
        r.paused,
        Some(2),
        "còn 2 video, dừng ngay không gọi tiếp: {r:?}"
    );
    assert!(
        !r.download_errors.iter().any(|e| e.contains("giới hạn")),
        "không liệt kê từng video bị giới hạn: {r:?}"
    );
    // Lần sau Google hết giới hạn: tải tiếp phần còn thiếu.
    *api.limited.borrow_mut() = 0;
    let r2 = drive_sync::sync(&db, &api, dir.path(), &mut |_| {}).unwrap();
    assert_eq!(r2.downloaded.len(), 2);
    assert_eq!(r2.paused, None);
}

#[test]
fn own_copy_with_same_name_and_size_is_not_downloaded() {
    let db = synced_source();
    // Người dùng tự tải "Ruza.mp4" (tên không có mã Drive) vào thư mục kho riêng.
    let own = tempfile::tempdir().unwrap();
    std::fs::copy(MP4, own.path().join("Ruza.mp4")).unwrap();
    {
        let mut conn = db.lock().unwrap();
        let f = library::add_folder(&conn, &own.path().to_string_lossy()).unwrap();
        library::scan(&mut conn, &f.id).unwrap();
    }
    let dir = tempfile::tempdir().unwrap();
    let api = FakeGoogle::default();
    let r = drive_sync::sync(&db, &api, dir.path(), &mut |_| {}).unwrap();
    assert!(
        !api.downloads.borrow().contains(&ID_RUZA.to_string()),
        "{r:?}"
    );
    assert_eq!(r.reused, vec!["Ruza.mp4".to_string()]);
    let v = library::find_by_drive_id(&db.lock().unwrap(), ID_RUZA)
        .unwrap()
        .expect("đã ghép mã Drive vào video có sẵn");
    // Windows chuẩn hóa đường dẫn khi thêm thư mục (\\?\, tên ngắn), nên so tên file chứ không so cả đường dẫn.
    assert_eq!(
        v.file_name, "Ruza.mp4",
        "đúng file người dùng tự tải, không phải bản tải mới"
    );
    // Lần sau tìm thẳng theo mã, không cần so tên nữa.
    let r2 = drive_sync::sync(&db, &api, dir.path(), &mut |_| {}).unwrap();
    assert!(r2.reused.is_empty() && r2.downloaded.is_empty(), "{r2:?}");
}

#[test]
fn same_name_but_different_size_is_still_downloaded() {
    let db = synced_source();
    let own = tempfile::tempdir().unwrap();
    std::fs::write(own.path().join("Ruza.mp4"), b"ban sua khac").unwrap();
    {
        let mut conn = db.lock().unwrap();
        let f = library::add_folder(&conn, &own.path().to_string_lossy()).unwrap();
        library::scan(&mut conn, &f.id).unwrap();
    }
    let dir = tempfile::tempdir().unwrap();
    let api = FakeGoogle::default();
    let r = drive_sync::sync(&db, &api, dir.path(), &mut |_| {}).unwrap();
    assert!(r.reused.is_empty());
    assert!(api.downloads.borrow().contains(&ID_RUZA.to_string()));
}

#[test]
fn pause_stops_before_next_video_and_resumes_later() {
    let db = synced_source();
    let dir = tempfile::tempdir().unwrap();
    let api = FakeGoogle::default();
    let stop = drive_sync::Stop::default();
    stop.pause.store(true, Ordering::SeqCst);
    let r = drive_sync::sync_with_stop(&db, &api, dir.path(), &stop, &mut |_| {}).unwrap();
    assert!(api.downloads.borrow().is_empty());
    assert_eq!(r.stopped, Some(2));
    assert!(!r.cancelled);
    assert_eq!(r.import.file_name, "Kịch bản chung", "vẫn nhập caption");
    let r2 = drive_sync::sync(&db, &api, dir.path(), &mut |_| {}).unwrap();
    assert_eq!(r2.downloaded.len(), 2);
    assert_eq!(r2.stopped, None);
}

#[test]
fn blocked_videos_are_retried_later_with_growing_delay() {
    let db = synced_source();
    let dir = tempfile::tempdir().unwrap();
    let api = FakeGoogle::default();
    *api.limited.borrow_mut() = 1000;
    let before = time::OffsetDateTime::now_utc();
    let r = drive_sync::sync(&db, &api, dir.path(), &mut |_| {}).unwrap();
    assert_eq!(r.retry_later, 2, "{r:?}");
    let src = drive_sync::source(&db.lock().unwrap()).unwrap();
    assert_eq!(src.retry_round, 1);
    let at = ai_ops_core::clock::parse_iso(src.retry_at.as_deref().unwrap()).unwrap();
    assert!(
        at >= before + time::Duration::minutes(14) && at <= before + time::Duration::minutes(16)
    );
    {
        let conn = db.lock().unwrap();
        assert!(!drive_sync::retry_due(&conn, before).unwrap());
        assert!(drive_sync::retry_due(&conn, before + time::Duration::minutes(16)).unwrap());
        // Người dùng tắt tự tải tiếp: không chạy dù tới giờ.
        drive_sync::set_auto_retry(&conn, false).unwrap();
        assert!(!drive_sync::retry_due(&conn, before + time::Duration::minutes(16)).unwrap());
        drive_sync::set_auto_retry(&conn, true).unwrap();
    }
    // Vẫn không tải thêm được gì: lần sau chờ lâu hơn (1 giờ).
    drive_sync::sync(&db, &api, dir.path(), &mut |_| {}).unwrap();
    let src = drive_sync::source(&db.lock().unwrap()).unwrap();
    assert_eq!(src.retry_round, 2);
    let at = ai_ops_core::clock::parse_iso(src.retry_at.as_deref().unwrap()).unwrap();
    assert!(at >= before + time::Duration::minutes(59));
    // Lần 3, 4 vẫn bị chặn; lần 5 thì thôi không hẹn nữa.
    for _ in 0..3 {
        drive_sync::sync(&db, &api, dir.path(), &mut |_| {}).unwrap();
    }
    let src = drive_sync::source(&db.lock().unwrap()).unwrap();
    assert_eq!(src.retry_at, None, "hết 4 lượt thì dừng tự thử");
    assert_eq!(src.retry_round, 5);
    // Google hết chặn, tải được: xóa hẹn.
    *api.limited.borrow_mut() = 0;
    let r = drive_sync::sync(&db, &api, dir.path(), &mut |_| {}).unwrap();
    assert_eq!(r.downloaded.len(), 2);
    let src = drive_sync::source(&db.lock().unwrap()).unwrap();
    assert_eq!((src.retry_at, src.retry_round), (None, 0));
}

#[test]
fn cancel_drops_the_retry_plan() {
    let db = synced_source();
    let dir = tempfile::tempdir().unwrap();
    let api = FakeGoogle::default();
    *api.limited.borrow_mut() = 1000;
    drive_sync::sync(&db, &api, dir.path(), &mut |_| {}).unwrap();
    assert_eq!(
        drive_sync::source(&db.lock().unwrap()).unwrap().retry_round,
        1
    );
    let stop = drive_sync::Stop::default();
    stop.cancel.store(true, Ordering::SeqCst);
    let r = drive_sync::sync_with_stop(&db, &api, dir.path(), &stop, &mut |_| {}).unwrap();
    assert!(r.cancelled);
    let src = drive_sync::source(&db.lock().unwrap()).unwrap();
    assert_eq!((src.retry_at, src.retry_round), (None, 0));
}

#[test]
fn progress_resets_the_wait_so_it_keeps_going_until_done() {
    let db = synced_source();
    let dir = tempfile::tempdir().unwrap();
    let api = FakeGoogle::default();
    *api.limited.borrow_mut() = 1000;
    drive_sync::sync(&db, &api, dir.path(), &mut |_| {}).unwrap();
    drive_sync::sync(&db, &api, dir.path(), &mut |_| {}).unwrap();
    assert_eq!(
        drive_sync::source(&db.lock().unwrap()).unwrap().retry_round,
        2
    );
    // Google cho tải 1 video rồi lại chặn: có tiến triển, quay về chờ 15 phút.
    *api.limited.borrow_mut() = 0;
    struct OneThenBlocked<'a>(&'a FakeGoogle);
    impl DriveApi for OneThenBlocked<'_> {
        fn read_sheet(&self, id: &str) -> Result<Vec<Tab>> {
            self.0.read_sheet(id)
        }
        fn file_info(&self, id: &str) -> Result<DriveFile> {
            self.0.file_info(id)
        }
        fn list_files(&self, id: &str) -> Result<Vec<(String, DriveFile)>> {
            self.0.list_files(id)
        }
        fn download(&self, f: &DriveFile, dest: &Path, p: &mut dyn FnMut(u64, u64)) -> Result<()> {
            if !self.0.downloads.borrow().is_empty() {
                *self.0.limited.borrow_mut() = 1000;
            }
            self.0.download(f, dest, p)
        }
        fn pause(&self, _: u64, _: &drive_sync::Stop) {}
    }
    let r = drive_sync::sync(&db, &OneThenBlocked(&api), dir.path(), &mut |_| {}).unwrap();
    assert_eq!(r.downloaded.len(), 1, "{r:?}");
    assert_eq!(r.retry_later, 1);
    let src = drive_sync::source(&db.lock().unwrap()).unwrap();
    assert_eq!(
        src.retry_round, 1,
        "có tải thêm được thì chờ lại từ 15 phút"
    );
    assert!(src.retry_at.is_some());
}

/// 0.0.37: quét hằng ngày theo giờ Việt Nam; mỗi mốc một lần; máy tắt qua mốc thì quét khi mở lại.
#[test]
fn daily_scan_fires_once_per_day_at_vietnam_time() {
    use time::macros::datetime;
    let conn = ai_ops_core::db::open_in_memory().unwrap();
    let at = |t| drive_sync::daily_scan_due(&conn, t).unwrap();
    // Chưa đặt giờ: không quét.
    assert!(!at(datetime!(2026-12-17 01:00 UTC)));
    // Đặt 07:30 VN (00:30 UTC) lúc 11:50 VN: mốc hôm nay đã qua, không quét ngay.
    drive_sync::set_daily_scan(&conn, "7:30", datetime!(2026-12-17 04:50 UTC)).unwrap();
    assert_eq!(
        drive_sync::source(&conn)
            .unwrap()
            .daily_scan_time
            .as_deref(),
        Some("07:30")
    );
    assert!(!at(datetime!(2026-12-17 23:00 UTC)));
    // 07:30 VN hôm sau: tới giờ.
    assert!(at(datetime!(2026-12-18 00:30 UTC)));
    drive_sync::mark_daily_scan(&conn, datetime!(2026-12-18 00:30 UTC)).unwrap();
    assert!(!at(datetime!(2026-12-18 10:00 UTC)));
    // Máy tắt suốt ngày 19, mở lúc 14:00 VN: quét bù một lần.
    assert!(at(datetime!(2026-12-19 07:00 UTC)));
    // Tắt quét.
    drive_sync::set_daily_scan(&conn, "", datetime!(2026-12-19 07:00 UTC)).unwrap();
    assert!(!at(datetime!(2026-12-20 01:00 UTC)));
    // Sai dạng bị từ chối.
    for bad in ["24:00", "7:5", "abc", "07:60"] {
        assert!(drive_sync::set_daily_scan(&conn, bad, datetime!(2026-12-19 07:00 UTC)).is_err());
    }
}
