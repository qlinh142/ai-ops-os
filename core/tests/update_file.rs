//! D-108: gói cập nhật tải về chỉ được nhận khi chữ ký đúng và phiên bản mới hơn.
use std::io::Write;
use std::path::Path;

use ai_ops_core::update_file::{is_newer, read_package, scan, verify};

const FX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/update");
const EXE: &str = "Content-Publisher_0.0.9_x64-setup.exe";

fn fx(name: &str) -> Vec<u8> {
    std::fs::read(Path::new(FX).join(name)).unwrap()
}
fn fx_text(name: &str) -> String {
    String::from_utf8(fx(name)).unwrap()
}
fn pubkey() -> String {
    fx_text("test.key.pub")
}

fn make_zip(path: &Path, files: &[(&str, &[u8])]) {
    let mut z = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    for (name, data) in files {
        z.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        z.write_all(data).unwrap();
    }
    z.finish().unwrap();
}

#[test]
fn good_signature_gives_signed_version() {
    let v = verify(&fx(EXE), &fx_text(&format!("{EXE}.sig")), &pubkey()).unwrap();
    assert_eq!(v.to_string(), "0.0.9");
}

#[test]
fn tampered_file_or_wrong_key_is_rejected() {
    let mut data = fx(EXE);
    data.push(b'!');
    assert!(verify(&data, &fx_text(&format!("{EXE}.sig")), &pubkey()).is_err());
    assert!(verify(
        &fx(EXE),
        &fx_text(&format!("{EXE}.sig")),
        &fx_text("other.key.pub")
    )
    .is_err());
}

#[test]
fn signature_without_version_is_rejected() {
    // Ký đúng bằng khóa kia nhưng không ghi phiên bản: không nhận (chặn hạ cấp bằng gói cũ đổi tên).
    assert!(verify(
        &fx(EXE),
        &fx_text("no-version.sig"),
        &fx_text("other.key.pub")
    )
    .is_err());
}

#[test]
fn version_compare() {
    let v = semver::Version::parse("0.0.9").unwrap();
    assert!(is_newer(&v, "0.0.2"));
    assert!(!is_newer(&v, "0.0.9"));
    assert!(!is_newer(&v, "0.1.0"));
}

#[test]
fn package_must_hold_exe_and_its_signature() {
    let dir = tempfile::tempdir().unwrap();
    let good = dir.path().join("Content-Publisher_0.0.9_cap-nhat.zip");
    let sig = fx(&format!("{EXE}.sig"));
    make_zip(&good, &[(EXE, &fx(EXE)), (&format!("{EXE}.sig"), &sig)]);
    let p = read_package(&good, &pubkey()).unwrap();
    assert_eq!(p.version.to_string(), "0.0.9");
    assert_eq!(p.installer, fx(EXE));

    let no_sig = dir.path().join("a.zip");
    make_zip(&no_sig, &[(EXE, &fx(EXE))]);
    assert!(read_package(&no_sig, &pubkey()).is_err());

    let not_zip = dir.path().join("b.zip");
    std::fs::write(&not_zip, b"not a zip").unwrap();
    assert!(read_package(&not_zip, &pubkey()).is_err());
}

#[test]
fn scan_picks_valid_newer_package_and_counts_bad_ones() {
    let dir = tempfile::tempdir().unwrap();
    let sig = fx(&format!("{EXE}.sig"));
    make_zip(
        &dir.path().join("Content-Publisher_0.0.9_cap-nhat.zip"),
        &[(EXE, &fx(EXE)), (&format!("{EXE}.sig"), &sig)],
    );
    // Gói giả: đổi tên thành bản cao hơn nhưng bộ cài bị sửa nên chữ ký sai.
    let mut fake = fx(EXE);
    fake.extend_from_slice(b"malware");
    make_zip(
        &dir.path().join("Content-Publisher_9.9.9_cap-nhat.zip"),
        &[(EXE, &fake), (&format!("{EXE}.sig"), &sig)],
    );
    std::fs::write(dir.path().join("khac.zip"), b"x").unwrap();

    let (found, rejected) = scan(dir.path(), "0.0.2", &pubkey()).unwrap();
    assert_eq!(found.unwrap().version.to_string(), "0.0.9");
    assert_eq!(rejected, 1);

    let (found, _) = scan(dir.path(), "0.0.9", &pubkey()).unwrap();
    assert!(found.is_none(), "không mời cài lại bản đang chạy");

    let (found, rejected) = scan(&dir.path().join("khong-co"), "0.0.2", &pubkey()).unwrap();
    assert!(found.is_none() && rejected == 0);
}
