//! Chế độ tự động theo cột "Trạng thái" của file caption (0.0.38).
//!
//! Sau mỗi lần đồng bộ, khi người dùng đã bật:
//! - Dòng "Đăng ngay": bài nháp được đặt đăng ngay; bài từ file đã lên lịch (chưa đăng) được dời về bây giờ.
//! - Dòng "Lên lịch": bài nháp được tự xếp vào khung giờ đăng, tối đa `PER_DAY` bài mỗi ngày, cách mọi bài khác
//!   ít nhất `GAP`. Bài "Lên lịch" đã hẹn quá gần bài "Đăng ngay" vừa đặt được dời sang ô sau.
//! - 0.0.53: dòng "Đăng ngay" vừa được đặt đăng (cột Nền tảng trống hoặc có TikTok) còn được đưa vào danh sách
//!   gửi vào hộp thư TikTok (`AutoReport::tiktok_post_ids`), nếu đã kết nối TikTok và video chưa từng gửi. Phần
//!   gửi (gọi mạng, token) do lớp ứng dụng làm sau khi đồng bộ xong, qua `tiktok::begin_send` như nút bấm tay.
//! - Bài đăng xong trên mọi nền tảng đã chọn: trả về ô cần ghi "Đã đăng" (`done_cells`).
//! - 0.0.56: file có cột "Ghi chú": ghi kết quả gửi TikTok của dòng (`note_cells`), kể cả lý do không gửi được.
//!
//! Mọi bước đặt lịch đi qua `queue::schedule` và `calendar::move_post`, nên luật chống đăng trùng, kiểm nội
//! dung và kiểm tài khoản giữ nguyên. Không đổi trạng thái target trực tiếp.

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use time::{Duration, OffsetDateTime};

use crate::clock::{parse_iso, to_iso};
use crate::compat::{CompatStatus, Platform};
use crate::excel::{RowState, SheetRow};
use crate::platforms::gdrive::CellWrite;
use crate::{calendar, compose, excel, library, queue, Result};

/// Khoảng cách tối thiểu giữa bài tự xếp và bài khác (gồm bài "Đăng ngay").
pub const GAP: Duration = Duration::hours(3);
/// Số bài tối đa mỗi ngày (giờ Việt Nam) khi tự xếp bài "Lên lịch".
pub const PER_DAY: usize = 2;
/// Chữ ghi vào cột Trạng thái khi bài đã đăng xong.
pub const DONE_TEXT: &str = "Đã đăng";
/// Nền tảng mặc định cho dòng "Đăng ngay" khi cột Nền tảng để trống (quy ước người dùng, 21/12/2026).
/// TikTok không nằm ở đây vì không phải target đăng: dòng "Đăng ngay" được gửi vào hộp thư TikTok riêng.
pub const NOW_PLATFORMS: [Platform; 3] =
    [Platform::Facebook, Platform::Instagram, Platform::Youtube];
/// Nền tảng mặc định cho dòng "Lên lịch" khi cột Nền tảng để trống.
pub const SCHEDULE_PLATFORMS: [Platform; 2] = [Platform::Instagram, Platform::Youtube];

/// Quét lại nguồn nội dung mỗi bấy nhiêu phút khi bật.
pub const SCAN_MINUTES: i64 = 10;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutoReport {
    /// Tên video được đặt đăng ngay.
    pub posted_now: Vec<String>,
    /// "tên video → giờ (ISO UTC)" được tự xếp.
    pub planned: Vec<String>,
    /// Số bài "Lên lịch" được dời ra xa bài "Đăng ngay".
    #[serde(default)]
    pub moved: usize,
    /// "tên video: lý do" cho bài không đặt được. Bài lỗi không chặn bài khác.
    pub errors: Vec<String>,
    /// Số ô đã ghi vào Google Sheet ("Đã đăng" ở cột Trạng thái, 0.0.56: ghi chú TikTok ở cột Ghi chú).
    #[serde(default)]
    pub written: usize,
    /// Lý do không ghi được vào Sheet (vd. file Excel trên máy, chưa có quyền).
    #[serde(default)]
    pub write_error: Option<String>,
    /// 0.0.43: dòng "Đăng ngay" đã được đăng trước đó nhưng còn nền tảng lỗi hoặc cần kiểm tra
    /// ("tên video: Facebook lỗi, ..."), để người dùng biết vì sao chưa có "Đã đăng" và vào Hàng đợi xử lý.
    #[serde(default)]
    pub stuck: Vec<String>,
    /// 0.0.53: tên video sẽ được gửi vào hộp thư TikTok sau lần đồng bộ này.
    #[serde(default)]
    pub tiktok_queued: Vec<String>,
    /// Bài (post id) cần gửi vào hộp thư TikTok, theo thứ tự dòng trong file. Không gửi ra giao diện.
    #[serde(skip)]
    pub tiktok_post_ids: Vec<String>,
}

pub fn enabled(conn: &Connection) -> Result<bool> {
    Ok(
        conn.query_row("SELECT sheet_auto FROM settings WHERE id = 1", [], |r| {
            r.get::<_, i64>(0)
        })? != 0,
    )
}

pub fn set_enabled(conn: &Connection, on: bool) -> Result<()> {
    conn.execute(
        "UPDATE settings SET sheet_auto = ?1 WHERE id = 1",
        [on as i64],
    )?;
    Ok(())
}

/// Bài của video này (hoặc bản chép) có nền tảng lỗi hoặc cần kiểm tra: "tên video: Facebook lỗi, Threads cần kiểm tra".
fn stuck_note(conn: &Connection, video_id: &str) -> Result<Option<String>> {
    let mut st = conn.prepare(&format!(
        "SELECT p.id, t.platform, t.status FROM posts p JOIN videos v ON v.id = p.video_id
         JOIN videos me ON me.id = ?1 JOIN post_targets t ON t.post_id = p.id
         WHERE {} AND t.status IN ('failed', 'needs_review')
         ORDER BY p.updated_at DESC, t.platform",
        queue::SAME_CONTENT
    ))?;
    let rows: Vec<(String, String, String)> = st
        .query_map([video_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let Some(first) = rows.first().map(|r| r.0.clone()) else {
        return Ok(None);
    };
    let parts: Vec<String> = rows
        .iter()
        .filter(|r| r.0 == first)
        .map(|(_, p, s)| {
            let name = Platform::parse_loose(p)
                .map(|p| p.label())
                .unwrap_or(p.as_str());
            let what = if s == "failed" {
                "lỗi"
            } else {
                "cần kiểm tra"
            };
            format!("{name} {what}")
        })
        .collect();
    Ok(Some(format!(
        "{}: {}",
        name_of(conn, &first),
        parts.join(", ")
    )))
}

fn name_of(conn: &Connection, post_id: &str) -> String {
    compose::get(conn, post_id)
        .map(|d| d.video_file_name)
        .unwrap_or_else(|_| "Bài".into())
}

/// Đặt nền tảng của bài nháp theo trạng thái (bộ mặc định), bỏ nền tảng mà video không đăng được.
/// Dòng có ghi cột Nền tảng thì giữ nguyên. Lỗi trả về để báo theo bài.
fn apply_defaults(conn: &mut Connection, r: &SheetRow, post_id: &str) -> Result<()> {
    if r.explicit_platforms {
        return Ok(());
    }
    let wanted: &[Platform] = match r.state {
        RowState::Now => &NOW_PLATFORMS,
        RowState::Schedule => &SCHEDULE_PLATFORMS,
        _ => return Ok(()),
    };
    let draft = compose::get(conn, post_id)?;
    let video = library::get_video(conn, &draft.video_id)?;
    let ok: Vec<Platform> = wanted
        .iter()
        .copied()
        .filter(|p| {
            video
                .compat
                .iter()
                .any(|c| c.platform == *p && c.status != CompatStatus::Blocked)
        })
        .collect();
    if ok.is_empty() {
        return Err(crate::CoreError::Invalid(
            "video không hợp nền tảng nào trong bộ mặc định của trạng thái".into(),
        ));
    }
    if ok != draft.platforms {
        let rep = compose::set_platforms(conn, &[post_id.to_string()], &ok)?;
        if let Some(e) = rep.errors.first() {
            return Err(crate::CoreError::Invalid(e.clone()));
        }
    }
    Ok(())
}

/// Giờ hẹn chung của bài (target `scheduled` sớm nhất).
fn scheduled_at(conn: &Connection, post_id: &str) -> Result<Option<OffsetDateTime>> {
    let at: Option<String> = conn
        .query_row(
            "SELECT MIN(scheduled_at) FROM post_targets WHERE post_id = ?1 AND status = 'scheduled'",
            [post_id],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    Ok(at.as_deref().and_then(parse_iso))
}

/// Đăng và xếp lịch theo cột Trạng thái. Lỗi từng bài ghi vào báo cáo, không dừng các bài khác.
/// Đưa bài vừa được đặt "Đăng ngay" vào danh sách gửi TikTok khi dòng muốn TikTok và video chưa từng gửi.
/// Chỉ bài vừa đặt trong lần này: bài "Đăng ngay" cũ đã đăng xong không bị gửi sang TikTok hàng loạt.
fn queue_tiktok(
    conn: &Connection,
    report: &mut AutoReport,
    r: &SheetRow,
    post_id: &str,
) -> Result<()> {
    if r.tiktok
        && !report.tiktok_post_ids.iter().any(|p| p == post_id)
        && crate::tiktok::auto_ready(conn, &r.video_id)?
    {
        report.tiktok_post_ids.push(post_id.to_string());
        report.tiktok_queued.push(name_of(conn, post_id));
    }
    Ok(())
}

pub fn run(conn: &mut Connection, rows: &[SheetRow], now: OffsetDateTime) -> Result<AutoReport> {
    let mut report = AutoReport::default();
    let privacy = calendar::settings(conn)?.youtube_privacy;
    let fail = |report: &mut AutoReport, name: String, e: crate::CoreError| {
        if report.errors.len() < 50 {
            report.errors.push(format!("{name}: {e}"));
        }
    };

    // 1. "Đăng ngay" trước bài "Lên lịch". Dòng trống: không làm gì (chỉ là bài nháp).
    let mut now_count = 0;
    for r in rows.iter().filter(|r| r.state == RowState::Now) {
        if let Some(id) = compose::find_excel_draft(conn, &r.video_id)? {
            if let Err(e) = apply_defaults(conn, r, &id) {
                fail(&mut report, name_of(conn, &id), e);
                continue;
            }
            match queue::schedule(conn, &id, None, Some(&privacy), now) {
                Ok(_) => {
                    now_count += 1;
                    report.posted_now.push(name_of(conn, &id));
                    queue_tiktok(conn, &mut report, r, &id)?;
                }
                Err(e) => fail(&mut report, name_of(conn, &id), e),
            }
        } else if let Some(id) = excel::find_excel_scheduled(conn, &r.video_id)? {
            // Bài đã tự xếp lịch trước đó, nay được đánh "Đăng ngay": dời về bây giờ.
            if scheduled_at(conn, &id)?.is_some_and(|t| t > now + Duration::minutes(2)) {
                match calendar::move_post(conn, &id, &to_iso(now), now) {
                    Ok(_) => {
                        now_count += 1;
                        report.posted_now.push(name_of(conn, &id));
                        queue_tiktok(conn, &mut report, r, &id)?;
                    }
                    Err(e) => fail(&mut report, name_of(conn, &id), e),
                }
            }
        } else if let Some(note) = stuck_note(conn, &r.video_id)? {
            // Đã đăng trước đó, còn nền tảng lỗi: không tự đăng lại (chống trùng), chỉ báo.
            if report.stuck.len() < 50 {
                report.stuck.push(note);
            }
        }
    }

    // 2. Bài "Lên lịch" đã hẹn quá gần bài "Đăng ngay" vừa đặt: dời sang ô sau.
    let mut placed: Vec<OffsetDateTime> = Vec::new();
    if now_count > 0 {
        for r in rows.iter().filter(|r| r.state == RowState::Schedule) {
            let Some(id) = excel::find_excel_scheduled(conn, &r.video_id)? else {
                continue;
            };
            let Some(at) = scheduled_at(conn, &id)? else {
                continue;
            };
            if at >= now + GAP || at <= now + Duration::minutes(5) {
                continue;
            }
            let slot = calendar::next_auto_slot(conn, now, GAP, PER_DAY, &placed)?;
            let Some(slot) = slot else { continue };
            match calendar::move_post(conn, &id, &slot, now) {
                Ok(_) => {
                    report.moved += 1;
                    placed.extend(parse_iso(&slot));
                }
                Err(e) => fail(&mut report, name_of(conn, &id), e),
            }
        }
    }

    // 3. Bài "Lên lịch" còn là nháp: tự xếp lịch, giữ thứ tự dòng trong file.
    for r in rows.iter().filter(|r| r.state == RowState::Schedule) {
        let Some(id) = compose::find_excel_draft(conn, &r.video_id)? else {
            continue;
        };
        if let Err(e) = apply_defaults(conn, r, &id) {
            fail(&mut report, name_of(conn, &id), e);
            continue;
        }
        // Giờ đăng ghi trong file (còn ở tương lai) được ưu tiên.
        let planned = compose::get(conn, &id)?
            .planned_at
            .as_deref()
            .and_then(parse_iso)
            .filter(|t| *t > now + Duration::minutes(5));
        let slot = match planned {
            Some(t) => Some(to_iso(t)),
            None => calendar::next_auto_slot(conn, now, GAP, PER_DAY, &placed)?,
        };
        let Some(slot) = slot else {
            fail(
                &mut report,
                name_of(conn, &id),
                crate::CoreError::Invalid("hết ô giờ trong 1 năm tới".into()),
            );
            continue;
        };
        match queue::schedule(conn, &id, Some(&slot), Some(&privacy), now) {
            Ok(_) => {
                report
                    .planned
                    .push(format!("{} → {slot}", name_of(conn, &id)));
                placed.extend(parse_iso(&slot));
            }
            Err(e) => fail(&mut report, name_of(conn, &id), e),
        }
    }
    Ok(report)
}

/// Video (hoặc bản chép cùng nội dung) có bài đã đăng xong: có nền tảng `published` và không còn nền tảng
/// nào đang chờ, đang đăng, lỗi hay cần xem lại.
fn posted(conn: &Connection, video_id: &str) -> Result<bool> {
    Ok(conn.query_row(
        &format!(
            "SELECT EXISTS(SELECT 1 FROM posts p JOIN videos v ON v.id = p.video_id JOIN videos me ON me.id = ?1
             WHERE {}
             AND EXISTS (SELECT 1 FROM post_targets t WHERE t.post_id = p.id AND t.status = 'published')
             AND NOT EXISTS (SELECT 1 FROM post_targets t WHERE t.post_id = p.id
                             AND t.status NOT IN ('draft', 'published')))",
            queue::SAME_CONTENT
        ),
        [video_id],
        |r| r.get(0),
    )?)
}

/// 0.0.56: ô "Ghi chú" cần ghi kết quả gửi TikTok. Chỉ ghi khi chữ mới khác chữ đang có, và ô đang trống hoặc
/// là ghi chú phần mềm ghi trước đó (bắt đầu bằng "TikTok"); ghi chú người dùng tự viết thì giữ nguyên.
pub fn note_cells(conn: &Connection, rows: &[SheetRow]) -> Result<Vec<CellWrite>> {
    let mut out = Vec::new();
    for r in rows {
        let Some(col) = r.note_col else { continue };
        let ours = r.note.is_empty() || r.note.starts_with(crate::tiktok::NOTE_PREFIX);
        if !ours {
            continue;
        }
        let wants = r.tiktok && r.state == RowState::Now;
        let Some(note) = crate::tiktok::sheet_note(conn, &r.video_id, wants)? else {
            continue;
        };
        if note != r.note {
            out.push(CellWrite {
                tab: r.tab.clone(),
                row: r.row,
                col,
                value: note,
            });
        }
    }
    Ok(out)
}

/// Ô "Trạng thái" cần ghi "Đã đăng": dòng chưa ghi, file có cột Trạng thái, video đã đăng xong.
pub fn done_cells(conn: &Connection, rows: &[SheetRow]) -> Result<Vec<CellWrite>> {
    let mut out = Vec::new();
    for r in rows {
        let Some(col) = r.status_col else { continue };
        if r.state == RowState::Done || !posted(conn, &r.video_id)? {
            continue;
        }
        out.push(CellWrite {
            tab: r.tab.clone(),
            row: r.row,
            col,
            value: DONE_TEXT.into(),
        });
    }
    Ok(out)
}
