//! Kho video nằm trong thư mục trên máy (P-010). Phần mềm chỉ đọc, không sửa hay di chuyển file.

use std::collections::HashSet;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;
use time::OffsetDateTime;
use walkdir::WalkDir;

use crate::audit::{self, Actor, AuditEntry};
use crate::clock::{now_iso, to_iso};
use crate::compat::{self, Compat, VideoFacts};
use crate::db::new_id;
use crate::{CoreError, Result};

/// Quét tối đa 5 tầng thư mục con và 3.000 video mỗi thư mục gốc (FEATURES P-010).
pub const MAX_DEPTH: usize = 5;
pub const MAX_FILES: usize = 3000;

#[derive(Debug, Clone, Serialize)]
pub struct Folder {
    pub id: String,
    pub path: String,
    pub last_scanned_at: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ScanReport {
    pub found: usize,
    pub added: usize,
    pub missing: usize,
    pub unreadable: usize,
    /// true khi chạm MAX_FILES: không đánh dấu "mất" cho video chưa thấy vì có thể chỉ là chưa quét tới.
    pub truncated: bool,
    /// Video người dùng đã chuyển chỗ (cùng tên, dung lượng, ngày sửa; chỗ cũ không còn file): giữ nguyên
    /// video trong kho, chỉ đổi đường dẫn, nên bài đã soạn hoặc đã lên lịch đi theo.
    #[serde(default)]
    pub moved: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct Video {
    pub id: String,
    pub file_name: String,
    pub source_path: String,
    pub size_bytes: u64,
    pub duration_ms: Option<u64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub status: String,
    pub compat: Vec<Compat>,
    /// Mã số ngắn của video (hiện là V-0012), cấp khi phần mềm thấy video lần đầu.
    pub code: i64,
    /// Bài mới nhất làm từ video này (nếu có), để bấm video mở thẳng bài.
    pub post: Option<VideoPost>,
    /// Số bản của cùng video trong các thư mục đang theo dõi (danh sách chỉ hiện một bản).
    pub copies: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VideoPost {
    pub post_id: String,
    /// `draft`: chưa lên lịch; `scheduled`: còn nền tảng chờ hoặc đang đăng; `published`: đã đăng hết;
    /// `problem`: có nền tảng lỗi hoặc cần kiểm tra.
    pub state: String,
    pub published: u32,
    pub total: u32,
}

/// Trạng thái gộp của một bài từ trạng thái các nền tảng.
pub fn post_state(statuses: &[&str]) -> &'static str {
    let any = |xs: &[&str]| statuses.iter().any(|s| xs.contains(s));
    if statuses.is_empty() || statuses.iter().all(|s| *s == "draft") {
        "draft"
    } else if any(&["failed", "needs_review"]) {
        "problem"
    } else if any(&["scheduled", "publishing", "draft"]) {
        "scheduled"
    } else {
        "published"
    }
}

/// Mã hiển thị của video: V-0012.
pub fn video_code_label(code: i64) -> String {
    format!("V-{code:04}")
}

/// Bỏ một thư mục khỏi danh sách theo dõi (không xóa file trên máy). Video của thư mục rời danh sách.
/// Thư mục còn video đang gắn với bài thì từ chối: dùng "Chọn lại thư mục video" chuyển bài sang thư mục
/// khác trước. Trả số video rời danh sách.
pub fn remove_folder(conn: &mut Connection, folder_id: &str) -> Result<usize> {
    let tx = conn.transaction()?;
    let path: String = tx
        .query_row(
            "SELECT path FROM library_folders WHERE id = ?1",
            [folder_id],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| CoreError::NotFound("thư mục".into()))?;
    let used: i64 = tx.query_row(
        "SELECT COUNT(DISTINCT p.id) FROM posts p JOIN videos v ON v.id = p.video_id WHERE v.folder_id = ?1",
        [folder_id],
        |r| r.get(0),
    )?;
    if used > 0 {
        return Err(CoreError::Invalid(format!(
            "Còn {used} bài dùng video trong thư mục này. Bấm \"Chọn lại thư mục video…\" ở Bài nháp để chuyển các bài sang thư mục khác trước, rồi bỏ thư mục."
        )));
    }
    let videos = tx.execute("DELETE FROM videos WHERE folder_id = ?1", [folder_id])?;
    tx.execute("DELETE FROM library_folders WHERE id = ?1", [folder_id])?;
    audit::write(
        &tx,
        AuditEntry {
            actor: Actor::User,
            action: "library.remove_folder",
            entity_type: "library_folder",
            entity_id: Some(folder_id),
            before: Some(serde_json::json!({ "path": path, "videos": videos })),
            after: None,
            reason: None,
        },
    )?;
    tx.commit()?;
    Ok(videos)
}

pub fn is_mp4_name(name: &str) -> bool {
    !name.starts_with('.') && name.to_ascii_lowercase().ends_with(".mp4")
}

fn is_skipped_dir(name: &str) -> bool {
    name.starts_with('.')
        || name.eq_ignore_ascii_case("$RECYCLE.BIN")
        || name.eq_ignore_ascii_case("System Volume Information")
}

pub fn add_folder(conn: &Connection, path: &str) -> Result<Folder> {
    let p = Path::new(path);
    if !p.is_absolute() {
        return Err(CoreError::Invalid(
            "cần đường dẫn đầy đủ tới thư mục".into(),
        ));
    }
    if !p.is_dir() {
        return Err(CoreError::NotFound(format!("thư mục {path}")));
    }
    let canonical = p.canonicalize()?.to_string_lossy().into_owned();
    if let Some(existing) = conn
        .query_row(
            "SELECT id, path, last_scanned_at FROM library_folders WHERE path = ?1",
            [&canonical],
            |r| {
                Ok(Folder {
                    id: r.get(0)?,
                    path: r.get(1)?,
                    last_scanned_at: r.get(2)?,
                })
            },
        )
        .optional()?
    {
        return Ok(existing);
    }
    let id = new_id();
    conn.execute(
        "INSERT INTO library_folders (id, path, added_at) VALUES (?1, ?2, ?3)",
        (&id, &canonical, now_iso()),
    )?;
    audit::write(
        conn,
        AuditEntry {
            actor: Actor::User,
            action: "library.folder_added",
            entity_type: "library_folder",
            entity_id: Some(&id),
            before: None,
            after: Some(serde_json::json!({ "path": canonical })),
            reason: None,
        },
    )?;
    Ok(Folder {
        id,
        path: canonical,
        last_scanned_at: None,
    })
}

pub fn list_folders(conn: &Connection) -> Result<Vec<Folder>> {
    let mut stmt =
        conn.prepare("SELECT id, path, last_scanned_at FROM library_folders ORDER BY added_at")?;
    let rows = stmt.query_map([], |r| {
        Ok(Folder {
            id: r.get(0)?,
            path: r.get(1)?,
            last_scanned_at: r.get(2)?,
        })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Mp4Meta {
    pub duration_ms: Option<u64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

/// Đọc thời lượng và khung hình từ header MP4, không cần ffmpeg. File hỏng thì trả None.
pub fn read_mp4_meta(path: &Path) -> Option<Mp4Meta> {
    let f = File::open(path).ok()?;
    let size = f.metadata().ok()?.len();
    let reader = mp4::Mp4Reader::read_header(BufReader::new(f), size).ok()?;
    let duration_ms = Some(reader.duration().as_millis() as u64);
    let video = reader
        .tracks()
        .values()
        .find(|t| matches!(t.track_type(), Ok(mp4::TrackType::Video)));
    Some(Mp4Meta {
        duration_ms,
        width: video.map(|t| t.width() as u32).filter(|w| *w > 0),
        height: video.map(|t| t.height() as u32).filter(|h| *h > 0),
    })
}

pub fn scan(conn: &mut Connection, folder_id: &str) -> Result<ScanReport> {
    let root: String = conn
        .query_row(
            "SELECT path FROM library_folders WHERE id = ?1",
            [folder_id],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| CoreError::NotFound(format!("thư mục {folder_id}")))?;

    // Thư mục con cũng đang được theo dõi riêng (ví dụ thư mục Drive nằm trong thư mục cha): để thư mục
    // con tự quét, không đếm hai lần, không đánh dấu thiếu thay nó.
    let nested: Vec<std::path::PathBuf> = {
        let mut stmt = conn.prepare("SELECT path FROM library_folders WHERE id <> ?1")?;
        let rows = stmt.query_map([folder_id], |r| r.get::<_, String>(0))?;
        rows.collect::<std::result::Result<Vec<_>, _>>()?
            .into_iter()
            .map(std::path::PathBuf::from)
            .filter(|p| p.starts_with(&root) && p.as_path() != Path::new(&root))
            .collect()
    };

    let mut report = ScanReport::default();
    let mut seen: HashSet<String> = HashSet::new();
    let now = now_iso();
    let tx = conn.transaction()?;

    let walker = WalkDir::new(&root)
        .max_depth(MAX_DEPTH + 1)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            e.depth() == 0
                || !(e.file_type().is_dir()
                    && (is_skipped_dir(&e.file_name().to_string_lossy())
                        || nested.iter().any(|n| n.as_path() == e.path())))
        });

    for entry in walker {
        let Ok(entry) = entry else {
            report.unreadable += 1;
            continue;
        };
        if !entry.file_type().is_file() || !is_mp4_name(&entry.file_name().to_string_lossy()) {
            continue;
        }
        if report.found >= MAX_FILES {
            report.truncated = true;
            break;
        }
        let Ok(md) = entry.metadata() else {
            report.unreadable += 1;
            continue;
        };
        if md.len() == 0 {
            continue;
        }
        report.found += 1;
        let path = entry.path().to_string_lossy().into_owned();
        let modified = md
            .modified()
            .map(|m| to_iso(OffsetDateTime::from(m)))
            .unwrap_or_else(|_| now.clone());
        let size = md.len() as i64;

        let existing: Option<String> = tx
            .query_row(
                "SELECT id FROM videos WHERE source_path = ?1 AND size_bytes = ?2 AND source_modified_at = ?3",
                (&path, size, &modified),
                |r| r.get(0),
            )
            .optional()?;
        // Chưa thấy ở đường dẫn này: có phải video cũ vừa bị chuyển sang đây không?
        let existing = match existing {
            Some(id) => Some(id),
            None => {
                let name = entry.file_name().to_string_lossy().into_owned();
                let moved = moved_from(&tx, &name, size, &modified, &seen)?;
                if let Some(id) = &moved {
                    tx.execute(
                        "UPDATE videos SET source_path = ?2, folder_id = ?3, last_seen_at = ?4, status = 'ready'
                         WHERE id = ?1",
                        (id, &path, folder_id, &now),
                    )?;
                    report.moved += 1;
                }
                moved
            }
        };
        let id = match existing {
            Some(id) => {
                // Thư mục đang quét nhận video này (thư mục cha không quét vào thư mục con được theo dõi).
                tx.execute(
                    "UPDATE videos SET last_seen_at = ?2, folder_id = ?3, status = CASE WHEN status = 'missing' THEN 'ready' ELSE status END WHERE id = ?1",
                    (&id, &now, folder_id),
                )?;
                id
            }
            None => {
                let meta = read_mp4_meta(entry.path()).unwrap_or_default();
                let id = new_id();
                tx.execute(
                    "INSERT INTO videos (id, folder_id, source_path, file_name, size_bytes, source_modified_at,
                       duration_ms, width, height, first_seen_at, last_seen_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10)",
                    rusqlite::params![
                        id,
                        folder_id,
                        path,
                        entry.file_name().to_string_lossy(),
                        size,
                        modified,
                        meta.duration_ms.map(|v| v as i64),
                        meta.width,
                        meta.height,
                        now
                    ],
                )?;
                report.added += 1;
                id
            }
        };
        seen.insert(id);
    }

    if !report.truncated {
        let ids: Vec<String> = {
            let mut stmt =
                tx.prepare("SELECT id FROM videos WHERE folder_id = ?1 AND status = 'ready'")?;
            let rows = stmt.query_map([folder_id], |r| r.get(0))?;
            rows.collect::<std::result::Result<_, _>>()?
        };
        for id in ids.into_iter().filter(|id| !seen.contains(id)) {
            let path: String =
                tx.query_row("SELECT source_path FROM videos WHERE id = ?1", [&id], |r| {
                    r.get(0)
                })?;
            if nested.iter().any(|n| Path::new(&path).starts_with(n)) {
                // Video nằm trong thư mục con được theo dõi riêng: giao cho thư mục đó.
                continue;
            }
            tx.execute("UPDATE videos SET status = 'missing' WHERE id = ?1", [&id])?;
            report.missing += 1;
        }
    }
    tx.execute(
        "UPDATE library_folders SET last_scanned_at = ?2 WHERE id = ?1",
        (folder_id, &now),
    )?;
    tx.commit()?;
    Ok(report)
}

/// Video trong kho cùng tên, dung lượng, ngày sửa mà file ở đường dẫn cũ không còn: coi là đã chuyển chỗ.
/// Bản chép (file cũ vẫn còn) không tính, để hai bản là hai video riêng như trước.
fn moved_from(
    conn: &Connection,
    name: &str,
    size: i64,
    modified: &str,
    seen: &HashSet<String>,
) -> Result<Option<String>> {
    let mut stmt = conn.prepare(
        "SELECT id, source_path FROM videos
         WHERE file_name = ?1 AND size_bytes = ?2 AND source_modified_at = ?3
         ORDER BY last_seen_at DESC",
    )?;
    let rows = stmt.query_map((name, size, modified), |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
    })?;
    for row in rows {
        let (id, old) = row?;
        if !seen.contains(&id) && !Path::new(&old).exists() {
            return Ok(Some(id));
        }
    }
    Ok(None)
}

/// Danh sách video đang có (không gồm file đã mất), mới nhất trước, lọc theo tên nếu có `query`.
const VIDEO_COLS: &str = "id, file_name, source_path, size_bytes, duration_ms, width, height, status,
     COALESCE(code, 0),
     (SELECT p.id FROM posts p WHERE p.video_id = videos.id ORDER BY p.created_at DESC, p.id DESC LIMIT 1) AS lp,
     (SELECT group_concat(t.status) FROM post_targets t WHERE t.post_id =
        (SELECT p.id FROM posts p WHERE p.video_id = videos.id ORDER BY p.created_at DESC, p.id DESC LIMIT 1))";

fn video_from_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Video> {
    let size: i64 = r.get(3)?;
    let duration: Option<i64> = r.get(4)?;
    let width: Option<u32> = r.get(5)?;
    let height: Option<u32> = r.get(6)?;
    let facts = VideoFacts {
        duration_ms: duration.map(|d| d as u64),
        width,
        height,
        size_bytes: size as u64,
    };
    Ok(Video {
        id: r.get(0)?,
        file_name: r.get(1)?,
        source_path: r.get(2)?,
        size_bytes: size as u64,
        duration_ms: facts.duration_ms,
        width,
        height,
        status: r.get(7)?,
        compat: compat::all(&facts),
        code: r.get(8)?,
        copies: 1,
        post: r.get::<_, Option<String>>(9)?.map(|post_id| {
            let joined: Option<String> = r.get(10).unwrap_or(None);
            let statuses: Vec<&str> = joined
                .as_deref()
                .map(|j| j.split(',').collect())
                .unwrap_or_default();
            VideoPost {
                post_id,
                state: post_state(&statuses).to_string(),
                published: statuses.iter().filter(|s| **s == "published").count() as u32,
                total: statuses.len() as u32,
            }
        }),
    })
}

pub fn list_videos(conn: &Connection, query: Option<&str>) -> Result<Vec<Video>> {
    let pattern = query.map(str::trim).filter(|q| !q.is_empty()).map(|q| {
        format!(
            "%{}%",
            q.replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_")
        )
    });
    let mut stmt = conn.prepare(&format!(
        "SELECT {VIDEO_COLS} FROM videos
         WHERE status = 'ready' AND (?1 IS NULL OR file_name LIKE ?1 ESCAPE '\\' OR code = ?2)
         ORDER BY source_modified_at DESC
         LIMIT 3000"
    ))?;
    // Tìm theo mã: "V-0012", "v12", "12".
    let code: Option<i64> = query.and_then(|q| {
        let q = q.trim();
        let digits = q
            .strip_prefix(['V', 'v'])
            .map(|r| r.trim_start_matches('-'))
            .unwrap_or(q);
        digits.parse().ok()
    });
    let rows = stmt.query_map(rusqlite::params![pattern, code], video_from_row)?;
    Ok(merge_copies(rows.collect::<rusqlite::Result<Vec<_>>>()?))
}

/// Cùng một video nằm ở nhiều thư mục (ví dụ thư mục Drive cũ và mới): chỉ hiện một bản.
/// Cùng bản = cùng tên (bỏ mã Drive, không phân biệt hoa thường) và đúng dung lượng.
/// Giữ mọi bản đang gắn với bài (để bài nào cũng thấy video của nó); không bản nào có bài thì giữ bản
/// có mã nhỏ nhất. `copies` ghi số bản để giao diện báo.
fn merge_copies(videos: Vec<Video>) -> Vec<Video> {
    use std::collections::HashMap;
    let key = |v: &Video| (display_stem(&v.file_name).to_lowercase(), v.size_bytes);
    let mut groups: HashMap<(String, u64), Vec<usize>> = HashMap::new();
    for (i, v) in videos.iter().enumerate() {
        groups.entry(key(v)).or_default().push(i);
    }
    let mut keep = vec![false; videos.len()];
    let mut copies = vec![1u32; videos.len()];
    for idx in groups.values() {
        let with_post: Vec<usize> = idx
            .iter()
            .copied()
            .filter(|&i| videos[i].post.is_some())
            .collect();
        let chosen = if with_post.is_empty() {
            vec![*idx
                .iter()
                .min_by_key(|&&i| videos[i].code)
                .expect("nhóm không rỗng")]
        } else {
            with_post
        };
        for i in chosen {
            keep[i] = true;
            copies[i] = idx.len() as u32;
        }
    }
    videos
        .into_iter()
        .enumerate()
        .filter(|(i, _)| keep[*i])
        .map(|(i, mut v)| {
            v.copies = copies[i];
            v
        })
        .collect()
}

pub fn get_video(conn: &Connection, id: &str) -> Result<Video> {
    conn.query_row(
        &format!("SELECT {VIDEO_COLS} FROM videos WHERE id = ?1"),
        [id],
        video_from_row,
    )
    .optional()?
    .ok_or_else(|| CoreError::NotFound("video".into()))
}

/// Tên file video tải từ Drive: `<tên gốc> [<mã Drive>].mp4`. Mã nằm trong tên để ghép lại theo link
/// mà không cần thêm cột DB.
pub fn drive_file_name(original: &str, drive_id: &str) -> String {
    let stem = original
        .rsplit_once('.')
        .filter(|(_, ext)| ext.eq_ignore_ascii_case("mp4"))
        .map(|(s, _)| s)
        .unwrap_or(original);
    let clean: String = stem
        .chars()
        .map(|c| {
            if c.is_control()
                || matches!(
                    c,
                    '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' | '[' | ']'
                )
            {
                '_'
            } else {
                c
            }
        })
        .collect();
    let clean: String = clean
        .trim()
        .trim_end_matches('.')
        .chars()
        .take(120)
        .collect();
    let clean = if clean.is_empty() {
        "video".to_string()
    } else {
        clean
    };
    format!("{clean} [{drive_id}].mp4")
}

/// Tên hiển thị không đuôi, bỏ phần ` [<mã Drive>]` nếu có.
pub fn display_stem(file_name: &str) -> String {
    let stem = file_name
        .rsplit_once('.')
        .map(|(s, _)| s)
        .unwrap_or(file_name);
    match stem.rsplit_once(" [") {
        Some((base, rest)) if rest.ends_with(']') => base.to_string(),
        _ => stem.to_string(),
    }
}

fn like_escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

/// Video tải từ Drive theo mã file: mã nằm trong tên file, hoặc đã ghép ở cột `drive_id`.
pub fn find_by_drive_id(conn: &Connection, drive_id: &str) -> Result<Option<Video>> {
    if drive_id.is_empty() {
        return Ok(None);
    }
    Ok(conn
        .query_row(
            &format!(
                "SELECT {VIDEO_COLS} FROM videos WHERE status = 'ready'
                   AND (drive_id = ?2 OR file_name LIKE ?1 ESCAPE '\\')
                 ORDER BY source_modified_at DESC LIMIT 1"
            ),
            [
                format!("% [{}].mp4", like_escape(drive_id)),
                drive_id.to_string(),
            ],
            video_from_row,
        )
        .optional()?)
}

/// Video có sẵn trên máy trùng tên (không phân biệt hoa thường, có hoặc không có mã Drive trong tên) và
/// trùng đúng dung lượng với file trên Drive: coi là cùng một video, ghép mã Drive vào để lần sau tìm
/// thẳng theo mã. Không trùng dung lượng thì không nhận (có thể là bản sửa khác cùng tên).
pub fn adopt_same_file(
    conn: &Connection,
    drive_name: &str,
    size: u64,
    drive_id: &str,
) -> Result<Option<Video>> {
    let n = drive_name.trim();
    if n.is_empty() || drive_id.is_empty() || size == 0 {
        return Ok(None);
    }
    let with_ext = if is_mp4_name(n) {
        n.to_string()
    } else {
        format!("{n}.mp4")
    };
    let stem = &with_ext[..with_ext.len() - 4];
    let found = conn
        .query_row(
            &format!(
                "SELECT {VIDEO_COLS} FROM videos WHERE status = 'ready' AND size_bytes = ?3
                   AND (file_name = ?1 COLLATE NOCASE OR file_name LIKE ?2 ESCAPE '\\')
                 ORDER BY source_modified_at DESC LIMIT 1"
            ),
            rusqlite::params![
                with_ext,
                format!("{} [%].mp4", like_escape(stem)),
                size as i64
            ],
            video_from_row,
        )
        .optional()?;
    if let Some(v) = &found {
        conn.execute(
            "UPDATE videos SET drive_id = ?2 WHERE id = ?1",
            (&v.id, drive_id),
        )?;
    }
    Ok(found)
}

/// Tìm video sẵn sàng theo tên file, không phân biệt hoa thường, có hoặc không có đuôi `.mp4`.
/// Video tải từ Drive (`<tên> [<mã>].mp4`) cũng khớp theo tên gốc. Trùng tên thì lấy file sửa gần nhất.
/// Số video sẵn sàng khớp tên như `find_by_name` (tên đúng, hoặc tên gốc của video tải từ Drive).
pub fn count_by_name(conn: &Connection, name: &str) -> Result<usize> {
    let n = name.trim();
    if n.is_empty() {
        return Ok(0);
    }
    let with_ext = if is_mp4_name(n) {
        n.to_string()
    } else {
        format!("{n}.mp4")
    };
    let stem = &with_ext[..with_ext.len() - 4];
    let c: i64 = conn.query_row(
        "SELECT COUNT(*) FROM videos WHERE status = 'ready'
           AND (file_name = ?1 COLLATE NOCASE OR file_name LIKE ?2 ESCAPE '\\')",
        [with_ext.clone(), format!("{} [%].mp4", like_escape(stem))],
        |r| r.get(0),
    )?;
    Ok(c as usize)
}

pub fn find_by_name(conn: &Connection, name: &str) -> Result<Option<Video>> {
    let n = name.trim();
    if n.is_empty() {
        return Ok(None);
    }
    let with_ext = if is_mp4_name(n) {
        n.to_string()
    } else {
        format!("{n}.mp4")
    };
    let stem = &with_ext[..with_ext.len() - 4];
    Ok(conn
        .query_row(
            &format!(
                "SELECT {VIDEO_COLS} FROM videos WHERE status = 'ready'
                   AND (file_name = ?1 COLLATE NOCASE OR file_name LIKE ?2 ESCAPE '\\')
                 ORDER BY file_name = ?1 COLLATE NOCASE DESC, source_modified_at DESC LIMIT 1"
            ),
            [with_ext.clone(), format!("{} [%].mp4", like_escape(stem))],
            video_from_row,
        )
        .optional()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drive_names() {
        let n = drive_file_name("Matrix: Event/12.09.MP4", "1AbC_d-EfGhIjK");
        assert_eq!(n, "Matrix_ Event_12.09 [1AbC_d-EfGhIjK].mp4");
        assert_eq!(display_stem(&n), "Matrix_ Event_12.09");
        assert_eq!(display_stem("Ruza.mp4"), "Ruza");
        assert_eq!(
            drive_file_name("...", "1AbC_d-EfGhIjK"),
            "video [1AbC_d-EfGhIjK].mp4"
        );
    }

    #[test]
    fn mp4_names() {
        assert!(is_mp4_name("clip.mp4"));
        assert!(is_mp4_name("CLIP.MP4"));
        assert!(!is_mp4_name(".hidden.mp4"));
        assert!(!is_mp4_name("clip.mov"));
        assert!(!is_mp4_name("clip.mp4.part"));
    }
}
