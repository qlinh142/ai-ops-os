#![allow(dead_code)]
use ai_ops_core::{clock::now_iso, db};
use rusqlite::Connection;

pub fn mem() -> Connection {
    db::open_in_memory().expect("mở DB thử")
}

/// Tạo một video, một tài khoản và một target ở trạng thái cho trước. Trả về id target.
pub fn seed_target(conn: &Connection, platform: &str, status: &str) -> String {
    let now = now_iso();
    let folder = db::new_id();
    let video = db::new_id();
    let account = db::new_id();
    let post = db::new_id();
    let target = db::new_id();
    conn.execute(
        "INSERT INTO library_folders (id, path, added_at) VALUES (?1, ?2, ?3)",
        (&folder, format!("/videos/{folder}"), &now),
    )
    .unwrap();
    conn.execute(
        "INSERT INTO videos (id, folder_id, source_path, file_name, size_bytes, source_modified_at, first_seen_at, last_seen_at)
         VALUES (?1, ?2, ?3, 'a.mp4', 100 + (SELECT COUNT(*) FROM videos), ?4, ?4, ?4)",
        (&video, &folder, format!("/videos/{video}.mp4"), &now),
    )
    .unwrap();
    conn.execute(
        "INSERT INTO platform_accounts (id, platform, external_account_id, display_name, credential_key, connected_at)
         VALUES (?1, ?2, ?3, 'Test', ?4, ?5)",
        (&account, platform, format!("ext-{account}"), format!("ai-ops-os/{platform}/{account}"), &now),
    )
    .unwrap();
    conn.execute(
        "INSERT INTO posts (id, video_id, created_at, updated_at) VALUES (?1, ?2, ?3, ?3)",
        (&post, &video, &now),
    )
    .unwrap();
    let scheduled_at = if status == "draft" {
        None
    } else {
        Some(now.clone())
    };
    let privacy = if platform == "youtube" {
        Some("private")
    } else {
        None
    };
    let external_post_id = if status == "published" {
        Some("p1")
    } else {
        None
    };
    conn.execute(
        "INSERT INTO post_targets (id, post_id, platform_account_id, platform, format, status, scheduled_at, privacy_status, external_post_id, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, 'video', ?5, ?6, ?7, ?8, ?9, ?9)",
        rusqlite::params![target, post, account, platform, status, scheduled_at, privacy, external_post_id, now],
    )
    .unwrap();
    target
}

pub fn status_of(conn: &Connection, id: &str) -> String {
    conn.query_row("SELECT status FROM post_targets WHERE id = ?1", [id], |r| {
        r.get(0)
    })
    .unwrap()
}
