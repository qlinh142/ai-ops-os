//! Màn Lịch và Tự xếp lịch (P-035 khung giờ, P-036 xếp lịch). Giờ hiển thị là giờ Việt Nam (UTC+7);
//! DB vẫn giữ ISO-8601 UTC. Đặt lịch thật đi qua `queue::schedule` (và `targets`), module này chỉ
//! tính ô giờ và gom dữ liệu cho giao diện.

use std::collections::{BTreeMap, HashSet};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use time::{Date, Duration, OffsetDateTime, Time, UtcOffset};

use crate::clock::{parse_iso, to_iso};
use crate::compose::{self, Level};
use crate::queue::{self, PRIVACY};
use crate::{accounts, library, CoreError, Result};

/// Giờ Việt Nam, không có giờ mùa hè.
pub const VN: UtcOffset = match UtcOffset::from_hms(7, 0, 0) {
    Ok(o) => o,
    Err(_) => panic!("UTC+7 luôn hợp lệ"),
};
/// Tối đa 12 khung mỗi ngày: thấp hơn nhiều so với giới hạn bài/ngày của mọi nền tảng
/// (`shared/platform-limits.json`, thấp nhất là Facebook 30 bài/24 giờ).
pub const MAX_SLOTS: usize = 12;
/// Ô giờ phải cách hiện tại ít nhất chừng này để kịp chuẩn bị đăng.
const LEAD: Duration = Duration::minutes(5);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Settings {
    /// "HH:MM" giờ Việt Nam, tăng dần.
    pub slots: Vec<String>,
    pub youtube_privacy: String,
}

fn parse_slot(s: &str) -> Option<Time> {
    let (h, m) = s.trim().split_once(':')?;
    if h.is_empty() || h.len() > 2 || m.len() != 2 {
        return None;
    }
    Time::from_hms(h.parse().ok()?, m.parse().ok()?, 0).ok()
}

fn fmt_slot(t: Time) -> String {
    format!("{:02}:{:02}", t.hour(), t.minute())
}

pub fn settings(conn: &Connection) -> Result<Settings> {
    let (raw, privacy): (String, String) = conn.query_row(
        "SELECT post_slots, default_youtube_privacy FROM settings WHERE id = 1",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let slots: Vec<String> = serde_json::from_str(&raw).unwrap_or_default();
    Ok(Settings {
        slots,
        youtube_privacy: privacy,
    })
}

/// Lưu khung giờ (1–12 khung, "H:MM" hoặc "HH:MM", bỏ trùng, xếp tăng dần) và chế độ YouTube mặc định.
pub fn set_settings(
    conn: &Connection,
    slots: &[String],
    youtube_privacy: &str,
) -> Result<Settings> {
    let mut times = Vec::new();
    for s in slots {
        let t = parse_slot(s).ok_or_else(|| {
            CoreError::Invalid(format!("khung giờ \"{}\" không đúng dạng HH:MM", s.trim()))
        })?;
        if !times.contains(&t) {
            times.push(t);
        }
    }
    if times.is_empty() {
        return Err(CoreError::Invalid("cần ít nhất một khung giờ đăng".into()));
    }
    if times.len() > MAX_SLOTS {
        return Err(CoreError::Invalid(format!(
            "tối đa {MAX_SLOTS} khung giờ mỗi ngày"
        )));
    }
    if !PRIVACY.contains(&youtube_privacy) {
        return Err(CoreError::Invalid("chế độ YouTube không hợp lệ".into()));
    }
    times.sort();
    let slots: Vec<String> = times.into_iter().map(fmt_slot).collect();
    conn.execute(
        "UPDATE settings SET post_slots = ?1, default_youtube_privacy = ?2 WHERE id = 1",
        (
            serde_json::to_string(&slots).expect("mảng chuỗi luôn ra JSON"),
            youtube_privacy,
        ),
    )?;
    settings(conn)
}

fn slot_times(s: &Settings) -> Vec<Time> {
    s.slots.iter().filter_map(|x| parse_slot(x)).collect()
}

/// Một nền tảng của một bài trên lịch.
#[derive(Debug, Clone, Serialize)]
pub struct CalTarget {
    pub target_id: String,
    pub platform: String,
    pub status: String,
    pub external_url: Option<String>,
    /// Lý do lỗi gần nhất (bài lỗi hoặc cần kiểm tra), để người dùng biết cần làm gì.
    pub error_message: Option<String>,
}

/// Một bài trên lịch: bài đã đặt lịch/đã đăng (có `targets`), hoặc bài nháp có giờ dự kiến.
#[derive(Debug, Clone, Serialize)]
pub struct CalPost {
    pub post_id: String,
    pub video_file_name: String,
    pub caption: String,
    /// ISO-8601 UTC: giờ đặt lịch (hoặc giờ đăng thật nếu đã đăng, hoặc giờ dự kiến của bài nháp).
    pub at: String,
    pub draft: bool,
    pub targets: Vec<CalTarget>,
}

fn head(caption: &str) -> String {
    caption
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .chars()
        .take(120)
        .collect()
}

/// Bài trong khoảng [from, to) (ISO-8601 UTC), xếp theo giờ.
pub fn range(conn: &Connection, from: &str, to: &str) -> Result<Vec<CalPost>> {
    let (from, to) = match (parse_iso(from), parse_iso(to)) {
        (Some(f), Some(t)) if f < t && t - f <= Duration::days(62) => (to_iso(f), to_iso(t)),
        _ => return Err(CoreError::Invalid("khoảng ngày không hợp lệ".into())),
    };
    let mut posts: BTreeMap<String, CalPost> = BTreeMap::new();
    {
        let mut st = conn.prepare(
            "SELECT t.id, t.post_id, v.file_name, p.base_caption, t.platform, t.status, t.external_url, t.last_error_message,
                    CASE WHEN t.status = 'published' THEN COALESCE(t.published_at, t.scheduled_at) ELSE t.scheduled_at END AS at
             FROM post_targets t
             JOIN posts p ON p.id = t.post_id
             JOIN videos v ON v.id = p.video_id
             WHERE t.status <> 'draft' AND at >= ?1 AND at < ?2
             ORDER BY at, t.platform",
        )?;
        let rows = st.query_map((&from, &to), |r| {
            Ok((
                CalTarget {
                    target_id: r.get(0)?,
                    platform: r.get(4)?,
                    status: r.get(5)?,
                    external_url: r.get(6)?,
                    error_message: r.get(7)?,
                },
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(8)?,
            ))
        })?;
        for x in rows {
            let (t, post_id, file, caption, at) = x?;
            posts
                .entry(post_id.clone())
                .or_insert_with(|| CalPost {
                    post_id,
                    video_file_name: file,
                    caption: head(&caption),
                    at,
                    draft: false,
                    targets: Vec::new(),
                })
                .targets
                .push(t);
        }
    }
    {
        let mut st = conn.prepare(
            "SELECT p.id, v.file_name, p.base_caption, p.planned_at
             FROM posts p JOIN videos v ON v.id = p.video_id
             WHERE p.planned_at >= ?1 AND p.planned_at < ?2
               AND NOT EXISTS (SELECT 1 FROM post_targets t WHERE t.post_id = p.id AND t.status <> 'draft')",
        )?;
        let rows = st.query_map((&from, &to), |r| {
            Ok(CalPost {
                post_id: r.get(0)?,
                video_file_name: r.get(1)?,
                caption: head(&r.get::<_, String>(2)?),
                at: r.get(3)?,
                draft: true,
                targets: Vec::new(),
            })
        })?;
        for p in rows {
            let p = p?;
            posts.entry(p.post_id.clone()).or_insert(p);
        }
    }
    let mut out: Vec<CalPost> = posts.into_values().collect();
    out.sort_by(|a, b| a.at.cmp(&b.at).then(a.post_id.cmp(&b.post_id)));
    Ok(out)
}

/// Đổi giờ cả bài: mọi nền tảng còn `scheduled` của bài chuyển sang giờ mới. Trả số nền tảng đã đổi.
pub fn move_post(
    conn: &mut Connection,
    post_id: &str,
    at: &str,
    now: OffsetDateTime,
) -> Result<usize> {
    let ids: Vec<String> = {
        let mut st = conn
            .prepare("SELECT id FROM post_targets WHERE post_id = ?1 AND status = 'scheduled'")?;
        let rows = st.query_map([post_id], |r| r.get(0))?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    if ids.is_empty() {
        return Err(CoreError::Invalid(
            "bài này không còn nền tảng nào đang chờ đăng".into(),
        ));
    }
    for id in &ids {
        queue::reschedule(conn, id, at, now)?;
    }
    Ok(ids.len())
}

/// Bài trên lịch để mở màn sửa: nội dung (như bài nháp), giờ, chế độ YouTube đang dùng và sửa được nội dung không.
#[derive(Debug, Clone, Serialize)]
pub struct PostView {
    pub draft: compose::Draft,
    /// Giờ đăng chung (ISO UTC) của các nền tảng còn chờ, hoặc giờ dự kiến của bài nháp.
    pub at: Option<String>,
    pub youtube_privacy: Option<String>,
    /// Mọi nền tảng còn `scheduled` và chưa gọi đăng: sửa được cả nội dung. Không thì chỉ đổi giờ.
    pub content_editable: bool,
    pub targets: Vec<CalTarget>,
}

pub fn post(conn: &Connection, post_id: &str) -> Result<PostView> {
    let draft = compose::get(conn, post_id)?;
    let mut st = conn.prepare(
        "SELECT id, platform, status, external_url, scheduled_at, privacy_status, publish_requested_at,
                last_error_message
         FROM post_targets WHERE post_id = ?1 AND status <> 'draft' ORDER BY platform",
    )?;
    let rows = st.query_map([post_id], |r| {
        Ok((
            CalTarget {
                target_id: r.get(0)?,
                platform: r.get(1)?,
                status: r.get(2)?,
                external_url: r.get(3)?,
                error_message: r.get(7)?,
            },
            r.get::<_, Option<String>>(4)?,
            r.get::<_, Option<String>>(5)?,
            r.get::<_, Option<String>>(6)?,
        ))
    })?;
    let mut targets = Vec::new();
    let mut at = None;
    let mut privacy = None;
    let mut editable = true;
    for x in rows {
        let (t, sched, priv_, requested) = x?;
        if t.status != "scheduled" || requested.is_some() {
            editable = false;
        } else if at.is_none() {
            at = sched;
        }
        if privacy.is_none() {
            privacy = priv_;
        }
        targets.push(t);
    }
    if targets.is_empty() {
        at = draft.planned_at.clone();
    }
    Ok(PostView {
        draft,
        at,
        youtube_privacy: privacy,
        content_editable: editable,
        targets,
    })
}

/// Sửa nội dung và giờ của bài đã lên lịch nhưng chưa nền tảng nào bắt đầu đăng: rút lịch (về nháp),
/// lưu nội dung mới, đặt lịch lại. Nếu đặt lại lỗi (ví dụ caption mới vượt giới hạn) thì bài ở lại
/// Bài nháp với nội dung mới, không mất, không đăng trùng.
pub fn edit_scheduled(
    conn: &mut Connection,
    post_id: &str,
    input: &compose::DraftInput,
    at: &str,
    youtube_privacy: Option<&str>,
    now: OffsetDateTime,
) -> Result<usize> {
    let view = post(conn, post_id)?;
    if view.targets.is_empty() {
        return Err(CoreError::Invalid("bài này chưa lên lịch".into()));
    }
    if !view.content_editable {
        return Err(CoreError::Invalid(
            "bài đã bắt đầu đăng trên một nền tảng, chỉ đổi được giờ của nền tảng còn chờ".into(),
        ));
    }
    let when = queue::check_time(at, now)?;
    crate::targets::unschedule_post(conn, post_id)?;
    let mut input = input.clone();
    input.planned_at = Some(when.clone());
    compose::update(conn, post_id, &input)?;
    queue::schedule(conn, post_id, Some(&when), youtube_privacy, now)
        .map(|v| v.len())
        .map_err(|e| {
            CoreError::Invalid(format!(
                "đã lưu nội dung nhưng chưa đặt lại lịch, bài nằm ở Bài nháp: {e}"
            ))
        })
}

/// Một dòng của bản xếp lịch xem trước.
#[derive(Debug, Clone, Serialize)]
pub struct PlanItem {
    pub post_id: String,
    pub video_file_name: String,
    pub caption: String,
    /// ISO-8601 UTC; `None` khi bài chưa xếp được (xem `problem`).
    pub at: Option<String>,
    /// Giờ lấy từ cột Giờ đăng (giờ dự kiến của bài nháp), không phải ô giờ tự xếp.
    pub planned: bool,
    pub problem: Option<String>,
}

/// Giờ các bài đang chờ đăng hoặc đang đăng (mỗi giờ tính một lần).
fn taken(conn: &Connection) -> Result<HashSet<String>> {
    let mut st = conn.prepare(
        "SELECT DISTINCT scheduled_at FROM post_targets
         WHERE status IN ('scheduled','publishing') AND scheduled_at IS NOT NULL",
    )?;
    let rows = st.query_map([], |r| r.get::<_, String>(0))?;
    Ok(rows
        .filter_map(|r| r.ok())
        .filter_map(|s| parse_iso(&s).map(to_iso))
        .collect())
}

/// Ô giờ trống kế tiếp từ ngày `start` (giờ Việt Nam), bỏ ô đã qua hoặc đã có bài.
fn next_slot(
    slots: &[Time],
    start: Date,
    now: OffsetDateTime,
    taken: &HashSet<String>,
) -> Option<String> {
    next_slot_where(slots, start, now, taken, &|_| true)
}

/// Như `next_slot`, chỉ nhận ô mà `ok` cho qua (chế độ tự động: cách bài khác, tối đa số bài mỗi ngày).
fn next_slot_where(
    slots: &[Time],
    start: Date,
    now: OffsetDateTime,
    taken: &HashSet<String>,
    ok: &dyn Fn(OffsetDateTime) -> bool,
) -> Option<String> {
    for d in 0..366 {
        let day = start + Duration::days(d);
        for &t in slots {
            let at = day.with_time(t).assume_offset(VN).to_offset(UtcOffset::UTC);
            if at < now + LEAD {
                continue;
            }
            let iso = to_iso(at);
            if !taken.contains(&iso) && ok(at) {
                return Some(iso);
            }
        }
    }
    None
}

/// Giờ (UTC) các bài đang chờ, đang đăng, hoặc đã đăng trong `since` trở lại đây: để chế độ tự động
/// xếp bài cách các bài này.
fn busy_times(
    conn: &Connection,
    now: OffsetDateTime,
    since: Duration,
) -> Result<Vec<OffsetDateTime>> {
    let mut st = conn.prepare(
        "SELECT DISTINCT CASE WHEN status = 'published' THEN COALESCE(published_at, scheduled_at)
                              ELSE scheduled_at END
         FROM post_targets
         WHERE status IN ('scheduled', 'publishing', 'published', 'needs_review')
           AND scheduled_at IS NOT NULL",
    )?;
    let rows = st.query_map([], |r| r.get::<_, Option<String>>(0))?;
    Ok(rows
        .filter_map(|r| r.ok().flatten())
        .filter_map(|s| parse_iso(&s))
        .filter(|t| *t >= now - since)
        .collect())
}

/// Ô trống kế tiếp cho chế độ tự động: cách mọi bài khác (đang chờ, hoặc vừa đăng) ít nhất `gap`,
/// và mỗi ngày (giờ Việt Nam) không quá `per_day` bài. `also`: giờ các bài vừa xếp trong lần này.
pub fn next_auto_slot(
    conn: &Connection,
    now: OffsetDateTime,
    gap: Duration,
    per_day: usize,
    also: &[OffsetDateTime],
) -> Result<Option<String>> {
    let slots = slot_times(&settings(conn)?);
    if slots.is_empty() {
        return Err(CoreError::Invalid("chưa có khung giờ đăng".into()));
    }
    let mut busy = busy_times(conn, now, gap)?;
    busy.extend_from_slice(also);
    let taken: HashSet<String> = busy.iter().map(|t| to_iso(*t)).collect();
    let ok = |at: OffsetDateTime| {
        let day = at.to_offset(VN).date();
        busy.iter().all(|b| (*b - at).abs() >= gap)
            && busy
                .iter()
                .filter(|b| b.to_offset(VN).date() == day)
                .count()
                < per_day
    };
    Ok(next_slot_where(
        &slots,
        now.to_offset(VN).date(),
        now,
        &taken,
        &ok,
    ))
}

/// Lý do bài nháp chưa đặt lịch được (lỗi nội dung, chưa kết nối, thiếu file).
fn problem(conn: &Connection, d: &compose::Draft) -> Result<Option<String>> {
    if let Some(i) = d.issues.iter().find(|i| i.level == Level::Error) {
        return Ok(Some(format!("Còn lỗi: {}", i.message)));
    }
    if d.platforms.is_empty() {
        return Ok(Some("Chưa chọn nền tảng".into()));
    }
    for &p in &d.platforms {
        if accounts::enabled_for(conn, p)?.is_none() {
            return Ok(Some(format!(
                "Chưa kết nối {0}: kết nối ở Tài khoản, hoặc bỏ {0} khỏi bài ở Nội dung",
                p.label()
            )));
        }
    }
    if library::get_video(conn, &d.video_id)?.status != "ready" {
        return Ok(Some("Không thấy file video trên máy".into()));
    }
    for &p in &d.platforms {
        if let Some(st) = queue::duplicate_on(conn, &d.video_id, p, Some(&d.id))? {
            return Ok(Some(queue::duplicate_message(p, st)));
        }
    }
    Ok(None)
}

/// Xem trước Tự xếp lịch: mọi bài nháp theo thứ tự tạo (đúng thứ tự dòng trong file Excel).
/// Bài có giờ dự kiến (cột Giờ đăng) còn ở tương lai giữ giờ đó; bài khác lấp ô giờ trống kế tiếp,
/// bắt đầu từ hôm nay hoặc ngày mai. Không ghi gì vào DB.
pub fn plan(conn: &Connection, now: OffsetDateTime, from_tomorrow: bool) -> Result<Vec<PlanItem>> {
    plan_for(conn, now, from_tomorrow, None)
}

/// Như `plan`, chỉ xếp các bài nháp trong `only` (0.0.20: người dùng chọn bài ở Nội dung rồi bấm
/// "Tự xếp lịch N bài"). `None` = mọi bài nháp.
pub fn plan_for(
    conn: &Connection,
    now: OffsetDateTime,
    from_tomorrow: bool,
    only: Option<&[String]>,
) -> Result<Vec<PlanItem>> {
    let s = settings(conn)?;
    let slots = slot_times(&s);
    if slots.is_empty() {
        return Err(CoreError::Invalid("chưa có khung giờ đăng".into()));
    }
    let mut busy = taken(conn)?;
    let today = now.to_offset(VN).date();
    let start = if from_tomorrow {
        today + Duration::days(1)
    } else {
        today
    };
    let ids: Vec<String> = {
        let mut st = conn.prepare(
            "SELECT p.id FROM posts p
             WHERE NOT EXISTS (SELECT 1 FROM post_targets t WHERE t.post_id = p.id AND t.status <> 'draft')
             ORDER BY p.created_at, p.rowid LIMIT 1000",
        )?;
        let rows = st.query_map([], |r| r.get(0))?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    let mut drafts = Vec::new();
    for id in ids
        .into_iter()
        .filter(|id| only.is_none_or(|o| o.contains(id)))
    {
        drafts.push(compose::get(conn, &id)?);
    }
    // Giờ dự kiến hợp lệ chiếm chỗ trước, để ô tự xếp không trùng với chúng.
    let planned_ok = |d: &compose::Draft| {
        d.planned_at
            .as_deref()
            .and_then(parse_iso)
            .filter(|t| *t >= now + LEAD && *t <= now + Duration::days(366))
            .map(to_iso)
    };
    for d in &drafts {
        if let Some(at) = planned_ok(d) {
            busy.insert(at);
        }
    }
    let mut out = Vec::new();
    for d in &drafts {
        let mut item = PlanItem {
            post_id: d.id.clone(),
            video_file_name: d.video_file_name.clone(),
            caption: head(&d.caption),
            at: None,
            planned: false,
            problem: problem(conn, d)?,
        };
        if item.problem.is_none() {
            if let Some(at) = planned_ok(d) {
                item.at = Some(at);
                item.planned = true;
            } else if let Some(at) = next_slot(&slots, start, now, &busy) {
                busy.insert(at.clone());
                item.at = Some(at);
            } else {
                item.problem = Some("Hết ô giờ trong 1 năm tới".into());
            }
        }
        out.push(item);
    }
    Ok(out)
}

#[derive(Debug, Clone, Deserialize)]
pub struct ApplyItem {
    pub post_id: String,
    pub at: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct ApplyReport {
    pub scheduled: usize,
    /// "tên video: lý do" cho bài không đặt lịch được; các bài khác vẫn được đặt.
    pub errors: Vec<String>,
}

/// Đặt lịch theo bản xem trước. Mỗi bài đặt riêng qua `queue::schedule`: bài lỗi không chặn bài khác.
pub fn apply(
    conn: &mut Connection,
    items: &[ApplyItem],
    now: OffsetDateTime,
) -> Result<ApplyReport> {
    if items.len() > 1000 {
        return Err(CoreError::Invalid("quá nhiều bài trong một lần xếp".into()));
    }
    let privacy = settings(conn)?.youtube_privacy;
    let mut report = ApplyReport::default();
    for it in items {
        match queue::schedule(conn, &it.post_id, Some(&it.at), Some(&privacy), now) {
            Ok(_) => report.scheduled += 1,
            Err(e) => {
                let name = compose::get(conn, &it.post_id)
                    .map(|d| d.video_file_name)
                    .unwrap_or_else(|_| "Bài nháp".into());
                report.errors.push(format!("{name}: {e}"));
            }
        }
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::{date, datetime};

    #[test]
    fn slots_parse_and_next_free() {
        assert_eq!(parse_slot("9:05").map(fmt_slot).as_deref(), Some("09:05"));
        assert!(parse_slot("24:00").is_none());
        assert!(parse_slot("9h").is_none());
        let slots = vec![parse_slot("09:00").unwrap(), parse_slot("19:00").unwrap()];
        // 10:00 giờ VN ngày 08/12 = 03:00 UTC: ô 09:00 hôm nay đã qua, lấy 19:00 (12:00 UTC).
        let now = datetime!(2026-12-08 03:00 UTC);
        let mut busy = HashSet::new();
        let a = next_slot(&slots, date!(2026 - 12 - 08), now, &busy).unwrap();
        assert_eq!(a, "2026-12-08T12:00:00Z");
        busy.insert(a);
        let b = next_slot(&slots, date!(2026 - 12 - 08), now, &busy).unwrap();
        assert_eq!(b, "2026-12-09T02:00:00Z");
        // Lọc: bỏ ô 19:00 hôm nay (ví dụ: quá gần bài "Đăng ngay") → sang 09:00 hôm sau.
        let empty = HashSet::new();
        let near = datetime!(2026-12-08 11:00 UTC);
        let c = next_slot_where(&slots, date!(2026 - 12 - 08), now, &empty, &|at| {
            (at - near).abs() >= Duration::hours(3)
        })
        .unwrap();
        assert_eq!(c, "2026-12-09T02:00:00Z");
    }
}
