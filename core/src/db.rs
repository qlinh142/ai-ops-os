//! Mở SQLite và chạy migration (ADR-B-02).

use std::path::Path;

pub use rusqlite::Connection;

use crate::clock::now_iso;
use crate::Result;

/// Migration theo thứ tự. Đã phát hành thì không sửa, chỉ thêm phần tử mới.
const MIGRATIONS: &[(&str, &str)] = &[
    ("0001_v0", include_str!("../migrations/0001_v0.sql")),
    (
        "0002_desktop",
        include_str!("../migrations/0002_desktop.sql"),
    ),
    (
        "0003_app_lock",
        include_str!("../migrations/0003_app_lock.sql"),
    ),
    (
        "0004_compose",
        include_str!("../migrations/0004_compose.sql"),
    ),
    ("0005_drive", include_str!("../migrations/0005_drive.sql")),
    (
        "0006_calendar",
        include_str!("../migrations/0006_calendar.sql"),
    ),
    (
        "0007_drive_dir",
        include_str!("../migrations/0007_drive_dir.sql"),
    ),
    (
        "0008_sync_base",
        include_str!("../migrations/0008_sync_base.sql"),
    ),
    (
        "0009_drive_retry",
        include_str!("../migrations/0009_drive_retry.sql"),
    ),
    (
        "0010_video_code",
        include_str!("../migrations/0010_video_code.sql"),
    ),
    (
        "0011_daily_scan",
        include_str!("../migrations/0011_daily_scan.sql"),
    ),
    (
        "0012_sheet_auto",
        include_str!("../migrations/0012_sheet_auto.sql"),
    ),
    (
        "0013_login_name",
        include_str!("../migrations/0013_login_name.sql"),
    ),
    ("0014_tiktok", include_str!("../migrations/0014_tiktok.sql")),
    (
        "0015_tiktok_direct",
        include_str!("../migrations/0015_tiktok_direct.sql"),
    ),
];

fn configure(conn: &Connection) -> Result<()> {
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    Ok(())
}

pub fn open(path: &Path) -> Result<Connection> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let conn = Connection::open(path)?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    configure(&conn)?;
    migrate(&conn)?;
    Ok(conn)
}

pub fn open_in_memory() -> Result<Connection> {
    let conn = Connection::open_in_memory()?;
    configure(&conn)?;
    migrate(&conn)?;
    Ok(conn)
}

pub fn migrate(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (name TEXT PRIMARY KEY, applied_at TEXT NOT NULL);",
    )?;
    for (name, sql) in MIGRATIONS {
        let done: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE name = ?1)",
            [name],
            |r| r.get(0),
        )?;
        if done {
            continue;
        }
        let tx = conn.unchecked_transaction()?;
        tx.execute_batch(sql)?;
        tx.execute(
            "INSERT INTO schema_migrations (name, applied_at) VALUES (?1, ?2)",
            (name, now_iso()),
        )?;
        tx.commit()?;
    }
    Ok(())
}

pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}
