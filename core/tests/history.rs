//! Lịch sử đăng bài: chỉ bài đã đăng (cần xem lại nằm ở Cần xử lý), tìm theo tên/caption, lọc theo nền tảng.
mod common;

use ai_ops_core::compat::Platform;
use ai_ops_core::history;

#[test]
fn history_lists_published_only_with_search_and_filter() {
    let conn = common::mem();
    let a = common::seed_target(&conn, "youtube", "published");
    let b = common::seed_target(&conn, "threads", "published");
    let c = common::seed_target(&conn, "threads", "needs_review");
    common::seed_target(&conn, "facebook", "scheduled");
    common::seed_target(&conn, "facebook", "failed");
    conn.execute(
        "UPDATE post_targets SET caption = 'Review son môi 100%', external_url = 'https://youtu.be/x', published_at = '2026-12-01T01:00:00Z' WHERE id = ?1",
        [&a],
    )
    .unwrap();
    conn.execute(
        "UPDATE post_targets SET caption = 'Unbox quà', published_at = '2026-12-05T01:00:00Z' WHERE id = ?1",
        [&b],
    )
    .unwrap();

    let all = history::list(&conn, "", None, 0).unwrap();
    assert_eq!(all.total, 2);
    let ids: Vec<_> = all.entries.iter().map(|e| e.target_id.clone()).collect();
    assert!(ids.contains(&a) && ids.contains(&b) && !ids.contains(&c));
    assert!(
        all.entries.iter().position(|e| e.target_id == b)
            < all.entries.iter().position(|e| e.target_id == a),
        "mới nhất trước"
    );
    assert_eq!(
        all.by_platform,
        vec![(Platform::Threads, 1), (Platform::Youtube, 1)]
    );

    let son = history::list(&conn, "son môi", None, 0).unwrap();
    assert_eq!(son.total, 1);
    assert_eq!(
        son.entries[0].external_url.as_deref(),
        Some("https://youtu.be/x")
    );
    // % trong từ khóa là chữ thường, không phải ký tự đại diện.
    assert_eq!(history::list(&conn, "100%", None, 0).unwrap().total, 1);
    assert_eq!(history::list(&conn, "%", None, 0).unwrap().total, 1);

    let threads = history::list(&conn, "", Some(Platform::Threads), 0).unwrap();
    assert_eq!(threads.total, 1);
    assert!(history::list(&conn, &"a".repeat(201), None, 0).is_err());
}
