//! Huy hiệu tương thích của một video với từng nền tảng (P-011).
//! Chỉ dựa trên metadata đọc được; nền tảng vẫn tự kiểm khi đăng. Đây là gợi ý sớm, không phải bảo đảm.

use serde::Serialize;

use crate::limits;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, serde::Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Facebook,
    Instagram,
    Threads,
    Youtube,
}

impl Platform {
    pub const ALL: [Platform; 4] = [
        Platform::Facebook,
        Platform::Instagram,
        Platform::Threads,
        Platform::Youtube,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Platform::Facebook => "facebook",
            Platform::Instagram => "instagram",
            Platform::Threads => "threads",
            Platform::Youtube => "youtube",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Platform::Facebook => "Facebook",
            Platform::Instagram => "Instagram",
            Platform::Threads => "Threads",
            Platform::Youtube => "YouTube",
        }
    }

    /// Nhận tên nền tảng người dùng gõ (Excel): không phân biệt hoa thường, chấp nhận vài cách viết tắt.
    pub fn parse_loose(s: &str) -> Option<Platform> {
        match s.trim().to_lowercase().as_str() {
            "facebook" | "fb" | "face" => Some(Platform::Facebook),
            "instagram" | "ig" | "insta" => Some(Platform::Instagram),
            "threads" | "thread" => Some(Platform::Threads),
            "youtube" | "yt" | "youtube shorts" | "shorts" => Some(Platform::Youtube),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CompatStatus {
    Ok,
    Warning,
    Blocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Reel,
    Video,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Compat {
    pub platform: Platform,
    pub status: CompatStatus,
    pub format: Format,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, Copy)]
pub struct VideoFacts {
    pub duration_ms: Option<u64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub size_bytes: u64,
}

pub fn is_vertical_9_16(width: Option<u32>, height: Option<u32>) -> bool {
    match (width, height) {
        (Some(w), Some(h)) if w > 0 && h > 0 => ((h as f64 / w as f64) - 16.0 / 9.0).abs() <= 0.02,
        _ => false,
    }
}

fn fmt_seconds(ms: u64) -> String {
    let total = (ms as f64 / 1000.0).round() as u64;
    format!("{}:{:02}", total / 60, total % 60)
}

pub fn facebook(v: &VideoFacts) -> Compat {
    let fb = &limits::get().facebook;
    let Some(ms) = v.duration_ms else {
        return Compat {
            platform: Platform::Facebook,
            status: CompatStatus::Warning,
            format: Format::Video,
            reasons: vec!["Chưa đọc được thời lượng video.".into()],
        };
    };
    let seconds = ms as f64 / 1000.0;
    let by_length = seconds >= fb.reel_min_seconds as f64 && seconds <= fb.reel_max_seconds as f64;
    let by_shape = is_vertical_9_16(v.width, v.height)
        && v.width.unwrap_or(0) >= fb.reel_min_width
        && v.height.unwrap_or(0) >= fb.reel_min_height;
    if by_length && by_shape {
        return Compat {
            platform: Platform::Facebook,
            status: CompatStatus::Ok,
            format: Format::Reel,
            reasons: vec![],
        };
    }
    let reason = if !by_length {
        format!(
            "Dài {}, ngoài khoảng {}–{} giây của Reels: sẽ đăng thành video Page.",
            fmt_seconds(ms),
            fb.reel_min_seconds,
            fb.reel_max_seconds
        )
    } else {
        format!(
            "Không phải khung dọc 9:16 đủ {}×{}: sẽ đăng thành video Page.",
            fb.reel_min_width, fb.reel_min_height
        )
    };
    Compat {
        platform: Platform::Facebook,
        status: CompatStatus::Ok,
        format: Format::Video,
        reasons: vec![reason],
    }
}

pub fn instagram(v: &VideoFacts) -> Compat {
    let mut c = Compat {
        platform: Platform::Instagram,
        status: CompatStatus::Ok,
        format: Format::Reel,
        reasons: vec![],
    };
    if !is_vertical_9_16(v.width, v.height) {
        c.status = CompatStatus::Warning;
        c.reasons
            .push("Reels hiển thị tốt nhất ở khung dọc 9:16.".into());
    }
    c
}

pub fn threads(v: &VideoFacts) -> Compat {
    let th = &limits::get().threads;
    let mut c = Compat {
        platform: Platform::Threads,
        status: CompatStatus::Ok,
        format: Format::Video,
        reasons: vec![],
    };
    match v.duration_ms {
        None => {
            c.status = CompatStatus::Warning;
            c.reasons.push("Chưa đọc được thời lượng video.".into());
        }
        Some(ms) if ms > th.video_max_seconds as u64 * 1000 => {
            c.status = CompatStatus::Blocked;
            c.reasons.push(format!(
                "Dài {}, Threads chỉ nhận video tối đa {} phút.",
                fmt_seconds(ms),
                th.video_max_seconds / 60
            ));
        }
        _ => {}
    }
    if v.size_bytes > th.video_max_bytes {
        c.status = CompatStatus::Blocked;
        c.reasons
            .push("Dung lượng vượt 1 GB, Threads không nhận.".into());
    }
    c
}

pub fn youtube(_v: &VideoFacts) -> Compat {
    Compat {
        platform: Platform::Youtube,
        status: CompatStatus::Ok,
        format: Format::Video,
        reasons: vec![],
    }
}

pub fn all(v: &VideoFacts) -> Vec<Compat> {
    vec![facebook(v), instagram(v), threads(v), youtube(v)]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(duration_s: f64, w: u32, h: u32) -> VideoFacts {
        VideoFacts {
            duration_ms: Some((duration_s * 1000.0) as u64),
            width: Some(w),
            height: Some(h),
            size_bytes: 10_000_000,
        }
    }

    #[test]
    fn short_vertical_video_is_facebook_reel() {
        let c = facebook(&facts(30.0, 1080, 1920));
        assert_eq!((c.status, c.format), (CompatStatus::Ok, Format::Reel));
    }

    #[test]
    fn reel_length_boundaries() {
        assert_eq!(facebook(&facts(90.0, 1080, 1920)).format, Format::Reel);
        assert_eq!(facebook(&facts(3.0, 1080, 1920)).format, Format::Reel);
        let long = facebook(&facts(90.5, 1080, 1920));
        assert_eq!(long.format, Format::Video);
        assert!(long.reasons[0].contains("1:31"), "{:?}", long.reasons);
        assert_eq!(facebook(&facts(2.9, 1080, 1920)).format, Format::Video);
    }

    #[test]
    fn small_or_horizontal_is_page_video() {
        assert_eq!(facebook(&facts(30.0, 360, 640)).format, Format::Video);
        assert_eq!(facebook(&facts(30.0, 1920, 1080)).format, Format::Video);
    }

    #[test]
    fn unknown_duration_warns() {
        let v = VideoFacts {
            duration_ms: None,
            width: None,
            height: None,
            size_bytes: 1,
        };
        assert_eq!(facebook(&v).status, CompatStatus::Warning);
        assert_eq!(threads(&v).status, CompatStatus::Warning);
    }

    #[test]
    fn instagram_warns_when_not_vertical() {
        assert_eq!(
            instagram(&facts(30.0, 1920, 1080)).status,
            CompatStatus::Warning
        );
        assert_eq!(instagram(&facts(30.0, 1080, 1920)).status, CompatStatus::Ok);
    }

    #[test]
    fn threads_blocks_over_5_minutes_or_1_gb() {
        assert_eq!(threads(&facts(300.0, 1080, 1920)).status, CompatStatus::Ok);
        assert_eq!(
            threads(&facts(301.0, 1080, 1920)).status,
            CompatStatus::Blocked
        );
        let mut big = facts(60.0, 1080, 1920);
        big.size_bytes = 1024 * 1024 * 1024 + 1;
        assert_eq!(threads(&big).status, CompatStatus::Blocked);
    }

    #[test]
    fn all_returns_four_platforms_in_order() {
        let p: Vec<_> = all(&facts(30.0, 1080, 1920))
            .into_iter()
            .map(|c| c.platform)
            .collect();
        assert_eq!(
            p,
            [
                Platform::Facebook,
                Platform::Instagram,
                Platform::Threads,
                Platform::Youtube
            ]
        );
    }
}
