//! Soạn bài (P-020): bài nháp gồm một video, caption dùng chung mọi nền tảng (PRODUCT_SPEC P-014),
//! tiêu đề YouTube và danh sách nền tảng muốn đăng. Kiểm theo luật từng nền tảng trong
//! `shared/platform-limits.json` (ADR-B-09), không hard-code giới hạn ở đây.
//!
//! Bài nháp được lưu cả khi còn lỗi để người dùng sửa dần; bước đặt lịch (0.0.4) mới chặn bài còn lỗi.
//! Bài đã có target khác `draft` (đã đặt lịch, đang đăng, đã đăng) thì không sửa, không xóa ở đây.

use std::collections::BTreeSet;

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::audit::{self, Actor, AuditEntry};
use crate::clock::{now_iso, parse_iso, to_iso};
use crate::compat::{CompatStatus, Platform};
use crate::db::new_id;
use crate::library::{self, Video};
use crate::limits;
use crate::{CoreError, Result};

/// Chặn dữ liệu bất thường từ giao diện hoặc Excel (không phải luật nền tảng).
pub const CAPTION_INPUT_MAX: usize = 20_000;
pub const TITLE_INPUT_MAX: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Error,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Issue {
    pub platform: Option<Platform>,
    pub level: Level,
    pub message: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Counts {
    pub chars: usize,
    pub hashtags: usize,
    pub links: usize,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DraftInput {
    pub video_id: String,
    pub caption: String,
    pub youtube_title: Option<String>,
    pub platforms: Vec<Platform>,
    /// ISO-8601 UTC, tùy chọn.
    pub planned_at: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Draft {
    pub id: String,
    pub video_id: String,
    pub video_file_name: String,
    pub caption: String,
    pub youtube_title: Option<String>,
    pub platforms: Vec<Platform>,
    pub source: String,
    pub planned_at: Option<String>,
    pub updated_at: String,
    pub counts: Counts,
    pub issues: Vec<Issue>,
}

fn is_tag_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Đếm ký tự (điểm mã Unicode), hashtag (`#` đứng đầu hoặc sau khoảng trắng, theo sau là chữ/số/_)
/// và link (`http://`, `https://`, `www.`).
pub fn counts(caption: &str) -> Counts {
    let chars: Vec<char> = caption.chars().collect();
    let mut hashtags = 0;
    for (i, c) in chars.iter().enumerate() {
        let starts = i == 0 || chars[i - 1].is_whitespace();
        if *c == '#' && starts && chars.get(i + 1).is_some_and(|n| is_tag_char(*n)) {
            hashtags += 1;
        }
    }
    let lower = caption.to_lowercase();
    let mut links = 0;
    for word in lower.split_whitespace() {
        if word.contains("http://") || word.contains("https://") || word.starts_with("www.") {
            links += 1;
        }
    }
    Counts {
        chars: chars.len(),
        hashtags,
        links,
    }
}

/// Vị trí (theo ký tự) và độ dài các hashtag trong caption, cùng luật đếm với `counts`.
fn hashtag_spans(chars: &[char]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let starts = i == 0 || chars[i - 1].is_whitespace();
        if chars[i] == '#' && starts && chars.get(i + 1).is_some_and(|n| is_tag_char(*n)) {
            let mut j = i + 1;
            while j < chars.len() && is_tag_char(chars[j]) {
                j += 1;
            }
            out.push((i, j - i));
            i = j;
        } else {
            i += 1;
        }
    }
    out
}

/// Caption gửi cho từng nền tảng (P-014, đã chốt 06/12: một caption chung, phần mềm tự chuyển).
/// Instagram: giữ `max_hashtags` hashtag đầu, bỏ các hashtag sau (cả khoảng trắng đứng trước nó).
/// Nền tảng khác: giữ nguyên.
pub fn caption_for(caption: &str, platform: Platform) -> String {
    if platform != Platform::Instagram {
        return caption.to_string();
    }
    let max = limits::get().instagram.max_hashtags as usize;
    let chars: Vec<char> = caption.chars().collect();
    let spans = hashtag_spans(&chars);
    if spans.len() <= max {
        return caption.to_string();
    }
    let mut drop = vec![false; chars.len()];
    for &(start, len) in &spans[max..] {
        // Bỏ cả khoảng trắng ngang đứng ngay trước (giữ xuống dòng).
        let mut s = start;
        while s > 0 && (chars[s - 1] == ' ' || chars[s - 1] == '\t') {
            s -= 1;
        }
        for d in drop.iter_mut().take(start + len).skip(s) {
            *d = true;
        }
    }
    let out: String = chars
        .iter()
        .zip(drop)
        .filter(|(_, d)| !d)
        .map(|(c, _)| *c)
        .collect();
    // Dòng chỉ còn khoảng trắng (toàn hashtag bị bỏ) thì xóa khoảng trắng; bỏ dòng trống thừa ở cuối.
    let lines: Vec<&str> = out
        .lines()
        .map(|l| if l.trim().is_empty() { "" } else { l })
        .collect();
    lines.join("\n").trim_end().to_string()
}

/// Dòng nối bài chính Threads với phần bình luận bên dưới.
pub const THREADS_MORE: &str = "(tiếp ở bình luận 👇)";
/// Phần nội dung tối thiểu còn lại ở bài chính Threads sau khi chừa chỗ cho hashtag.
const THREADS_MIN_HEAD: usize = 80;
/// Chân bài sau hashtag cuối dài tối đa chừng này thì giữ ở bài chính Threads.
const THREADS_FOOTER_MAX: usize = 200;

/// Cắt `text` thành đoạn đầu dài tối đa `max` ký tự, ưu tiên cắt ở cuối câu, rồi ở khoảng trắng,
/// cuối cùng mới cắt cứng. Trả (đầu, phần còn lại), cả hai đã bỏ khoảng trắng hai đầu.
fn cut_at_sentence(text: &str, max: usize) -> (String, String) {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max {
        return (text.trim().to_string(), String::new());
    }
    let window = &chars[..max];
    // Vị trí ngay sau dấu kết câu (theo sau là khoảng trắng) hoặc xuống dòng.
    let sentence = (1..=max).rev().find(|&i| {
        let c = window[i - 1];
        let next_space = chars.get(i).is_none_or(|n| n.is_whitespace());
        c == '\n' || (matches!(c, '.' | '!' | '?' | '…') && next_space)
    });
    let cut = match sentence {
        Some(i) if i >= max / 3 => i,
        _ => (1..=max)
            .rev()
            .find(|&i| chars[i].is_whitespace())
            .filter(|&i| i >= max / 3)
            .unwrap_or(max),
    };
    let head: String = chars[..cut].iter().collect();
    let rest: String = chars[cut..].iter().collect();
    (head.trim().to_string(), rest.trim().to_string())
}

/// Chia caption cho Threads (giới hạn `text_max_chars` mỗi bài).
/// Vừa giới hạn: một phần, giữ nguyên. Dài hơn: bài chính gồm phần đầu nội dung (cắt ở cuối câu),
/// dòng "(tiếp ở bình luận 👇)", toàn bộ hashtag và chân bài ngắn sau hashtag (giữ nguyên);
/// phần nội dung còn lại vào các bình luận nối tiếp.
/// Trả None khi hashtag quá dài, không còn chỗ cho nội dung ở bài chính.
pub fn threads_parts(caption: &str) -> Option<Vec<String>> {
    let max = limits::get().threads.text_max_chars as usize;
    let caption = caption.trim();
    if caption.chars().count() <= max {
        return Some(vec![caption.to_string()]);
    }
    let all: Vec<char> = caption.chars().collect();
    // Chân bài: các dòng sau dòng chứa hashtag cuối (ví dụ "Nội dung hợp tác…", cảnh báo rượu bia).
    // Giữ ở bài chính cùng hashtag nếu ngắn, vì thường là câu bắt buộc phải hiện cùng bài.
    let footer_start = hashtag_spans(&all).last().and_then(|&(s, l)| {
        let nl = all[s + l..].iter().position(|c| *c == '\n')? + s + l + 1;
        let f: String = all[nl..].iter().collect();
        let f = f.trim();
        let ok = !f.is_empty() && f.chars().count() <= THREADS_FOOTER_MAX && !f.contains('#');
        ok.then_some(nl)
    });
    let footer: String = footer_start
        .map(|n| all[n..].iter().collect::<String>().trim().to_string())
        .unwrap_or_default();
    let chars: Vec<char> = all[..footer_start.unwrap_or(all.len())].to_vec();
    let spans = hashtag_spans(&chars);
    let tags: Vec<String> = spans
        .iter()
        .map(|&(s, l)| chars[s..s + l].iter().collect())
        .collect();
    let mut drop = vec![false; chars.len()];
    for &(start, len) in &spans {
        for d in drop.iter_mut().skip(start).take(len) {
            *d = true;
        }
    }
    let body: String = chars
        .iter()
        .zip(drop)
        .filter(|(_, d)| !d)
        .map(|(c, _)| *c)
        .collect();
    // Bỏ dòng chỉ còn khoảng trắng và khoảng trắng thừa cuối dòng sau khi rút hashtag.
    let mut body_lines: Vec<String> = Vec::new();
    for line in body.lines() {
        let l = line.trim_end();
        if l.trim().is_empty() && body_lines.last().is_none_or(|p| p.is_empty()) {
            continue;
        }
        body_lines.push(if l.trim().is_empty() {
            String::new()
        } else {
            l.to_string()
        });
    }
    let body = body_lines.join("\n").trim().to_string();
    let mut tail = format!("\n\n{THREADS_MORE}");
    if !tags.is_empty() {
        tail.push_str("\n\n");
        tail.push_str(&tags.join(" "));
    }
    if !footer.is_empty() {
        tail.push('\n');
        tail.push_str(&footer);
    }
    let budget = max.checked_sub(tail.chars().count())?;
    if budget < THREADS_MIN_HEAD {
        return None;
    }
    let (head, mut rest) = cut_at_sentence(&body, budget);
    let mut parts = vec![format!("{head}{tail}")];
    while !rest.is_empty() {
        let (h, r) = cut_at_sentence(&rest, max);
        parts.push(h);
        rest = r;
    }
    Some(parts)
}

/// Hashtag bị bỏ khi đăng Instagram (để báo trước cho người dùng).
pub fn instagram_dropped_hashtags(caption: &str) -> Vec<String> {
    let max = limits::get().instagram.max_hashtags as usize;
    let chars: Vec<char> = caption.chars().collect();
    hashtag_spans(&chars)
        .into_iter()
        .skip(max)
        .map(|(s, l)| chars[s..s + l].iter().collect())
        .collect()
}

fn warn(platform: Option<Platform>, message: String) -> Issue {
    Issue {
        platform,
        level: Level::Warning,
        message,
    }
}

fn err(platform: Option<Platform>, message: String) -> Issue {
    Issue {
        platform,
        level: Level::Error,
        message,
    }
}

/// Tiêu đề YouTube tự lấy từ dòng đầu caption khi người dùng để trống (PRODUCT_SPEC P-014):
/// bỏ dấu < >, gộp khoảng trắng, dài quá giới hạn thì cắt và thêm "…". Trả None nếu caption trống.
pub fn suggest_title(caption: &str) -> Option<String> {
    let line = caption.lines().find(|l| !l.trim().is_empty())?;
    let clean: String = line
        .replace(['<', '>'], "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if clean.is_empty() {
        return None;
    }
    let max = limits::get().youtube.title_max_chars as usize;
    if clean.chars().count() <= max {
        return Some(clean);
    }
    let cut: String = clean.chars().take(max.saturating_sub(1)).collect();
    Some(format!("{}…", cut.trim_end()))
}

/// Tiêu đề sẽ dùng: tiêu đề người dùng ghi, nếu trống thì dòng đầu caption.
pub fn effective_title(caption: &str, youtube_title: Option<&str>) -> Option<String> {
    match youtube_title.map(str::trim).filter(|t| !t.is_empty()) {
        Some(t) => Some(t.to_string()),
        None => suggest_title(caption),
    }
}

/// Kiểm một bài theo luật nền tảng và độ hợp của video. Không đụng DB.
pub fn validate(
    caption: &str,
    youtube_title: Option<&str>,
    platforms: &[Platform],
    video: Option<&Video>,
) -> Vec<Issue> {
    let l = limits::get();
    let c = counts(caption);
    let mut out = Vec::new();
    if platforms.is_empty() {
        out.push(err(None, "Chưa chọn nền tảng nào.".into()));
    }
    if caption.trim().is_empty() {
        out.push(err(None, "Caption đang trống.".into()));
    }
    for &p in platforms {
        let some = Some(p);
        match p {
            Platform::Facebook => {}
            Platform::Instagram => {
                let ig = &l.instagram;
                // Kiểm theo caption thật sự gửi Instagram (đã bỏ hashtag thừa).
                let ig_chars = caption_for(caption, Platform::Instagram).chars().count();
                if ig_chars > ig.caption_max_chars as usize {
                    out.push(err(
                        some,
                        format!(
                            "Caption dài {} ký tự, Instagram chỉ nhận tối đa {}.",
                            ig_chars, ig.caption_max_chars
                        ),
                    ));
                }
                if c.hashtags > ig.max_hashtags as usize {
                    let dropped = instagram_dropped_hashtags(caption);
                    out.push(warn(
                        some,
                        format!(
                            "Có {} hashtag, Instagram chỉ nhận {}: khi đăng Instagram phần mềm giữ {} hashtag đầu, bỏ {}. Nền tảng khác vẫn đủ. Muốn giữ hashtag nào thì đưa lên trước.",
                            c.hashtags,
                            ig.max_hashtags,
                            ig.max_hashtags,
                            dropped.join(" ")
                        ),
                    ));
                }
            }
            Platform::Threads => {
                let th = &l.threads;
                if c.chars > th.text_max_chars as usize {
                    match threads_parts(caption) {
                        Some(parts) => out.push(warn(
                            some,
                            format!(
                                "Caption dài {} ký tự, Threads nhận tối đa {} mỗi bài: bài chính đăng phần đầu kèm toàn bộ hashtag, phần còn lại đăng thành {} bình luận ngay dưới bài.",
                                c.chars,
                                th.text_max_chars,
                                parts.len() - 1
                            ),
                        )),
                        None => out.push(err(
                            some,
                            format!(
                                "Hashtag quá dài, bài chính Threads (tối đa {} ký tự) không còn chỗ cho nội dung. Bớt hashtag rồi thử lại.",
                                th.text_max_chars
                            ),
                        )),
                    }
                }
                if c.links > th.max_links as usize {
                    out.push(err(
                        some,
                        format!(
                            "Có {} link, Threads chỉ nhận tối đa {}.",
                            c.links, th.max_links
                        ),
                    ));
                }
            }
            Platform::Youtube => {
                let yt = &l.youtube;
                let title = effective_title(caption, youtube_title).unwrap_or_default();
                let title_len = title.chars().count();
                if title.is_empty() {
                    out.push(err(some, "YouTube cần tiêu đề.".into()));
                } else if title_len > yt.title_max_chars as usize {
                    out.push(err(
                        some,
                        format!(
                            "Tiêu đề dài {} ký tự, YouTube chỉ nhận tối đa {}.",
                            title_len, yt.title_max_chars
                        ),
                    ));
                }
                if title.contains(['<', '>']) {
                    out.push(err(
                        some,
                        "Tiêu đề YouTube không được có dấu < hoặc >.".into(),
                    ));
                }
                if c.chars > yt.description_max_chars as usize {
                    out.push(err(
                        some,
                        format!(
                            "Caption (mô tả YouTube) dài {} ký tự, YouTube chỉ nhận tối đa {}.",
                            c.chars, yt.description_max_chars
                        ),
                    ));
                }
                if caption.contains(['<', '>']) {
                    out.push(err(
                        some,
                        "Mô tả YouTube không được có dấu < hoặc >.".into(),
                    ));
                }
            }
        }
        if let Some(v) = video {
            if let Some(compat) = v.compat.iter().find(|x| x.platform == p) {
                let level = match compat.status {
                    CompatStatus::Ok => None,
                    CompatStatus::Warning => Some(Level::Warning),
                    CompatStatus::Blocked => Some(Level::Error),
                };
                if let Some(level) = level {
                    for r in &compat.reasons {
                        out.push(Issue {
                            platform: some,
                            level,
                            message: r.clone(),
                        });
                    }
                }
            }
        }
    }
    out
}

fn normalize_platforms(ps: &[Platform]) -> Vec<Platform> {
    ps.iter()
        .copied()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn check_input(input: &DraftInput) -> Result<(Option<String>, Option<String>)> {
    if input.caption.chars().count() > CAPTION_INPUT_MAX {
        return Err(CoreError::Invalid("caption quá dài".into()));
    }
    // Chọn YouTube mà để trống tiêu đề: lưu luôn tiêu đề lấy từ dòng đầu caption để người dùng thấy và sửa.
    let title = if input.platforms.contains(&Platform::Youtube) {
        effective_title(&input.caption, input.youtube_title.as_deref())
    } else {
        input
            .youtube_title
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(str::to_string)
    };
    if title
        .as_deref()
        .is_some_and(|t| t.chars().count() > TITLE_INPUT_MAX)
    {
        return Err(CoreError::Invalid("tiêu đề quá dài".into()));
    }
    let planned = match input
        .planned_at
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        None => None,
        Some(s) => Some(to_iso(parse_iso(s).ok_or_else(|| {
            CoreError::Invalid("giờ đăng không đúng định dạng".into())
        })?)),
    };
    Ok((title, planned))
}

fn platforms_json(ps: &[Platform]) -> String {
    serde_json::to_string(&normalize_platforms(ps)).expect("mảng enum luôn ra JSON")
}

fn locked(conn: &Connection, post_id: &str) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM post_targets WHERE post_id = ?1 AND status <> 'draft')",
        [post_id],
        |r| r.get(0),
    )?)
}

fn log(conn: &Connection, action: &str, id: &str, after: Option<serde_json::Value>) -> Result<()> {
    audit::write(
        conn,
        AuditEntry {
            actor: Actor::User,
            action,
            entity_type: "post",
            entity_id: Some(id),
            before: None,
            after,
            reason: None,
        },
    )
}

pub fn create(conn: &Connection, input: &DraftInput, source: &str) -> Result<Draft> {
    let (title, planned) = check_input(input)?;
    let video = library::get_video(conn, &input.video_id)?;
    let id = new_id();
    let now = now_iso();
    conn.execute(
        "INSERT INTO posts (id, video_id, base_caption, youtube_title, platforms, source, planned_at, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
        rusqlite::params![
            id,
            video.id,
            input.caption,
            title,
            platforms_json(&input.platforms),
            source,
            planned,
            now
        ],
    )?;
    log(
        conn,
        "post.draft_created",
        &id,
        Some(serde_json::json!({ "source": source })),
    )?;
    get(conn, &id)
}

pub fn update(conn: &Connection, id: &str, input: &DraftInput) -> Result<Draft> {
    let (title, planned) = check_input(input)?;
    let video = library::get_video(conn, &input.video_id)?;
    if locked(conn, id)? {
        return Err(CoreError::Conflict);
    }
    let n = conn.execute(
        "UPDATE posts SET video_id = ?2, base_caption = ?3, youtube_title = ?4, platforms = ?5,
         planned_at = ?6, updated_at = ?7 WHERE id = ?1",
        rusqlite::params![
            id,
            video.id,
            input.caption,
            title,
            platforms_json(&input.platforms),
            planned,
            now_iso()
        ],
    )?;
    if n == 0 {
        return Err(CoreError::NotFound("bài nháp".into()));
    }
    get(conn, id)
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct BulkReport {
    pub updated: usize,
    /// "tên video: lý do" cho bài không đổi được; các bài khác vẫn đổi.
    pub errors: Vec<String>,
}

/// Đổi nền tảng cho nhiều bài nháp cùng lúc (tick chọn nhiều bài, hoặc bấm nền tảng trên một thẻ).
/// Bài đã lên lịch hoặc đã đăng thì bỏ qua và báo lại, không chặn các bài khác.
pub fn set_platforms(
    conn: &mut Connection,
    ids: &[String],
    platforms: &[Platform],
) -> Result<BulkReport> {
    if ids.is_empty() || ids.len() > 1000 {
        return Err(CoreError::Invalid("chọn từ 1 đến 1000 bài".into()));
    }
    if platforms.is_empty() {
        return Err(CoreError::Invalid("chọn ít nhất một nền tảng".into()));
    }
    let json = platforms_json(platforms);
    let now = now_iso();
    let tx = conn.transaction()?;
    let mut report = BulkReport::default();
    for id in ids {
        let name = get(&tx, id)
            .map(|d| d.video_file_name)
            .unwrap_or_else(|_| "bài không còn".into());
        if locked(&tx, id)? {
            report.errors.push(format!(
                "{name}: đã lên lịch hoặc đã đăng, đổi ở Lịch đăng bài"
            ));
            continue;
        }
        let n = tx.execute(
            "UPDATE posts SET platforms = ?2, updated_at = ?3 WHERE id = ?1",
            (id, &json, &now),
        )?;
        if n == 0 {
            report
                .errors
                .push(format!("{name}: không tìm thấy bài nháp"));
        } else {
            report.updated += 1;
        }
    }
    tx.commit()?;
    Ok(report)
}

pub fn delete(conn: &mut Connection, id: &str) -> Result<()> {
    let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    if locked(&tx, id)? {
        return Err(CoreError::Conflict);
    }
    tx.execute("DELETE FROM post_targets WHERE post_id = ?1", [id])?;
    if tx.execute("DELETE FROM posts WHERE id = ?1", [id])? == 0 {
        return Err(CoreError::NotFound("bài nháp".into()));
    }
    log(&tx, "post.draft_deleted", id, None)?;
    tx.commit()?;
    Ok(())
}

struct Row {
    id: String,
    video_id: String,
    caption: Option<String>,
    youtube_title: Option<String>,
    platforms: String,
    source: String,
    planned_at: Option<String>,
    updated_at: String,
}

const COLS: &str =
    "id, video_id, base_caption, youtube_title, platforms, source, planned_at, updated_at";

fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Row> {
    Ok(Row {
        id: r.get(0)?,
        video_id: r.get(1)?,
        caption: r.get(2)?,
        youtube_title: r.get(3)?,
        platforms: r.get(4)?,
        source: r.get(5)?,
        planned_at: r.get(6)?,
        updated_at: r.get(7)?,
    })
}

fn to_draft(conn: &Connection, r: Row) -> Result<Draft> {
    let video = library::get_video(conn, &r.video_id).ok();
    let platforms: Vec<Platform> = serde_json::from_str(&r.platforms).unwrap_or_default();
    let caption = r.caption.unwrap_or_default();
    let mut issues = validate(
        &caption,
        r.youtube_title.as_deref(),
        &platforms,
        video.as_ref().filter(|v| v.status == "ready"),
    );
    if video.as_ref().is_none_or(|v| v.status != "ready") {
        issues.insert(
            0,
            err(
                None,
                "Không thấy file video nữa (đã xóa hoặc di chuyển). Quét lại kho video.".into(),
            ),
        );
    }
    Ok(Draft {
        id: r.id,
        video_id: r.video_id,
        video_file_name: video.map(|v| v.file_name).unwrap_or_default(),
        counts: counts(&caption),
        caption,
        youtube_title: r.youtube_title,
        platforms,
        source: r.source,
        planned_at: r.planned_at,
        updated_at: r.updated_at,
        issues,
    })
}

pub fn get(conn: &Connection, id: &str) -> Result<Draft> {
    let r = conn
        .query_row(
            &format!("SELECT {COLS} FROM posts WHERE id = ?1"),
            [id],
            row,
        )
        .optional()?
        .ok_or_else(|| CoreError::NotFound("bài nháp".into()))?;
    to_draft(conn, r)
}

/// Bài còn là nháp (chưa có target nào khác `draft`), mới sửa trước.
pub fn list(conn: &Connection) -> Result<Vec<Draft>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLS} FROM posts p
         WHERE NOT EXISTS (SELECT 1 FROM post_targets t WHERE t.post_id = p.id AND t.status <> 'draft')
         ORDER BY updated_at DESC LIMIT 1000"
    ))?;
    let rows = stmt
        .query_map([], row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter().map(|r| to_draft(conn, r)).collect()
}

/// Bài nháp gần nhất nhập từ Excel cho video này (để lần nhập sau cập nhật thay vì tạo trùng).
pub fn find_excel_draft(conn: &Connection, video_id: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            // 0.0.33: tìm cả nháp của bản chép cùng nội dung (video tải lại từ Drive thành file mới),
            // ưu tiên đúng video; để không tạo nháp thứ hai cho cùng một video.
            &format!(
                "SELECT p.id FROM posts p JOIN videos v ON v.id = p.video_id JOIN videos me ON me.id = ?1
                 WHERE {} AND p.source = 'excel'
                 AND NOT EXISTS (SELECT 1 FROM post_targets t WHERE t.post_id = p.id AND t.status <> 'draft')
                 ORDER BY (v.id = me.id) DESC, p.updated_at DESC LIMIT 1",
                crate::queue::SAME_CONTENT
            ),
            [video_id],
            |r| r.get(0),
        )
        .optional()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counting() {
        let c = counts("Son mới 💄 #review #son_moi #1 xem https://a.vn và www.b.vn #");
        assert_eq!(c.hashtags, 3);
        assert_eq!(c.links, 2);
        assert_eq!(counts("Tiếng Việt").chars, 10);
        assert_eq!(
            counts("a#b #c").hashtags,
            1,
            "# giữa chữ không phải hashtag"
        );
    }

    #[test]
    fn instagram_and_threads_limits_from_json() {
        let l = limits::get();
        let long = "a".repeat(l.threads.text_max_chars as usize + 1);
        let issues = validate(&long, None, &[Platform::Threads, Platform::Facebook], None);
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].platform, Some(Platform::Threads));
        assert_eq!(
            issues[0].level,
            Level::Warning,
            "dài quá thì chia bình luận, không chặn"
        );
        assert!(validate(
            &"a".repeat(l.threads.text_max_chars as usize),
            None,
            &[Platform::Threads],
            None
        )
        .is_empty());

        let tags = (0..=l.instagram.max_hashtags)
            .map(|i| format!("#t{i}"))
            .collect::<Vec<_>>()
            .join(" ");
        let issues = validate(&tags, None, &[Platform::Instagram], None);
        assert_eq!(issues.len(), 1, "hashtag thứ 6 được báo");
        assert_eq!(
            issues[0].level,
            Level::Warning,
            "không chặn, phần mềm tự bỏ khi đăng"
        );
        assert!(issues[0].message.contains("#t5"));
    }

    #[test]
    fn threads_short_caption_is_one_part() {
        assert_eq!(threads_parts("  Ngắn #a  ").unwrap(), vec!["Ngắn #a"]);
    }

    #[test]
    fn threads_long_caption_keeps_hashtags_in_main_post() {
        let max = limits::get().threads.text_max_chars as usize;
        let sentence = "Hôm nay mình đi Uniqlo săn đồ giảm giá rất vui. ";
        let body = sentence.repeat(14);
        let cap = format!("{body}\n\n#UNIQLO #Kanshasai #NangThuVaThich");
        let parts = threads_parts(&cap).unwrap();
        assert!(parts.len() >= 2);
        for p in &parts {
            assert!(
                p.chars().count() <= max,
                "mỗi phần tối đa {max}: {}",
                p.chars().count()
            );
        }
        let main = &parts[0];
        assert!(main.ends_with(&format!(
            "{THREADS_MORE}\n\n#UNIQLO #Kanshasai #NangThuVaThich"
        )));
        assert!(main.starts_with("Hôm nay"));
        assert!(main.contains("rất vui.\n\n"), "cắt ở cuối câu");
        for p in &parts[1..] {
            assert!(!p.contains('#'), "bình luận không có hashtag");
            assert!(p.ends_with("vui."), "cắt ở cuối câu: {p}");
        }
        // Không mất chữ nào của nội dung.
        let joined: String = std::iter::once(main.split(THREADS_MORE).next().unwrap().trim())
            .chain(parts[1..].iter().map(|p| p.as_str()))
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(joined, body.trim());
    }

    #[test]
    fn threads_footer_after_hashtags_stays_in_main_post() {
        let max = limits::get().threads.text_max_chars as usize;
        let body = "Một câu nội dung khá dài để vượt giới hạn. ".repeat(14);
        let footer =
            "Nội dung hợp tác cùng Bia Saigon.\nNGƯỜI DƯỚI 18 TUỔI KHÔNG ĐƯỢC UỐNG RƯỢU BIA.";
        let cap = format!("{body}\n\n#BiaSaigon #MuonSacVietNam\n{footer}");
        let parts = threads_parts(&cap).unwrap();
        assert!(parts.len() >= 2);
        assert!(parts[0].chars().count() <= max);
        assert!(
            parts[0].ends_with(&format!(
                "{THREADS_MORE}\n\n#BiaSaigon #MuonSacVietNam\n{footer}"
            )),
            "{}",
            parts[0]
        );
        assert!(parts[1..].iter().all(|p| !p.contains("18 TUỔI")));
    }

    #[test]
    fn threads_hashtags_too_long_is_error() {
        let tags = (0..60)
            .map(|i| format!("#hashtag{i}"))
            .collect::<Vec<_>>()
            .join(" ");
        let cap = format!("{} {tags}", "a ".repeat(100));
        assert!(threads_parts(&cap).is_none());
        let issues = validate(&cap, None, &[Platform::Threads], None);
        assert!(issues.iter().any(|i| i.level == Level::Error));
    }

    #[test]
    fn cut_without_sentence_end_uses_space() {
        let (h, r) = cut_at_sentence("một hai ba bốn năm", 9);
        assert_eq!((h.as_str(), r.as_str()), ("một hai", "ba bốn năm"));
    }

    #[test]
    fn instagram_keeps_first_hashtags_only() {
        let cap = "Mua sắm vui #a #b\nĐịa chỉ: 103 B1\n#c #d #e #f #g\n\n#h";
        let ig = caption_for(cap, Platform::Instagram);
        assert_eq!(ig, "Mua sắm vui #a #b\nĐịa chỉ: 103 B1\n#c #d #e");
        assert_eq!(counts(&ig).hashtags, 5);
        assert_eq!(instagram_dropped_hashtags(cap), vec!["#f", "#g", "#h"]);
        assert_eq!(
            caption_for(cap, Platform::Threads),
            cap,
            "nền tảng khác giữ nguyên"
        );
        let few = "Hai tag #a #b";
        assert_eq!(caption_for(few, Platform::Instagram), few);
        // # giữa chữ không phải hashtag, không bị bỏ.
        let mixed = "#1 #2 #3 #4 #5 số#6 #7";
        assert_eq!(
            caption_for(mixed, Platform::Instagram),
            "#1 #2 #3 #4 #5 số#6"
        );
    }

    #[test]
    fn youtube_needs_title_without_angle_brackets() {
        // Không tiêu đề, caption cũng trống thì không có gì để lấy làm tiêu đề.
        let issues = validate("  ", None, &[Platform::Youtube], None);
        assert!(issues.iter().any(|i| i.message.contains("cần tiêu đề")));
        let issues = validate("mô tả", Some("Tiêu đề <b>"), &[Platform::Youtube], None);
        assert!(issues.iter().any(|i| i.message.contains("< hoặc >")));
        let max = limits::get().youtube.title_max_chars as usize;
        assert!(validate("x", Some(&"đ".repeat(max)), &[Platform::Youtube], None).is_empty());
        assert!(!validate("x", Some(&"đ".repeat(max + 1)), &[Platform::Youtube], None).is_empty());
    }

    #[test]
    fn title_from_first_line() {
        assert_eq!(
            suggest_title("\n  Review <son> môi   mới  \n#noel").as_deref(),
            Some("Review son môi mới")
        );
        assert_eq!(suggest_title("  \n "), None);
        let max = limits::get().youtube.title_max_chars as usize;
        let long = suggest_title(&"a".repeat(max + 20)).unwrap();
        assert_eq!(long.chars().count(), max);
        assert!(long.ends_with('…'));
        assert_eq!(
            effective_title("Dòng đầu", Some("  ")).as_deref(),
            Some("Dòng đầu")
        );
        assert_eq!(
            effective_title("Dòng đầu", Some("Riêng")).as_deref(),
            Some("Riêng")
        );
        // Để trống tiêu đề nhưng caption có dòng đầu: không báo lỗi thiếu tiêu đề.
        let issues = validate("Dòng đầu", None, &[Platform::Youtube], None);
        assert!(issues.iter().all(|i| !i.message.contains("cần tiêu đề")));
    }

    #[test]
    fn empty_inputs() {
        let issues = validate("  ", None, &[], None);
        assert_eq!(issues.len(), 2);
    }
}
