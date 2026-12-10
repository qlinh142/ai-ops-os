//! Hàng đợi (P-030, P-036 chế độ thủ công): đặt lịch bài nháp, hủy, đổi giờ, đăng lại, xử lý bài cần xem lại,
//! tạm dừng. Mọi bước chuyển trạng thái đi qua `targets`.

use rusqlite::Connection;
use serde::Serialize;
use time::{Duration, OffsetDateTime};

use crate::audit::{self, Actor, AuditEntry};
use crate::clock::{now_iso, parse_iso, to_iso};
use crate::compat::{Format, Platform};
use crate::compose::{self, Level};
use crate::targets::{self, Column, NewTarget, Status, Transition};
use crate::{accounts, library, CoreError, Result};

/// Trễ hơn mốc này thì không tự đăng (ADR-B-04).
pub const LATE_LIMIT: Duration = Duration::minutes(15);
pub const PRIVACY: [&str; 3] = ["public", "unlisted", "private"];

/// Giờ người dùng chọn: hợp lệ nếu không ở quá khứ (cho lệch 1 phút) và không xa quá 1 năm.
pub fn check_time(at: &str, now: OffsetDateTime) -> Result<String> {
    let t =
        parse_iso(at).ok_or_else(|| CoreError::Invalid("giờ đăng không đúng định dạng".into()))?;
    if t < now - Duration::minutes(1) {
        return Err(CoreError::Invalid("giờ đăng đã qua".into()));
    }
    if t > now + Duration::days(366) {
        return Err(CoreError::Invalid("giờ đăng xa quá 1 năm".into()));
    }
    Ok(to_iso(t.max(now)))
}

/// Hai dòng video `v` và `me` là cùng một nội dung: cùng dòng, hoặc cùng dung lượng và cùng thời lượng
/// (file đổi tên, chuyển thư mục, chép thêm bản, tải lại từ Drive). Hai video khác nhau trùng đúng từng byte
/// dung lượng và thời lượng gần như không xảy ra.
pub(crate) const SAME_CONTENT: &str = "(v.id = me.id OR (v.size_bytes = me.size_bytes
     AND (v.duration_ms IS NULL OR me.duration_ms IS NULL OR v.duration_ms = me.duration_ms)))";

/// Chống đăng trùng: video này (hoặc bản chép, đổi tên của nó) đã có bài khác chờ đăng, đang đăng, đã đăng hoặc cần xem lại trên nền tảng `p`?
/// Trả về trạng thái tìm thấy. Target `failed` không tính (chắc chắn chưa lên mạng xã hội, đăng lại được).
pub fn duplicate_on(
    conn: &Connection,
    video_id: &str,
    p: Platform,
    except_post: Option<&str>,
) -> Result<Option<Status>> {
    use rusqlite::OptionalExtension;
    let s: Option<String> = conn
        .query_row(
            &format!(
                "SELECT t.status FROM post_targets t JOIN posts p ON p.id = t.post_id
                 JOIN videos v ON v.id = p.video_id JOIN videos me ON me.id = ?1
                 WHERE {SAME_CONTENT} AND t.platform = ?2 AND p.id <> ?3
                   AND t.status IN ('scheduled', 'publishing', 'published', 'needs_review')
             ORDER BY CASE t.status WHEN 'published' THEN 0 WHEN 'publishing' THEN 1
                          WHEN 'needs_review' THEN 2 ELSE 3 END
                 LIMIT 1"
            ),
            (video_id, p.as_str(), except_post.unwrap_or("")),
            |r| r.get(0),
        )
        .optional()?;
    Ok(s.as_deref().and_then(Status::parse))
}

/// Câu báo trùng dùng chung cho đặt lịch, Tự xếp lịch và nhập Excel.
pub fn duplicate_message(p: Platform, s: Status) -> String {
    let what = match s {
        Status::Published => "đã đăng",
        Status::Publishing => "đang đăng",
        Status::NeedsReview => "có bài cần xem lại",
        _ => "đã có lịch đăng",
    };
    format!(
        "Video này {what} trên {} ở bài khác. Bỏ {} khỏi bài này hoặc hủy bài cũ để tránh đăng trùng",
        p.label(),
        p.label()
    )
}

/// Đặt lịch một bài nháp lên mọi nền tảng đã chọn. `at = None` là đăng ngay.
pub fn schedule(
    conn: &mut Connection,
    post_id: &str,
    at: Option<&str>,
    youtube_privacy: Option<&str>,
    now: OffsetDateTime,
) -> Result<Vec<String>> {
    let draft = compose::get(conn, post_id)?;
    if let Some(i) = draft.issues.iter().find(|i| i.level == Level::Error) {
        return Err(CoreError::Invalid(format!("bài còn lỗi: {}", i.message)));
    }
    let video = library::get_video(conn, &draft.video_id)?;
    if video.status != "ready" {
        return Err(CoreError::Invalid("không thấy file video trên máy".into()));
    }
    let when = match at {
        Some(a) => check_time(a, now)?,
        None => to_iso(now),
    };
    for &p in &draft.platforms {
        if let Some(st) = duplicate_on(conn, &draft.video_id, p, Some(post_id))? {
            return Err(CoreError::Invalid(duplicate_message(p, st)));
        }
    }
    let mut accs = Vec::new();
    for &p in &draft.platforms {
        let acc = accounts::enabled_for(conn, p)?
            .ok_or_else(|| CoreError::Invalid(format!("chưa kết nối tài khoản {}", p.label())))?;
        let format = video
            .compat
            .iter()
            .find(|c| c.platform == p)
            .map(|c| match c.format {
                Format::Reel => "reel",
                Format::Video => "video",
            })
            .unwrap_or("video");
        accs.push((p, acc, format));
    }
    let privacy = if draft.platforms.contains(&Platform::Youtube) {
        let p = youtube_privacy.unwrap_or("");
        if !PRIVACY.contains(&p) {
            return Err(CoreError::Invalid("chọn chế độ hiển thị YouTube".into()));
        }
        Some(p)
    } else {
        None
    };
    let title = compose::effective_title(&draft.caption, draft.youtube_title.as_deref());
    // Caption riêng từng nền tảng (Instagram giữ 5 hashtag đầu), lưu vào target lúc đặt lịch.
    let captions: Vec<String> = accs
        .iter()
        .map(|(p, _, _)| compose::caption_for(&draft.caption, *p))
        .collect();
    let rows: Vec<NewTarget<'_>> = accs
        .iter()
        .zip(&captions)
        .map(|((p, acc, format), caption)| NewTarget {
            account_id: &acc.id,
            platform: p.as_str(),
            format,
            title: (*p == Platform::Youtube)
                .then_some(title.as_deref())
                .flatten(),
            caption,
            privacy_status: (*p == Platform::Youtube).then_some(privacy).flatten(),
        })
        .collect();
    targets::schedule_post(conn, post_id, &when, &rows)
}

#[derive(Debug, Clone, Serialize)]
pub struct Item {
    pub target_id: String,
    pub post_id: String,
    pub video_file_name: String,
    pub platform: String,
    pub account_name: String,
    pub status: Status,
    pub scheduled_at: Option<String>,
    pub published_at: Option<String>,
    pub external_url: Option<String>,
    pub error_message: Option<String>,
    pub caption: String,
    pub title: Option<String>,
    /// Đã quá giờ hơn 15 phút mà chưa đăng: không tự đăng nữa, người dùng chọn giờ mới hoặc hủy.
    pub missed: bool,
}

/// Mọi target chưa xong và bài đăng trong 7 ngày gần nhất. Bài cần xử lý lên đầu.
pub fn list(conn: &Connection, now: OffsetDateTime) -> Result<Vec<Item>> {
    let since = to_iso(now - Duration::days(7));
    let mut st = conn.prepare(
        "SELECT t.id, t.post_id, v.file_name, t.platform, a.display_name, t.status, t.scheduled_at,
                t.published_at, t.external_url, t.last_error_message, COALESCE(t.caption, ''), t.title
         FROM post_targets t
         JOIN posts p ON p.id = t.post_id
         JOIN videos v ON v.id = p.video_id
         JOIN platform_accounts a ON a.id = t.platform_account_id
         WHERE t.status IN ('scheduled','publishing','failed','needs_review')
            OR (t.status = 'published' AND t.published_at >= ?1)
         ORDER BY CASE t.status WHEN 'needs_review' THEN 0 WHEN 'failed' THEN 1 WHEN 'publishing' THEN 2
                  WHEN 'scheduled' THEN 3 ELSE 4 END,
                  CASE WHEN t.status = 'published' THEN NULL ELSE t.scheduled_at END,
                  t.published_at DESC",
    )?;
    let late = now - LATE_LIMIT;
    let rows = st.query_map([&since], |r| {
        let status: String = r.get(5)?;
        let scheduled_at: Option<String> = r.get(6)?;
        Ok((
            Item {
                target_id: r.get(0)?,
                post_id: r.get(1)?,
                video_file_name: r.get(2)?,
                platform: r.get(3)?,
                account_name: r.get(4)?,
                status: Status::Draft,
                scheduled_at: scheduled_at.clone(),
                published_at: r.get(7)?,
                external_url: r.get(8)?,
                error_message: r.get(9)?,
                caption: r.get(10)?,
                title: r.get(11)?,
                missed: false,
            },
            status,
        ))
    })?;
    let mut out = Vec::new();
    for x in rows {
        let (mut item, status) = x?;
        item.status = Status::parse(&status).unwrap_or(Status::Draft);
        item.missed = item.status == Status::Scheduled
            && item
                .scheduled_at
                .as_deref()
                .and_then(parse_iso)
                .is_some_and(|t| t < late);
        out.push(item);
    }
    Ok(out)
}

fn status_of(conn: &Connection, id: &str) -> Result<Status> {
    let s: String = conn
        .query_row("SELECT status FROM post_targets WHERE id = ?1", [id], |r| {
            r.get(0)
        })
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => {
                CoreError::NotFound("bài trong hàng đợi".into())
            }
            e => e.into(),
        })?;
    Status::parse(&s).ok_or(CoreError::Conflict)
}

/// Hủy lịch cả bài, bài quay lại Soạn bài.
pub fn cancel(conn: &mut Connection, post_id: &str) -> Result<usize> {
    targets::unschedule_post(conn, post_id)
}

/// Đổi giờ (bài còn chờ hoặc lỡ giờ).
pub fn reschedule(
    conn: &mut Connection,
    target_id: &str,
    at: &str,
    now: OffsetDateTime,
) -> Result<()> {
    let when = check_time(at, now)?;
    targets::reschedule(conn, target_id, &when)
}

/// Đăng lại bài lỗi (`failed → scheduled`). `at = None` là đăng ngay.
pub fn retry(
    conn: &mut Connection,
    target_id: &str,
    at: Option<&str>,
    now: OffsetDateTime,
) -> Result<()> {
    let when = match at {
        Some(a) => check_time(a, now)?,
        None => to_iso(now),
    };
    targets::transition(
        conn,
        Transition {
            id: target_id,
            from: Status::Failed,
            to: Status::Scheduled,
            by: Actor::User,
            patch: targets::reset_columns(&when),
            reason: Some("người dùng cho đăng lại"),
        },
    )
}

/// Địa chỉ bài phải là https và đúng tên miền của nền tảng.
pub fn check_post_url(platform: &str, url: &str) -> Result<String> {
    let url = url.trim();
    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| CoreError::Invalid("địa chỉ phải bắt đầu bằng https://".into()))?;
    let host = rest
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    let host = host
        .strip_prefix("www.")
        .or_else(|| host.strip_prefix("m."))
        .unwrap_or(&host);
    let ok: &[&str] = match platform {
        "youtube" => &["youtube.com", "youtu.be"],
        "facebook" => &["facebook.com", "fb.watch"],
        "instagram" => &["instagram.com"],
        "threads" => &["threads.net", "threads.com"],
        _ => &[],
    };
    if url.len() > 500 || !ok.contains(&host) || rest.len() <= host.len() + 1 {
        return Err(CoreError::Invalid(format!(
            "địa chỉ không phải bài trên {platform}"
        )));
    }
    Ok(url.to_string())
}

/// Địa chỉ bài được phép mở trong trình duyệt: https, đúng tên miền của một trong bốn nền tảng, không có khoảng trắng.
pub fn check_open_url(url: &str) -> Result<String> {
    if url
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || c == '"')
    {
        return Err(CoreError::Invalid("địa chỉ không hợp lệ".into()));
    }
    ["youtube", "facebook", "instagram", "threads"]
        .iter()
        .find_map(|p| check_post_url(p, url).ok())
        .ok_or_else(|| {
            CoreError::Invalid("chỉ mở được bài trên Facebook, Instagram, Threads, YouTube".into())
        })
}

/// Bài cần xem lại: người dùng đã kiểm trên nền tảng và thấy bài ĐÃ lên → dán địa chỉ bài.
pub fn review_published(conn: &mut Connection, target_id: &str, url: &str) -> Result<()> {
    let platform: String = conn
        .query_row(
            "SELECT platform FROM post_targets WHERE id = ?1",
            [target_id],
            |r| r.get(0),
        )
        .map_err(|_| CoreError::NotFound("bài trong hàng đợi".into()))?;
    let url = check_post_url(&platform, url)?;
    targets::transition(
        conn,
        Transition {
            id: target_id,
            from: Status::NeedsReview,
            to: Status::Published,
            by: Actor::User,
            patch: vec![
                (Column::ExternalPostId, Some(url.clone())),
                (Column::ExternalUrl, Some(url)),
                (Column::PublishedAt, Some(now_iso())),
                (Column::LockedAt, None),
            ],
            reason: Some("người dùng xác nhận bài đã lên"),
        },
    )
}

/// Bài cần xem lại: người dùng đã kiểm và chắc chắn bài CHƯA lên → cho đăng lại.
pub fn review_not_published(
    conn: &mut Connection,
    target_id: &str,
    at: Option<&str>,
    now: OffsetDateTime,
) -> Result<()> {
    if status_of(conn, target_id)? != Status::NeedsReview {
        return Err(CoreError::Conflict);
    }
    let when = match at {
        Some(a) => check_time(a, now)?,
        None => to_iso(now),
    };
    targets::transition(
        conn,
        Transition {
            id: target_id,
            from: Status::NeedsReview,
            to: Status::Scheduled,
            by: Actor::User,
            patch: targets::reset_columns(&when),
            reason: Some("người dùng xác nhận chưa có bài trên nền tảng"),
        },
    )
}

pub fn paused(conn: &Connection) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT publishing_paused FROM settings WHERE id = 1",
        [],
        |r| r.get::<_, i64>(0),
    )? == 1)
}

/// Tạm dừng: bài đang gửi dở được làm nốt, bài chưa tới lượt giữ nguyên trong hàng đợi.
pub fn set_paused(conn: &Connection, on: bool) -> Result<bool> {
    conn.execute(
        "UPDATE settings SET publishing_paused = ?1, updated_at = ?2 WHERE id = 1",
        (on as i64, now_iso()),
    )?;
    audit::write(
        conn,
        AuditEntry {
            actor: Actor::User,
            action: if on {
                "publishing.paused"
            } else {
                "publishing.resumed"
            },
            entity_type: "settings",
            entity_id: None,
            before: None,
            after: None,
            reason: None,
        },
    )?;
    Ok(on)
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::datetime;

    #[test]
    fn time_window() {
        let now = datetime!(2026-12-07 01:00 UTC);
        assert!(check_time("2026-12-07T00:58:00Z", now).is_err());
        assert_eq!(
            check_time("2026-12-07T00:59:30Z", now).unwrap(),
            "2026-12-07T01:00:00Z"
        );
        assert!(check_time("2027-12-09T00:00:00Z", now).is_err());
        assert!(check_time("nope", now).is_err());
    }

    #[test]
    fn post_urls() {
        assert!(check_post_url("youtube", "https://www.youtube.com/shorts/abc").is_ok());
        assert!(check_post_url("youtube", "https://youtu.be/abc").is_ok());
        assert!(check_post_url("youtube", "http://youtu.be/abc").is_err());
        assert!(check_post_url("youtube", "https://youtube.com.evil.vn/abc").is_err());
        assert!(check_post_url("youtube", "https://youtube.com/").is_err());
        assert!(check_post_url("threads", "https://www.threads.com/@a/post/x").is_ok());
        assert!(check_open_url("https://youtu.be/abc").is_ok());
        assert!(check_open_url("https://www.facebook.com/reel/1").is_ok());
        assert!(check_open_url("https://evil.com/x").is_err());
        assert!(check_open_url("file:///C:/x").is_err());
        assert!(check_open_url("https://youtu.be/a b").is_err());
        assert!(check_open_url("https://youtube.com.evil.com/x").is_err());
        assert!(check_post_url("instagram", "https://facebook.com/x").is_err());
    }
}
