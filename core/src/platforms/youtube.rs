//! YouTube Data API v3: đăng nhập OAuth (PKCE, loopback) và tải video lên bằng phiên resumable.
//! Nguồn: https://developers.google.com/youtube/v3/guides/using_resumable_upload_protocol
//! và https://developers.google.com/identity/protocols/oauth2/native-app (kiểm 07/12/2026).
//!
//! Mốc đăng: video được tạo khi tải xong byte cuối, nên `mark_publish_requested` ghi ngay trước lệnh PUT
//! gửi file. Lỗi trước đó là chưa có bài (thử lại an toàn); lỗi sau đó chỉ `failed` khi YouTube từ chối rõ.

use std::fs::File;
use std::sync::Arc;
use std::time::Duration;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use rand_core::{OsRng, RngCore};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use time::OffsetDateTime;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use ureq::Agent;

use super::{Job, Progress, PublishError, Published, Publisher, SecretStore, Step};

pub const AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
pub const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
pub const SCOPES: &str =
    "https://www.googleapis.com/auth/youtube.upload https://www.googleapis.com/auth/youtube.readonly";
const UPLOAD_URL: &str =
    "https://www.googleapis.com/upload/youtube/v3/videos?uploadType=resumable&part=snippet,status";
const CHANNEL_URL: &str = "https://www.googleapis.com/youtube/v3/channels?part=snippet&mine=true";

/// Mã ứng dụng Google (loại Desktop app) gắn lúc dựng bộ cài. Client secret của Desktop app theo Google
/// không được coi là bí mật, nhưng vẫn chỉ đến từ GitHub Secrets, không nằm trong repo.
#[derive(Clone)]
pub struct ClientApp {
    pub id: String,
    pub secret: String,
}

/// Token lưu trong kho bí mật dưới `credential_key` của tài khoản.
#[derive(Clone, Serialize, Deserialize)]
pub struct Tokens {
    pub refresh_token: String,
    pub access_token: String,
    /// Giây Unix.
    pub expires_at: i64,
}

impl std::fmt::Debug for Tokens {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Tokens(đã che)")
    }
}

pub fn agent(send_body_timeout: Option<Duration>) -> Agent {
    Agent::config_builder()
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(30)))
        .timeout_recv_response(Some(Duration::from_secs(300)))
        .timeout_recv_body(Some(Duration::from_secs(60)))
        .timeout_send_body(send_body_timeout.or(Some(Duration::from_secs(60))))
        .build()
        .into()
}

fn b64(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

fn random(n: usize) -> String {
    let mut buf = vec![0u8; n];
    OsRng.fill_bytes(&mut buf);
    b64(&buf)
}

/// PKCE (RFC 7636): (verifier, challenge S256).
pub fn pkce() -> (String, String) {
    let verifier = random(32);
    let challenge = b64(&Sha256::digest(verifier.as_bytes()));
    (verifier, challenge)
}

pub fn new_state() -> String {
    random(16)
}

/// Mã hóa phần trăm cho giá trị trong query (RFC 3986, giữ ký tự không cần mã hóa).
pub fn enc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

pub fn auth_url(app: &ClientApp, redirect_uri: &str, challenge: &str, state: &str) -> String {
    auth_url_scoped(app, redirect_uri, challenge, state, SCOPES)
}

/// Như `auth_url` nhưng xin quyền khác (Nguồn nội dung xin quyền chỉ đọc Drive).
pub fn auth_url_scoped(
    app: &ClientApp,
    redirect_uri: &str,
    challenge: &str,
    state: &str,
    scopes: &str,
) -> String {
    format!(
        "{AUTH_URL}?client_id={}&redirect_uri={}&response_type=code&scope={}&code_challenge={}&code_challenge_method=S256&state={}&access_type=offline&prompt=select_account%20consent",
        enc(&app.id),
        enc(redirect_uri),
        enc(scopes),
        enc(challenge),
        enc(state)
    )
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    expires_in: i64,
    refresh_token: Option<String>,
}

#[derive(Deserialize, Default)]
struct GoogleErrorBody {
    #[serde(default)]
    error: serde_json::Value,
    #[serde(default)]
    error_description: Option<String>,
}

/// Rút lý do và thông điệp từ lỗi Google (dạng OAuth hoặc dạng API). Không bao giờ chứa token.
fn google_error(body: &str) -> (String, String) {
    let parsed: GoogleErrorBody = serde_json::from_str(body).unwrap_or_default();
    match &parsed.error {
        serde_json::Value::String(code) => (
            code.clone(),
            parsed.error_description.unwrap_or_else(|| code.clone()),
        ),
        serde_json::Value::Object(o) => {
            let reason = o
                .get("errors")
                .and_then(|e| e.get(0))
                .and_then(|e| e.get("reason"))
                .and_then(|r| r.as_str())
                .unwrap_or("error")
                .to_string();
            let message = o
                .get("message")
                .and_then(|m| m.as_str())
                .unwrap_or("YouTube báo lỗi")
                .to_string();
            (reason, message)
        }
        _ => ("error".into(), "YouTube trả lời không đọc được".into()),
    }
}

fn now_unix() -> i64 {
    OffsetDateTime::now_utc().unix_timestamp()
}

fn token_request(agent: &Agent, form: &[(&str, &str)]) -> Result<TokenResponse, PublishError> {
    let mut resp = agent
        .post(TOKEN_URL)
        .send_form(form.iter().copied())
        .map_err(|e| PublishError::transient("network", &format!("Không gọi được Google: {e}")))?;
    let status = resp.status().as_u16();
    let body = resp.body_mut().read_to_string().unwrap_or_default();
    if status == 200 {
        return serde_json::from_str(&body).map_err(|_| {
            PublishError::transient("bad_response", "Google trả token không đọc được")
        });
    }
    let (code, message) = google_error(&body);
    if status >= 500 {
        Err(PublishError::transient(&code, &message))
    } else if code == "invalid_grant" {
        Err(PublishError::rejected(
            "auth_expired",
            "Quyền YouTube đã hết hạn hoặc bị thu hồi. Vào Tài khoản và kết nối lại YouTube.",
        ))
    } else {
        Err(PublishError::rejected(&code, &message))
    }
}

/// Đổi mã đăng nhập lấy token (sau khi người dùng đồng ý trên trang Google).
pub fn exchange_code(
    agent: &Agent,
    app: &ClientApp,
    code: &str,
    verifier: &str,
    redirect_uri: &str,
) -> Result<Tokens, PublishError> {
    let r = token_request(
        agent,
        &[
            ("client_id", &app.id),
            ("client_secret", &app.secret),
            ("code", code),
            ("code_verifier", verifier),
            ("grant_type", "authorization_code"),
            ("redirect_uri", redirect_uri),
        ],
    )?;
    let refresh_token = r.refresh_token.ok_or_else(|| {
        PublishError::rejected(
            "no_refresh_token",
            "Google không cấp quyền dùng lâu dài, hãy kết nối lại.",
        )
    })?;
    Ok(Tokens {
        refresh_token,
        access_token: r.access_token,
        expires_at: now_unix() + r.expires_in,
    })
}

pub fn refresh(agent: &Agent, app: &ClientApp, t: &Tokens) -> Result<Tokens, PublishError> {
    let r = token_request(
        agent,
        &[
            ("client_id", &app.id),
            ("client_secret", &app.secret),
            ("refresh_token", &t.refresh_token),
            ("grant_type", "refresh_token"),
        ],
    )?;
    Ok(Tokens {
        refresh_token: r.refresh_token.unwrap_or_else(|| t.refresh_token.clone()),
        access_token: r.access_token,
        expires_at: now_unix() + r.expires_in,
    })
}

/// Kênh của người vừa đăng nhập: (id kênh, tên kênh).
pub fn my_channel(agent: &Agent, access_token: &str) -> Result<(String, String), PublishError> {
    let mut resp = agent
        .get(CHANNEL_URL)
        .header("Authorization", &format!("Bearer {access_token}"))
        .call()
        .map_err(|e| PublishError::transient("network", &format!("Không gọi được YouTube: {e}")))?;
    let status = resp.status().as_u16();
    let body = resp.body_mut().read_to_string().unwrap_or_default();
    if status != 200 {
        let (code, message) = google_error(&body);
        return Err(PublishError::rejected(&code, &message));
    }
    let v: serde_json::Value = serde_json::from_str(&body).unwrap_or_default();
    let item = v.get("items").and_then(|i| i.get(0)).ok_or_else(|| {
        PublishError::rejected("no_channel", "Tài khoản Google này chưa có kênh YouTube.")
    })?;
    let id = item
        .get("id")
        .and_then(|x| x.as_str())
        .unwrap_or_default()
        .to_string();
    let title = item
        .pointer("/snippet/title")
        .and_then(|x| x.as_str())
        .unwrap_or("Kênh YouTube")
        .to_string();
    if id.is_empty() {
        return Err(PublishError::rejected(
            "no_channel",
            "Không đọc được kênh YouTube.",
        ));
    }
    Ok((id, title))
}

/// Nội dung gửi lúc mở phiên tải lên.
pub fn metadata(job: &Job) -> serde_json::Value {
    serde_json::json!({
        "snippet": {
            "title": job.title.clone().unwrap_or_default(),
            "description": job.caption,
            "categoryId": "22"
        },
        "status": {
            "privacyStatus": job.privacy_status.clone().unwrap_or_else(|| "private".into()),
            "selfDeclaredMadeForKids": false
        }
    })
}

/// Lỗi lúc mở phiên (chưa tải byte nào): 5xx là tạm thời, 4xx là bị từ chối.
fn classify_before(status: u16, body: &str) -> PublishError {
    let (code, message) = google_error(body);
    if status >= 500 || status == 429 && code != "quotaExceeded" {
        PublishError::transient(&code, &message)
    } else {
        PublishError::rejected(&code, &message)
    }
}

/// Lỗi sau khi đã gửi file: chỉ những lý do chắc chắn chưa tạo video mới là từ chối rõ ràng.
pub fn classify_after(status: u16, body: &str) -> PublishError {
    let (code, message) = google_error(body);
    let definitive = matches!(status, 400 | 403)
        && (code.starts_with("invalid") || code == "uploadLimitExceeded" || code == "forbidden");
    if definitive {
        PublishError::rejected(&code, &message)
    } else {
        PublishError::unknown(&code, &format!("{message} (HTTP {status})"))
    }
}

pub struct YouTube {
    pub app: ClientApp,
    pub store: Arc<dyn SecretStore>,
}

impl YouTube {
    fn tokens(&self, agent: &Agent, key: &str) -> Result<Tokens, PublishError> {
        let raw = self
            .store
            .get(key)
            .map_err(|e| PublishError::rejected("secret_store", &e.to_string()))?
            .ok_or_else(|| {
                PublishError::rejected(
                    "auth_missing",
                    "Chưa có quyền YouTube trên máy này, hãy kết nối lại.",
                )
            })?;
        let t: Tokens = serde_json::from_str(&raw).map_err(|_| {
            PublishError::rejected(
                "auth_missing",
                "Quyền YouTube lưu trên máy bị hỏng, hãy kết nối lại.",
            )
        })?;
        if t.expires_at - now_unix() > 120 {
            return Ok(t);
        }
        self.renew(agent, key, &t)
    }

    fn renew(&self, agent: &Agent, key: &str, t: &Tokens) -> Result<Tokens, PublishError> {
        let fresh = refresh(agent, &self.app, t)?;
        let json = serde_json::to_string(&fresh).expect("token luôn ra JSON");
        self.store
            .set(key, &json)
            .map_err(|e| PublishError::transient("secret_store", &e.to_string()))?;
        Ok(fresh)
    }

    fn open_session(
        &self,
        agent: &Agent,
        job: &Job,
        access: &str,
    ) -> Result<ureq::http::Response<ureq::Body>, PublishError> {
        agent
            .post(UPLOAD_URL)
            .header("Authorization", &format!("Bearer {access}"))
            .header("X-Upload-Content-Type", "video/mp4")
            .header("X-Upload-Content-Length", &job.video_size.to_string())
            .send_json(metadata(job))
            .map_err(|e| {
                PublishError::transient("network", &format!("Không gọi được YouTube: {e}"))
            })
    }
}

impl Publisher for YouTube {
    fn publish(&self, job: &Job, progress: &mut dyn Progress) -> Result<Published, PublishError> {
        let local = |e: crate::CoreError| PublishError::unknown("local_db", &e.to_string());
        let agent = agent(None);
        let mut tokens = self.tokens(&agent, &job.credential_key)?;

        // 1. Mở phiên tải lên (chưa tạo video).
        let mut resp = self.open_session(&agent, job, &tokens.access_token)?;
        if resp.status().as_u16() == 401 {
            tokens = self.renew(&agent, &job.credential_key, &tokens)?;
            resp = self.open_session(&agent, job, &tokens.access_token)?;
        }
        let status = resp.status().as_u16();
        if status != 200 {
            let body = resp.body_mut().read_to_string().unwrap_or_default();
            return Err(classify_before(status, &body));
        }
        let location = resp
            .headers()
            .get("location")
            .and_then(|v| v.to_str().ok())
            .filter(|l| l.starts_with("https://www.googleapis.com/"))
            .ok_or_else(|| {
                PublishError::transient("no_location", "YouTube không trả địa chỉ tải lên")
            })?
            .to_string();
        // Địa chỉ phiên chứa mã tải lên, không phải token; lưu để tra cứu khi cần xem lại.
        progress
            .step(Step::Started, Some(&location), None)
            .map_err(local)?;

        // 2. Kiểm file còn nguyên rồi ghi mốc đăng, sau đó mới gửi file.
        let file = File::open(&job.video_path).map_err(|_| {
            PublishError::rejected("file_missing", "Không mở được file video trên máy.")
        })?;
        let size = file.metadata().map(|m| m.len()).unwrap_or(0);
        if size != job.video_size {
            return Err(PublishError::rejected(
                "file_changed",
                "File video đã đổi từ lúc quét kho. Quét lại Kho video rồi đặt lịch lại.",
            ));
        }
        progress.mark_publish_requested().map_err(local)?;

        // Cho phép tải chậm tới ~50 KB/s, tối thiểu 10 phút.
        let budget = Duration::from_secs((size / 50_000).max(600));
        let upload_agent = self::agent(Some(budget));
        let mut resp = upload_agent
            .put(&location)
            .header("Content-Type", "video/mp4")
            .send(ureq::SendBody::from_owned_reader(file))
            .map_err(|e| {
                PublishError::unknown(
                    "network_during_upload",
                    &format!("Mất kết nối khi đang tải video lên: {e}"),
                )
            })?;
        let status = resp.status().as_u16();
        let body = resp.body_mut().read_to_string().unwrap_or_default();
        if status != 200 && status != 201 {
            return Err(classify_after(status, &body));
        }
        let v: serde_json::Value = serde_json::from_str(&body).unwrap_or_default();
        let id = v
            .get("id")
            .and_then(|x| x.as_str())
            .unwrap_or_default()
            .to_string();
        if id.is_empty() {
            return Err(PublishError::unknown(
                "no_video_id",
                "YouTube nhận file nhưng không trả mã video.",
            ));
        }
        progress.step(Step::Uploaded, None, None).map_err(local)?;
        Ok(Published {
            external_url: Some(format!("https://youtu.be/{id}")),
            external_post_id: id,
            note: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_matches_rfc7636_shape() {
        let (v, c) = pkce();
        assert_eq!(v.len(), 43);
        assert_eq!(c, b64(&Sha256::digest(v.as_bytes())));
        assert_ne!(pkce().0, v);
        // Ví dụ trong RFC 7636 phụ lục B.
        let rfc = b64(&Sha256::digest(
            b"dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk",
        ));
        assert_eq!(rfc, "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
    }

    #[test]
    fn auth_url_has_pkce_offline_and_encoded_redirect() {
        let app = ClientApp {
            id: "abc.apps.googleusercontent.com".into(),
            secret: "s".into(),
        };
        let u = auth_url(&app, "http://127.0.0.1:5123/", "CH", "ST");
        assert!(u.starts_with(AUTH_URL));
        assert!(u.contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A5123%2F"));
        assert!(u.contains("code_challenge=CH&code_challenge_method=S256"));
        assert!(u.contains("access_type=offline"));
        assert!(
            u.contains("prompt=select_account%20consent"),
            "luôn cho chọn tài khoản Google để đổi tài khoản được"
        );
        assert!(u.contains("youtube.upload"));
        assert!(
            !u.contains("client_secret"),
            "secret không bao giờ nằm trong địa chỉ mở trình duyệt"
        );
    }

    #[test]
    fn error_classification() {
        let api = |reason: &str| {
            format!(
                r#"{{"error":{{"code":400,"message":"m","errors":[{{"reason":"{reason}"}}]}}}}"#
            )
        };
        assert!(classify_after(400, &api("invalidTitle")).definitive);
        assert!(classify_after(400, &api("uploadLimitExceeded")).definitive);
        let e = classify_after(500, &api("backendError"));
        assert!(
            !e.definitive && !e.transient,
            "lỗi máy chủ sau khi gửi file: cần xem lại"
        );
        assert!(!classify_after(400, "rác").definitive);
        assert!(classify_before(503, &api("backendError")).transient);
        assert!(classify_before(403, &api("quotaExceeded")).definitive);
        assert_eq!(
            google_error(r#"{"error":"invalid_grant","error_description":"Bad"}"#).0,
            "invalid_grant"
        );
    }

    #[test]
    fn metadata_and_debug_hide_secrets() {
        let job = Job {
            target_id: "t".into(),
            platform: "youtube".into(),
            account_external_id: "UC1".into(),
            credential_key: "k".into(),
            format: "video".into(),
            video_path: "/v/a.mp4".into(),
            video_size: 10,
            title: Some("Tiêu đề".into()),
            caption: "Mô tả".into(),
            privacy_status: Some("unlisted".into()),
            external_upload_id: None,
            external_container_id: None,
        };
        let m = metadata(&job);
        assert_eq!(m["snippet"]["title"], "Tiêu đề");
        assert_eq!(m["status"]["privacyStatus"], "unlisted");
        let t = Tokens {
            refresh_token: "r-secret".into(),
            access_token: "a-secret".into(),
            expires_at: 0,
        };
        assert!(!format!("{t:?}").contains("secret"));
    }
}
