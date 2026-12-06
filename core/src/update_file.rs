//! Cập nhật từ file tải về (D-108, phương án không cần repo công khai).
//!
//! Người dùng tải một gói `Content-Publisher_<phiên bản>_cap-nhat.zip` (trong có bộ cài `.exe` và chữ ký
//! `.exe.sig`) vào thư mục Tải về. Phần mềm quét thư mục, kiểm chữ ký minisign bằng khóa công khai gắn
//! lúc dựng, đọc số phiên bản từ phần chú thích ĐÃ KÝ (không tin tên file), chỉ mời cài bản mới hơn.
//! Gói sai chữ ký, không ghi phiên bản, cũ hơn hoặc bằng bản đang chạy đều bị bỏ qua.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use base64::Engine;
use minisign_verify::{PublicKey, Signature};
use semver::Version;

use crate::{CoreError, Result};

pub const PACKAGE_PREFIX: &str = "content-publisher_";
pub const PACKAGE_SUFFIX: &str = "_cap-nhat.zip";
/// Bộ cài hiện khoảng 5 MB; chặn gói lớn bất thường để không đọc hết RAM.
const MAX_PACKAGE_BYTES: u64 = 300 * 1024 * 1024;
const MAX_SIG_BYTES: u64 = 4096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    pub version: Version,
    pub installer_name: String,
    pub installer: Vec<u8>,
}

fn invalid(why: &str) -> CoreError {
    CoreError::Invalid(why.to_string())
}

fn b64_text(s: &str) -> Result<String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(s.trim())
        .map_err(|_| invalid("chữ ký hoặc khóa không đúng định dạng"))?;
    String::from_utf8(bytes).map_err(|_| invalid("chữ ký hoặc khóa không đúng định dạng"))
}

/// Kiểm chữ ký của `data`. Trả số phiên bản đã ký trong chú thích tin cậy.
pub fn verify(data: &[u8], sig_b64: &str, pubkey_b64: &str) -> Result<Version> {
    let pk = PublicKey::decode(&b64_text(pubkey_b64)?)
        .map_err(|_| invalid("khóa công khai cập nhật hỏng"))?;
    let sig =
        Signature::decode(&b64_text(sig_b64)?).map_err(|_| invalid("chữ ký gói cập nhật hỏng"))?;
    pk.verify(data, &sig, false)
        .map_err(|_| invalid("chữ ký gói cập nhật không khớp, có thể là file giả hoặc bị hỏng"))?;
    // Chỉ đọc chú thích sau khi verify: chữ ký tổng của minisign phủ cả chú thích này.
    let v = sig
        .trusted_comment()
        .split('\t')
        .find_map(|f| f.strip_prefix("version:"))
        .ok_or_else(|| invalid("gói cập nhật không ghi phiên bản trong chữ ký"))?;
    Version::parse(v.trim_start_matches('v'))
        .map_err(|_| invalid("phiên bản trong chữ ký không hợp lệ"))
}

pub fn is_newer(candidate: &Version, current: &str) -> bool {
    Version::parse(current)
        .map(|c| *candidate > c)
        .unwrap_or(false)
}

/// Đọc và kiểm một gói zip. Gói phải có đúng một file `.exe` và chữ ký `<tên>.exe.sig` của nó.
pub fn read_package(path: &Path, pubkey_b64: &str) -> Result<Package> {
    let file = fs::File::open(path)?;
    if file.metadata()?.len() > MAX_PACKAGE_BYTES {
        return Err(invalid("gói cập nhật quá lớn"));
    }
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|_| invalid("file không phải gói cập nhật (zip) hợp lệ"))?;
    if zip.len() > 4 {
        return Err(invalid("gói cập nhật có file lạ"));
    }
    let mut exe: Option<(String, Vec<u8>)> = None;
    let mut sigs: Vec<(String, String)> = Vec::new();
    for i in 0..zip.len() {
        let mut entry = zip
            .by_index(i)
            .map_err(|_| invalid("gói cập nhật bị hỏng"))?;
        if entry.is_dir() {
            continue;
        }
        let name = entry
            .enclosed_name()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .ok_or_else(|| invalid("tên file trong gói không hợp lệ"))?;
        let lower = name.to_ascii_lowercase();
        if lower.ends_with(".exe") {
            if exe.is_some() {
                return Err(invalid("gói cập nhật có nhiều hơn một bộ cài"));
            }
            let mut buf = Vec::new();
            entry
                .by_ref()
                .take(MAX_PACKAGE_BYTES + 1)
                .read_to_end(&mut buf)?;
            if buf.len() as u64 > MAX_PACKAGE_BYTES {
                return Err(invalid("bộ cài trong gói quá lớn"));
            }
            exe = Some((name, buf));
        } else if lower.ends_with(".exe.sig") {
            let mut s = String::new();
            entry.by_ref().take(MAX_SIG_BYTES).read_to_string(&mut s)?;
            sigs.push((name, s));
        }
    }
    let (installer_name, installer) = exe.ok_or_else(|| invalid("gói cập nhật thiếu bộ cài"))?;
    let sig = sigs
        .into_iter()
        .find(|(n, _)| n.eq_ignore_ascii_case(&format!("{installer_name}.sig")))
        .map(|(_, s)| s)
        .ok_or_else(|| invalid("gói cập nhật thiếu chữ ký"))?;
    let version = verify(&installer, &sig, pubkey_b64)?;
    Ok(Package {
        version,
        installer_name,
        installer,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub path: PathBuf,
    pub version: Version,
}

/// Quét một thư mục (không đệ quy), trả gói hợp lệ có phiên bản cao nhất và mới hơn `current`.
/// Gói lỗi bị bỏ qua và đếm vào `rejected` để giao diện báo.
pub fn scan(dir: &Path, current: &str, pubkey_b64: &str) -> Result<(Option<Found>, usize)> {
    let mut best: Option<Found> = None;
    let mut rejected = 0;
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok((None, 0)),
        Err(e) => return Err(e.into()),
    };
    for entry in entries.flatten().take(5000) {
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if !(name.starts_with(PACKAGE_PREFIX) && name.ends_with(PACKAGE_SUFFIX)) {
            continue;
        }
        let path = entry.path();
        match read_package(&path, pubkey_b64) {
            Ok(p) if is_newer(&p.version, current) => {
                if best.as_ref().is_none_or(|b| p.version > b.version) {
                    best = Some(Found {
                        path,
                        version: p.version,
                    });
                }
            }
            Ok(_) => {}
            Err(_) => rejected += 1,
        }
    }
    Ok((best, rejected))
}
