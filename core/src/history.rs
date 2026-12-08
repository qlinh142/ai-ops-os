//! Lịch sử đăng bài: mọi bài đã đăng (và bài cần xem lại vì có thể đã lên mạng), mới nhất trước.
//! Chỉ đọc. Dùng để tra "video này đăng chưa, đăng ở đâu, link nào" khi nhập file Excel mới.

use rusqlite::Connection;
use serde::Serialize;

use crate::compat::Platform;
use crate::{CoreError, Result};

pub const PAGE: usize = 100;
const MAX_QUERY: usize = 200;

#[derive(Debug, Clone, Serialize)]
pub struct Entry {
    pub target_id: String,
    pub post_id: String,
    pub video_file_name: String,
    pub platform: Platform,
    pub account_name: String,
    /// `published` hoặc `needs_review` (không chắc đã đăng hay chưa).
    pub status: String,
    /// Giờ đăng thật; bài cần xem lại thì là giờ đã hẹn.
    pub at: Option<String>,
    pub external_url: Option<String>,
    pub caption: String,
    pub title: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Page {
    pub entries: Vec<Entry>,
    /// Tổng số dòng khớp bộ lọc (để hiện "còn N bài").
    pub total: usize,
    /// Số bài đã đăng theo nền tảng (không theo bộ lọc).
    pub by_platform: Vec<(Platform, usize)>,
}

fn like_escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

/// Một trang lịch sử. `query` tìm trong tên video, caption, tiêu đề (không phân biệt hoa thường với chữ không dấu).
pub fn list(
    conn: &Connection,
    query: &str,
    platform: Option<Platform>,
    offset: usize,
) -> Result<Page> {
    let q = query.trim();
    if q.chars().count() > MAX_QUERY {
        return Err(CoreError::Invalid("từ khóa quá dài".into()));
    }
    let pattern = format!("%{}%", like_escape(q));
    let plat = platform.map(|p| p.as_str()).unwrap_or("");
    let filter = "t.status IN ('published', 'needs_review')
         AND (?1 = '%%' OR v.file_name LIKE ?1 ESCAPE '\\' OR COALESCE(t.caption, '') LIKE ?1 ESCAPE '\\'
              OR COALESCE(t.title, '') LIKE ?1 ESCAPE '\\' OR COALESCE(t.external_url, '') LIKE ?1 ESCAPE '\\')
         AND (?2 = '' OR t.platform = ?2)";
    let from = "FROM post_targets t
         JOIN posts p ON p.id = t.post_id
         JOIN videos v ON v.id = p.video_id
         JOIN platform_accounts a ON a.id = t.platform_account_id";
    let total: i64 = conn.query_row(
        &format!("SELECT COUNT(*) {from} WHERE {filter}"),
        (&pattern, plat),
        |r| r.get(0),
    )?;
    let mut st = conn.prepare(&format!(
        "SELECT t.id, t.post_id, v.file_name, t.platform, a.display_name, t.status,
                COALESCE(t.published_at, t.scheduled_at), t.external_url, COALESCE(t.caption, ''), t.title
         {from} WHERE {filter}
         ORDER BY COALESCE(t.published_at, t.scheduled_at) DESC, t.id
         LIMIT ?3 OFFSET ?4"
    ))?;
    let rows = st.query_map(
        rusqlite::params![pattern, plat, PAGE as i64, offset as i64],
        |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, Option<String>>(6)?,
                r.get::<_, Option<String>>(7)?,
                r.get::<_, String>(8)?,
                r.get::<_, Option<String>>(9)?,
            ))
        },
    )?;
    let mut entries = Vec::new();
    for row in rows {
        let (target_id, post_id, video_file_name, p, account_name, status, at, url, caption, title) =
            row?;
        let Some(platform) = Platform::parse_loose(&p) else {
            continue;
        };
        entries.push(Entry {
            target_id,
            post_id,
            video_file_name,
            platform,
            account_name,
            status,
            at,
            external_url: url,
            caption,
            title,
        });
    }
    let mut by_platform = Vec::new();
    {
        let mut st = conn.prepare(
            "SELECT platform, COUNT(*) FROM post_targets WHERE status = 'published' GROUP BY platform ORDER BY platform",
        )?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?;
        for row in rows {
            let (p, n) = row?;
            if let Some(p) = Platform::parse_loose(&p) {
                by_platform.push((p, n as usize));
            }
        }
    }
    Ok(Page {
        entries,
        total: total as usize,
        by_platform,
    })
}
