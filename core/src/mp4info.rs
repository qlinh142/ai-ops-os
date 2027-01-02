//! Đọc chuẩn nén hình của file MP4/MOV (0.0.56) để chặn trước video TikTok không phát được.
//!
//! Chỉ đọc đầu các hộp (box) `moov → trak → mdia → minf → stbl → stsd`, nhảy qua dữ liệu hình, nên file vài
//! trăm MB vẫn đọc ngay. Không hiểu file thì trả `None` và không chặn gì.
//! Nguồn định dạng: ISO/IEC 14496-12 (ISO Base Media File Format), mục 4.2 (box), 8.5.2 (stsd).

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// Hộp chứa hộp con trên đường tới `stsd`.
const CONTAINERS: [&[u8; 4]; 5] = [b"moov", b"trak", b"mdia", b"minf", b"stbl"];
/// Tối đa số hộp đọc, để file hỏng không làm vòng lặp dài.
const MAX_BOXES: usize = 10_000;

/// Chuẩn nén TikTok nhận (Content Posting API → Media Transfer Guide → Video restrictions: H.264, H.265, VP8,
/// VP9; kiểm 02/01/2027, https://developers.tiktok.com/doc/content-posting-api-media-transfer-guide).
const TIKTOK_OK: [&str; 6] = ["avc1", "avc3", "hvc1", "hev1", "vp08", "vp09"];

/// Mã bốn ký tự của chuẩn nén hình đầu tiên (vd. "avc1", "av01"); `None` khi không đọc được.
pub fn video_codec(path: &Path) -> Option<String> {
    let mut f = File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    let mut count = 0;
    find_codec(&mut f, 0, len, &mut count)
}

/// Tên dễ hiểu của chuẩn nén, để báo người dùng.
pub fn codec_name(code: &str) -> &str {
    match code {
        "avc1" | "avc3" => "H.264",
        "hvc1" | "hev1" => "H.265",
        "av01" => "AV1",
        "vp08" => "VP8",
        "vp09" => "VP9",
        "mp4v" => "MPEG-4 Part 2",
        "apcn" | "apch" | "apcs" | "apco" | "ap4h" => "ProRes",
        other => other,
    }
}

/// Lý do TikTok không nhận video này, hoặc `None` khi nhận được hoặc không đọc được chuẩn nén.
pub fn tiktok_problem(path: &Path) -> Option<String> {
    let code = video_codec(path)?;
    if TIKTOK_OK.contains(&code.as_str()) {
        return None;
    }
    Some(format!(
        "video dùng chuẩn nén {}, TikTok không phát được; xuất lại video bằng H.264 rồi gửi",
        codec_name(&code)
    ))
}

fn find_codec(f: &mut File, start: u64, end: u64, count: &mut usize) -> Option<String> {
    let mut pos = start;
    while pos + 8 <= end {
        *count += 1;
        if *count > MAX_BOXES {
            return None;
        }
        f.seek(SeekFrom::Start(pos)).ok()?;
        let mut head = [0u8; 8];
        f.read_exact(&mut head).ok()?;
        let mut size = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as u64;
        let kind: [u8; 4] = [head[4], head[5], head[6], head[7]];
        let mut header = 8;
        if size == 1 {
            let mut big = [0u8; 8];
            f.read_exact(&mut big).ok()?;
            size = u64::from_be_bytes(big);
            header = 16;
        } else if size == 0 {
            size = end - pos;
        }
        if size < header || pos + size > end {
            return None;
        }
        if CONTAINERS.iter().any(|c| **c == kind) {
            if let Some(c) = find_codec(f, pos + header, pos + size, count) {
                return Some(c);
            }
        } else if &kind == b"stsd" {
            // FullBox (4 byte phiên bản + cờ), số mục (4 byte), rồi mục đầu: cỡ (4 byte) + mã (4 byte).
            let mut body = [0u8; 16];
            f.read_exact(&mut body).ok()?;
            let code = &body[12..16];
            if code.iter().all(|b| b.is_ascii_alphanumeric()) {
                let code = String::from_utf8_lossy(code).to_string();
                // stsd của track tiếng ("mp4a") bỏ qua, tìm tiếp track hình.
                if !matches!(code.as_str(), "mp4a" | "ac-3" | "ec-3" | "Opus" | "alac") {
                    return Some(code);
                }
            }
        }
        pos += size;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boxed(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut v = ((body.len() + 8) as u32).to_be_bytes().to_vec();
        v.extend_from_slice(kind);
        v.extend_from_slice(body);
        v
    }

    fn stsd(code: &[u8; 4]) -> Vec<u8> {
        let mut body = vec![0, 0, 0, 0, 0, 0, 0, 1];
        body.extend_from_slice(&[0, 0, 0, 16]);
        body.extend_from_slice(code);
        body.extend_from_slice(&[0; 8]);
        boxed(b"stsd", &body)
    }

    fn trak(code: &[u8; 4]) -> Vec<u8> {
        let stbl = boxed(b"stbl", &stsd(code));
        let minf = boxed(b"minf", &stbl);
        let mdia = boxed(b"mdia", &minf);
        boxed(b"trak", &mdia)
    }

    fn mp4(dir: &Path, name: &str, tracks: &[&[u8; 4]], moov_last: bool) -> std::path::PathBuf {
        let ftyp = boxed(b"ftyp", b"isom\0\0\0\0");
        let mdat = boxed(b"mdat", &[7u8; 4096]);
        let mut moov_body = Vec::new();
        for t in tracks {
            moov_body.extend(trak(t));
        }
        let moov = boxed(b"moov", &moov_body);
        let mut all = ftyp;
        if moov_last {
            all.extend(mdat);
            all.extend(moov);
        } else {
            all.extend(moov);
            all.extend(mdat);
        }
        let p = dir.join(name);
        std::fs::write(&p, all).unwrap();
        p
    }

    #[test]
    fn reads_video_codec_wherever_moov_is() {
        let dir = tempfile::tempdir().unwrap();
        let a = mp4(dir.path(), "a.mp4", &[b"mp4a", b"av01"], true);
        assert_eq!(video_codec(&a).as_deref(), Some("av01"));
        let h = mp4(dir.path(), "h.mp4", &[b"avc1", b"mp4a"], false);
        assert_eq!(video_codec(&h).as_deref(), Some("avc1"));
    }

    #[test]
    fn tiktok_blocks_av1_but_not_h264_or_unknown_files() {
        let dir = tempfile::tempdir().unwrap();
        let av1 = mp4(dir.path(), "av1.mp4", &[b"av01"], false);
        let msg = tiktok_problem(&av1).unwrap();
        assert!(msg.contains("AV1") && msg.contains("H.264"), "{msg}");
        for ok in [b"avc1", b"hvc1", b"vp09"] {
            let p = mp4(dir.path(), "ok.mp4", &[ok], true);
            assert_eq!(tiktok_problem(&p), None);
        }
        let junk = dir.path().join("junk.mp4");
        std::fs::write(&junk, b"not an mp4 file at all").unwrap();
        assert_eq!(tiktok_problem(&junk), None);
        assert_eq!(tiktok_problem(&dir.path().join("missing.mp4")), None);
    }
}
