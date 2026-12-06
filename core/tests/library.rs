//! P-010: quét thư mục video trên máy.
mod common;

use std::fs;
use std::path::Path;

use ai_ops_core::compat::{CompatStatus, Format, Platform};
use ai_ops_core::library::{add_folder, list_folders, list_videos, read_mp4_meta, scan};
use common::mem;

const FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/doc-2s-540x960.mp4"
);

#[test]
fn reads_duration_and_size_from_real_mp4() {
    let m = read_mp4_meta(Path::new(FIXTURE)).expect("đọc được header");
    assert_eq!((m.width, m.height), (Some(540), Some(960)));
    let d = m.duration_ms.unwrap();
    assert!((1900..=2100).contains(&d), "thời lượng {d}");
}

#[test]
fn corrupt_file_has_no_meta_but_is_listed() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("hong.mp4"), b"khong phai mp4").unwrap();
    let mut conn = mem();
    let f = add_folder(&conn, dir.path().to_str().unwrap()).unwrap();
    let r = scan(&mut conn, &f.id).unwrap();
    assert_eq!((r.found, r.added), (1, 1));
    let v = &list_videos(&conn, None).unwrap()[0];
    assert_eq!(v.duration_ms, None);
    assert_eq!(v.compat[0].status, CompatStatus::Warning);
}

#[test]
fn scan_finds_mp4_skips_others_and_is_idempotent() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("thang-12/tuan-1")).unwrap();
    fs::create_dir_all(root.join(".an")).unwrap();
    fs::copy(FIXTURE, root.join("a.mp4")).unwrap();
    fs::copy(FIXTURE, root.join("thang-12/tuan-1/B.MP4")).unwrap();
    fs::copy(FIXTURE, root.join(".an/c.mp4")).unwrap();
    fs::copy(FIXTURE, root.join(".x.mp4")).unwrap();
    fs::write(root.join("ghi-chu.txt"), b"x").unwrap();
    fs::write(root.join("rong.mp4"), b"").unwrap();

    let mut conn = mem();
    let f = add_folder(&conn, root.to_str().unwrap()).unwrap();
    assert_eq!(
        add_folder(&conn, root.to_str().unwrap()).unwrap().id,
        f.id,
        "thêm lại cùng thư mục không tạo dòng mới"
    );
    assert_eq!(list_folders(&conn).unwrap().len(), 1);

    let r1 = scan(&mut conn, &f.id).unwrap();
    assert_eq!(
        (r1.found, r1.added, r1.missing, r1.truncated),
        (2, 2, 0, false)
    );
    let r2 = scan(&mut conn, &f.id).unwrap();
    assert_eq!((r2.found, r2.added), (2, 0), "quét lại không tạo trùng");

    let vids = list_videos(&conn, None).unwrap();
    assert_eq!(vids.len(), 2);
    let fb = vids[0]
        .compat
        .iter()
        .find(|c| c.platform == Platform::Facebook)
        .unwrap();
    // Video mẫu dài 2 giây, ngắn hơn 3 giây tối thiểu của Reels → video Page.
    assert_eq!(fb.format, Format::Video);
}

#[test]
fn deleted_file_becomes_missing_and_comes_back() {
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("a.mp4");
    fs::copy(FIXTURE, &a).unwrap();
    let mut conn = mem();
    let f = add_folder(&conn, dir.path().to_str().unwrap()).unwrap();
    scan(&mut conn, &f.id).unwrap();
    let tmp = dir.path().join("a.bak");
    fs::rename(&a, &tmp).unwrap();
    assert_eq!(scan(&mut conn, &f.id).unwrap().missing, 1);
    assert!(list_videos(&conn, None).unwrap().is_empty());
    fs::rename(&tmp, &a).unwrap();
    let r = scan(&mut conn, &f.id).unwrap();
    assert_eq!((r.found, r.added), (1, 0), "file quay lại dùng dòng cũ");
    assert_eq!(list_videos(&conn, None).unwrap().len(), 1);
}

#[test]
fn search_by_name_escapes_wildcards() {
    let dir = tempfile::tempdir().unwrap();
    fs::copy(FIXTURE, dir.path().join("Review sữa 50%.mp4")).unwrap();
    fs::copy(FIXTURE, dir.path().join("huong_dan.mp4")).unwrap();
    fs::copy(FIXTURE, dir.path().join("khac.mp4")).unwrap();
    let mut conn = mem();
    let f = add_folder(&conn, dir.path().to_str().unwrap()).unwrap();
    scan(&mut conn, &f.id).unwrap();
    assert_eq!(list_videos(&conn, Some("sữa")).unwrap().len(), 1);
    assert_eq!(list_videos(&conn, Some("50%")).unwrap().len(), 1);
    assert_eq!(
        list_videos(&conn, Some("_")).unwrap().len(),
        1,
        "dấu _ là ký tự thường, không phải wildcard"
    );
    assert_eq!(list_videos(&conn, Some("  ")).unwrap().len(), 3);
}

#[test]
fn relative_or_missing_folder_is_rejected() {
    let conn = mem();
    assert!(add_folder(&conn, "videos").is_err());
    assert!(add_folder(&conn, "/khong/co/thu/muc/nay").is_err());
}
