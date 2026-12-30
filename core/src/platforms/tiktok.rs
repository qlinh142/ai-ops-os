//! TikTok: Login Kit for Desktop (PKCE, mã thách thức dạng hex) và Content Posting API ở chế độ **gửi vào hộp
//! thư** (`video.upload`): phần mềm tải video lên, người dùng mở TikTok để thêm caption và tự bấm Đăng.
//! Không đăng thẳng (Direct Post cần TikTok duyệt và tài khoản công khai sẽ bị chặn khi chưa duyệt).
//!
//! Client secret không có trong phần mềm: đổi mã và làm mới token đi qua hàm trên cloud (`/tiktok-token`,
//! `/tiktok-refresh`), giống App Secret của Meta (CLAUDE.md luật 6).
//!
//! Nguồn (kiểm 23/12/2026): developers.tiktok.com/docs/en/login-kit-desktop,
//! oauth-user-access-token-management, content-posting-api-reference-upload-video,
//! content-posting-api-media-transfer-guide, content-posting-api-reference-get-video-status.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::time::Duration;

use rand_core::{OsRng, RngCore};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use ureq::Agent;

use super::youtube::{agent, enc};
use super::PublishError;

pub const AUTH_URL: &str = "https://www.tiktok.com/v2/auth/authorize/";
pub const API: &str = "https://open.tiktokapis.com";
pub const SCOPES: &str = "user.info.basic,video.upload";
/// Thêm quyền đăng thẳng (Direct Post). Chỉ xin khi app đã được TikTok duyệt `video.publish`, nếu không trang đăng
/// nhập báo lỗi scope.
pub const SCOPES_DIRECT: &str = "user.info.basic,video.upload,video.publish";
/// Tối đa ký tự caption khi đăng thẳng (TikTok đếm theo UTF-16).
pub const MAX_TITLE_UTF16: usize = 2200;
/// Đường dẫn nhận mã trên máy; phải khớp Redirect URI khai báo trong app TikTok: `http://127.0.0.1:*/callback/`.
pub const CALLBACK_PATH: &str = "/callback/";

const MIB: u64 = 1024 * 1024;
/// Mỗi phần 5–64 MB (trừ phần cuối, tối đa 128 MB); file dưới 5 MB gửi một lần; tối đa 1000 phần.
const MIN_CHUNK: u64 = 5 * MIB;
/// Phần nhỏ nhất TikTok cho phép: đường tới máy chủ nhận file có thể rất chậm (đo được ~60 KB/giây), phần nhỏ
/// thì mỗi lần gửi xong sớm, lỗi thì chỉ gửi lại ít.
const CHUNK: u64 = 5 * MIB;
const MAX_CHUNKS: u64 = 1000;

/// Địa chỉ nhận mã cho cổng `port`.
pub fn redirect_uri(port: u16) -> String {
    format!("http://127.0.0.1:{port}{CALLBACK_PATH}")
}

fn random_token(n: usize) -> String {
    // Ký tự không cần mã hóa của RFC 7636; độ dài 43–128.
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~";
    let mut buf = vec![0u8; n];
    OsRng.fill_bytes(&mut buf);
    buf.iter()
        .map(|b| ALPHABET[*b as usize % ALPHABET.len()] as char)
        .collect()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// PKCE cho TikTok Desktop: (verifier, challenge = hex(SHA256(verifier))). TikTok dùng hex, không dùng base64url.
pub fn pkce() -> (String, String) {
    let verifier = random_token(64);
    let challenge = hex(&Sha256::digest(verifier.as_bytes()));
    (verifier, challenge)
}

pub fn new_state() -> String {
    random_token(32)
}

pub fn auth_url(
    client_key: &str,
    redirect: &str,
    challenge: &str,
    state: &str,
    direct: bool,
) -> String {
    format!(
        "{AUTH_URL}?client_key={}&response_type=code&scope={}&redirect_uri={}&state={}&code_challenge={}&code_challenge_method=S256",
        enc(client_key),
        enc(if direct { SCOPES_DIRECT } else { SCOPES }),
        enc(redirect),
        enc(state),
        enc(challenge)
    )
}

/// Token lưu trong kho bí mật của Windows (không vào DB, không qua lệnh Tauri).
#[derive(Clone, Serialize, Deserialize)]
pub struct Tokens {
    pub open_id: String,
    pub access_token: String,
    pub refresh_token: String,
    /// Unix giây.
    pub expires_at: i64,
    pub refresh_expires_at: i64,
    /// Các quyền người dùng đã cho, ngăn bởi dấu phẩy (token cũ trước 0.0.55 không có).
    #[serde(default)]
    pub scope: String,
    /// Token của app Sandbox (chỉ để quay video nộp duyệt); làm mới phải dùng cùng app.
    #[serde(default)]
    pub sandbox: bool,
}

impl std::fmt::Debug for Tokens {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Tokens({}, token đã che)", self.open_id)
    }
}

impl Tokens {
    /// Còn dưới 10 phút thì làm mới trước khi gọi API.
    pub fn needs_refresh(&self, now: i64) -> bool {
        self.expires_at - now < 600
    }

    /// Người dùng đã cho quyền đăng thẳng chưa.
    pub fn can_direct_post(&self) -> bool {
        self.scope.split(',').any(|s| s.trim() == "video.publish")
    }
}

fn net(e: ureq::Error) -> PublishError {
    PublishError::transient("network", &format!("Không gọi được TikTok: {e}"))
}

/// Lỗi TikTok dạng `{"error": {"code": "...", "message": "..."}}` (API) hoặc `{"error": "...", "error_description": "..."}`
/// (OAuth), hoặc `{"error": "..."}` từ hàm cloud. Đổi sang câu tiếng Việt cho người dùng.
pub fn classify(status: u16, body: &str) -> PublishError {
    let v: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
    let (code, msg) = match &v["error"] {
        serde_json::Value::Object(o) => (
            o.get("code")
                .and_then(|c| c.as_str())
                .unwrap_or("")
                .to_string(),
            o.get("message")
                .and_then(|c| c.as_str())
                .unwrap_or("")
                .to_string(),
        ),
        serde_json::Value::String(s) => (
            s.clone(),
            v["error_description"].as_str().unwrap_or("").to_string(),
        ),
        _ => (String::new(), String::new()),
    };
    let text = match code.as_str() {
        "access_token_invalid" | "invalid_grant" => {
            "Quyền TikTok đã hết hạn hoặc bị thu hồi. Vào Tài khoản và kết nối lại TikTok.".to_string()
        }
        "scope_not_authorized" => {
            "TikTok chưa cho quyền gửi video. Kết nối lại TikTok và cho phép mọi quyền.".to_string()
        }
        "spam_risk_too_many_pending_share" => {
            "TikTok chỉ cho tối đa 5 video chờ trong hộp thư mỗi 24 giờ. Mở TikTok đăng hoặc xóa bớt video chờ, rồi gửi lại sau.".to_string()
        }
        "spam_risk_user_banned_from_posting" => {
            "TikTok đang chặn tài khoản này đăng bài.".to_string()
        }
        "rate_limit_exceeded" => "TikTok báo gọi quá nhanh. Thử lại sau một phút.".to_string(),
        "unaudited_client_can_only_post_to_private_accounts" => {
            "App chưa qua kiểm tra (audit) của TikTok nên chỉ đăng được lên tài khoản để chế độ riêng tư. Trong app TikTok: Hồ sơ → ☰ → Cài đặt và quyền riêng tư → Quyền riêng tư → bật Tài khoản riêng tư, rồi đăng lại.".to_string()
        }
        "privacy_level_option_mismatch" => {
            "Chế độ xem đã chọn không còn hợp với tài khoản. Mở lại hộp đăng và chọn lại.".to_string()
        }
        "spam_risk_too_many_posts" => {
            "Tài khoản đã đăng quá nhiều bài hôm nay theo giới hạn của TikTok. Thử lại ngày mai.".to_string()
        }
        "reached_active_user_cap" => {
            "App đã đủ số người dùng đăng thẳng trong ngày theo giới hạn của TikTok. Thử lại ngày mai.".to_string()
        }
        "not_configured" => {
            "Hàm đổi mã chưa thiết lập TikTok. Chạy lại trien-khai.sh và nhập Client secret.".to_string()
        }
        _ if msg.is_empty() => format!("TikTok từ chối (HTTP {status})."),
        _ => format!("TikTok từ chối: {msg}"),
    };
    if status >= 500 || code == "rate_limit_exceeded" {
        PublishError::transient(&code, &text)
    } else {
        PublishError::rejected(if code.is_empty() { "tiktok" } else { &code }, &text)
    }
}

fn read(mut resp: ureq::http::Response<ureq::Body>) -> Result<serde_json::Value, PublishError> {
    let status = resp.status().as_u16();
    let body = resp.body_mut().read_to_string().unwrap_or_default();
    let v: serde_json::Value = serde_json::from_str(&body).unwrap_or_default();
    // API v2 trả HTTP 200 kèm error.code = "ok" khi thành công.
    let api_ok = v["error"]["code"].as_str().is_none_or(|c| c == "ok");
    if (200..300).contains(&status) && api_ok && !v["error"].is_string() {
        Ok(v)
    } else {
        Err(classify(status, &body))
    }
}

fn tokens_from(v: &serde_json::Value, now: i64) -> Result<Tokens, PublishError> {
    let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
    let t = Tokens {
        open_id: s("open_id"),
        access_token: s("access_token"),
        refresh_token: s("refresh_token"),
        expires_at: now + v["expires_in"].as_i64().unwrap_or(0),
        refresh_expires_at: now + v["refresh_expires_in"].as_i64().unwrap_or(0),
        scope: s("scope"),
        sandbox: false,
    };
    if t.access_token.is_empty() || t.open_id.is_empty() {
        return Err(PublishError::rejected(
            "tiktok_token",
            "TikTok không trả token. Kết nối lại TikTok.",
        ));
    }
    Ok(t)
}

fn cloud(base: &str, path: &str) -> String {
    format!("{}{path}", base.trim_end_matches('/'))
}

/// Đổi mã đăng nhập lấy token, qua hàm cloud (nó giữ Client secret).
pub fn exchange(
    a: &Agent,
    exchange_base: &str,
    code: &str,
    verifier: &str,
    redirect: &str,
    now: i64,
    sandbox: bool,
) -> Result<Tokens, PublishError> {
    let v = read(
        a.post(&cloud(exchange_base, "/tiktok-token"))
            .send_json(serde_json::json!({
                "code": code, "code_verifier": verifier, "redirect_uri": redirect, "sandbox": sandbox
            }))
            .map_err(net)?,
    )?;
    let mut t = tokens_from(&v, now)?;
    t.sandbox = sandbox;
    Ok(t)
}

/// Làm mới token (24 giờ); refresh token sống 365 ngày, TikTok có thể trả refresh token mới.
pub fn refresh(
    a: &Agent,
    exchange_base: &str,
    t: &Tokens,
    now: i64,
) -> Result<Tokens, PublishError> {
    let v = read(
        a.post(&cloud(exchange_base, "/tiktok-refresh"))
            .send_json(
                serde_json::json!({ "refresh_token": t.refresh_token, "sandbox": t.sandbox }),
            )
            .map_err(net)?,
    )?;
    let mut n = tokens_from(&v, now)?;
    n.sandbox = t.sandbox;
    if n.scope.is_empty() {
        n.scope = t.scope.clone();
    }
    if n.refresh_token.is_empty() {
        n.refresh_token = t.refresh_token.clone();
        n.refresh_expires_at = t.refresh_expires_at;
    }
    Ok(n)
}

/// Tên hiển thị của tài khoản (quyền user.info.basic).
pub fn display_name(a: &Agent, token: &str) -> Result<String, PublishError> {
    let v = read(
        a.get(&format!("{API}/v2/user/info/?fields=open_id,display_name"))
            .header("Authorization", &format!("Bearer {token}"))
            .call()
            .map_err(net)?,
    )?;
    Ok(v["data"]["user"]["display_name"]
        .as_str()
        .unwrap_or("")
        .to_string())
}

/// (chunk_size, total_chunk_count) theo hướng dẫn tải file của TikTok.
pub fn chunk_plan(size: u64) -> Result<(u64, u64), PublishError> {
    if size == 0 {
        return Err(PublishError::rejected("file_empty", "File video rỗng."));
    }
    if size < MIN_CHUNK {
        return Ok((size, 1));
    }
    let count = size / CHUNK;
    if count <= 1 {
        // 5–10 MB: một phần.
        return Ok((size, 1));
    }
    if count > MAX_CHUNKS {
        return Err(PublishError::rejected(
            "file_too_big",
            "Video quá lớn để gửi lên TikTok.",
        ));
    }
    Ok((CHUNK, count))
}

/// Byte đầu và cuối (tính cả) của phần `i` (đếm từ 0); phần cuối gộp phần dư.
pub fn chunk_range(size: u64, chunk: u64, count: u64, i: u64) -> (u64, u64) {
    let first = i * chunk;
    let last = if i + 1 == count {
        size - 1
    } else {
        first + chunk - 1
    };
    (first, last)
}

/// Gửi video vào hộp thư TikTok. Trả `publish_id` để hỏi trạng thái. Không có caption: TikTok không nhận
/// caption ở chế độ này, người dùng thêm trong app TikTok.
/// Kết quả một lần PUT tự viết: mã HTTP và thân trả về, hoặc lỗi kèm số byte đã gửi được.
struct RawFail {
    sent: usize,
    detail: String,
}

/// PUT một phần video bằng kết nối tự viết (TCP + TLS của hệ điều hành) thay vì ureq, để biết máy chủ có trả lời sớm
/// (từ chối ngay sau khi nhận header) hay ngừng nhận giữa chừng: ureq gửi hết thân rồi mới đọc trả lời nên không thấy.
fn put_raw(
    url: &str,
    headers: &[(&str, String)],
    body: &[u8],
    ipv4_only: bool,
) -> Result<(u16, String), RawFail> {
    use std::io::Write;
    use std::net::{TcpStream, ToSocketAddrs};
    let fail = |sent: usize, detail: String| RawFail { sent, detail };
    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| fail(0, "địa chỉ không phải https".into()))?;
    let (host, path) = match rest.find('/') {
        Some(k) => (&rest[..k], &rest[k..]),
        None => (rest, "/"),
    };
    let (name, port) = match host.rsplit_once(':') {
        Some((h, p)) if p.parse::<u16>().is_ok() => (h, p.parse::<u16>().unwrap_or(443)),
        _ => (host, 443),
    };
    let addrs: Vec<_> = (name, port)
        .to_socket_addrs()
        .map_err(|e| fail(0, format!("không tìm được máy chủ {name}: {e}")))?
        .filter(|a| !ipv4_only || a.is_ipv4())
        .collect();
    let addr = addrs
        .first()
        .ok_or_else(|| fail(0, format!("{name} không có địa chỉ phù hợp")))?;
    let tcp = TcpStream::connect_timeout(addr, Duration::from_secs(30))
        .map_err(|e| fail(0, format!("không kết nối được {addr}: {e}")))?;
    let _ = tcp.set_write_timeout(Some(Duration::from_secs(60)));
    let _ = tcp.set_read_timeout(Some(Duration::from_secs(120)));
    let tls = native_tls::TlsConnector::new().map_err(|e| fail(0, format!("TLS: {e}")))?;
    let mut s = tls
        .connect(name, tcp)
        .map_err(|e| fail(0, format!("bắt tay TLS với {addr} lỗi: {e}")))?;
    let mut head = format!(
        "PUT {path} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: ContentPublisher/{}\r\nAccept: */*\r\nConnection: close\r\nContent-Length: {}\r\n",
        env!("CARGO_PKG_VERSION"),
        body.len()
    );
    for (k, v) in headers {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    head.push_str("\r\n");
    s.write_all(head.as_bytes())
        .map_err(|e| fail(0, format!("gửi header lỗi: {e}")))?;
    let mut sent = 0usize;
    for piece in body.chunks(64 * 1024) {
        if let Err(e) = s.write_all(piece) {
            // Máy chủ có thể đã trả lời (từ chối) rồi ngừng nhận: thử đọc câu trả lời đó.
            let _ = s.get_ref().set_read_timeout(Some(Duration::from_secs(5)));
            let mut raw = Vec::new();
            let _ = s.read_to_end(&mut raw);
            if let Some(r) = parse_http(&raw) {
                return Ok(r);
            }
            return Err(fail(sent, format!("{e}")));
        }
        sent += piece.len();
    }
    let _ = s.flush();
    let mut raw = Vec::new();
    if let Err(e) = s.read_to_end(&mut raw) {
        if raw.is_empty() {
            return Err(fail(
                sent,
                format!("gửi xong nhưng không nhận được trả lời: {e}"),
            ));
        }
    }
    parse_http(&raw).ok_or_else(|| fail(sent, "trả lời không đọc được".into()))
}

/// Tách mã HTTP và thân từ câu trả lời thô (đủ để hiện lỗi; không giải mã chunked).
fn parse_http(raw: &[u8]) -> Option<(u16, String)> {
    let text = String::from_utf8_lossy(raw);
    let line = text.lines().next()?;
    if !line.starts_with("HTTP/") {
        return None;
    }
    let status = line.split_whitespace().nth(1)?.parse::<u16>().ok()?;
    let body = text
        .split_once("\r\n\r\n")
        .map(|(_, b)| b.to_string())
        .unwrap_or_default();
    Some((status, body))
}

/// Cách TikTok nhận video: vào hộp thư (nháp), hoặc đăng thẳng lên kênh kèm caption (Direct Post).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PostInfo {
    pub title: String,
    /// Một trong `privacy_level_options` của `creator_info`; người dùng tự chọn, không có mặc định.
    pub privacy_level: String,
    pub allow_comment: bool,
    pub allow_duet: bool,
    pub allow_stitch: bool,
    /// Nội dung quảng bá thương hiệu của chính mình.
    pub brand_organic: bool,
    /// Nội dung hợp tác trả phí (không được để chế độ "chỉ mình tôi").
    pub brand_content: bool,
}

impl PostInfo {
    pub fn validate(&self, creator: &CreatorInfo) -> Result<(), PublishError> {
        let bad = |m: &str| Err(PublishError::rejected("post_info", m));
        if self.title.encode_utf16().count() > MAX_TITLE_UTF16 {
            return bad("Caption dài quá 2.200 ký tự.");
        }
        if !creator.privacy_level_options.contains(&self.privacy_level) {
            return bad("Chưa chọn chế độ xem, hoặc chế độ này tài khoản không dùng được.");
        }
        if self.brand_content && self.privacy_level == "SELF_ONLY" {
            return bad("Nội dung hợp tác trả phí không được để chế độ Chỉ mình tôi.");
        }
        if (self.allow_comment && creator.comment_disabled)
            || (self.allow_duet && creator.duet_disabled)
            || (self.allow_stitch && creator.stitch_disabled)
        {
            return bad("Tài khoản đang tắt bình luận, duet hoặc stitch trong TikTok.");
        }
        Ok(())
    }

    fn json(&self) -> serde_json::Value {
        serde_json::json!({
            "title": self.title,
            "privacy_level": self.privacy_level,
            "disable_comment": !self.allow_comment,
            "disable_duet": !self.allow_duet,
            "disable_stitch": !self.allow_stitch,
            "brand_content_toggle": self.brand_content,
            "brand_organic_toggle": self.brand_organic,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Inbox,
    Direct(PostInfo),
}

impl Target {
    pub fn init_url(&self) -> String {
        match self {
            Target::Inbox => format!("{API}/v2/post/publish/inbox/video/init/"),
            Target::Direct(_) => format!("{API}/v2/post/publish/video/init/"),
        }
    }

    pub fn body(&self, source_info: serde_json::Value) -> serde_json::Value {
        match self {
            Target::Inbox => serde_json::json!({ "source_info": source_info }),
            Target::Direct(p) => {
                serde_json::json!({ "post_info": p.json(), "source_info": source_info })
            }
        }
    }
}

/// Thông tin kênh TikTok cho hộp đăng thẳng (phải hỏi lại mỗi lần mở hộp đăng, theo luật của TikTok).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CreatorInfo {
    pub nickname: String,
    pub username: String,
    pub privacy_level_options: Vec<String>,
    pub comment_disabled: bool,
    pub duet_disabled: bool,
    pub stitch_disabled: bool,
    pub max_video_post_duration_sec: i64,
}

pub fn parse_creator_info(v: &serde_json::Value) -> CreatorInfo {
    let d = &v["data"];
    CreatorInfo {
        nickname: d["creator_nickname"].as_str().unwrap_or("").to_string(),
        username: d["creator_username"].as_str().unwrap_or("").to_string(),
        privacy_level_options: d["privacy_level_options"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default(),
        comment_disabled: d["comment_disabled"].as_bool().unwrap_or(false),
        duet_disabled: d["duet_disabled"].as_bool().unwrap_or(false),
        stitch_disabled: d["stitch_disabled"].as_bool().unwrap_or(false),
        max_video_post_duration_sec: d["max_video_post_duration_sec"].as_i64().unwrap_or(0),
    }
}

/// Hỏi TikTok kênh nào sẽ nhận bài và được chọn những chế độ nào (quyền video.publish).
pub fn creator_info(token: &str) -> Result<CreatorInfo, PublishError> {
    let v = read(
        agent(None)
            .post(&format!("{API}/v2/post/publish/creator_info/query/"))
            .header("Authorization", &format!("Bearer {token}"))
            .header("Content-Type", "application/json; charset=UTF-8")
            .send_json(serde_json::json!({}))
            .map_err(net)?,
    )?;
    Ok(parse_creator_info(&v))
}

/// Số lần thử mỗi phần khi tải video lên TikTok.
const UPLOAD_TRIES: u32 = 5;

/// Gửi video vào hộp thư TikTok. Có hàm cloud (`cloud` = địa chỉ hàm) thì đi đường nhanh: tải lên kho riêng đã
/// xác minh với TikTok rồi để TikTok tự kéo về (PULL_FROM_URL). Hàm chưa hỗ trợ, hoặc app chưa xác minh địa chỉ kho
/// (bản Production chưa khai báo URL properties) thì gửi thẳng từng phần (FILE_UPLOAD), chậm hơn trên một số mạng.
pub fn send_to_inbox(
    token: &str,
    path: &str,
    size: u64,
    content_type: &str,
    cloud: Option<&str>,
    progress: &mut dyn FnMut(String),
) -> Result<String, PublishError> {
    send(
        token,
        &Target::Inbox,
        path,
        size,
        content_type,
        cloud,
        progress,
    )
}

/// Như `send_to_inbox`, với đích là hộp thư hoặc đăng thẳng. Lỗi ở bước xin chỗ (init) thì TikTok chưa tạo bài;
/// sau init chỉ còn tải file, TikTok chỉ tạo bài khi nhận đủ file.
pub fn send(
    token: &str,
    target: &Target,
    path: &str,
    size: u64,
    content_type: &str,
    cloud: Option<&str>,
    progress: &mut dyn FnMut(String),
) -> Result<String, PublishError> {
    if let Some(base) = cloud {
        if let Some(pid) = send_via_cloud(token, target, base, path, size, progress)? {
            return Ok(pid);
        }
        progress("Kho cloud chưa sẵn sàng cho TikTok, gửi thẳng (chậm hơn)…".into());
    }
    send_file_upload(token, target, path, size, content_type, progress)
}

/// Đếm byte đã gửi để hiện tiến độ tải lên kho cloud (mỗi 2 giây một lần).
struct Counting<'a, R: Read> {
    inner: R,
    sent: u64,
    total: u64,
    started: std::time::Instant,
    last: std::time::Instant,
    progress: &'a mut dyn FnMut(String),
}

impl<R: Read> Read for Counting<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.sent += n as u64;
        if self.last.elapsed() >= Duration::from_secs(2) {
            self.last = std::time::Instant::now();
            let secs = self.started.elapsed().as_secs().max(1);
            let pct = (self.sent * 100).checked_div(self.total).unwrap_or(0);
            (self.progress)(format!(
                "Đang tải video lên kho cloud: {pct}% (~{} KB/giây)…",
                self.sent / secs / 1024
            ));
        }
        Ok(n)
    }
}

/// Đường nhanh qua kho cloud. `Ok(None)`: chưa dùng được (hàm cũ, hoặc TikTok chưa nhận địa chỉ kho), gọi bên gửi
/// thẳng. Bản tạm trên kho được xóa khi TikTok đã kéo xong; lỡ còn thì kho tự xóa sau 1 ngày.
fn send_via_cloud(
    token: &str,
    target: &Target,
    base: &str,
    path: &str,
    size: u64,
    progress: &mut dyn FnMut(String),
) -> Result<Option<String>, PublishError> {
    progress("Đang xin chỗ tải video lên kho cloud…".into());
    let a = agent(None);
    let resp = a
        .post(&format!("{}/threads-upload", base.trim_end_matches('/')))
        .header("Authorization", &format!("Bearer {token}"))
        .send_json(serde_json::json!({ "size": size, "platform": "tiktok" }));
    let Ok(mut resp) = resp else {
        return Ok(None);
    };
    if resp.status().as_u16() != 200 {
        return Ok(None);
    }
    let v: serde_json::Value =
        serde_json::from_str(&resp.body_mut().read_to_string().unwrap_or_default())
            .unwrap_or_default();
    let field = |k: &str| v[k].as_str().unwrap_or("").to_string();
    let (put, video_url, del) = (field("upload_url"), field("video_url"), field("delete_url"));
    if !put.starts_with("https://") || !video_url.starts_with("https://") {
        return Ok(None);
    }
    let drop_copy = || {
        if del.starts_with("https://") {
            let _ = agent(None).delete(&del).call();
        }
    };
    let file = File::open(path).map_err(|_| {
        PublishError::rejected("file_missing", "Không mở được file video trên máy.")
    })?;
    if file.metadata().map(|m| m.len()).unwrap_or(0) != size {
        return Err(PublishError::rejected(
            "file_changed",
            "File video đã đổi từ lúc quét kho. Quét lại Kho video rồi gửi lại.",
        ));
    }
    let now = std::time::Instant::now();
    let mut body = Counting {
        inner: file,
        sent: 0,
        total: size,
        started: now,
        last: now,
        progress,
    };
    let up = agent(Some(Duration::from_secs((size / 50_000).max(600))))
        .put(&put)
        .header("Content-Type", "video/mp4")
        .send(ureq::SendBody::from_reader(&mut body));
    let progress = body.progress;
    match up {
        Ok(r) if r.status().is_success() => {}
        Ok(r) => {
            return Err(PublishError::transient(
                "cloud_upload",
                &format!(
                    "Kho cloud báo lỗi HTTP {} khi tải video. Bấm Gửi lại.",
                    r.status().as_u16()
                ),
            ))
        }
        Err(e) => {
            return Err(PublishError::transient(
                "cloud_upload",
                &format!("Mất kết nối khi tải video lên kho cloud: {e}. Bấm Gửi lại."),
            ))
        }
    }
    progress("Đã tải lên kho cloud. Đang nhờ TikTok kéo video về…".into());
    let mut resp = a
        .post(&target.init_url())
        .header("Authorization", &format!("Bearer {token}"))
        .header("Content-Type", "application/json; charset=UTF-8")
        .send_json(target.body(serde_json::json!({
            "source": "PULL_FROM_URL", "video_url": video_url
        })))
        .map_err(|e| {
            drop_copy();
            net(e)
        })?;
    let status = resp.status().as_u16();
    let text = resp.body_mut().read_to_string().unwrap_or_default();
    let v: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
    let code = v["error"]["code"].as_str().unwrap_or("");
    if code == "url_ownership_unverified" {
        drop_copy();
        return Ok(None);
    }
    if !(200..300).contains(&status) || code != "ok" && !code.is_empty() {
        drop_copy();
        return Err(classify(status, &text));
    }
    let publish_id = v["data"]["publish_id"].as_str().unwrap_or("").to_string();
    if publish_id.is_empty() {
        drop_copy();
        return Err(PublishError::unknown(
            "tiktok_init",
            "TikTok không trả mã gửi.",
        ));
    }
    // Chờ TikTok kéo xong (tối đa 30 phút) để xóa bản tạm. Quá hạn thì để kho tự xóa; video vẫn đang được gửi.
    let started = std::time::Instant::now();
    while started.elapsed() < Duration::from_secs(30 * 60) {
        std::thread::sleep(Duration::from_secs(3));
        match fetch_status(token, &publish_id) {
            Ok(SendStatus::Processing) | Err(_) => {
                progress(format!(
                    "TikTok đang kéo và xử lý video ({} giây)…",
                    started.elapsed().as_secs()
                ));
            }
            Ok(SendStatus::Failed(m)) => {
                drop_copy();
                return Err(PublishError::rejected("tiktok_failed", &m));
            }
            Ok(_) => break,
        }
    }
    drop_copy();
    Ok(Some(publish_id))
}

/// Gửi thẳng từng phần lên TikTok (FILE_UPLOAD).
fn send_file_upload(
    token: &str,
    target: &Target,
    path: &str,
    size: u64,
    content_type: &str,
    progress: &mut dyn FnMut(String),
) -> Result<String, PublishError> {
    let (chunk, count) = chunk_plan(size)?;
    progress(format!("Đang xin TikTok chỗ tải lên ({count} phần)…"));
    let a = agent(None);
    let v = read(
        a.post(&target.init_url())
            .header("Authorization", &format!("Bearer {token}"))
            .header("Content-Type", "application/json; charset=UTF-8")
            .send_json(target.body(serde_json::json!({
                "source": "FILE_UPLOAD",
                "video_size": size,
                "chunk_size": chunk,
                "total_chunk_count": count
            })))
            .map_err(net)?,
    )?;
    let publish_id = v["data"]["publish_id"].as_str().unwrap_or("").to_string();
    let upload_url = v["data"]["upload_url"].as_str().unwrap_or("").to_string();
    if publish_id.is_empty() || !upload_url.starts_with("https://") {
        return Err(PublishError::unknown(
            "tiktok_init",
            "TikTok không trả địa chỉ tải lên.",
        ));
    }
    let mut file = File::open(path).map_err(|_| {
        PublishError::rejected("file_missing", "Không mở được file video trên máy.")
    })?;
    if file.metadata().map(|m| m.len()).unwrap_or(0) != size {
        return Err(PublishError::rejected(
            "file_changed",
            "File video đã đổi từ lúc quét kho. Quét lại Kho video rồi gửi lại.",
        ));
    }
    // Tổng thời gian tối đa: 1 giờ, hoặc hơn nếu video lớn (tính 30 KB/giây). Quá hạn thì báo lỗi, không chờ mãi.
    let started = std::time::Instant::now();
    let deadline = started + Duration::from_secs((size / 30_000).max(3600));
    for i in 0..count {
        let (first, last) = chunk_range(size, chunk, count, i);
        let len = last - first + 1;
        let mut buf = vec![0u8; len as usize];
        file.seek(SeekFrom::Start(first))
            .and_then(|_| file.read_exact(&mut buf))
            .map_err(|_| PublishError::rejected("file_read", "Không đọc được file video."))?;
        // Lỗi 5xx hoặc mất kết nối giữa chừng: thử lại phần này tối đa 5 lần, nghỉ 3, 6, 12, 24 giây giữa các lần
        // (chưa có bài nào được đăng ở bước tải nên thử lại an toàn).
        let mut tries = 0;
        let mut last_fail = String::new();
        loop {
            tries += 1;
            if tries > 1 {
                progress(format!(
                    "Đã tải {i}/{count} phần. Mất kết nối ở phần {}, đang thử lại (lần {tries}/{UPLOAD_TRIES})…",
                    i + 1
                ));
                std::thread::sleep(Duration::from_secs(3 << (tries - 2).min(3)));
            }
            if std::time::Instant::now() > deadline {
                return Err(PublishError::transient(
                    "upload_timeout",
                    &format!("Tải lên TikTok quá lâu (mới xong {i}/{count} phần). Kiểm tra mạng rồi bấm Gửi lại."),
                ));
            }
            // Thử bằng IPv4 trước (3 lần đầu), rồi để hệ điều hành tự chọn (2 lần cuối) cho máy chỉ có IPv6.
            let resp = put_raw(
                &upload_url,
                &[
                    ("Content-Type", content_type.to_string()),
                    ("Content-Range", format!("bytes {first}-{last}/{size}")),
                ],
                &buf,
                tries <= 3,
            );
            match resp {
                Ok((200 | 201 | 206, _)) => {
                    let done = last + 1;
                    let secs = started.elapsed().as_secs().max(1);
                    let rate = done / secs; // byte/giây
                    let left_min = (size - done).checked_div(rate).unwrap_or(0) / 60;
                    progress(format!(
                        "Đã tải {}/{count} phần (~{} KB/giây, còn khoảng {left_min} phút).",
                        i + 1,
                        rate / 1024
                    ));
                    break;
                }
                Ok((status, _)) if status >= 500 && tries < UPLOAD_TRIES => continue,
                Ok((status, body)) => {
                    let mut e = classify(status, &body);
                    let snippet: String = body.chars().take(200).collect();
                    e.message = format!(
                        "{} (TikTok trả mã {status} ở phần {}: {snippet})",
                        e.message,
                        i + 1
                    );
                    return Err(e);
                }
                Err(f) if tries < UPLOAD_TRIES => {
                    last_fail = format!(
                        "đã gửi {} KB/{} KB của phần {} thì {}",
                        f.sent / 1024,
                        len / 1024,
                        i + 1,
                        f.detail
                    );
                    continue;
                }
                Err(f) => {
                    let e = format!(
                        "đã gửi {} KB/{} KB của phần {} thì {}",
                        f.sent / 1024,
                        len / 1024,
                        i + 1,
                        f.detail
                    );
                    return Err(PublishError::transient(
                        "upload_network",
                        &format!(
                            "Mạng bị ngắt khi đang tải video lên TikTok (mới xong {i}/{count} phần, đã thử {UPLOAD_TRIES} lần). \
                             Kiểm tra mạng rồi bấm Gửi lại. Chi tiết: {e}. Lần trước: {last_fail}"
                        ),
                    ));
                }
            }
        }
    }
    Ok(publish_id)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SendStatus {
    /// TikTok đang nhận hoặc xử lý file.
    Processing,
    /// Đã vào hộp thư, chờ người dùng mở TikTok.
    InInbox,
    /// Đã đăng (người dùng đăng từ hộp thư, hoặc đăng thẳng đã xong).
    Posted,
    Failed(String),
}

pub fn parse_status(v: &serde_json::Value) -> SendStatus {
    match v["data"]["status"].as_str().unwrap_or("") {
        "SEND_TO_USER_INBOX" => SendStatus::InInbox,
        "PUBLISH_COMPLETE" => SendStatus::Posted,
        "FAILED" => SendStatus::Failed(match v["data"]["fail_reason"].as_str().unwrap_or("") {
            "file_format_check_failed" => "TikTok không nhận định dạng video này.".into(),
            "duration_check_failed" => "Thời lượng video không hợp với TikTok.".into(),
            "frame_rate_check_failed" => "Tốc độ khung hình không hợp với TikTok.".into(),
            "auth_removed" => "Quyền TikTok đã bị thu hồi. Kết nối lại TikTok.".into(),
            "publish_cancelled" => "Đã hủy trong TikTok.".into(),
            r if r.starts_with("spam_risk") => "TikTok chặn vì nghi spam.".into(),
            r => format!("TikTok báo lỗi ({r})."),
        }),
        _ => SendStatus::Processing,
    }
}

pub fn fetch_status(token: &str, publish_id: &str) -> Result<SendStatus, PublishError> {
    let v = read(
        agent(None)
            .post(&format!("{API}/v2/post/publish/status/fetch/"))
            .header("Authorization", &format!("Bearer {token}"))
            .header("Content-Type", "application/json; charset=UTF-8")
            .send_json(serde_json::json!({ "publish_id": publish_id }))
            .map_err(net)?,
    )?;
    Ok(parse_status(&v))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_uses_hex_sha256_and_valid_verifier() {
        let (v, c) = pkce();
        assert_eq!(v.len(), 64);
        assert!(v
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-._~".contains(&b)));
        assert_eq!(c.len(), 64);
        assert!(c
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()));
        assert_eq!(c, hex(&Sha256::digest(v.as_bytes())));
    }

    #[test]
    fn auth_url_has_desktop_params() {
        let u = auth_url("sbkey", &redirect_uri(51234), "abc", "st", false);
        assert!(u.starts_with(AUTH_URL));
        assert!(u.contains("client_key=sbkey"));
        assert!(u.contains("scope=user.info.basic%2Cvideo.upload&"));
        let d = auth_url("sbkey", &redirect_uri(51234), "abc", "st", true);
        assert!(d.contains("scope=user.info.basic%2Cvideo.upload%2Cvideo.publish&"));
        assert!(u.contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A51234%2Fcallback%2F"));
        assert!(u.contains("code_challenge=abc&code_challenge_method=S256"));
    }

    fn creator() -> CreatorInfo {
        parse_creator_info(&serde_json::json!({ "data": {
            "creator_nickname": "Linh", "creator_username": "linh",
            "privacy_level_options": ["SELF_ONLY"],
            "comment_disabled": false, "duet_disabled": true, "stitch_disabled": false,
            "max_video_post_duration_sec": 600
        }, "error": { "code": "ok" } }))
    }

    fn info() -> PostInfo {
        PostInfo {
            title: "Món mới #food".into(),
            privacy_level: "SELF_ONLY".into(),
            allow_comment: true,
            allow_duet: false,
            allow_stitch: false,
            brand_organic: false,
            brand_content: false,
        }
    }

    #[test]
    fn creator_info_parses() {
        let c = creator();
        assert_eq!(c.nickname, "Linh");
        assert_eq!(c.privacy_level_options, vec!["SELF_ONLY".to_string()]);
        assert!(c.duet_disabled && !c.comment_disabled);
        assert_eq!(c.max_video_post_duration_sec, 600);
    }

    #[test]
    fn post_info_follows_sharing_guidelines() {
        let c = creator();
        assert!(info().validate(&c).is_ok());
        // Không chọn chế độ xem (không có mặc định) hoặc chọn chế độ tài khoản không có.
        assert!(PostInfo {
            privacy_level: String::new(),
            ..info()
        }
        .validate(&c)
        .is_err());
        assert!(PostInfo {
            privacy_level: "PUBLIC_TO_EVERYONE".into(),
            ..info()
        }
        .validate(&c)
        .is_err());
        // Duet đang bị tắt trong TikTok thì không bật được.
        assert!(PostInfo {
            allow_duet: true,
            ..info()
        }
        .validate(&c)
        .is_err());
        // Hợp tác trả phí không để "chỉ mình tôi".
        assert!(PostInfo {
            brand_content: true,
            ..info()
        }
        .validate(&c)
        .is_err());
        let long = "a".repeat(MAX_TITLE_UTF16 + 1);
        assert!(PostInfo {
            title: long,
            ..info()
        }
        .validate(&c)
        .is_err());
    }

    #[test]
    fn targets_pick_endpoint_and_body() {
        let src = serde_json::json!({ "source": "PULL_FROM_URL", "video_url": "https://x/v.mp4" });
        assert!(Target::Inbox
            .init_url()
            .ends_with("/v2/post/publish/inbox/video/init/"));
        assert_eq!(
            Target::Inbox.body(src.clone()),
            serde_json::json!({ "source_info": src })
        );
        let d = Target::Direct(info());
        assert!(d.init_url().ends_with("/v2/post/publish/video/init/"));
        let b = d.body(src.clone());
        assert_eq!(b["source_info"], src);
        assert_eq!(b["post_info"]["title"], "Món mới #food");
        assert_eq!(b["post_info"]["privacy_level"], "SELF_ONLY");
        assert_eq!(b["post_info"]["disable_comment"], false);
        assert_eq!(b["post_info"]["disable_duet"], true);
        assert_eq!(b["post_info"]["brand_content_toggle"], false);
    }

    #[test]
    fn scope_decides_direct_post() {
        let v = serde_json::json!({ "open_id": "o", "access_token": "a", "refresh_token": "r",
            "expires_in": 86400, "refresh_expires_in": 100, "scope": "user.info.basic,video.publish,video.upload" });
        assert!(tokens_from(&v, 0).unwrap().can_direct_post());
        let old: Tokens = serde_json::from_str(
            r#"{"open_id":"o","access_token":"a","refresh_token":"r","expires_at":1,"refresh_expires_at":2}"#,
        )
        .unwrap();
        assert!(!old.can_direct_post());
        assert!(!old.sandbox, "token cũ là app Production");
    }

    #[test]
    fn unaudited_error_explains_private_account() {
        let e = classify(
            403,
            r#"{"error":{"code":"unaudited_client_can_only_post_to_private_accounts","message":"x"}}"#,
        );
        assert!(e.message.contains("Tài khoản riêng tư"));
    }

    #[test]
    fn chunks_follow_media_transfer_guide() {
        assert_eq!(chunk_plan(3 * MIB).unwrap(), (3 * MIB, 1));
        assert_eq!(chunk_plan(7 * MIB).unwrap(), (7 * MIB, 1));
        // Ví dụ: 12 MB + 123 byte → 2 phần 5 MB, phần dư gộp vào phần cuối.
        let size = 12 * MIB + 123;
        let (c, n) = chunk_plan(size).unwrap();
        assert_eq!((c, n), (CHUNK, 2));
        assert_eq!(chunk_range(size, c, n, 0), (0, CHUNK - 1));
        assert_eq!(chunk_range(size, c, n, 1), (CHUNK, size - 1));
        assert!(size - CHUNK <= 128 * MIB);
        // 219 MB → 43 phần, đúng công thức làm tròn xuống.
        let size = 229_638_144;
        let (c, n) = chunk_plan(size).unwrap();
        assert_eq!((c, n), (CHUNK, size / CHUNK));
        assert!(chunk_range(size, c, n, n - 1).1 == size - 1);
        assert!(chunk_plan(0).is_err());
    }

    #[test]
    fn errors_become_vietnamese_and_classified() {
        let e = classify(
            403,
            r#"{"error":{"code":"spam_risk_too_many_pending_share","message":"x"}}"#,
        );
        assert!(e.definitive && e.message.contains("5 video"));
        let e = classify(
            401,
            r#"{"error":{"code":"access_token_invalid","message":"x"}}"#,
        );
        assert!(e.message.contains("kết nối lại TikTok"));
        let e = classify(503, "");
        assert!(e.transient);
        let e = classify(
            400,
            r#"{"error":"invalid_grant","error_description":"bad"}"#,
        );
        assert!(e.message.contains("kết nối lại"));
    }

    #[test]
    fn old_cloud_function_falls_back_to_direct_upload() {
        // Hàm cloud cũ chưa có đường cho TikTok (trả 400): không lỗi, để bên gọi gửi thẳng.
        use std::io::Write;
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let srv = std::thread::spawn(move || {
            let (mut c, _) = l.accept().unwrap();
            let mut buf = [0u8; 4096];
            let _ = c.read(&mut buf);
            let _ = c.write_all(
                b"HTTP/1.1 400 Bad Request\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}",
            );
        });
        let mut seen = Vec::new();
        let r = send_via_cloud("tok", &Target::Inbox, &base, "/khong-co", 10, &mut |t| {
            seen.push(t)
        });
        srv.join().unwrap();
        assert!(matches!(r, Ok(None)));
        assert!(seen[0].contains("kho cloud"));
    }

    #[test]
    fn status_values_map() {
        let s = |j: &str| parse_status(&serde_json::from_str(j).unwrap());
        assert_eq!(
            s(r#"{"data":{"status":"SEND_TO_USER_INBOX"}}"#),
            SendStatus::InInbox
        );
        assert_eq!(
            s(r#"{"data":{"status":"PUBLISH_COMPLETE"}}"#),
            SendStatus::Posted
        );
        assert_eq!(
            s(r#"{"data":{"status":"PROCESSING_UPLOAD"}}"#),
            SendStatus::Processing
        );
        assert!(matches!(
            s(r#"{"data":{"status":"FAILED","fail_reason":"duration_check_failed"}}"#),
            SendStatus::Failed(m) if m.contains("Thời lượng")
        ));
    }

    #[test]
    fn tokens_debug_hides_secrets() {
        let t = Tokens {
            open_id: "o".into(),
            access_token: "act.secret".into(),
            refresh_token: "rft.secret".into(),
            expires_at: 0,
            refresh_expires_at: 0,
            scope: String::new(),
            sandbox: false,
        };
        assert!(!format!("{t:?}").contains("secret"));
        assert!(t.needs_refresh(0));
    }

    #[test]
    fn parse_http_reads_status_and_body() {
        let raw =
            b"HTTP/1.1 403 Forbidden\r\nContent-Type: application/json\r\n\r\n{\"error\":\"x\"}";
        assert_eq!(
            parse_http(raw),
            Some((403, "{\"error\":\"x\"}".to_string()))
        );
        assert_eq!(parse_http(b"garbage"), None);
    }

    /// Chạy tay khi có mạng: `cargo test -p ai-ops-core put_raw_live -- --ignored`.
    #[test]
    #[ignore]
    fn put_raw_live() {
        let r = put_raw(
            "https://api.github.com/zen",
            &[
                ("Content-Type", "video/mp4".into()),
                ("Content-Range", "bytes 0-1048575/2097152".into()),
            ],
            &vec![1u8; 1024 * 1024],
            true,
        );
        match r {
            Ok((status, body)) => println!(
                "status {status} body {}",
                body.chars().take(120).collect::<String>()
            ),
            Err(f) => panic!("sent {} {}", f.sent, f.detail),
        }
    }
}
