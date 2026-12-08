//! Đồng bộ từ Google Drive công khai với Google giả: không gọi mạng, không đụng tài khoản thật.
mod common;

use std::cell::RefCell;
use std::path::Path;
use std::sync::Mutex;

use ai_ops_core::compose;
use ai_ops_core::drive_sync::{self, DriveApi};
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
        std::fs::copy(if f.name.ends_with(".xlsx") { XLSX } else { MP4 }, dest)?;
        let n = f.size_bytes().unwrap();
        on_progress(n, n);
        Ok(())
    }
    fn pause(&self, secs: u64) {
        self.pauses.borrow_mut().push(secs);
    }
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
        std::fs::copy(if f.name.ends_with(".xlsx") { XLSX } else { MP4 }, dest)?;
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
            std::fs::copy(if f.name.ends_with(".xlsx") { XLSX } else { MP4 }, dest)?;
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
