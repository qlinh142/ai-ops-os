//! Giới hạn nền tảng, đọc từ `shared/platform-limits.json` lúc build (ADR-B-09).
//! Mỗi giá trị khớp một dòng bảng ADR-V1-08 trong docs/DECISIONS.md.

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

const RAW: &str = include_str!("../../shared/platform-limits.json");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Facebook {
    pub api_version: String,
    pub reel_min_seconds: u32,
    pub reel_max_seconds: u32,
    pub reel_min_width: u32,
    pub reel_min_height: u32,
    pub posts_per_24h: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Instagram {
    pub api_version: String,
    pub caption_max_chars: u32,
    pub max_hashtags: u32,
    pub posts_per_24h: u32,
    pub container_ttl_hours: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Threads {
    pub api_version: String,
    pub text_max_chars: u32,
    pub max_links: u32,
    pub topic_tag_min_chars: u32,
    pub topic_tag_max_chars: u32,
    pub video_max_seconds: u32,
    pub video_max_bytes: u64,
    pub posts_per_24h: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Youtube {
    pub api_version: String,
    pub title_max_chars: u32,
    pub description_max_chars: u32,
    pub tags_max_chars: u32,
    pub uploads_per_day: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Limits {
    pub verified_on: String,
    pub facebook: Facebook,
    pub instagram: Instagram,
    pub threads: Threads,
    pub youtube: Youtube,
}

pub fn get() -> &'static Limits {
    static LIMITS: OnceLock<Limits> = OnceLock::new();
    LIMITS
        .get_or_init(|| serde_json::from_str(RAW).expect("shared/platform-limits.json phải hợp lệ"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_file_parses_and_matches_adr_v1_08() {
        let l = get();
        assert_eq!(l.verified_on, "2026-12-06");
        assert_eq!(l.facebook.api_version, "v26.0");
        assert_eq!(
            (l.facebook.reel_min_seconds, l.facebook.reel_max_seconds),
            (3, 90)
        );
        assert_eq!(l.instagram.max_hashtags, 5);
        assert_eq!(l.threads.text_max_chars, 500);
        assert_eq!(l.threads.video_max_bytes, 1024 * 1024 * 1024);
        assert_eq!(l.youtube.title_max_chars, 100);
    }
}
