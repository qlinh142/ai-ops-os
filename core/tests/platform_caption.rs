//! P-014: một caption chung, phần mềm tự chuyển cho từng nền tảng (Instagram giữ 5 hashtag đầu).
mod common;

use ai_ops_core::compat::Platform;
use ai_ops_core::compose::{self, DraftInput};

#[test]
fn instagram_target_gets_first_five_hashtags_others_keep_all() {
    let mut conn = common::mem();
    let now = ai_ops_core::clock::now_iso();
    let folder = ai_ops_core::db::new_id();
    conn.execute(
        "INSERT INTO library_folders (id, path, added_at) VALUES (?1, '/v', ?2)",
        (&folder, &now),
    )
    .unwrap();
    let vid = ai_ops_core::db::new_id();
    conn.execute(
        "INSERT INTO videos (id, folder_id, source_path, file_name, size_bytes, duration_ms, width, height, source_modified_at, first_seen_at, last_seen_at)
         VALUES (?1, ?2, '/v/a.mp4', 'a.mp4', 1000, 30000, 1080, 1920, ?3, ?3, ?3)",
        rusqlite::params![vid, folder, now],
    )
    .unwrap();
    for p in [Platform::Instagram, Platform::Threads] {
        ai_ops_core::accounts::upsert(
            &conn,
            p,
            "ext",
            "Kênh",
            &format!("cp/{}", p.as_str()),
            &[],
            None,
        )
        .unwrap();
    }
    let caption = "Shopping vui\n#a #b #c #d #e #f";
    let d = compose::create(
        &conn,
        &DraftInput {
            video_id: vid,
            caption: caption.into(),
            youtube_title: None,
            platforms: vec![Platform::Instagram, Platform::Threads],
            planned_at: None,
        },
        "manual",
    )
    .unwrap();
    assert!(
        d.issues.iter().all(|i| i.level != compose::Level::Error),
        "6 hashtag không chặn: {:?}",
        d.issues
    );
    let at = ai_ops_core::clock::to_iso(time::OffsetDateTime::now_utc() + time::Duration::days(1));
    ai_ops_core::queue::schedule(
        &mut conn,
        &d.id,
        Some(&at),
        None,
        time::OffsetDateTime::now_utc(),
    )
    .unwrap();
    let cap = |p: &str| -> String {
        conn.query_row(
            "SELECT caption FROM post_targets WHERE post_id = ?1 AND platform = ?2",
            (&d.id, p),
            |r| r.get(0),
        )
        .unwrap()
    };
    assert_eq!(cap("instagram"), "Shopping vui\n#a #b #c #d #e");
    assert_eq!(cap("threads"), caption);
}
