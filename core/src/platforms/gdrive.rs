//! Google Drive và Google Sheets, chỉ đọc. Hai cách xác thực:
//! - Đăng nhập Google (0.0.36, mặc định): quyền `drive.readonly`, đọc file người dùng được xem, kể cả file
//!   không công khai. Token nằm trong kho bí mật, tự làm mới.
//! - Khóa API (cách cũ, vẫn giữ): chỉ đọc file chia sẻ "bất kỳ ai có liên kết".
//!
//! Nguồn (kiểm 07/12/2026):
//! - https://developers.google.com/workspace/drive/api/reference/rest/v3/files/get (alt=media, key)
//! - https://developers.google.com/workspace/sheets/api/reference/rest/v4/spreadsheets/get
//! - https://developers.google.com/workspace/guides/create-credentials#api-key
//!
//! Khóa API nằm trong kho bí mật của máy (CLAUDE.md luật 6), không ghi log, không trả về giao diện.
//! Mọi URL gửi đi đều dựng từ mã file đã kiểm (chỉ chữ, số, `-`, `_`), không ghép chuỗi người dùng gõ.

use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::Deserialize;

use crate::{CoreError, Result};
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use ureq::Agent;

/// Tên mục trong kho bí mật của máy.
pub const API_KEY_SECRET: &str = "google-api-key";
/// Token đăng nhập Google dùng cho Nguồn nội dung (JSON `DriveLogin`).
pub const LOGIN_SECRET: &str = "google-drive-login";
/// Quyền xin khi đăng nhập: đọc Drive (Sheets API cũng nhận quyền này), và sửa Google Sheet để ghi
/// "Đã đăng" vào cột Trạng thái (0.0.38). Không xin quyền sửa hay xóa file Drive.
/// Nguồn: https://developers.google.com/workspace/drive/api/guides/api-specific-auth
/// và https://developers.google.com/workspace/sheets/api/scopes (kiểm 17/12/2026).
pub const LOGIN_SCOPE: &str =
    "https://www.googleapis.com/auth/drive.readonly https://www.googleapis.com/auth/spreadsheets";
const ABOUT: &str = "https://www.googleapis.com/drive/v3/about";

/// Cách xác thực một lần gọi. Không in ra giá trị (Debug đã che).
#[derive(Clone)]
pub enum Auth {
    /// Khóa API: chỉ file công khai.
    Key(String),
    /// Access token của lần đăng nhập Google.
    Bearer(String),
}

impl std::fmt::Debug for Auth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Auth::Key(_) => f.write_str("Auth::Key(đã che)"),
            Auth::Bearer(_) => f.write_str("Auth::Bearer(đã che)"),
        }
    }
}

type Req = ureq::RequestBuilder<ureq::typestate::WithoutBody>;

fn with_auth(req: Req, auth: &Auth) -> Req {
    match auth {
        Auth::Key(k) => req.query("key", k),
        Auth::Bearer(t) => req.header("Authorization", &format!("Bearer {t}")),
    }
}

/// Lần đăng nhập Google lưu trong kho bí mật: token và email để hiện cho người dùng.
#[derive(Clone, serde::Serialize, Deserialize)]
pub struct DriveLogin {
    pub tokens: super::youtube::Tokens,
    pub email: String,
}

impl std::fmt::Debug for DriveLogin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DriveLogin(đã che)")
    }
}

/// Email của tài khoản vừa đăng nhập (Drive `about`, không cần thêm quyền).
pub fn my_email(access_token: &str) -> Result<String> {
    let mut resp = with_auth(
        agent(READ_TIMEOUT)
            .get(ABOUT)
            .query("fields", "user(emailAddress)"),
        &Auth::Bearer(access_token.into()),
    )
    .call()
    .map_err(|_| CoreError::Invalid("không kết nối được Google Drive".into()))?;
    let status = resp.status().as_u16();
    let body = resp.body_mut().read_to_string().unwrap_or_default();
    if status != 200 {
        return Err(google_error(status, &body));
    }
    let v: serde_json::Value = serde_json::from_str(&body).unwrap_or_default();
    Ok(v["user"]["emailAddress"]
        .as_str()
        .unwrap_or("tài khoản Google")
        .to_string())
}
const DRIVE_FILES: &str = "https://www.googleapis.com/drive/v3/files";
const SHEETS: &str = "https://sheets.googleapis.com/v4/spreadsheets";
/// Video lớn nhất chấp nhận tải (giới hạn cao nhất trong các nền tảng là YouTube; Meta thấp hơn nhiều).
pub const MAX_VIDEO_BYTES: u64 = 4 * 1024 * 1024 * 1024;
/// Tổng thời gian tối đa cho một lần tải video.
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(2 * 60 * 60);
const READ_TIMEOUT: Duration = Duration::from_secs(120);

/// Kết nối HTTPS bằng kho chứng chỉ của Windows. `body_timeout` là tổng thời gian nhận thân phản hồi.
fn agent(body_timeout: Duration) -> Agent {
    Agent::config_builder()
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(30)))
        .timeout_recv_response(Some(Duration::from_secs(120)))
        .timeout_recv_body(Some(body_timeout))
        .build()
        .into()
}

fn valid_id(s: &str) -> bool {
    (10..=200).contains(&s.len())
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Lấy mã file hoặc thư mục từ link Drive hoặc Docs. Nhận các dạng thường gặp:
/// `.../file/d/<id>/view`, `.../spreadsheets/d/<id>/edit`, `...open?id=<id>`, `...uc?id=<id>&export=download`.
/// Chỉ nhận tên miền của Google; link khác trả `None`.
pub fn file_id(link: &str) -> Option<String> {
    let link = link.trim();
    let rest = link
        .strip_prefix("https://")
        .or_else(|| link.strip_prefix("http://"))?;
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let host = host.to_ascii_lowercase();
    if !matches!(
        host.as_str(),
        "drive.google.com" | "docs.google.com" | "drive.usercontent.google.com"
    ) {
        return None;
    }
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    let segs: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    if let Some(i) = segs.iter().position(|s| *s == "d" || *s == "folders") {
        if let Some(id) = segs.get(i + 1) {
            return valid_id(id).then(|| id.to_string());
        }
    }
    query
        .split('&')
        .filter_map(|kv| kv.split_once('='))
        .find(|(k, _)| *k == "id")
        .map(|(_, v)| v.split('#').next().unwrap_or(v))
        .filter(|v| valid_id(v))
        .map(str::to_string)
}

/// Lỗi từ Google, đã đổi sang câu người dùng hiểu. Không chứa khóa API.
fn google_error(status: u16, body: &str) -> CoreError {
    let reason = serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|v| {
            v["error"]["errors"][0]["reason"]
                .as_str()
                .or(v["error"]["status"].as_str())
                .map(str::to_string)
        })
        .unwrap_or_default();
    let msg = match (status, reason.as_str()) {
        (404, _) => "Không mở được link: file không tồn tại, hoặc tài khoản Google đã đăng nhập không được xem file này (nếu dùng khóa API: file phải để \"Bất kỳ ai có liên kết\").",
        (401, _) => "Đăng nhập Google đã hết hạn. Bấm Đăng nhập Google lại ở bước 1.",
        (403, r) if r.contains("PERMISSION") || r == "forbidden" => {
            "Không mở được link: tài khoản Google đã đăng nhập không được xem file này."
        }
        (403, r) if r.contains("accessNotConfigured") || r.contains("SERVICE_DISABLED") => {
            "Google Drive API hoặc Google Sheets API chưa được bật trong project Google Cloud của khóa API hoặc của ứng dụng đăng nhập (bật ở console.cloud.google.com → APIs & Services → Library)."
        }
        (403, r) if r.contains("keyInvalid") || r.contains("API_KEY") => {
            "Khóa API Google không dùng được (sai khóa, hoặc khóa bị giới hạn không cho Drive API/Sheets API)."
        }
        (400, r) if r.contains("keyInvalid") || r.contains("INVALID_ARGUMENT") => {
            "Khóa API Google không hợp lệ."
        }
        (403, r) if r.contains("downloadQuotaExceeded") => QUOTA_EXCEEDED,
        (429, _) | (403, _) => RATE_LIMITED,
        _ => "Google báo lỗi khi đọc file.",
    };
    CoreError::Invalid(format!("{msg} (mã {status})"))
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DriveFile {
    pub id: String,
    pub name: String,
    pub mime_type: String,
    /// Drive trả số dạng chuỗi.
    #[serde(default)]
    pub size: Option<String>,
    /// Giờ sửa gần nhất (RFC 3339), để chọn file caption mới nhất.
    #[serde(default)]
    pub modified_time: Option<String>,
}

impl DriveFile {
    pub fn size_bytes(&self) -> Option<u64> {
        self.size.as_deref().and_then(|s| s.parse().ok())
    }
}

/// Tên, loại và dung lượng của file công khai.
pub fn file_info(auth: &Auth, id: &str) -> Result<DriveFile> {
    if !valid_id(id) {
        return Err(CoreError::Invalid("mã file Drive không hợp lệ".into()));
    }
    let url = format!("{DRIVE_FILES}/{id}");
    let req = agent(READ_TIMEOUT)
        .get(&url)
        .query("fields", "id,name,mimeType,size,modifiedTime")
        .query("supportsAllDrives", "true");
    let mut resp = with_auth(req, auth)
        .call()
        .map_err(|_| CoreError::Invalid("không kết nối được Google Drive".into()))?;
    let status = resp.status().as_u16();
    let body = resp.body_mut().read_to_string().unwrap_or_default();
    if status != 200 {
        return Err(google_error(status, &body));
    }
    serde_json::from_str(&body)
        .map_err(|_| CoreError::Invalid("Google Drive trả dữ liệu lạ".into()))
}

/// Lời báo khi Google giới hạn số lần gọi (403/429 không rõ lý do khác). Đồng bộ nhận ra để chờ rồi thử lại.
pub const RATE_LIMITED: &str = "Google đang giới hạn số lần gọi. Thử lại sau ít phút.";

pub fn is_rate_limited(e: &CoreError) -> bool {
    matches!(e, CoreError::Invalid(s) if s.starts_with(RATE_LIMITED))
}

/// Lời báo khi một file bị tải quá nhiều (Google chặn riêng file đó, thường vài giờ đến một ngày).
pub const QUOTA_EXCEEDED: &str =
    "Google tạm chặn tải file này vì bị tải quá nhiều. Thử lại sau vài giờ.";

/// Lỗi tự hết sau một thời gian (giới hạn lượt gọi hoặc file bị tải quá nhiều): đáng tự thử lại.
pub fn is_temporary(e: &CoreError) -> bool {
    is_rate_limited(e) || matches!(e, CoreError::Invalid(s) if s.starts_with(QUOTA_EXCEEDED))
}

/// Tải file công khai về `dest`. Ghi vào file tạm `<dest>.tai` rồi đổi tên khi đủ byte, nên không bao giờ
/// để lại video dở dang mang tên thật. `cancel` bật thì cắt ngay, xóa file tạm. `on_progress(đã_tải, tổng)` được gọi theo từng khối.
pub fn download(
    auth: &Auth,
    file: &DriveFile,
    dest: &Path,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(u64, u64),
) -> Result<()> {
    let total = file.size_bytes().ok_or_else(|| {
        CoreError::Invalid("file trên Drive không có dung lượng (không phải video?)".into())
    })?;
    if total > MAX_VIDEO_BYTES {
        return Err(CoreError::Invalid("video lớn hơn 4 GB, không tải".into()));
    }
    let url = format!("{DRIVE_FILES}/{}", file.id);
    let req = agent(DOWNLOAD_TIMEOUT)
        .get(&url)
        .query("alt", "media")
        .query("supportsAllDrives", "true")
        .query("acknowledgeAbuse", "false");
    let mut resp = with_auth(req, auth)
        .call()
        .map_err(|_| CoreError::Invalid("không kết nối được Google Drive".into()))?;
    let status = resp.status().as_u16();
    if status != 200 {
        let body = resp.body_mut().read_to_string().unwrap_or_default();
        return Err(google_error(status, &body));
    }
    let tmp: PathBuf = {
        let mut s = dest.as_os_str().to_owned();
        s.push(".tai");
        s.into()
    };
    let result = (|| -> Result<()> {
        let mut out = File::create(&tmp)?;
        let mut reader = resp
            .body_mut()
            .with_config()
            .limit(MAX_VIDEO_BYTES + 1)
            .reader();
        let mut buf = vec![0u8; 1 << 20];
        let mut got: u64 = 0;
        loop {
            let n = reader
                .read(&mut buf)
                .map_err(|_| CoreError::Invalid("mất kết nối khi tải video".into()))?;
            if n == 0 {
                break;
            }
            if cancel.load(Ordering::SeqCst) {
                return Err(CoreError::Invalid("đã dừng tải".into()));
            }
            out.write_all(&buf[..n])?;
            got += n as u64;
            on_progress(got, total);
        }
        out.sync_all()?;
        if got != total {
            return Err(CoreError::Invalid(format!(
                "tải thiếu: được {got} trên {total} byte"
            )));
        }
        Ok(())
    })();
    match result {
        Ok(()) => {
            std::fs::rename(&tmp, dest)?;
            Ok(())
        }
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(e)
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FileList {
    #[serde(default)]
    files: Vec<DriveFile>,
    #[serde(default)]
    next_page_token: Option<String>,
}

const FOLDER_MIME: &str = "application/vnd.google-apps.folder";
/// Giới hạn để một thư mục lớn không làm treo app.
const MAX_LISTED_FILES: usize = 5_000;
const MAX_FOLDER_DEPTH: usize = 4;

pub const SHEET_MIME: &str = "application/vnd.google-apps.spreadsheet";
pub const XLSX_MIME: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";

/// File caption: Google Sheet, hoặc file Excel (.xlsx) up lên Drive.
pub fn is_caption_file(f: &DriveFile) -> bool {
    f.mime_type == SHEET_MIME
        || f.mime_type == XLSX_MIME
        || f.name.to_ascii_lowercase().ends_with(".xlsx")
}

/// Video `.mp4` và file caption trong thư mục công khai và các thư mục con (tối đa 4 tầng, 5.000 file).
/// Trả kèm đường dẫn thư mục con (vd. "Matrix/Edit") để người dùng nhận ra file.
pub fn list_files(auth: &Auth, folder_id: &str) -> Result<Vec<(String, DriveFile)>> {
    if !valid_id(folder_id) {
        return Err(CoreError::Invalid("link thư mục Drive không hợp lệ".into()));
    }
    let mut out = Vec::new();
    let mut stack = vec![(folder_id.to_string(), String::new(), 0usize)];
    let mut seen = std::collections::HashSet::new();
    let mut listed = 0usize;
    while let Some((id, path, depth)) = stack.pop() {
        if !seen.insert(id.clone()) {
            continue; // lối tắt vòng lặp
        }
        let mut page: Option<String> = None;
        loop {
            let q = format!("'{id}' in parents and trashed = false");
            let mut req = agent(READ_TIMEOUT)
                .get(DRIVE_FILES)
                .query("q", &q)
                .query(
                    "fields",
                    "nextPageToken,files(id,name,mimeType,size,modifiedTime)",
                )
                .query("pageSize", "1000")
                .query("supportsAllDrives", "true")
                .query("includeItemsFromAllDrives", "true");
            req = with_auth(req, auth);
            if let Some(t) = &page {
                req = req.query("pageToken", t);
            }
            let mut resp = req
                .call()
                .map_err(|_| CoreError::Invalid("không kết nối được Google Drive".into()))?;
            let status = resp.status().as_u16();
            let body = resp
                .body_mut()
                .with_config()
                .limit(32 * 1024 * 1024)
                .read_to_string()
                .unwrap_or_default();
            if status != 200 {
                return Err(google_error(status, &body));
            }
            let list: FileList = serde_json::from_str(&body)
                .map_err(|_| CoreError::Invalid("Google Drive trả dữ liệu lạ".into()))?;
            for f in list.files {
                listed += 1;
                if listed > MAX_LISTED_FILES {
                    return Err(CoreError::Invalid(
                        "thư mục Drive có quá 5.000 file; chọn thư mục nhỏ hơn".into(),
                    ));
                }
                if f.mime_type == FOLDER_MIME {
                    if depth < MAX_FOLDER_DEPTH && valid_id(&f.id) {
                        let sub = if path.is_empty() {
                            f.name.clone()
                        } else {
                            format!("{path}/{}", f.name)
                        };
                        stack.push((f.id, sub, depth + 1));
                    }
                } else if (crate::library::is_mp4_name(&f.name) || is_caption_file(&f))
                    && valid_id(&f.id)
                {
                    out.push((path.clone(), f));
                }
            }
            match list.next_page_token {
                Some(t) => page = Some(t),
                None => break,
            }
        }
    }
    Ok(out)
}

/// Một ô của Sheet: chữ hiển thị và link (nếu ô có link, chip file Drive, hoặc chữ chính là link).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Cell {
    pub text: String,
    pub link: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Tab {
    pub title: String,
    pub rows: Vec<Vec<Cell>>,
}

#[derive(Deserialize)]
struct SheetResp {
    #[serde(default)]
    sheets: Vec<SheetJson>,
}
#[derive(Deserialize)]
struct SheetJson {
    properties: Props,
    #[serde(default)]
    data: Vec<GridData>,
}
#[derive(Deserialize)]
struct Props {
    title: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GridData {
    #[serde(default)]
    row_data: Vec<RowJson>,
}
#[derive(Deserialize)]
struct RowJson {
    #[serde(default)]
    values: Vec<CellJson>,
}
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct CellJson {
    #[serde(default)]
    formatted_value: Option<String>,
    #[serde(default)]
    hyperlink: Option<String>,
    #[serde(default)]
    chip_runs: Vec<serde_json::Value>,
    #[serde(default)]
    text_format_runs: Vec<serde_json::Value>,
}

impl CellJson {
    fn into_cell(self) -> Cell {
        let text = self.formatted_value.unwrap_or_default().trim().to_string();
        let chip = self.chip_runs.iter().find_map(|c| {
            c["chip"]["richLinkProperties"]["uri"]
                .as_str()
                .map(str::to_string)
        });
        let run = self
            .text_format_runs
            .iter()
            .find_map(|r| r["format"]["link"]["uri"].as_str().map(str::to_string));
        let plain = text.starts_with("http").then(|| text.clone());
        Cell {
            link: self.hyperlink.or(chip).or(run).or(plain),
            text,
        }
    }
}

const SHEET_FIELDS: &str = "sheets(properties(title),data(rowData(values(formattedValue,hyperlink,chipRuns,textFormatRuns))))";

/// Đọc mọi tab của Sheet công khai, kèm link trong ô.
pub fn read_sheet(auth: &Auth, sheet_id: &str) -> Result<Vec<Tab>> {
    if !valid_id(sheet_id) {
        return Err(CoreError::Invalid("link Google Sheet không hợp lệ".into()));
    }
    let url = format!("{SHEETS}/{sheet_id}");
    let req = agent(READ_TIMEOUT)
        .get(&url)
        .query("includeGridData", "true")
        .query("fields", SHEET_FIELDS);
    let mut resp = with_auth(req, auth)
        .call()
        .map_err(|_| CoreError::Invalid("không kết nối được Google Sheets".into()))?;
    let status = resp.status().as_u16();
    let body = resp
        .body_mut()
        .with_config()
        .limit(64 * 1024 * 1024)
        .read_to_string()
        .map_err(|_| CoreError::Invalid("file kịch bản quá lớn".into()))?;
    if status != 200 {
        return Err(google_error(status, &body));
    }
    parse_sheet(&body)
}

/// Tên cột kiểu A1 từ số thứ tự (đếm từ 0): 0 → A, 25 → Z, 26 → AA.
pub fn col_letter(mut i: usize) -> String {
    let mut out = Vec::new();
    loop {
        out.push(b'A' + (i % 26) as u8);
        if i < 26 {
            break;
        }
        i = i / 26 - 1;
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

/// Ô cần ghi: tab, dòng (đếm từ 1), cột (đếm từ 0), giá trị.
pub struct CellWrite {
    pub tab: String,
    pub row: usize,
    pub col: usize,
    pub value: String,
}

/// Thân lệnh `values:batchUpdate`: ghi nguyên chữ (RAW), tên tab đặt trong dấu nháy đơn.
pub fn write_body(cells: &[CellWrite]) -> serde_json::Value {
    let data: Vec<serde_json::Value> = cells
        .iter()
        .map(|c| {
            serde_json::json!({
                "range": format!("'{}'!{}{}", c.tab.replace('\'', "''"), col_letter(c.col), c.row),
                "values": [[c.value]],
            })
        })
        .collect();
    serde_json::json!({ "valueInputOption": "RAW", "data": data })
}

/// Ghi các ô vào Google Sheet. Cần đăng nhập Google có quyền sửa Sheet (khóa API không ghi được).
/// Nguồn: https://developers.google.com/workspace/sheets/api/reference/rest/v4/spreadsheets.values/batchUpdate
pub fn write_cells(auth: &Auth, sheet_id: &str, cells: &[CellWrite]) -> Result<()> {
    if !valid_id(sheet_id) {
        return Err(CoreError::Invalid("link Google Sheet không hợp lệ".into()));
    }
    if cells.is_empty() {
        return Ok(());
    }
    let Auth::Bearer(token) = auth else {
        return Err(CoreError::Invalid(
            "cần đăng nhập Google để ghi vào Sheet (khóa API chỉ đọc được)".into(),
        ));
    };
    let url = format!("{SHEETS}/{sheet_id}/values:batchUpdate");
    let mut resp = agent(READ_TIMEOUT)
        .post(&url)
        .header("Authorization", &format!("Bearer {token}"))
        .send_json(write_body(cells))
        .map_err(|_| CoreError::Invalid("không kết nối được Google Sheets".into()))?;
    let status = resp.status().as_u16();
    if status == 200 {
        return Ok(());
    }
    let body = resp.body_mut().read_to_string().unwrap_or_default();
    if status == 403 && body.contains("SCOPE") {
        return Err(CoreError::Invalid(
            "chưa có quyền ghi vào Sheet: đăng xuất Google rồi đăng nhập lại ở Nguồn nội dung"
                .into(),
        ));
    }
    Err(google_error(status, &body))
}

/// Tách riêng để test không cần mạng.
pub fn parse_sheet(body: &str) -> Result<Vec<Tab>> {
    let resp: SheetResp = serde_json::from_str(body)
        .map_err(|_| CoreError::Invalid("Google Sheets trả dữ liệu lạ".into()))?;
    Ok(resp
        .sheets
        .into_iter()
        .map(|s| Tab {
            title: s.properties.title,
            rows: s
                .data
                .into_iter()
                .flat_map(|g| g.row_data)
                .map(|r| r.values.into_iter().map(CellJson::into_cell).collect())
                .collect(),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auth_never_prints_secret() {
        let k = format!("{:?}", Auth::Key("AIzaSECRET".into()));
        let b = format!("{:?}", Auth::Bearer("ya29.SECRET".into()));
        assert!(!k.contains("SECRET") && !b.contains("SECRET"));
    }

    #[test]
    fn login_asks_only_drive_readonly() {
        let app = crate::platforms::youtube::ClientApp {
            id: "cid".into(),
            secret: "s".into(),
        };
        let url = crate::platforms::youtube::auth_url_scoped(
            &app,
            "http://127.0.0.1:5000/",
            "ch",
            "st",
            LOGIN_SCOPE,
        );
        assert!(url.contains(
            "scope=https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fdrive.readonly+https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fspreadsheets&"
        ) || url.contains(
            "scope=https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fdrive.readonly%20https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fspreadsheets&"
        ));
        // Không xin quyền sửa/xóa file Drive.
        assert!(
            !url.contains("auth%2Fdrive&")
                && !url.contains("auth%2Fdrive+")
                && !url.contains("auth%2Fdrive%20")
        );
        assert!(!url.contains("youtube"));
        assert!(url.contains("access_type=offline"));
    }

    #[test]
    fn write_targets_status_cells() {
        assert_eq!(col_letter(0), "A");
        assert_eq!(col_letter(6), "G");
        assert_eq!(col_letter(25), "Z");
        assert_eq!(col_letter(26), "AA");
        assert_eq!(col_letter(27), "AB");
        let b = write_body(&[CellWrite {
            tab: "Bài's 12".into(),
            row: 5,
            col: 6,
            value: "Đã đăng".into(),
        }]);
        assert_eq!(b["valueInputOption"], "RAW");
        assert_eq!(b["data"][0]["range"], "'Bài''s 12'!G5");
        assert_eq!(b["data"][0]["values"][0][0], "Đã đăng");
        assert!(write_cells(
            &Auth::Key("k".into()),
            "1ZV2xJglPrnKYxWsUzyKxDsyiPkx86qX7",
            &[CellWrite {
                tab: "a".into(),
                row: 1,
                col: 0,
                value: "x".into()
            }]
        )
        .is_err());
    }

    #[test]
    fn links_to_ids() {
        let id = "1ZV2xJglPrnKYxWsUzyKxDsyiPkx86qX7";
        for l in [
            format!("https://drive.google.com/file/d/{id}/view"),
            format!("https://drive.google.com/file/d/{id}/view?usp=drive_link"),
            format!("https://drive.google.com/open?id={id}"),
            format!("https://drive.google.com/uc?id={id}&export=download"),
            format!("https://docs.google.com/spreadsheets/d/{id}/edit?usp=drivesdk"),
            format!("  https://drive.google.com/file/d/{id}  "),
            format!("https://drive.google.com/drive/folders/{id}?usp=sharing"),
            format!("https://drive.google.com/drive/u/0/folders/{id}"),
        ] {
            assert_eq!(file_id(&l).as_deref(), Some(id), "{l}");
        }
        for bad in [
            "https://evil.example/file/d/1ZV2xJglPrnKYxWsUzyKxDsyiPkx86qX7/view",
            "https://drive.google.com.evil.example/file/d/1ZV2xJglPrnKYxWsUzyKxDsyiPkx86qX7",
            "https://drive.google.com/file/d/abc/view",
            "https://drive.google.com/file/d/../../x/view",
            "https://drive.google.com/drive/folders/",
            "Ruza.mp4",
            "",
        ] {
            assert_eq!(file_id(bad), None, "{bad}");
        }
    }

    #[test]
    fn sheet_cells_keep_links() {
        let body = r#"{"sheets":[{"properties":{"title":"Check in RUZA"},"data":[{"rowData":[
          {"values":[{"formattedValue":"Caption"},{"formattedValue":"Link"}]},
          {"values":[{"formattedValue":"Xin chào\n#a"},{"formattedValue":"Ruza.mp4","hyperlink":"https://drive.google.com/file/d/1ZV2xJglPrnKYxWsUzyKxDsyiPkx86qX7/view"}]},
          {"values":[{},{"formattedValue":"https://drive.google.com/file/d/1AybDEAIKTTxxACOSSAzri0cIMjESLyIs/view"}]},
          {"values":[{"formattedValue":"x","chipRuns":[{"chip":{"richLinkProperties":{"uri":"https://drive.google.com/file/d/1IgiSpIPHDDvJmIDZAjuUi388SnDfQNZn/view"}}}]}]}
        ]}]}]}"#;
        let tabs = parse_sheet(body).unwrap();
        assert_eq!(tabs.len(), 1);
        assert_eq!(tabs[0].title, "Check in RUZA");
        let r = &tabs[0].rows;
        assert_eq!(r[1][0].text, "Xin chào\n#a");
        assert_eq!(r[1][0].link, None);
        assert!(r[1][1].link.as_deref().unwrap().contains("1ZV2x"));
        assert!(r[2][1].link.as_deref().unwrap().contains("1AybDEAIK"));
        assert!(r[3][0].link.as_deref().unwrap().contains("1IgiS"));
        assert!(parse_sheet("not json").is_err());
    }

    #[test]
    fn errors_are_plain_and_keyless() {
        let e = google_error(404, "{}").to_string();
        assert!(e.contains("Bất kỳ ai có liên kết"));
        let e = google_error(
            400,
            r#"{"error":{"status":"INVALID_ARGUMENT","errors":[{"reason":"keyInvalid"}]}}"#,
        )
        .to_string();
        assert!(e.contains("Khóa API"));
    }
}
