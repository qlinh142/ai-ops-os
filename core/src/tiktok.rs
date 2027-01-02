//! TikTok ở chế độ gửi vào hộp thư: tài khoản (một dòng trong settings), ghi từng lần gửi, chống gửi trùng và
//! giới hạn 5 video chờ trong 24 giờ của TikTok. Gọi mạng nằm ở `platforms::tiktok`; module này chỉ đụng DB.
//! Không dùng `post_targets`: gửi vào hộp thư chưa phải là đăng (người dùng tự bấm Đăng trong TikTok).

use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;
use time::{Duration, OffsetDateTime};

use crate::clock::{parse_iso, to_iso};
use crate::{CoreError, Result};

/// Khóa trong Windows Credential Manager cho token TikTok của một tài khoản.
pub fn credential_key(open_id: &str) -> String {
    format!("content-publisher/tiktok/{open_id}")
}

/// TikTok cho tối đa 5 video chờ trong hộp thư mỗi 24 giờ.
pub const MAX_PENDING_PER_DAY: i64 = 5;
/// Lần gửi kẹt ở "đang tải" lâu hơn chừng này (phần mềm bị tắt giữa chừng) coi như lỗi, gửi lại được.
const STALE_UPLOAD_MIN: i64 = 45;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Account {
    pub open_id: String,
    pub name: String,
    pub connected_at: String,
}

pub fn account(conn: &Connection) -> Result<Option<Account>> {
    let row: (Option<String>, Option<String>, Option<String>) = conn.query_row(
        "SELECT tiktok_open_id, tiktok_name, tiktok_connected_at FROM settings WHERE id = 1",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    Ok(match row {
        (Some(open_id), name, Some(connected_at)) if !open_id.is_empty() => Some(Account {
            open_id,
            name: name.unwrap_or_default(),
            connected_at,
        }),
        _ => None,
    })
}

pub fn set_account(
    conn: &Connection,
    open_id: &str,
    name: &str,
    now: OffsetDateTime,
) -> Result<()> {
    if open_id.is_empty() || open_id.len() > 200 {
        return Err(CoreError::Invalid(
            "mã tài khoản TikTok không hợp lệ".into(),
        ));
    }
    let name: String = name.trim().chars().take(200).collect();
    conn.execute(
        "UPDATE settings SET tiktok_open_id = ?1, tiktok_name = ?2, tiktok_connected_at = ?3 WHERE id = 1",
        (open_id, name, to_iso(now)),
    )?;
    Ok(())
}

pub fn clear_account(conn: &Connection) -> Result<Option<String>> {
    let old = account(conn)?.map(|a| a.open_id);
    conn.execute(
        "UPDATE settings SET tiktok_open_id = NULL, tiktok_name = NULL, tiktok_connected_at = NULL WHERE id = 1",
        [],
    )?;
    Ok(old)
}

/// Những gì cần để tải một video lên hộp thư TikTok.
#[derive(Debug, Clone)]
pub struct SendJob {
    pub send_id: String,
    pub open_id: String,
    pub video_path: String,
    pub video_size: u64,
    pub caption: String,
    /// Thời lượng video (ms), để so với giới hạn đăng thẳng của kênh.
    pub duration_ms: Option<i64>,
}

fn expire_stale(conn: &Connection, now: OffsetDateTime) -> Result<()> {
    let cutoff = to_iso(now - Duration::minutes(STALE_UPLOAD_MIN));
    conn.execute(
        "UPDATE tiktok_sends SET status = 'failed', error = 'Phần mềm bị tắt khi đang gửi.', updated_at = ?2
         WHERE status = 'uploading' AND updated_at < ?1",
        (&cutoff, to_iso(now)),
    )?;
    Ok(())
}

/// Lúc mở phần mềm: không lần gửi nào còn chạy được, nên mọi dòng "đang tải" coi là lỗi để gửi lại ngay.
pub fn fail_interrupted(conn: &Connection, now: OffsetDateTime) -> Result<usize> {
    Ok(conn.execute(
        "UPDATE tiktok_sends SET status = 'failed', error = 'Phần mềm bị tắt khi đang gửi. Bấm Gửi lại vào TikTok.', updated_at = ?1
         WHERE status = 'uploading'",
        [to_iso(now)],
    )?)
}

/// Bắt đầu gửi video của bài `post_id`: kiểm tài khoản, chống gửi trùng (cùng video hoặc bản chép cùng nội dung
/// đã gửi hoặc đang gửi), giới hạn 24 giờ; ghi dòng "uploading". Lỗi thì không ghi gì.
/// Đích của một lần gửi: hộp thư TikTok (nháp) hoặc đăng thẳng lên kênh.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Inbox,
    Direct,
}

impl Mode {
    pub fn as_str(self) -> &'static str {
        match self {
            Mode::Inbox => "inbox",
            Mode::Direct => "direct",
        }
    }
}

pub fn begin_send(conn: &Connection, post_id: &str, now: OffsetDateTime) -> Result<SendJob> {
    begin_send_mode(conn, post_id, now, Mode::Inbox)
}

/// Mở một lần gửi. Chống trùng như nhau cho cả hai đích: video (hoặc bản chép cùng nội dung) đang gửi, đã vào
/// hộp thư hay đã đăng thì không gửi nữa. Giới hạn 5 video chờ mỗi 24 giờ chỉ áp cho hộp thư.
pub fn begin_send_mode(
    conn: &Connection,
    post_id: &str,
    now: OffsetDateTime,
    mode: Mode,
) -> Result<SendJob> {
    begin(conn, post_id, now, mode, false, None)
}

/// 0.0.56: người dùng bấm "Gửi lại vào TikTok" và đã xác nhận, cho bài đã vào hộp thư hoặc đã đăng (vd. video
/// lỗi bên TikTok). Vẫn chặn khi video đang gửi, vẫn giữ giới hạn 24 giờ. Chế độ tự động không dùng hàm này.
pub fn begin_send_again(conn: &Connection, post_id: &str, now: OffsetDateTime) -> Result<SendJob> {
    begin(conn, post_id, now, Mode::Inbox, true, None)
}

/// 0.0.57: gửi lại bài vào hộp thư TikTok bằng video khác (người dùng dán link video mới, vd. bản xuất lại
/// H.264). Caption vẫn của bài. Chỉ gửi TikTok, không đổi video hay trạng thái của bài trên các nền tảng khác.
pub fn begin_send_video(
    conn: &Connection,
    post_id: &str,
    video_id: &str,
    now: OffsetDateTime,
) -> Result<SendJob> {
    begin(conn, post_id, now, Mode::Inbox, true, Some(video_id))
}

fn begin(
    conn: &Connection,
    post_id: &str,
    now: OffsetDateTime,
    mode: Mode,
    again: bool,
    video: Option<&str>,
) -> Result<SendJob> {
    let acc = account(conn)?.ok_or_else(|| {
        CoreError::Invalid("chưa kết nối TikTok (vào Tài khoản → Kết nối TikTok)".into())
    })?;
    expire_stale(conn, now)?;
    #[allow(clippy::type_complexity)]
    let (video_id, path, size, caption, status, duration_ms): (
        String,
        String,
        i64,
        String,
        String,
        Option<i64>,
    ) = conn
        .query_row(
            "SELECT v.id, v.source_path, v.size_bytes, p.base_caption, v.status, v.duration_ms
             FROM posts p JOIN videos v ON v.id = COALESCE(?2, p.video_id) WHERE p.id = ?1",
            rusqlite::params![post_id, video],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            },
        )
        .optional()?
        .ok_or_else(|| CoreError::NotFound("bài".into()))?;
    if status != "ready" {
        return Err(CoreError::Invalid(
            "không thấy file video trên máy (quét lại Kho video)".into(),
        ));
    }
    if let Some(problem) = crate::mp4info::tiktok_problem(std::path::Path::new(&path)) {
        return Err(CoreError::Invalid(problem));
    }
    let dup: Option<String> = conn
        .query_row(
            &format!(
                "SELECT s.status FROM tiktok_sends s JOIN videos v ON v.id = s.video_id JOIN videos me ON me.id = ?1
                 WHERE {} AND s.status IN ('uploading', 'sent', 'posted') ORDER BY s.created_at DESC LIMIT 1",
                crate::queue::SAME_CONTENT
            ),
            [&video_id],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(s) = dup.filter(|s| !again || s == "uploading") {
        let what = match s.as_str() {
            "uploading" => "đang được gửi",
            "posted" => "đã đăng trên TikTok",
            _ => "đã nằm trong hộp thư TikTok",
        };
        return Err(CoreError::Invalid(format!(
            "video này {what}, không gửi lại để tránh trùng"
        )));
    }
    let since = to_iso(now - Duration::hours(24));
    let pending: i64 = conn.query_row(
        "SELECT COUNT(*) FROM tiktok_sends WHERE mode = 'inbox' AND status IN ('uploading', 'sent') AND created_at >= ?1",
        [&since],
        |r| r.get(0),
    )?;
    if mode == Mode::Inbox && pending >= MAX_PENDING_PER_DAY {
        return Err(CoreError::Invalid(format!(
            "TikTok chỉ cho {MAX_PENDING_PER_DAY} video chờ trong hộp thư mỗi 24 giờ; mở TikTok đăng bớt rồi gửi tiếp"
        )));
    }
    let id = crate::db::new_id();
    let ts = to_iso(now);
    conn.execute(
        "INSERT INTO tiktok_sends (id, video_id, post_id, status, created_at, updated_at, mode)
         VALUES (?1, ?2, ?3, 'uploading', ?4, ?4, ?5)",
        (&id, &video_id, post_id, &ts, mode.as_str()),
    )?;
    Ok(SendJob {
        send_id: id,
        open_id: acc.open_id,
        video_path: path,
        video_size: size as u64,
        caption,
        duration_ms,
    })
}

/// Kết quả tải: Ok(publish_id) → "sent"; Err(lý do) → "failed" (gửi lại được, TikTok chưa nhận video).
pub fn finish_send(
    conn: &Connection,
    send_id: &str,
    result: std::result::Result<&str, &str>,
    now: OffsetDateTime,
) -> Result<()> {
    let ts = to_iso(now);
    let n = match result {
        Ok(publish_id) => conn.execute(
            "UPDATE tiktok_sends SET status = 'sent', publish_id = ?2, error = NULL, updated_at = ?3
             WHERE id = ?1 AND status = 'uploading'",
            (send_id, publish_id, &ts),
        )?,
        Err(msg) => conn.execute(
            "UPDATE tiktok_sends SET status = 'failed', error = ?2, updated_at = ?3
             WHERE id = ?1 AND status = 'uploading'",
            (send_id, msg.chars().take(500).collect::<String>(), &ts),
        )?,
    };
    if n == 0 {
        return Err(CoreError::Conflict);
    }
    Ok(())
}

/// Ghi tiến độ tải lên (dùng cột `error` khi còn 'uploading'; `finish_send` ghi đè khi xong). Chỉ để hiển thị.
pub fn set_progress(conn: &Connection, send_id: &str, text: &str) -> Result<()> {
    conn.execute(
        "UPDATE tiktok_sends SET error = ?2 WHERE id = ?1 AND status = 'uploading'",
        (send_id, text.chars().take(300).collect::<String>()),
    )?;
    Ok(())
}

/// Cập nhật theo trạng thái TikTok trả về (chỉ cho dòng "sent"): đã đăng, hoặc TikTok báo lỗi sau khi nhận.
pub fn mark_status(
    conn: &Connection,
    send_id: &str,
    posted: bool,
    error: Option<&str>,
    now: OffsetDateTime,
) -> Result<()> {
    let ts = to_iso(now);
    if posted {
        conn.execute(
            "UPDATE tiktok_sends SET status = 'posted', updated_at = ?2 WHERE id = ?1 AND status = 'sent'",
            (send_id, &ts),
        )?;
    } else if let Some(e) = error {
        conn.execute(
            "UPDATE tiktok_sends SET status = 'failed', error = ?2, updated_at = ?3 WHERE id = ?1 AND status = 'sent'",
            (send_id, e, &ts),
        )?;
    }
    Ok(())
}

/// Lần gửi mới nhất của mỗi bài, để hiện trên thẻ bài.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct SendView {
    pub id: String,
    pub post_id: String,
    pub status: String,
    pub error: Option<String>,
    pub publish_id: Option<String>,
    pub updated_at: String,
    /// "inbox" hoặc "direct".
    pub mode: String,
}

pub fn latest_sends(conn: &Connection) -> Result<Vec<SendView>> {
    let mut st = conn.prepare(
        "SELECT s.id, s.post_id, s.status, s.error, s.publish_id, s.updated_at, s.mode FROM tiktok_sends s
         WHERE s.post_id IS NOT NULL AND s.rowid = (
           SELECT x.rowid FROM tiktok_sends x WHERE x.post_id = s.post_id
           ORDER BY x.created_at DESC, x.rowid DESC LIMIT 1)
         ORDER BY s.updated_at DESC LIMIT 500",
    )?;
    let out = st
        .query_map([], |r| {
            Ok(SendView {
                id: r.get(0)?,
                post_id: r.get(1)?,
                status: r.get(2)?,
                error: r.get(3)?,
                publish_id: r.get(4)?,
                updated_at: r.get(5)?,
                mode: r.get(6)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(out)
}

/// Chữ đầu mọi ghi chú TikTok phần mềm ghi vào cột "Ghi chú" của Sheet. Ô trống hoặc bắt đầu bằng chữ này thì
/// phần mềm được ghi đè; ô người dùng tự viết thì giữ nguyên.
pub const NOTE_PREFIX: &str = "TikTok";

/// 0.0.56: ghi chú TikTok cho dòng trong Sheet, theo lần gửi mới nhất của video (hoặc bản chép cùng nội dung).
/// `wants`: dòng "Đăng ngay" có gửi TikTok; khi chưa gửi lần nào, báo trước nếu video TikTok không nhận.
pub fn sheet_note(conn: &Connection, video_id: &str, wants: bool) -> Result<Option<String>> {
    let last: Option<(String, Option<String>, String)> = conn
        .query_row(
            &format!(
                "SELECT s.status, s.error, s.mode FROM tiktok_sends s JOIN videos v ON v.id = s.video_id
                 JOIN videos me ON me.id = ?1
                 WHERE ({}) OR s.post_id IN (SELECT id FROM posts WHERE video_id = ?1)
                 ORDER BY s.created_at DESC, s.rowid DESC LIMIT 1",
                crate::queue::SAME_CONTENT
            ),
            [video_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let note = match last {
        Some((status, error, mode)) => match status.as_str() {
            "uploading" => "TikTok: đang gửi".to_string(),
            "sent" if mode == "direct" => "TikTok: đã đăng thẳng, TikTok đang xử lý".to_string(),
            "sent" => "TikTok: đã vào hộp thư, mở app TikTok thêm caption rồi đăng".to_string(),
            "posted" => "TikTok: đã đăng".to_string(),
            _ => {
                let why = error.unwrap_or_else(|| "không rõ lý do".into());
                let why: String = why.chars().take(200).collect();
                format!("TikTok lỗi: {why}. Sửa xong bấm Gửi lại vào TikTok trong phần mềm")
            }
        },
        None if wants => {
            let path: Option<String> = conn
                .query_row(
                    "SELECT source_path FROM videos WHERE id = ?1",
                    [video_id],
                    |r| r.get(0),
                )
                .optional()?;
            match path.and_then(|p| crate::mp4info::tiktok_problem(std::path::Path::new(&p))) {
                Some(problem) => format!("TikTok: chưa gửi, {problem}"),
                None => return Ok(None),
            }
        }
        None => return Ok(None),
    };
    Ok(Some(note))
}

/// Các lần gửi đã vào hộp thư trong 7 ngày qua, để hỏi TikTok xem người dùng đã đăng chưa.
pub fn open_sends(conn: &Connection, now: OffsetDateTime) -> Result<Vec<(String, String)>> {
    let since = to_iso(now - Duration::days(7));
    let mut st = conn.prepare(
        "SELECT id, publish_id FROM tiktok_sends WHERE status = 'sent' AND publish_id IS NOT NULL AND created_at >= ?1",
    )?;
    let out = st
        .query_map([since], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(out)
}

/// Chế độ tự động có được gửi video này vào hộp thư TikTok không: đã kết nối TikTok và video (hoặc bản chép
/// cùng nội dung) chưa từng được gửi, kể cả lần gửi lỗi. Lần lỗi không tự gửi lại; người dùng bấm "Gửi vào TikTok".
pub fn auto_ready(conn: &Connection, video_id: &str) -> Result<bool> {
    if account(conn)?.is_none() {
        return Ok(false);
    }
    let sent: i64 = conn.query_row(
        &format!(
            "SELECT COUNT(*) FROM tiktok_sends s JOIN videos v ON v.id = s.video_id JOIN videos me ON me.id = ?1
             WHERE {}",
            crate::queue::SAME_CONTENT
        ),
        [video_id],
        |r| r.get(0),
    )?;
    Ok(sent == 0)
}

/// Ngày giờ (UTC) của lần gửi; dùng cho test.
pub fn created_at(conn: &Connection, send_id: &str) -> Result<Option<OffsetDateTime>> {
    let s: Option<String> = conn
        .query_row(
            "SELECT created_at FROM tiktok_sends WHERE id = ?1",
            [send_id],
            |r| r.get(0),
        )
        .optional()?;
    Ok(s.as_deref().and_then(parse_iso))
}

/// Đường dẫn file video của bài (để mở xem trước khi đăng thẳng). Chỉ trả khi file còn trên máy.
pub fn post_video_path(conn: &Connection, post_id: &str) -> Result<String> {
    let (path, status): (String, String) = conn
        .query_row(
            "SELECT v.source_path, v.status FROM posts p JOIN videos v ON v.id = p.video_id WHERE p.id = ?1",
            [post_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or_else(|| CoreError::NotFound("bài".into()))?;
    if status != "ready" {
        return Err(CoreError::Invalid(
            "không thấy file video trên máy (quét lại Kho video)".into(),
        ));
    }
    Ok(path)
}
