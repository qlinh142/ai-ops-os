//! Đồng bộ an toàn Excel/Sheet ↔ phần mềm (P-066, luật bất biến 3: đồng bộ không âm thầm làm mất
//! chỉnh sửa trong phần mềm).
//!
//! Mỗi bài từ file có một **mốc đồng bộ**: giá trị từng trường sau lần đồng bộ gần nhất. Khi đồng bộ,
//! so ba bên theo từng trường:
//! - file giống mốc → giữ bản phần mềm (người dùng có thể đã sửa trong phần mềm);
//! - phần mềm giống mốc → lấy bản file;
//! - cả hai đổi và khác nhau → xung đột, chờ người dùng chọn. Trong lúc chờ, bài giữ bản phần mềm và
//!   các lần đồng bộ sau không tự đổi trường đó, chỉ cập nhật bản file mới nhất.
//!
//! Bài tạo trước 0.0.15 chưa có mốc: trường nào file khác phần mềm thì hỏi người dùng (một lần).

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use crate::calendar;
use crate::clock::{now_iso, parse_iso};
use crate::compat::Platform;
use crate::compose::{self, DraftInput};
use crate::{CoreError, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Field {
    Caption,
    YoutubeTitle,
    Platforms,
    PlannedAt,
}

impl Field {
    pub const ALL: [Field; 4] = [
        Field::Caption,
        Field::YoutubeTitle,
        Field::Platforms,
        Field::PlannedAt,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Field::Caption => "caption",
            Field::YoutubeTitle => "youtube_title",
            Field::Platforms => "platforms",
            Field::PlannedAt => "planned_at",
        }
    }

    fn parse(s: &str) -> Option<Field> {
        Field::ALL.into_iter().find(|f| f.as_str() == s)
    }

    fn idx(self) -> usize {
        self as usize
    }

    pub fn label(self) -> &'static str {
        match self {
            Field::Caption => "caption",
            Field::YoutubeTitle => "tiêu đề YouTube",
            Field::Platforms => "nền tảng",
            Field::PlannedAt => "giờ đăng",
        }
    }
}

/// Giá trị bốn trường, theo thứ tự `Field::ALL`. `None` = rỗng (không tiêu đề, không giờ).
/// Nền tảng là mảng JSON đã sắp xếp (dùng `platforms_key`).
pub type Vals = [Option<String>; 4];

pub fn platforms_key(p: &[Platform]) -> String {
    let mut v = p.to_vec();
    v.sort();
    v.dedup();
    serde_json::to_string(&v).expect("nền tảng luôn ra JSON")
}

fn parse_platforms(s: &str) -> Result<Vec<Platform>> {
    serde_json::from_str(s)
        .map_err(|_| CoreError::Invalid("nền tảng trong mốc đồng bộ hỏng".into()))
}

/// Giá trị hiện tại trong phần mềm của một bài (giờ = giờ hẹn nếu đã lên lịch, giờ dự kiến nếu nháp).
pub fn app_vals(view: &calendar::PostView) -> Vals {
    let d = &view.draft;
    [
        Some(d.caption.clone()),
        d.youtube_title.clone(),
        Some(platforms_key(&d.platforms)),
        view.at.clone(),
    ]
}

/// Ghi giá trị của một trường vào bài nháp sắp lưu.
pub fn set_field(input: &mut DraftInput, f: Field, v: &Option<String>) -> Result<()> {
    match f {
        Field::Caption => input.caption = v.clone().unwrap_or_default(),
        Field::YoutubeTitle => input.youtube_title = v.clone(),
        Field::Platforms => input.platforms = parse_platforms(v.as_deref().unwrap_or("[]"))?,
        Field::PlannedAt => input.planned_at = v.clone(),
    }
    Ok(())
}

pub fn load_base(conn: &Connection, post_id: &str) -> Result<Option<Vals>> {
    Ok(conn
        .query_row(
            "SELECT caption, youtube_title, platforms, planned_at FROM sync_base WHERE post_id = ?1",
            [post_id],
            |r| Ok([r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?]),
        )
        .optional()?)
}

pub fn save_base(conn: &Connection, post_id: &str, b: &Vals) -> Result<()> {
    conn.execute(
        "INSERT INTO sync_base (post_id, caption, youtube_title, platforms, planned_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(post_id) DO UPDATE SET caption = ?2, youtube_title = ?3, platforms = ?4,
           planned_at = ?5, updated_at = ?6",
        (post_id, &b[0], &b[1], &b[2], &b[3], now_iso()),
    )?;
    Ok(())
}

/// Xung đột đang chờ của một bài: trường → bản file.
pub fn pending(conn: &Connection, post_id: &str) -> Result<HashMap<Field, Option<String>>> {
    let mut st = conn.prepare("SELECT field, file_value FROM sync_conflicts WHERE post_id = ?1")?;
    let rows = st.query_map([post_id], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))
    })?;
    let mut out = HashMap::new();
    for r in rows {
        let (f, v) = r?;
        if let Some(f) = Field::parse(&f) {
            out.insert(f, v);
        }
    }
    Ok(out)
}

fn put_conflict(conn: &Connection, post_id: &str, f: Field, file: &Option<String>) -> Result<()> {
    conn.execute(
        "INSERT INTO sync_conflicts (post_id, field, file_value, detected_at) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(post_id, field) DO UPDATE SET file_value = ?3",
        (post_id, f.as_str(), file, now_iso()),
    )?;
    Ok(())
}

fn drop_conflict(conn: &Connection, post_id: &str, f: Field) -> Result<()> {
    conn.execute(
        "DELETE FROM sync_conflicts WHERE post_id = ?1 AND field = ?2",
        (post_id, f.as_str()),
    )?;
    Ok(())
}

/// Kết quả so ba bên cho một bài.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// Giá trị bài nên có sau đồng bộ.
    pub merged: Vals,
    /// Mốc mới, ghi khi đã áp dụng xong.
    pub base: Vals,
    /// Trường lấy theo file.
    pub take: Vec<Field>,
    /// Trường xung đột (mới hoặc đang chờ) kèm bản file mới nhất.
    pub conflicts: Vec<(Field, Option<String>)>,
    /// Xung đột đang chờ mà nay file và phần mềm đã giống nhau: tự đóng.
    pub settled: Vec<Field>,
}

/// So ba bên. `managed[i]` = file có quản lý trường đó lần này (cột Nền tảng/Giờ đăng để trống thì không).
pub fn plan(
    base: Option<&Vals>,
    app: &Vals,
    file: &Vals,
    managed: [bool; 4],
    waiting: &HashMap<Field, Option<String>>,
) -> Plan {
    let mut p = Plan {
        merged: app.clone(),
        base: base.cloned().unwrap_or_else(|| app.clone()),
        take: vec![],
        conflicts: vec![],
        settled: vec![],
    };
    for f in Field::ALL {
        let i = f.idx();
        let (a, fv) = (&app[i], &file[i]);
        if !managed[i] {
            if waiting.contains_key(&f) {
                // File thôi quản lý trường này: giữ bản phần mềm, đóng xung đột.
                p.settled.push(f);
                p.base[i] = a.clone();
            }
            continue;
        }
        if waiting.contains_key(&f) {
            if a == fv {
                p.settled.push(f);
                p.base[i] = fv.clone();
            } else {
                p.conflicts.push((f, fv.clone()));
            }
            continue;
        }
        match base {
            None => {
                if a == fv {
                    p.base[i] = fv.clone();
                } else {
                    p.conflicts.push((f, fv.clone()));
                }
            }
            Some(b) => {
                let bv = &b[i];
                if fv == bv {
                    // File không đổi: giữ bản phần mềm.
                } else if a == bv {
                    p.merged[i] = fv.clone();
                    p.base[i] = fv.clone();
                    p.take.push(f);
                } else if a == fv {
                    p.base[i] = fv.clone();
                } else {
                    p.conflicts.push((f, fv.clone()));
                }
            }
        }
    }
    p
}

/// Ghi xung đột mới/đang chờ và đóng xung đột đã hết. Gọi trong giao dịch nhập.
pub fn record(conn: &Connection, post_id: &str, p: &Plan) -> Result<()> {
    for (f, v) in &p.conflicts {
        put_conflict(conn, post_id, *f, v)?;
    }
    for f in &p.settled {
        drop_conflict(conn, post_id, *f)?;
    }
    Ok(())
}

/// Một trường đang chờ chọn phiên bản.
#[derive(Debug, Clone, Serialize)]
pub struct Conflict {
    pub post_id: String,
    pub video_file_name: String,
    pub field: Field,
    pub field_label: String,
    /// Bản trong phần mềm (đang dùng). Nền tảng là mảng JSON, giờ là ISO UTC.
    pub app_value: Option<String>,
    /// Bản trong file mới nhất.
    pub file_value: Option<String>,
    /// Bài đã lên lịch (chưa đăng): chọn bản file sẽ đặt lại lịch.
    pub scheduled: bool,
    pub detected_at: String,
}

/// Xung đột đang chờ, cũ trước. Bài đã bắt đầu đăng thì bỏ qua (và xóa xung đột của nó).
pub fn list(conn: &Connection) -> Result<Vec<Conflict>> {
    let rows: Vec<(String, String, Option<String>, String)> = {
        let mut st = conn.prepare(
            "SELECT post_id, field, file_value, detected_at FROM sync_conflicts
             ORDER BY detected_at, post_id, field",
        )?;
        let r = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
        r.collect::<std::result::Result<_, _>>()?
    };
    let mut out = Vec::new();
    for (post_id, field, file_value, detected_at) in rows {
        let Some(field) = Field::parse(&field) else {
            continue;
        };
        let view = match calendar::post(conn, &post_id) {
            Ok(v) => v,
            Err(CoreError::NotFound(_)) => continue,
            Err(e) => return Err(e),
        };
        if !view.targets.is_empty() && !view.content_editable {
            drop_conflict(conn, &post_id, field)?;
            continue;
        }
        let app = app_vals(&view);
        out.push(Conflict {
            post_id,
            video_file_name: view.draft.video_file_name.clone(),
            field,
            field_label: field.label().into(),
            app_value: app[field.idx()].clone(),
            file_value,
            scheduled: !view.targets.is_empty(),
            detected_at,
        });
    }
    Ok(out)
}

pub fn count(conn: &Connection) -> Result<usize> {
    Ok(list(conn)?.len())
}

/// Chọn phiên bản cho một trường. `use_file`: lấy bản file (bài đã lên lịch thì đặt lại lịch);
/// không thì giữ bản phần mềm. Cả hai cách đều cập nhật mốc = bản file, để lần đồng bộ sau
/// (file không đổi tiếp) không hỏi lại.
pub fn resolve(
    conn: &mut Connection,
    post_id: &str,
    field: Field,
    use_file: bool,
    now: OffsetDateTime,
) -> Result<()> {
    let file: Option<Option<String>> = conn
        .query_row(
            "SELECT file_value FROM sync_conflicts WHERE post_id = ?1 AND field = ?2",
            (post_id, field.as_str()),
            |r| r.get(0),
        )
        .optional()?;
    let Some(file) = file else {
        return Err(CoreError::NotFound("xung đột này đã được xử lý".into()));
    };
    let view = calendar::post(conn, post_id)?;
    let scheduled = !view.targets.is_empty();
    if scheduled && !view.content_editable {
        drop_conflict(conn, post_id, field)?;
        return Err(CoreError::Invalid(
            "bài đã bắt đầu đăng, không đổi nội dung được nữa".into(),
        ));
    }
    if use_file {
        let d = &view.draft;
        let mut input = DraftInput {
            video_id: d.video_id.clone(),
            caption: d.caption.clone(),
            youtube_title: d.youtube_title.clone(),
            platforms: d.platforms.clone(),
            planned_at: view.at.clone(),
        };
        set_field(&mut input, field, &file)?;
        if scheduled {
            let at = input.planned_at.clone().ok_or_else(|| {
                CoreError::Invalid("file không có giờ đăng cho bài đã lên lịch".into())
            })?;
            if parse_iso(&at).is_some_and(|t| t <= now) {
                return Err(CoreError::Invalid(
                    "giờ trong file đã qua, hãy giữ bản phần mềm rồi đổi giờ trên lịch".into(),
                ));
            }
            calendar::edit_scheduled(
                conn,
                post_id,
                &input,
                &at,
                view.youtube_privacy.as_deref(),
                now,
            )?;
        } else {
            compose::update(conn, post_id, &input)?;
        }
    }
    let after = calendar::post(conn, post_id)?;
    let mut base = load_base(conn, post_id)?.unwrap_or_else(|| app_vals(&after));
    base[field.idx()] = file;
    save_base(conn, post_id, &base)?;
    drop_conflict(conn, post_id, field)?;
    Ok(())
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct ResolveAll {
    pub done: usize,
    /// "Tên video: lý do" cho bài không áp dụng được (xung đột vẫn chờ).
    pub failed: Vec<String>,
}

/// "Áp dụng cho tất cả": chỉ các xung đột cùng loại trường (P-066), không lan sang trường khác.
pub fn resolve_all(
    conn: &mut Connection,
    field: Field,
    use_file: bool,
    now: OffsetDateTime,
) -> Result<ResolveAll> {
    let items: Vec<Conflict> = list(conn)?
        .into_iter()
        .filter(|c| c.field == field)
        .collect();
    let mut out = ResolveAll::default();
    for c in items {
        match resolve(conn, &c.post_id, field, use_file, now) {
            Ok(()) => out.done += 1,
            Err(e) => out.failed.push(format!("{}: {e}", c.video_file_name)),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(c: &str, t: Option<&str>, p: &str, at: Option<&str>) -> Vals {
        [
            Some(c.into()),
            t.map(Into::into),
            Some(p.into()),
            at.map(Into::into),
        ]
    }
    const ALL: [bool; 4] = [true; 4];

    #[test]
    fn file_unchanged_keeps_app_edit() {
        let b = v("A", None, "[]", None);
        let app = v("C", None, "[]", None);
        let p = plan(Some(&b), &app, &b, ALL, &HashMap::new());
        assert_eq!(p.merged, app);
        assert!(p.take.is_empty() && p.conflicts.is_empty());
        assert_eq!(p.base, b);
    }

    #[test]
    fn app_unchanged_takes_file() {
        let b = v("A", None, "[]", None);
        let file = v("B", None, "[]", Some("2026-12-10T02:00:00Z"));
        let p = plan(Some(&b), &b, &file, ALL, &HashMap::new());
        assert_eq!(p.merged, file);
        assert_eq!(p.take, vec![Field::Caption, Field::PlannedAt]);
        assert_eq!(p.base, file);
    }

    #[test]
    fn both_changed_is_conflict_per_field() {
        let b = v("A", Some("T"), "[]", None);
        // File đổi caption và tiêu đề; phần mềm đổi caption (khác) và giờ.
        let file = v("B", Some("T2"), "[]", None);
        let app = v("C", Some("T"), "[]", Some("2026-12-10T02:00:00Z"));
        let p = plan(Some(&b), &app, &file, ALL, &HashMap::new());
        assert_eq!(p.conflicts, vec![(Field::Caption, Some("B".into()))]);
        assert_eq!(p.take, vec![Field::YoutubeTitle]);
        assert_eq!(
            p.merged[0],
            Some("C".into()),
            "caption giữ bản phần mềm khi xung đột"
        );
        assert_eq!(p.merged[1], Some("T2".into()));
        assert_eq!(p.merged[3], app[3], "giờ sửa trong phần mềm được giữ");
    }

    #[test]
    fn same_change_on_both_sides_is_not_conflict() {
        let b = v("A", None, "[]", None);
        let both = v("B", None, "[]", None);
        let p = plan(Some(&b), &both, &both, ALL, &HashMap::new());
        assert!(p.conflicts.is_empty() && p.take.is_empty());
        assert_eq!(p.base, both);
    }

    #[test]
    fn pending_conflict_is_not_overwritten_by_later_sync() {
        let b = v("A", None, "[]", None);
        let app = v("C", None, "[]", None);
        let mut waiting = HashMap::new();
        waiting.insert(Field::Caption, Some("B".to_string()));
        // File đổi tiếp sang D: vẫn giữ C, cập nhật bản file đang chờ thành D.
        let file = v("D", None, "[]", None);
        let p = plan(Some(&b), &app, &file, ALL, &waiting);
        assert_eq!(p.merged[0], Some("C".into()));
        assert_eq!(p.conflicts, vec![(Field::Caption, Some("D".into()))]);
        assert!(p.take.is_empty());
        // File sửa về đúng bản phần mềm: xung đột tự đóng.
        let p = plan(Some(&b), &app, &app, ALL, &waiting);
        assert_eq!(p.settled, vec![Field::Caption]);
        assert!(p.conflicts.is_empty());
    }

    #[test]
    fn legacy_post_without_base_asks_when_different() {
        let app = v("C", None, "[\"threads\"]", None);
        let file = v("B", None, "[\"threads\"]", None);
        let p = plan(None, &app, &file, ALL, &HashMap::new());
        assert_eq!(p.conflicts, vec![(Field::Caption, Some("B".into()))]);
        assert!(p.take.is_empty());
        let p = plan(None, &app, &app, ALL, &HashMap::new());
        assert!(p.conflicts.is_empty());
    }

    #[test]
    fn unmanaged_columns_keep_app_value() {
        let b = v("A", None, "[\"threads\"]", Some("2026-12-10T02:00:00Z"));
        let app = v("A", None, "[\"youtube\"]", Some("2026-12-11T02:00:00Z"));
        let file = v("A", None, "[]", None);
        let p = plan(
            Some(&b),
            &app,
            &file,
            [true, true, false, false],
            &HashMap::new(),
        );
        assert_eq!(p.merged, app);
        assert!(p.take.is_empty() && p.conflicts.is_empty());
    }
}
