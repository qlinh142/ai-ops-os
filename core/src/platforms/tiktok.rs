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
use ureq::config::IpFamily;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use ureq::Agent;

use super::youtube::{agent, enc};
use super::PublishError;

pub const AUTH_URL: &str = "https://www.tiktok.com/v2/auth/authorize/";
pub const API: &str = "https://open.tiktokapis.com";
pub const SCOPES: &str = "user.info.basic,video.upload";
/// Đường dẫn nhận mã trên máy; phải khớp Redirect URI khai báo trong app TikTok: `http://127.0.0.1:*/callback/`.
pub const CALLBACK_PATH: &str = "/callback/";

const MIB: u64 = 1024 * 1024;
/// Mỗi phần 5–64 MB (trừ phần cuối, tối đa 128 MB); file dưới 5 MB gửi một lần; tối đa 1000 phần.
const MIN_CHUNK: u64 = 5 * MIB;
const CHUNK: u64 = 10 * MIB;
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

pub fn auth_url(client_key: &str, redirect: &str, challenge: &str, state: &str) -> String {
    format!(
        "{AUTH_URL}?client_key={}&response_type=code&scope={}&redirect_uri={}&state={}&code_challenge={}&code_challenge_method=S256",
        enc(client_key),
        enc(SCOPES),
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
) -> Result<Tokens, PublishError> {
    let v = read(
        a.post(&cloud(exchange_base, "/tiktok-token"))
            .send_json(serde_json::json!({
                "code": code, "code_verifier": verifier, "redirect_uri": redirect
            }))
            .map_err(net)?,
    )?;
    tokens_from(&v, now)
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
            .send_json(serde_json::json!({ "refresh_token": t.refresh_token }))
            .map_err(net)?,
    )?;
    let mut n = tokens_from(&v, now)?;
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
    if count == 0 {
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
/// Agent tải file lên TikTok. `ipv4_only`: chỉ dùng IPv4 — đường IPv6 tới máy chủ tải lên của TikTok có thể nghẽn gói lớn
/// (kết nối mở được, gửi file thì treo rồi bị ngắt, os error 10054) trong khi IPv4 bình thường.
fn upload_agent(ipv4_only: bool) -> Agent {
    Agent::config_builder()
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .http_status_as_error(false)
        .ip_family(if ipv4_only {
            IpFamily::Ipv4Only
        } else {
            IpFamily::Any
        })
        .timeout_connect(Some(Duration::from_secs(30)))
        .timeout_recv_response(Some(Duration::from_secs(120)))
        .timeout_recv_body(Some(Duration::from_secs(60)))
        // Mỗi phần tối đa 10 MB (phần cuối dưới 20 MB): 120 giây là dư cho mạng chậm 2 Mbps.
        .timeout_send_body(Some(Duration::from_secs(120)))
        .build()
        .into()
}

/// Số lần thử mỗi phần khi tải video lên TikTok.
const UPLOAD_TRIES: u32 = 5;

pub fn send_to_inbox(
    token: &str,
    path: &str,
    size: u64,
    content_type: &str,
    progress: &mut dyn FnMut(String),
) -> Result<String, PublishError> {
    let (chunk, count) = chunk_plan(size)?;
    progress(format!("Đang xin TikTok chỗ tải lên ({count} phần)…"));
    let a = agent(None);
    let v = read(
        a.post(&format!("{API}/v2/post/publish/inbox/video/init/"))
            .header("Authorization", &format!("Bearer {token}"))
            .header("Content-Type", "application/json; charset=UTF-8")
            .send_json(serde_json::json!({
                "source_info": {
                    "source": "FILE_UPLOAD",
                    "video_size": size,
                    "chunk_size": chunk,
                    "total_chunk_count": count
                }
            }))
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
    // Thử bằng IPv4 trước (3 lần đầu), rồi để hệ điều hành tự chọn (2 lần cuối) cho máy chỉ có IPv6.
    let up_v4 = upload_agent(true);
    let up_any = upload_agent(false);
    // Tổng thời gian tối đa: 30 phút, hoặc hơn nếu video rất lớn (tính 100 KB/giây). Quá hạn thì báo lỗi, không chờ mãi.
    let deadline = std::time::Instant::now() + Duration::from_secs((size / 100_000).max(1800));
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
            let up = if tries <= 3 { &up_v4 } else { &up_any };
            let resp = up
                .put(&upload_url)
                .header("Content-Type", content_type)
                .header("Content-Range", &format!("bytes {first}-{last}/{size}"))
                .send(&buf[..]);
            match resp {
                Ok(r) if matches!(r.status().as_u16(), 200 | 201 | 206) => {
                    progress(format!("Đã tải {}/{count} phần.", i + 1));
                    break;
                }
                Ok(r) if r.status().as_u16() >= 500 && tries < UPLOAD_TRIES => continue,
                Ok(mut r) => {
                    let status = r.status().as_u16();
                    let body = r.body_mut().read_to_string().unwrap_or_default();
                    return Err(classify(status, &body));
                }
                Err(_) if tries < UPLOAD_TRIES => continue,
                Err(e) => {
                    return Err(PublishError::transient(
                        "upload_network",
                        &format!(
                            "Mạng bị ngắt khi đang tải video lên TikTok (mới xong {i}/{count} phần, đã thử {UPLOAD_TRIES} lần). \
                             Kiểm tra mạng rồi bấm Gửi lại. Chi tiết: {e}"
                        ),
                    ))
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
    /// Người dùng đã đăng từ hộp thư.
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
        let u = auth_url("sbkey", &redirect_uri(51234), "abc", "st");
        assert!(u.starts_with(AUTH_URL));
        assert!(u.contains("client_key=sbkey"));
        assert!(u.contains("scope=user.info.basic%2Cvideo.upload"));
        assert!(u.contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A51234%2Fcallback%2F"));
        assert!(u.contains("code_challenge=abc&code_challenge_method=S256"));
    }

    #[test]
    fn chunks_follow_media_transfer_guide() {
        assert_eq!(chunk_plan(3 * MIB).unwrap(), (3 * MIB, 1));
        assert_eq!(chunk_plan(7 * MIB).unwrap(), (7 * MIB, 1));
        // Ví dụ: 25 MB + 123 byte → 2 phần 10 MB, phần dư gộp vào phần cuối.
        let size = 25 * MIB + 123;
        let (c, n) = chunk_plan(size).unwrap();
        assert_eq!((c, n), (CHUNK, 2));
        assert_eq!(chunk_range(size, c, n, 0), (0, CHUNK - 1));
        assert_eq!(chunk_range(size, c, n, 1), (CHUNK, size - 1));
        assert!(size - CHUNK <= 128 * MIB);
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
        };
        assert!(!format!("{t:?}").contains("secret"));
        assert!(t.needs_refresh(0));
    }
}
