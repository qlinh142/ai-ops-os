//! Sao lưu và khôi phục DB (D-104, ARCHITECTURE mục 8): mỗi ngày một bản lúc cuối ngày (23:50 giờ Việt Nam), giữ 7 bản.
//! Sao lưu bằng `VACUUM INTO` (bản chụp nhất quán khi DB đang mở). Khôi phục làm qua hai bước để
//! không đè file khi kết nối đang mở: `stage_restore` kiểm bản sao lưu rồi đặt sẵn, lần khởi động sau
//! `apply_pending_restore` mới thay file (giữ lại bản trước khi khôi phục).

use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags};
use time::OffsetDateTime;

use crate::{CoreError, Result};

pub const KEEP: usize = 7;
const PREFIX: &str = "data-";
const SUFFIX: &str = ".db";

fn stamp(t: OffsetDateTime) -> String {
    format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}",
        t.year(),
        u8::from(t.month()),
        t.day(),
        t.hour(),
        t.minute(),
        t.second()
    )
}

/// Bản sao lưu, mới nhất trước. Tên file `data-YYYYMMDD-HHMMSS.db` (giờ UTC) nên sắp theo tên là sắp theo thời gian.
pub fn list(dir: &Path) -> Result<Vec<PathBuf>> {
    if !dir.exists() {
        return Ok(vec![]);
    }
    let mut out: Vec<PathBuf> = fs::read_dir(dir)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
                n.starts_with(PREFIX)
                    && n.ends_with(SUFFIX)
                    && n.len() == PREFIX.len() + 15 + SUFFIX.len()
            })
        })
        .collect();
    out.sort();
    out.reverse();
    Ok(out)
}

pub fn backup_now(conn: &Connection, dir: &Path, now: OffsetDateTime) -> Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let path = dir.join(format!("{PREFIX}{}{SUFFIX}", stamp(now)));
    if path.exists() {
        return Ok(path);
    }
    let target = path
        .to_str()
        .ok_or_else(|| CoreError::Invalid("đường dẫn sao lưu không phải UTF-8".into()))?;
    conn.execute("VACUUM INTO ?1", [target])?;
    for old in list(dir)?.into_iter().skip(KEEP) {
        fs::remove_file(old)?;
    }
    Ok(path)
}

/// Giờ sao lưu cuối ngày theo giờ Việt Nam (0.0.33, chủ dự án chốt: lưu lúc gần nửa đêm cho chắc).
pub const END_OF_DAY_VN: (u8, u8) = (23, 50);

/// Mốc sao lưu cuối ngày gần nhất không sau `now` (23:50 giờ Việt Nam = 16:50 UTC).
pub fn last_due(now: OffsetDateTime) -> OffsetDateTime {
    last_due_at(now, END_OF_DAY_VN)
}

/// Mốc `(giờ, phút)` giờ Việt Nam gần nhất không sau `now` (dùng chung cho sao lưu và quét hằng ngày).
pub fn last_due_at(now: OffsetDateTime, (h, m): (u8, u8)) -> OffsetDateTime {
    let now = now.to_offset(time::UtcOffset::UTC);
    let utc_minutes = (h as i64 * 60 + m as i64 - 7 * 60).rem_euclid(24 * 60);
    let today = now
        .replace_time(time::Time::MIDNIGHT)
        .saturating_add(time::Duration::minutes(utc_minutes));
    if today <= now {
        today
    } else {
        today - time::Duration::days(1)
    }
}

/// Cần sao lưu khi bản mới nhất có trước mốc cuối ngày gần nhất. Máy mở lúc 23:50 thì lưu lúc đó;
/// máy tắt qua đêm thì lưu ngay lần mở sau (vẫn là trạng thái cuối ngày hôm trước).
pub fn needs_daily(dir: &Path, now: OffsetDateTime) -> Result<bool> {
    let due = stamp(last_due(now));
    Ok(list(dir)?
        .first()
        .and_then(|p| {
            p.file_name()?
                .to_str()
                .map(|n| n[PREFIX.len()..PREFIX.len() + 15].to_string())
        })
        .is_none_or(|d| d < due))
}

fn pending_path(data: &Path) -> PathBuf {
    data.with_extension("db.restore")
}

/// Kiểm bản sao lưu (mở được, integrity_check ok, đúng là DB của phần mềm) rồi đặt sẵn để khôi phục ở lần khởi động sau.
pub fn stage_restore(data: &Path, backup: &Path) -> Result<()> {
    {
        let c = Connection::open_with_flags(backup, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let ok: String = c.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
        if ok != "ok" {
            return Err(CoreError::Invalid("bản sao lưu bị hỏng".into()));
        }
        let ours: bool = c.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='schema_migrations')",
            [],
            |r| r.get(0),
        )?;
        if !ours {
            return Err(CoreError::Invalid(
                "file này không phải bản sao lưu của Content Publisher".into(),
            ));
        }
    }
    fs::copy(backup, pending_path(data))?;
    Ok(())
}

/// Gọi lúc khởi động, TRƯỚC khi mở DB. Có bản đặt sẵn thì thay file, giữ bản cũ ở `data.db.before-restore`.
pub fn apply_pending_restore(data: &Path) -> Result<bool> {
    let pending = pending_path(data);
    if !pending.exists() {
        return Ok(false);
    }
    if data.exists() {
        fs::rename(data, data.with_extension("db.before-restore"))?;
    }
    for ext in ["db-wal", "db-shm"] {
        let side = data.with_extension(ext);
        if side.exists() {
            fs::remove_file(side)?;
        }
    }
    fs::rename(&pending, data)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::datetime;

    #[test]
    fn stamp_is_sortable() {
        assert_eq!(stamp(datetime!(2026-12-06 08:05:09 UTC)), "20261206-080509");
    }
}
