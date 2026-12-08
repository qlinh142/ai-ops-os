//! 0.0.19: ghép lại video cho bài khi người dùng chuyển video sang thư mục khác (P-010, P-015).
//!
//! Người dùng chọn một thư mục; phần mềm quét thư mục đó rồi, với mỗi bài chưa đăng (nháp, chờ đăng,
//! lỗi), tìm video trong thư mục trùng tên (bỏ mã Drive trong ngoặc vuông, không phân biệt hoa thường)
//! **và** trùng đúng dung lượng. Xem trước trước khi đổi; chỉ đổi khi người dùng bấm Áp dụng.
//! Bài đã bắt đầu đăng, đã đăng hoặc cần xem lại thì không đụng tới.

use std::collections::HashMap;
use std::path::Path;

use rusqlite::Connection;
use serde::Serialize;

use crate::library::{self, display_stem};
use crate::Result;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct RelinkItem {
    pub post_id: String,
    /// Đoạn đầu caption để người dùng nhận ra bài.
    pub caption: String,
    pub old_file_name: String,
    /// Đường dẫn video sẽ dùng (khi ghép được).
    pub new_path: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct RelinkPlan {
    /// Thư mục đã quét (đường dẫn đầy đủ đã chuẩn hóa).
    pub folder: String,
    /// Bài sẽ được đổi sang video trong thư mục này.
    pub matched: Vec<RelinkItem>,
    /// Bài không tìm thấy video trùng tên và dung lượng trong thư mục.
    pub unmatched: Vec<RelinkItem>,
    /// Bài đã dùng video trong thư mục này sẵn rồi.
    pub already: usize,
}

struct Candidate {
    post_id: String,
    caption: String,
    file_name: String,
    size: i64,
    folder_id: String,
}

/// Bài chưa đăng: không có nền tảng nào đang đăng, đã đăng hoặc cần xem lại.
fn candidates(conn: &Connection) -> Result<Vec<Candidate>> {
    let mut stmt = conn.prepare(
        "SELECT p.id, p.base_caption, v.file_name, v.size_bytes, v.folder_id
         FROM posts p JOIN videos v ON v.id = p.video_id
         WHERE NOT EXISTS (
             SELECT 1 FROM post_targets t WHERE t.post_id = p.id
               AND t.status IN ('publishing', 'published', 'needs_review'))
         ORDER BY p.created_at",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(Candidate {
            post_id: r.get(0)?,
            caption: r.get(1)?,
            file_name: r.get(2)?,
            size: r.get(3)?,
            folder_id: r.get(4)?,
        })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

fn key(file_name: &str, size: i64) -> (String, i64) {
    (display_stem(file_name).trim().to_lowercase(), size)
}

fn short(caption: &str) -> String {
    let line = caption.lines().next().unwrap_or("").trim();
    let mut out: String = line.chars().take(60).collect();
    if line.chars().count() > 60 {
        out.push('…');
    }
    out
}

fn plan(conn: &mut Connection, folder_path: &str) -> Result<(RelinkPlan, Vec<(String, String)>)> {
    let folder = library::add_folder(conn, folder_path)?;
    library::scan(conn, &folder.id)?;
    // Video trong thư mục vừa quét, theo (tên, dung lượng). Trùng khóa (hai bản giống hệt) thì lấy bản
    // sửa gần nhất: nội dung như nhau nên bản nào cũng đúng.
    let mut found: HashMap<(String, i64), (String, String)> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT id, file_name, size_bytes, source_path FROM videos
             WHERE folder_id = ?1 AND status = 'ready' ORDER BY source_modified_at",
        )?;
        let rows = stmt.query_map([&folder.id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, String>(3)?,
            ))
        })?;
        for row in rows {
            let (id, name, size, path) = row?;
            found.insert(key(&name, size), (id, path));
        }
    }
    let mut out = RelinkPlan {
        folder: folder.path.clone(),
        ..Default::default()
    };
    let mut changes = Vec::new();
    for c in candidates(conn)? {
        if c.folder_id == folder.id {
            out.already += 1;
            continue;
        }
        let mut item = RelinkItem {
            post_id: c.post_id.clone(),
            caption: short(&c.caption),
            old_file_name: display_stem(&c.file_name),
            new_path: None,
        };
        match found.get(&key(&c.file_name, c.size)) {
            Some((video_id, path)) => {
                item.new_path = Some(path.clone());
                changes.push((c.post_id, video_id.clone()));
                out.matched.push(item);
            }
            None => out.unmatched.push(item),
        }
    }
    Ok((out, changes))
}

/// Quét thư mục và cho biết bài nào sẽ được ghép lại. Không đổi bài nào.
pub fn preview(conn: &mut Connection, folder_path: &str) -> Result<RelinkPlan> {
    plan(conn, folder_path).map(|(p, _)| p)
}

/// Tính lại như `preview` rồi đổi video cho các bài ghép được, trong một transaction. Trả số bài đã đổi.
pub fn apply(conn: &mut Connection, folder_path: &str) -> Result<usize> {
    let (_, changes) = plan(conn, folder_path)?;
    let tx = conn.transaction()?;
    let now = crate::clock::now_iso();
    for (post_id, video_id) in &changes {
        tx.execute(
            "UPDATE posts SET video_id = ?2, updated_at = ?3 WHERE id = ?1",
            (post_id, video_id, &now),
        )?;
    }
    tx.commit()?;
    Ok(changes.len())
}

/// Bài đang chờ đăng mà file video không còn ở đường dẫn đã lưu (bị chuyển, đổi tên, xóa, hoặc ổ rút ra).
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct MissingVideo {
    pub post_id: String,
    pub caption: String,
    pub video_file_name: String,
    pub source_path: String,
    /// Giờ đăng sớm nhất còn chờ (UTC ISO).
    pub scheduled_at: String,
}

/// Kiểm từng bài chờ đăng xem file video còn không, để báo sớm ở "Cần xử lý" thay vì đợi tới giờ mới lỗi.
pub fn missing_videos(conn: &Connection) -> Result<Vec<MissingVideo>> {
    let mut stmt = conn.prepare(
        "SELECT p.id, p.base_caption, v.file_name, v.source_path, MIN(t.scheduled_at)
         FROM posts p JOIN videos v ON v.id = p.video_id JOIN post_targets t ON t.post_id = p.id
         WHERE t.status = 'scheduled'
         GROUP BY p.id ORDER BY MIN(t.scheduled_at)",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(MissingVideo {
            post_id: r.get(0)?,
            caption: r.get(1)?,
            video_file_name: r.get(2)?,
            source_path: r.get(3)?,
            scheduled_at: r.get::<_, Option<String>>(4)?.unwrap_or_default(),
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        let mut m = row?;
        if !Path::new(&m.source_path).is_file() {
            m.caption = short(&m.caption);
            m.video_file_name = display_stem(&m.video_file_name);
            out.push(m);
        }
    }
    Ok(out)
}
