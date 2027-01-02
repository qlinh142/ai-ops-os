//! Nhập caption từ file Excel (P-014). Người dùng cập nhật file hằng ngày; phần mềm nhớ đường dẫn,
//! thấy file đổi (mtime) thì nhập lại. Mỗi dòng: tên video, caption (dùng chung mọi nền tảng),
//! tùy chọn tiêu đề YouTube, nền tảng, giờ đăng. Tên cột linh hoạt (có dấu hay không, hoa thường).
//!
//! Một video chỉ có một bài nháp "từ Excel": nhập lại thì cập nhật bài đó, không tạo trùng.
//! Bài đã đặt lịch hoặc đã đăng không bị Excel ghi đè.

use std::collections::HashMap;
use std::path::Path;

use calamine::{open_workbook_auto, Data, Reader};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use time::{Date, Duration, Month, OffsetDateTime, PrimitiveDateTime, Time, UtcOffset};

use crate::clock::{now_iso, parse_iso, to_iso};
use crate::compat::{CompatStatus, Platform};
use crate::compose::{self, DraftInput};
use crate::library;
use crate::sync_base::{self, Vals};
use crate::{CoreError, Result};

const MAX_ROWS: usize = 5000;
const MAX_LISTED: usize = 50;
const MAX_FILE_BYTES: u64 = 50 * 1024 * 1024;
/// Giờ trong Excel hiểu theo giờ Việt Nam (không có giờ mùa hè).
const LOCAL_OFFSET_HOURS: i8 = 7;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RowNote {
    pub row: usize,
    pub message: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportReport {
    pub file_name: String,
    pub imported_at: String,
    pub rows: usize,
    pub created: usize,
    pub updated: usize,
    pub unchanged: usize,
    /// Dòng bỏ qua vì video đã có lịch đăng hoặc đã đăng ở bài khác (chống đăng trùng).
    #[serde(default)]
    pub already_posted: usize,
    /// Bài đã lên lịch (chưa đăng) được cập nhật theo file: rút lịch, lưu nội dung mới, đặt lại giờ.
    #[serde(default)]
    pub rescheduled: usize,
    /// Bài có trường bị sửa ở cả file và phần mềm (khác nhau): chờ người dùng chọn phiên bản (P-066).
    #[serde(default)]
    pub conflicts: usize,
    /// Dòng ghi "Đã đăng" ở cột Trạng thái: bỏ qua.
    #[serde(default)]
    pub marked_done: usize,
    /// Dòng có video, để chế độ tự động dùng (không gửi ra giao diện).
    #[serde(skip)]
    pub sheet_rows: Vec<SheetRow>,
    /// Tên video trong Excel mà kho chưa có (chưa quét hoặc sai tên).
    pub missing_videos: Vec<String>,
    pub notes: Vec<RowNote>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Col {
    Video,
    Caption,
    Title,
    Platforms,
    Time,
    Link,
    Hashtag,
    /// Cột "Trạng thái" (0.0.38): "Đăng ngay", "Đã đăng" hoặc trống.
    Status,
    /// Cột "Ghi chú" (0.0.56): phần mềm ghi kết quả gửi TikTok vào đây.
    Note,
}

/// Trạng thái một dòng theo cột "Trạng thái".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowState {
    /// Trống (hoặc chữ khác): chỉ tạo bài nháp, chế độ tự động không đụng tới (0.0.41).
    Plain,
    /// "Lên lịch": tự xếp lịch khi bật chế độ tự động (0.0.41).
    Schedule,
    /// "Đăng ngay": đăng ngay khi bật chế độ tự động.
    Now,
    /// "Đã đăng": bỏ qua dòng, không tải video, không tạo bài.
    Done,
}

pub fn row_state(cell: &str) -> RowState {
    match fold(cell).as_str() {
        "dangngay" | "postnow" | "now" => RowState::Now,
        "lenlich" | "xeplich" | "schedule" | "scheduled" => RowState::Schedule,
        "dadang" | "posted" | "done" => RowState::Done,
        _ => RowState::Plain,
    }
}

/// Dòng có video (sau khi bỏ dòng trùng) để chế độ tự động đăng và ghi "Đã đăng" vào file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetRow {
    /// Tên tab (Google Sheet) hoặc trang tính.
    pub tab: String,
    /// Số dòng trong file, đếm từ 1.
    pub row: usize,
    /// Cột "Trạng thái", đếm từ 0; `None` khi file chưa có cột này.
    pub status_col: Option<usize>,
    pub video_id: String,
    pub state: RowState,
    /// Cột "Nền tảng" của dòng có ghi nền tảng hợp lệ: chế độ tự động giữ nguyên, không dùng bộ mặc định.
    pub explicit_platforms: bool,
    /// Dòng cũng gửi vào hộp thư TikTok khi "Đăng ngay": cột "Nền tảng" để trống hoặc có ghi TikTok.
    pub tiktok: bool,
    /// Cột "Ghi chú", đếm từ 0; `None` khi file chưa có cột này (0.0.56).
    pub note_col: Option<usize>,
    /// Chữ đang có trong ô Ghi chú của dòng, để không ghi lại khi không đổi và không đè ghi chú người dùng viết.
    pub note: String,
}

/// Bỏ dấu tiếng Việt, viết thường, chỉ giữ chữ và số: "Tên Video" → "tenvideo".
pub fn fold(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'à' | 'á' | 'ả' | 'ã' | 'ạ' | 'ă' | 'ằ' | 'ắ' | 'ẳ' | 'ẵ' | 'ặ' | 'â' | 'ầ' | 'ấ'
            | 'ẩ' | 'ẫ' | 'ậ' => 'a',
            'è' | 'é' | 'ẻ' | 'ẽ' | 'ẹ' | 'ê' | 'ề' | 'ế' | 'ể' | 'ễ' | 'ệ' => {
                'e'
            }
            'ì' | 'í' | 'ỉ' | 'ĩ' | 'ị' => 'i',
            'ò' | 'ó' | 'ỏ' | 'õ' | 'ọ' | 'ô' | 'ồ' | 'ố' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ờ' | 'ớ'
            | 'ở' | 'ỡ' | 'ợ' => 'o',
            'ù' | 'ú' | 'ủ' | 'ũ' | 'ụ' | 'ư' | 'ừ' | 'ứ' | 'ử' | 'ữ' | 'ự' => {
                'u'
            }
            'ỳ' | 'ý' | 'ỷ' | 'ỹ' | 'ỵ' => 'y',
            'đ' => 'd',
            other => other,
        })
        .filter(|c| c.is_ascii_alphanumeric())
        .collect()
}

fn col_of(header: &str) -> Option<Col> {
    match fold(header).as_str() {
        "tenvideo" | "video" | "tenfile" | "file" | "filevideo" | "tenfilevideo" => {
            Some(Col::Video)
        }
        "linkdrivevideo" | "linkvideo" | "linkdrive" | "link" | "linkvideodrive" | "drive" => {
            Some(Col::Link)
        }
        "hashtag" | "hashtags" | "tag" | "tags" => Some(Col::Hashtag),
        "caption" | "noidung" | "mota" | "content" | "captionchung" => Some(Col::Caption),
        "tieudeyoutube" | "tieude" | "title" | "youtubetitle" | "tieudeyt" => Some(Col::Title),
        "nentang" | "platform" | "platforms" | "kenh" | "kenhdang" => Some(Col::Platforms),
        "trangthai" | "status" | "tinhtrang" => Some(Col::Status),
        "ghichu" | "note" | "notes" | "ghichutiktok" => Some(Col::Note),
        "giodang" | "thoigiandang" | "ngaygiodang" | "lichdang" | "thoigian" | "ngaydang"
        | "time" | "schedule" => Some(Col::Time),
        _ => None,
    }
}

fn cell_text(d: &Data) -> String {
    match d {
        Data::String(s) => s.trim().to_string(),
        Data::Int(i) => i.to_string(),
        Data::Float(f) if f.fract() == 0.0 => format!("{}", *f as i64),
        Data::Float(f) => f.to_string(),
        Data::Bool(b) => b.to_string(),
        Data::DateTimeIso(s) | Data::DurationIso(s) => s.clone(),
        Data::DateTime(dt) => dt.as_f64().to_string(),
        Data::Error(_) | Data::Empty => String::new(),
    }
}

fn local_to_utc(date: Date, t: Time) -> OffsetDateTime {
    PrimitiveDateTime::new(date, t)
        .assume_offset(UtcOffset::from_hms(LOCAL_OFFSET_HOURS, 0, 0).expect("+7 hợp lệ"))
        .to_offset(UtcOffset::UTC)
}

/// Số ngày kiểu Excel (gốc 1899-12-30) theo giờ Việt Nam → UTC.
fn from_serial(serial: f64) -> Option<OffsetDateTime> {
    if !(1.0..2_958_466.0).contains(&serial) {
        return None;
    }
    let base = Date::from_calendar_date(1899, Month::December, 30).ok()?;
    let secs = (serial * 86_400.0).round() as i64;
    let date = base.checked_add(Duration::days(secs / 86_400))?;
    let t = Time::MIDNIGHT + Duration::seconds(secs % 86_400);
    Some(local_to_utc(date, t))
}

/// Chữ dạng "07/12/2026 08:30", "7/12/2026 8:30", "2026-12-07 08:30" hoặc ISO có múi giờ.
fn from_text(s: &str) -> Option<OffsetDateTime> {
    if let Some(t) = parse_iso(s) {
        return Some(t);
    }
    let s = s.trim();
    let (d, t) = s.split_once([' ', 'T']).unwrap_or((s, "00:00"));
    let nums: Vec<i32> = d
        .split(['/', '-', '.'])
        .map(|x| x.trim().parse().ok())
        .collect::<Option<_>>()?;
    let (y, m, day) = match nums.as_slice() {
        [a, b, c] if *a > 31 => (*a, *b, *c),
        [a, b, c] => (*c, *b, *a),
        _ => return None,
    };
    let hm: Vec<u8> = t
        .trim()
        .split(':')
        .map(|x| x.trim().parse().ok())
        .collect::<Option<_>>()?;
    let (h, mi) = match hm.as_slice() {
        [h] => (*h, 0),
        [h, mi] | [h, mi, _] => (*h, *mi),
        _ => return None,
    };
    let date = Date::from_calendar_date(y, Month::try_from(m as u8).ok()?, day as u8).ok()?;
    Some(local_to_utc(date, Time::from_hms(h, mi, 0).ok()?))
}

fn cell_time(d: &Data) -> std::result::Result<Option<OffsetDateTime>, ()> {
    match d {
        Data::Empty => Ok(None),
        Data::DateTime(dt) => from_serial(dt.as_f64()).map(Some).ok_or(()),
        Data::Float(f) => from_serial(*f).map(Some).ok_or(()),
        Data::Int(i) => from_serial(*i as f64).map(Some).ok_or(()),
        Data::String(s) if s.trim().is_empty() => Ok(None),
        Data::String(s) | Data::DateTimeIso(s) => from_text(s).map(Some).ok_or(()),
        _ => Err(()),
    }
}

/// Ô "Nền tảng" có ghi TikTok ("TikTok", "tik tok", "tt").
fn is_tiktok(part: &str) -> bool {
    matches!(fold(part).as_str(), "tiktok" | "tt")
}

/// Dòng "Đăng ngay" có gửi vào hộp thư TikTok không: ô "Nền tảng" để trống (mặc định gồm TikTok)
/// hoặc có ghi TikTok. Ô chỉ ghi nền tảng khác thì không gửi.
pub fn wants_tiktok(cell: &str) -> bool {
    let parts: Vec<&str> = cell
        .split([',', ';', '/', '\n', '+'])
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect();
    parts.is_empty() || parts.iter().any(|p| is_tiktok(p))
}

fn parse_platforms(s: &str) -> (Vec<Platform>, Vec<String>) {
    let mut ok = Vec::new();
    let mut bad = Vec::new();
    for part in s.split([',', ';', '/', '\n', '+']) {
        let p = part.trim();
        if p.is_empty() {
            continue;
        }
        match Platform::parse_loose(p) {
            Some(x) if !ok.contains(&x) => ok.push(x),
            Some(_) => {}
            // TikTok không phải nền tảng đăng của bài (gửi vào hộp thư riêng), không báo "không rõ".
            None if is_tiktok(p) => {}
            None => bad.push(p.to_string()),
        }
    }
    (ok, bad)
}

fn note(r: &mut ImportReport, row: usize, message: String) {
    if r.notes.len() < MAX_LISTED {
        r.notes.push(RowNote { row, message });
    }
}

/// Một ô đã đọc: giá trị (giữ kiểu của Excel để đọc giờ) và link nếu ô có.
#[derive(Debug, Clone)]
pub struct GridCell {
    pub data: Data,
    pub link: Option<String>,
}

impl GridCell {
    pub fn text(s: &str, link: Option<String>) -> Self {
        GridCell {
            data: Data::String(s.to_string()),
            link,
        }
    }
}

/// Một trang tính (tab) cần nhập.
#[derive(Debug, Clone)]
pub struct Grid {
    pub name: String,
    pub rows: Vec<Vec<GridCell>>,
}

/// Một dòng hợp lệ (có caption) cần video: theo link Drive hoặc theo tên file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wanted {
    pub drive_id: Option<String>,
    pub name: Option<String>,
}

struct Header {
    idx: usize,
    caption: usize,
    video: Option<usize>,
    link: Option<usize>,
    title: Option<usize>,
    platforms: Option<usize>,
    time: Option<usize>,
    hashtag: Option<usize>,
    status: Option<usize>,
    note: Option<usize>,
}

/// Dòng tiêu đề trong 10 dòng đầu: cần cột Caption và (cột tên video hoặc cột link video).
fn header(grid: &Grid) -> Option<Header> {
    grid.rows.iter().take(10).enumerate().find_map(|(i, r)| {
        let cols: Vec<Option<Col>> = r.iter().map(|c| col_of(&cell_text(&c.data))).collect();
        let idx = |want: Col| cols.iter().position(|c| *c == Some(want));
        let caption = idx(Col::Caption)?;
        let (video, link) = (idx(Col::Video), idx(Col::Link));
        (video.is_some() || link.is_some()).then_some(Header {
            idx: i,
            caption,
            video,
            link,
            title: idx(Col::Title),
            platforms: idx(Col::Platforms),
            time: idx(Col::Time),
            hashtag: idx(Col::Hashtag),
            status: idx(Col::Status),
            note: idx(Col::Note),
        })
    })
}

const NO_HEADER: &str =
    "không thấy dòng tiêu đề có cột \"Caption\" và cột \"Tên video\" hoặc \"Link video\" (xem Nguồn nội dung → Cài đặt, bước 2)";

fn state_of(h: &Header, r: &[GridCell]) -> RowState {
    h.status
        .and_then(|c| r.get(c))
        .map(|c| row_state(&cell_text(&c.data)))
        .unwrap_or(RowState::Plain)
}

fn note_of(h: &Header, r: &[GridCell]) -> String {
    h.note
        .and_then(|c| r.get(c))
        .map(|c| cell_text(&c.data))
        .unwrap_or_default()
}

fn row_values(h: &Header, r: &[GridCell]) -> (String, String, Option<String>) {
    let get = |c: Option<usize>| c.and_then(|c| r.get(c));
    let name = get(h.video).map(|c| cell_text(&c.data)).unwrap_or_default();
    let caption = match get(Some(h.caption)).map(|c| &c.data) {
        Some(Data::String(s)) => s.trim().to_string(),
        Some(other) => cell_text(other),
        None => String::new(),
    };
    let tags = hashtags(
        &get(h.hashtag)
            .map(|c| cell_text(&c.data))
            .unwrap_or_default(),
    );
    let caption = join_hashtags(caption, &tags);
    let drive_id = get(h.link).and_then(|c| {
        c.link
            .clone()
            .or_else(|| Some(cell_text(&c.data)))
            .and_then(|l| crate::platforms::gdrive::file_id(&l))
    });
    (name, caption, drive_id)
}

/// Cột Hashtag: "#a #b", "a, b" hay "a b" đều thành "#a #b".
fn hashtags(s: &str) -> Vec<String> {
    s.split(|c: char| c.is_whitespace() || c == ',' || c == ';')
        .map(|t| t.trim_start_matches('#'))
        .filter(|t| !t.is_empty())
        .map(|t| format!("#{t}"))
        .collect()
}

/// Nối hashtag vào cuối caption (dòng trống ở giữa), bỏ hashtag caption đã có.
fn join_hashtags(caption: String, tags: &[String]) -> String {
    let lower = caption.to_lowercase();
    let extra: Vec<&str> = tags
        .iter()
        .filter(|t| {
            !lower
                .split(|c: char| c.is_whitespace())
                .any(|w| w == t.to_lowercase())
        })
        .map(String::as_str)
        .collect();
    match (caption.is_empty(), extra.is_empty()) {
        (_, true) => caption,
        (true, false) => extra.join(" "),
        (false, false) => format!("{caption}\n\n{}", extra.join(" ")),
    }
}

/// Tab có dòng tiêu đề hợp lệ và có cột "Trạng thái".
pub fn has_status_column(g: &Grid) -> bool {
    header(g).is_some_and(|h| h.status.is_some())
}

/// Dòng có cột Trạng thái chưa ghi "Đã đăng", kèm video tìm được trong kho (theo link Drive, rồi theo tên).
/// Chỉ đọc, không tạo hay sửa bài: dùng cho nút "Ghi Đã đăng vào Sheet".
pub fn status_rows(conn: &Connection, grids: &[Grid]) -> Result<Vec<SheetRow>> {
    let mut out = Vec::new();
    for g in grids {
        let Some(h) = header(g) else { continue };
        let Some(col) = h.status else { continue };
        for (i, r) in g.rows.iter().enumerate().skip(h.idx + 1).take(MAX_ROWS) {
            let state = state_of(&h, r);
            if state == RowState::Done {
                continue;
            }
            let (name, _, drive_id) = row_values(&h, r);
            let by_link = match &drive_id {
                Some(id) => library::find_by_drive_id(conn, id)?,
                None => None,
            };
            let video = match by_link {
                Some(v) => Some(v),
                None if !name.is_empty() => library::find_by_name(conn, &name)?,
                None => None,
            };
            if let Some(v) = video {
                out.push(SheetRow {
                    tab: g.name.clone(),
                    row: i + 1,
                    status_col: Some(col),
                    video_id: v.id,
                    state,
                    explicit_platforms: false,
                    tiktok: false,
                    note_col: h.note,
                    note: note_of(&h, r),
                });
            }
        }
    }
    Ok(out)
}

/// Video mà các dòng có caption cần (để tải trước khi nhập). Không đụng DB.
pub fn wanted(grids: &[Grid]) -> Vec<Wanted> {
    let mut out = Vec::new();
    for g in grids {
        let Some(h) = header(g) else { continue };
        for r in g.rows.iter().skip(h.idx + 1).take(MAX_ROWS) {
            if state_of(&h, r) == RowState::Done {
                continue;
            }
            let (name, caption, drive_id) = row_values(&h, r);
            if caption.is_empty() || (name.is_empty() && drive_id.is_none()) {
                continue;
            }
            let w = Wanted {
                drive_id,
                name: (!name.is_empty()).then_some(name),
            };
            if !out.contains(&w) {
                out.push(w);
            }
        }
    }
    out
}

/// Đọc trang tính đầu của file Excel. Ô chứa chữ là link được giữ làm link.
pub fn read_excel(path: &Path) -> Result<Grid> {
    if std::fs::metadata(path)?.len() > MAX_FILE_BYTES {
        return Err(CoreError::Invalid("file Excel quá lớn".into()));
    }
    let mut wb = open_workbook_auto(path).map_err(|_| {
        CoreError::Invalid("không đọc được file Excel (cần .xlsx, .xls hoặc .ods)".into())
    })?;
    let range = wb
        .worksheet_range_at(0)
        .ok_or_else(|| CoreError::Invalid("file Excel không có trang tính nào".into()))?
        .map_err(|_| CoreError::Invalid("không đọc được trang tính đầu tiên".into()))?;
    Ok(Grid {
        name: String::new(),
        rows: range
            .rows()
            .take(MAX_ROWS + 20)
            .map(|r| {
                r.iter()
                    .map(|d| {
                        let t = cell_text(d);
                        GridCell {
                            link: t.starts_with("http").then_some(t),
                            data: d.clone(),
                        }
                    })
                    .collect()
            })
            .collect(),
    })
}

/// Nhập một file Excel. Mọi thay đổi nằm trong một giao dịch: lỗi giữa chừng thì không đổi gì.
pub fn import(conn: &mut Connection, path: &Path) -> Result<ImportReport> {
    let grid = read_excel(path)?;
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    import_grids(conn, &file_name, &[grid])
}

/// Nhập các tab có dòng tiêu đề hợp lệ (tab khác, như tab kịch bản, bị bỏ qua).
/// Video tìm theo link Drive trước (video đã tải về), rồi theo tên file.
pub fn import_grids(
    conn: &mut Connection,
    file_name: &str,
    grids: &[Grid],
) -> Result<ImportReport> {
    let tabs: Vec<(&Grid, Header)> = grids
        .iter()
        .filter_map(|g| header(g).map(|h| (g, h)))
        .collect();
    if tabs.is_empty() {
        return Err(CoreError::Invalid(NO_HEADER.into()));
    }
    let many = tabs.len() > 1;
    let mut report = ImportReport {
        file_name: file_name.to_string(),
        imported_at: now_iso(),
        ..Default::default()
    };
    let now = OffsetDateTime::now_utc();
    // Bài đã lên lịch cần cập nhật: làm sau khi ghi xong giao dịch nhập (sửa lịch có giao dịch riêng).
    let mut resched: Vec<Resched> = Vec::new();
    let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    // Mỗi video chỉ một nháp từ Excel: dòng sau trùng video thì báo và bỏ qua, không ghi đè dòng trước.
    let mut first_row: HashMap<String, String> = HashMap::new();
    // 0.0.33: cùng nội dung (bản tải lại, bản chép: cùng dung lượng) → dòng đầu tiên. Hai dòng khác link
    // nhưng là một video thì chỉ một bài, tránh nháp trùng bị chặn khi lên lịch.
    let mut first_content: HashMap<u64, (String, String)> = HashMap::new();
    // Caption (bỏ khoảng trắng thừa, không phân biệt hoa thường) → dòng đầu tiên dùng caption đó.
    let mut first_caption: HashMap<String, String> = HashMap::new();
    for (grid, h) in &tabs {
        let rows = &grid.rows;
        for (i, r) in rows.iter().enumerate().skip(h.idx + 1).take(MAX_ROWS) {
            let excel_row = i + 1;
            let place = if many {
                format!("{} dòng {excel_row}", grid.name)
            } else {
                format!("dòng {excel_row}")
            };
            let (name, caption, drive_id) = row_values(h, r);
            let get = |c: Option<usize>| {
                c.and_then(|c| r.get(c))
                    .map(|c| &c.data)
                    .unwrap_or(&Data::Empty)
            };
            if name.is_empty() && caption.is_empty() && drive_id.is_none() {
                continue;
            }
            report.rows += 1;
            let state = state_of(h, r);
            if state == RowState::Done {
                report.marked_done += 1;
                continue;
            }
            let row_note = |report: &mut ImportReport, m: String| {
                if many {
                    note(report, excel_row, format!("[{}] {m}", grid.name));
                } else {
                    note(report, excel_row, m);
                }
            };
            if name.is_empty() && drive_id.is_none() {
                row_note(&mut report, "Thiếu tên video hoặc link video.".into());
                continue;
            }
            let by_link = match &drive_id {
                Some(id) => library::find_by_drive_id(&tx, id)?,
                None => None,
            };
            let linked = by_link.is_some();
            let found = match by_link {
                Some(v) => Some(v),
                None => library::find_by_name(&tx, &name)?,
            };
            let Some(video) = found else {
                if report.missing_videos.len() < MAX_LISTED {
                    report.missing_videos.push(if name.is_empty() {
                        format!("link Drive {}", drive_id.unwrap_or_default())
                    } else {
                        name
                    });
                }
                continue;
            };
            if let Some((first, first_id)) = first_content.get(&video.size_bytes) {
                if *first_id != video.id && same_content(&tx, first_id, &video.id)? {
                    row_note(
                        &mut report,
                        format!(
                            "Video \"{}\" giống hệt video ở {first} (cùng dung lượng, có thể là bản tải lại), bỏ qua dòng này (mỗi video một bài).",
                            video.file_name
                        ),
                    );
                    continue;
                }
            }
            if let Some(first) = first_row.get(&video.id) {
                row_note(
                    &mut report,
                    format!(
                        "Video \"{}\" đã có ở {first}, bỏ qua dòng này (mỗi video một bài).",
                        video.file_name
                    ),
                );
                continue;
            }
            if !linked {
                let same = library::count_by_name(&tx, &name)?;
                if same > 1 {
                    row_note(
                        &mut report,
                        format!(
                            "Kho có {same} video tên \"{name}\", đã chọn bản mới nhất. Đặt tên khác nhau hoặc thêm Link video để chọn đúng."
                        ),
                    );
                }
            }
            first_row.insert(video.id.clone(), place.clone());
            report.sheet_rows.push(SheetRow {
                tab: grid.name.clone(),
                row: excel_row,
                status_col: h.status,
                video_id: video.id.clone(),
                state,
                explicit_platforms: !parse_platforms(&cell_text(get(h.platforms))).0.is_empty(),
                tiktok: wants_tiktok(&cell_text(get(h.platforms))),
                note_col: h.note,
                note: note_of(h, r),
            });
            first_content
                .entry(video.size_bytes)
                .or_insert_with(|| (place.clone(), video.id.clone()));
            if caption.is_empty() {
                row_note(&mut report, "Chưa có caption.".into());
            }

            let (mut platforms, bad) = parse_platforms(&cell_text(get(h.platforms)));
            // Cột Nền tảng để trống: bài đã có thì giữ nền tảng đang chọn (chọn tay hoặc chọn hàng loạt).
            let explicit_platforms = !platforms.is_empty();
            if !bad.is_empty() {
                row_note(
                    &mut report,
                    format!("Bỏ qua nền tảng không rõ: {}.", bad.join(", ")),
                );
            }
            if platforms.is_empty() {
                // Không ghi nền tảng: chọn mọi nền tảng mà video hợp.
                platforms = video
                    .compat
                    .iter()
                    .filter(|c| c.status != CompatStatus::Blocked)
                    .map(|c| c.platform)
                    .collect();
            }
            let title_cell = cell_text(get(h.title));
            let caption_for_title = caption.clone();
            let file_name_for_title = video.file_name.clone();
            // Tiêu đề YouTube theo file: cột có chữ thì lấy; để trống thì lấy dòng đầu caption (giống khi
            // soạn tay), caption không có chữ thì lấy tên file. Chỉ khi có YouTube.
            let file_title = |ps: &[Platform]| -> Option<String> {
                if !title_cell.is_empty() {
                    Some(title_cell.clone())
                } else if ps.contains(&Platform::Youtube) {
                    Some(
                        compose::suggest_title(&caption_for_title)
                            .unwrap_or_else(|| library::display_stem(&file_name_for_title)),
                    )
                } else {
                    None
                }
            };
            let planned = match cell_time(get(h.time)) {
                Ok(t) => t.map(to_iso),
                Err(()) => {
                    row_note(
                        &mut report,
                        "Giờ đăng không đọc được (dùng dạng 07/12/2026 08:30), đã bỏ qua giờ."
                            .into(),
                    );
                    None
                }
            };
            let existing = compose::find_excel_draft(&tx, &video.id)?;
            let scheduled = if existing.is_none() && video_in_use(&tx, &video.id)? {
                match find_excel_scheduled(&tx, &video.id)? {
                    Some(id) => Some(id),
                    None => {
                        // Video đã đăng, đang đăng, hoặc lên lịch từ bài soạn tay: không tạo nháp mới để tránh đăng trùng.
                        report.already_posted += 1;
                        continue;
                    }
                }
            } else {
                None
            };
            if scheduled.is_none() {
                // Caption trùng chỉ cảnh báo (vẫn nhập): đăng cùng nội dung nhiều lần dễ bị nền tảng coi là spam.
                let key = caption_key(&caption);
                if !key.is_empty() {
                    if let Some(first) = first_caption.get(&key) {
                        row_note(
                            &mut report,
                            format!(
                                "Caption giống hệt {first}. Nên viết caption khác cho mỗi video."
                            ),
                        );
                    } else {
                        first_caption.insert(key, place);
                        if caption_in_use(&tx, &caption)? {
                            row_note(
                                &mut report,
                                "Caption giống hệt một bài đã lên lịch hoặc đã đăng. Nên viết caption khác.".into(),
                            );
                        }
                    }
                }
            }
            let Some(post_id) = existing.clone().or(scheduled.clone()) else {
                // Video chưa có bài từ Excel: tạo nháp mới, ghi mốc đồng bộ.
                let input = DraftInput {
                    video_id: video.id.clone(),
                    youtube_title: file_title(&platforms),
                    caption,
                    platforms,
                    planned_at: planned,
                };
                let d = compose::create(&tx, &input, "excel")?;
                let base: Vals = [
                    Some(d.caption.clone()),
                    d.youtube_title.clone(),
                    Some(sync_base::platforms_key(&d.platforms)),
                    d.planned_at.clone(),
                ];
                sync_base::save_base(&tx, &d.id, &base)?;
                report.created += 1;
                continue;
            };
            // Bài đã có: so ba bên theo từng trường (P-066), không ghi đè chỉnh sửa trong phần mềm.
            let view = crate::calendar::post(&tx, &post_id)?;
            if scheduled.is_some() && !view.content_editable {
                report.already_posted += 1;
                continue;
            }
            let app = sync_base::app_vals(&view);
            let file_platforms = if explicit_platforms {
                platforms.clone()
            } else {
                view.draft.platforms.clone()
            };
            let file: Vals = [
                Some(caption.clone()),
                // Tiêu đề suy ra theo nền tảng trong file (hoặc nền tảng hợp với video khi cột trống),
                // không theo lựa chọn trong phần mềm, để bỏ YouTube trong phần mềm không bị coi là file đổi.
                file_title(&platforms),
                Some(sync_base::platforms_key(&file_platforms)),
                planned.clone(),
            ];
            let managed = [true, true, explicit_platforms, planned.is_some()];
            let base = sync_base::load_base(&tx, &post_id)?;
            let waiting = sync_base::pending(&tx, &post_id)?;
            let mut plan = sync_base::plan(base.as_ref(), &app, &file, managed, &waiting);
            sync_base::record(&tx, &post_id, &plan)?;
            if !plan.conflicts.is_empty() {
                report.conflicts += 1;
            }
            if plan.take.is_empty() {
                if plan.conflicts.is_empty() {
                    report.unchanged += 1;
                }
                sync_base::save_base(&tx, &post_id, &plan.base)?;
                continue;
            }
            let cur_at = view.at.clone();
            if scheduled.is_some() && plan.take.contains(&sync_base::Field::PlannedAt) {
                // Giờ trong file đã qua: giữ giờ đang hẹn (mốc vẫn ghi giờ trong file để lần sau không hỏi lại).
                let future = plan.merged[3]
                    .as_deref()
                    .and_then(parse_iso)
                    .is_some_and(|t| t > now + Duration::minutes(2));
                if !future {
                    plan.merged[3] = cur_at.clone();
                    plan.take.retain(|f| *f != sync_base::Field::PlannedAt);
                    row_note(
                        &mut report,
                        "Giờ đăng trong file đã qua, giữ giờ đang hẹn.".into(),
                    );
                    if plan.take.is_empty() {
                        sync_base::save_base(&tx, &post_id, &plan.base)?;
                        continue;
                    }
                }
            }
            let mut input = DraftInput {
                video_id: video.id.clone(),
                caption: String::new(),
                youtube_title: None,
                platforms: vec![],
                planned_at: None,
            };
            for f in sync_base::Field::ALL {
                sync_base::set_field(&mut input, f, &plan.merged[f as usize])?;
            }
            if scheduled.is_none() {
                compose::update(&tx, &post_id, &input)?;
                sync_base::save_base(&tx, &post_id, &plan.base)?;
                report.updated += 1;
                continue;
            }
            // Bài từ Excel đã lên lịch nhưng chưa đăng: cập nhật theo file.
            let at = plan.merged[3].clone().unwrap_or_default();
            if cur_at
                .as_deref()
                .and_then(parse_iso)
                .is_some_and(|t| t <= now + Duration::minutes(5))
            {
                row_note(
                    &mut report,
                    "Bài sắp đến giờ đăng (dưới 5 phút), không cập nhật theo file để tránh lỗi."
                        .into(),
                );
            } else if let Some(why) = resched_blocker(&tx, &input, &video)? {
                // Kiểm trước: lỗi thì không rút lịch, bài vẫn chờ đăng với nội dung cũ.
                row_note(
                    &mut report,
                    format!("Không cập nhật bài đã lên lịch (giữ nội dung cũ): {why}."),
                );
            } else {
                resched.push(Resched {
                    row: excel_row,
                    tab: many.then(|| grid.name.clone()),
                    post_id,
                    input,
                    at,
                    privacy: view.youtube_privacy.clone(),
                    base: plan.base,
                });
            }
        }
        if rows.len() > h.idx + 1 + MAX_ROWS {
            note(
                &mut report,
                0,
                format!("Tab quá {MAX_ROWS} dòng, chỉ nhập {MAX_ROWS} dòng đầu."),
            );
        }
    }
    tx.commit()?;
    for r in resched {
        match crate::calendar::edit_scheduled(
            conn,
            &r.post_id,
            &r.input,
            &r.at,
            r.privacy.as_deref(),
            now,
        ) {
            Ok(_) => {
                sync_base::save_base(conn, &r.post_id, &r.base)?;
                report.rescheduled += 1;
            }
            Err(e) => {
                let m = format!("Chưa cập nhật được bài đã lên lịch: {e}");
                match r.tab {
                    Some(t) => note(&mut report, r.row, format!("[{t}] {m}")),
                    None => note(&mut report, r.row, m),
                }
            }
        }
    }
    Ok(report)
}

/// Lý do bài đã lên lịch không đặt lại được với nội dung mới (lỗi nội dung hoặc nền tảng chưa kết nối).
fn resched_blocker(
    conn: &Connection,
    input: &DraftInput,
    video: &library::Video,
) -> Result<Option<String>> {
    let issues = compose::validate(
        &input.caption,
        input.youtube_title.as_deref(),
        &input.platforms,
        Some(video),
    );
    if let Some(i) = issues.iter().find(|i| i.level == compose::Level::Error) {
        return Ok(Some(i.message.trim_end_matches('.').to_string()));
    }
    for &p in &input.platforms {
        if crate::accounts::enabled_for(conn, p)?.is_none() {
            return Ok(Some(format!("chưa kết nối {}", p.label())));
        }
    }
    Ok(None)
}

struct Resched {
    row: usize,
    tab: Option<String>,
    post_id: String,
    input: DraftInput,
    at: String,
    privacy: Option<String>,
    /// Mốc đồng bộ ghi khi đặt lại lịch thành công.
    base: Vals,
}

/// Bài từ Excel của video này đang chờ đăng (có nền tảng `scheduled`, chưa nền tảng nào đăng, đang đăng hay cần xem lại).
pub(crate) fn find_excel_scheduled(conn: &Connection, video_id: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            &format!(
                "SELECT p.id FROM posts p JOIN videos v ON v.id = p.video_id JOIN videos me ON me.id = ?1
                 WHERE {} AND p.source = 'excel'
                 AND EXISTS (SELECT 1 FROM post_targets t WHERE t.post_id = p.id AND t.status = 'scheduled')
                 AND NOT EXISTS (SELECT 1 FROM post_targets t WHERE t.post_id = p.id
                                 AND t.status IN ('publishing', 'published', 'needs_review'))
                 ORDER BY (v.id = me.id) DESC, p.updated_at DESC LIMIT 1",
                crate::queue::SAME_CONTENT
            ),
            [video_id],
            |r| r.get(0),
        )
        .optional()?)
}

/// Hai video cùng nội dung (cùng luật `queue::SAME_CONTENT`: cùng dung lượng, thời lượng khớp nếu biết).
fn same_content(conn: &Connection, a: &str, b: &str) -> Result<bool> {
    Ok(conn.query_row(
        &format!(
            "SELECT EXISTS(SELECT 1 FROM videos v JOIN videos me ON me.id = ?1 WHERE v.id = ?2 AND {})",
            crate::queue::SAME_CONTENT
        ),
        [a, b],
        |r| r.get(0),
    )?)
}

fn caption_key(c: &str) -> String {
    c.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Caption đã dùng cho một bài chờ đăng, đang đăng, đã đăng hoặc cần xem lại.
fn caption_in_use(conn: &Connection, caption: &str) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM post_targets
         WHERE caption = ?1 AND status IN ('scheduled', 'publishing', 'published', 'needs_review'))",
        [caption],
        |r| r.get(0),
    )?)
}

/// Video (hoặc bản chép, đổi tên của nó) đã có target chờ đăng, đang đăng, đã đăng hoặc cần xem lại (target lỗi không tính).
fn video_in_use(conn: &Connection, video_id: &str) -> Result<bool> {
    Ok(conn.query_row(
        &format!(
            "SELECT EXISTS(SELECT 1 FROM post_targets t JOIN posts p ON p.id = t.post_id
             JOIN videos v ON v.id = p.video_id JOIN videos me ON me.id = ?1
             WHERE {} AND t.status IN ('scheduled', 'publishing', 'published', 'needs_review'))",
            crate::queue::SAME_CONTENT
        ),
        [video_id],
        |r| r.get(0),
    )?)
}

#[derive(Debug, Clone, Serialize)]
pub struct ExcelSource {
    pub path: Option<String>,
    pub last_report: Option<ImportReport>,
}

pub fn source(conn: &Connection) -> Result<ExcelSource> {
    let (path, report): (Option<String>, Option<String>) = conn.query_row(
        "SELECT caption_excel_path, caption_excel_last_report FROM settings WHERE id = 1",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    Ok(ExcelSource {
        path,
        last_report: report.and_then(|s| serde_json::from_str(&s).ok()),
    })
}

fn mtime_iso(path: &Path) -> Result<String> {
    let m = std::fs::metadata(path)?.modified()?;
    Ok(to_iso(OffsetDateTime::from(m)))
}

pub(crate) fn save_result(conn: &Connection, path: &Path, report: &ImportReport) -> Result<()> {
    conn.execute(
        "UPDATE settings SET caption_excel_path = ?1, caption_excel_imported_mtime = ?2,
         caption_excel_last_report = ?3 WHERE id = 1",
        (
            path.to_string_lossy().into_owned(),
            mtime_iso(path)?,
            serde_json::to_string(report).expect("báo cáo luôn ra JSON"),
        ),
    )?;
    Ok(())
}

/// Chọn file Excel (nhớ cho các lần quét sau) và nhập ngay.
pub fn set_and_import(conn: &mut Connection, path: &Path) -> Result<ImportReport> {
    let canonical = std::fs::canonicalize(path)?;
    let report = import(conn, &canonical)?;
    save_result(conn, &canonical, &report)?;
    Ok(report)
}

/// Nhập lại file đã nhớ (nút "Nhập lại").
pub fn reimport(conn: &mut Connection) -> Result<ImportReport> {
    let path = source(conn)?
        .path
        .ok_or_else(|| CoreError::Invalid("chưa chọn file Excel".into()))?;
    let p = Path::new(&path);
    let report = import(conn, p)?;
    save_result(conn, p, &report)?;
    Ok(report)
}

/// Quét định kỳ: file đã nhớ có đổi (mtime khác lần nhập trước) thì nhập lại. Trả None nếu không cần.
pub fn auto_import(conn: &mut Connection) -> Result<Option<ImportReport>> {
    let (path, last): (Option<String>, Option<String>) = conn
        .query_row(
            "SELECT caption_excel_path, caption_excel_imported_mtime FROM settings WHERE id = 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .unwrap_or((None, None));
    let Some(path) = path else { return Ok(None) };
    let p = Path::new(&path);
    let Ok(now) = mtime_iso(p) else {
        return Ok(None); // file tạm thời không có (đang đồng bộ, ổ mạng): lần sau thử lại
    };
    if last.as_deref() == Some(now.as_str()) {
        return Ok(None);
    }
    let report = import(conn, p)?;
    save_result(conn, p, &report)?;
    Ok(Some(report))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_names_are_flexible() {
        assert_eq!(col_of("Tên Video"), Some(Col::Video));
        assert_eq!(col_of("TEN VIDEO"), Some(Col::Video));
        assert_eq!(col_of("Nội dung"), Some(Col::Caption));
        assert_eq!(col_of("Giờ đăng"), Some(Col::Time));
        assert_eq!(col_of("Nền tảng"), Some(Col::Platforms));
        assert_eq!(col_of("Tiêu đề YouTube"), Some(Col::Title));
        assert_eq!(col_of("Ghi chú"), Some(Col::Note));
        assert_eq!(col_of("Người duyệt"), None);
    }

    #[test]
    fn times_are_vietnam_local() {
        assert_eq!(
            from_text("07/12/2026 08:30").map(to_iso).as_deref(),
            Some("2026-12-07T01:30:00Z")
        );
        assert_eq!(
            from_text("2026-12-07 8:05").map(to_iso).as_deref(),
            Some("2026-12-07T01:05:00Z")
        );
        assert!(from_text("31/02/2026 08:00").is_none());
        assert!(from_text("mai").is_none());
        // 46363.5 = 07/12/2026 12:00 trong Excel
        assert_eq!(
            from_serial(46363.5).map(to_iso).as_deref(),
            Some("2026-12-07T05:00:00Z")
        );
    }

    #[test]
    fn hashtag_column() {
        assert_eq!(col_of("Hashtag"), Some(Col::Hashtag));
        assert_eq!(hashtags("#a b, c;#d"), vec!["#a", "#b", "#c", "#d"]);
        assert_eq!(
            join_hashtags("Xin chào #a".into(), &hashtags("a b")),
            "Xin chào #a\n\n#b"
        );
        assert_eq!(join_hashtags("".into(), &hashtags("a")), "#a");
        assert_eq!(join_hashtags("X".into(), &[]), "X");
    }

    #[test]
    fn platform_list() {
        let (ok, bad) = parse_platforms("Facebook, IG; tiktok / youtube + Myspace");
        assert_eq!(
            ok,
            vec![Platform::Facebook, Platform::Instagram, Platform::Youtube]
        );
        // 0.0.53: TikTok được hiểu (gửi vào hộp thư riêng), không còn là "nền tảng không rõ".
        assert_eq!(bad, vec!["Myspace".to_string()]);
    }
}
