//! Facebook Page (Reels và video), Instagram (Reels) và Threads (video) qua Graph API.
//! Nguồn (kiểm 07/12/2026):
//! - Reels Page: https://developers.facebook.com/docs/video-api/guides/reels-publishing
//! - Instagram tải file từ máy: https://developers.facebook.com/docs/instagram-platform/content-publishing/resumable-uploads
//! - Threads: https://developers.facebook.com/docs/threads/posts (video phải có địa chỉ công khai)
//! - Instagram Login (không cần Page): https://developers.facebook.com/docs/instagram-platform/instagram-api-with-instagram-login/content-publishing
//!   (graph.instagram.com, video phải có địa chỉ công khai; tải lên tiếp tục được chỉ dành cho Facebook Login)
//!
//! Mốc đăng (`mark_publish_requested`) luôn ghi ngay trước lời gọi tạo bài công khai: `upload_phase=finish`
//! (Reels), lệnh tải video Page, `media_publish` (Instagram), `threads_publish` (Threads).

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::sync::Arc;
use std::time::{Duration, Instant};

use rand_core::{OsRng, RngCore};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use ureq::Agent;

use super::meta_login::GRAPH_VERSION;
use super::youtube::agent;
use super::{Job, Progress, PublishError, Published, Publisher, SecretStore, Step};

const GRAPH: &str = "https://graph.facebook.com";
const GRAPH_VIDEO: &str = "https://graph-video.facebook.com";
const RUPLOAD: &str = "https://rupload.facebook.com";
const THREADS: &str = "https://graph.threads.net/v1.0";
const IG_GRAPH: &str = "https://graph.instagram.com";
/// Chờ nền tảng xử lý video tối đa 15 phút, hỏi lại mỗi 5 giây.
const PROCESS_WAIT: Duration = Duration::from_secs(15 * 60);
const POLL_EVERY: Duration = Duration::from_secs(5);

/// Token lưu trong kho bí mật cho Page/Instagram (token Page không hết hạn), Instagram Login và Threads (60 ngày).
#[derive(Clone, Serialize, Deserialize)]
pub struct StoredToken {
    pub token: String,
    #[serde(default)]
    pub expires_at: Option<i64>,
    /// Token Instagram Login (graph.instagram.com) thay vì token Page (graph.facebook.com).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub instagram_login: bool,
}

impl std::fmt::Debug for StoredToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("StoredToken(đã che)")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphError {
    pub status: u16,
    pub code: i64,
    pub message: String,
    pub transient: bool,
}

/// Đọc lỗi Graph: {"error":{"message","code","error_subcode","is_transient"}}. Không chứa token.
pub fn graph_error(status: u16, body: &str) -> GraphError {
    let v: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
    let e = &v["error"];
    let code = e["code"].as_i64().unwrap_or(0);
    // rupload.facebook.com báo lỗi dạng {"debug_info":{"message","type","retriable"}}.
    let d = &v["debug_info"];
    let message = e["error_user_msg"]
        .as_str()
        .or_else(|| e["message"].as_str())
        .or_else(|| d["message"].as_str())
        .filter(|m| !m.trim().is_empty())
        .map(String::from)
        .unwrap_or_else(|| unknown_body(status, body));
    // 1, 2: lỗi tạm; 4, 17, 32, 613: vượt giới hạn gọi; 5xx: máy chủ.
    let transient = status >= 500
        || e["is_transient"].as_bool() == Some(true)
        || d["retriable"].as_bool() == Some(true)
        || matches!(code, 1 | 2 | 4 | 17 | 32 | 613);
    GraphError {
        status,
        code,
        message,
        transient,
    }
}

/// Lỗi không có thông báo rõ: ghi mã HTTP và đoạn đầu nội dung trả về (đã che phần giống token) để biết lý do.
fn unknown_body(status: u16, body: &str) -> String {
    let short: String = body
        .split_whitespace()
        .map(|w| {
            if w.len() > 40 && w.chars().all(|c| c.is_ascii_alphanumeric()) {
                "***"
            } else {
                w
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(200)
        .collect();
    if short.is_empty() {
        format!("Meta báo lỗi (HTTP {status}, không kèm nội dung)")
    } else {
        format!("Meta báo lỗi (HTTP {status}): {short}")
    }
}

/// Lỗi trước mốc đăng: tạm thời thì thử lại được, còn lại là bị từ chối (chưa có bài).
pub fn before(e: GraphError) -> PublishError {
    if e.code == 190 {
        return PublishError::rejected(
            "auth_expired",
            "Quyền đăng đã hết hạn hoặc bị thu hồi. Vào Tài khoản và kết nối lại.",
        );
    }
    let code = format!("meta_{}", e.code);
    if e.transient {
        PublishError::transient(&code, &e.message)
    } else {
        PublishError::rejected(&code, &e.message)
    }
}

/// Lỗi sau mốc đăng: chỉ lỗi tham số (100) hoặc quyền (10, 200) là chắc chắn chưa đăng; còn lại cần xem lại.
pub fn after(e: GraphError) -> PublishError {
    let code = format!("meta_{}", e.code);
    if e.status == 400 && matches!(e.code, 100 | 10 | 200) {
        PublishError::rejected(&code, &e.message)
    } else {
        PublishError::unknown(&code, &format!("{} (HTTP {})", e.message, e.status))
    }
}

fn net(e: ureq::Error) -> GraphError {
    GraphError {
        status: 0,
        code: 0,
        message: format!("Không gọi được Meta: {e}"),
        transient: true,
    }
}

fn read(mut resp: ureq::http::Response<ureq::Body>) -> Result<serde_json::Value, GraphError> {
    let status = resp.status().as_u16();
    let body = resp.body_mut().read_to_string().unwrap_or_default();
    if (200..300).contains(&status) {
        Ok(serde_json::from_str(&body).unwrap_or_default())
    } else {
        Err(graph_error(status, &body))
    }
}

fn post_form(a: &Agent, url: &str, form: &[(&str, &str)]) -> Result<serde_json::Value, GraphError> {
    read(a.post(url).send_form(form.iter().copied()).map_err(net)?)
}

fn get(a: &Agent, url: &str, token: &str) -> Result<serde_json::Value, GraphError> {
    read(
        a.get(url)
            .header("Authorization", &format!("Bearer {token}"))
            .call()
            .map_err(net)?,
    )
}

fn s(v: &serde_json::Value, k: &str) -> String {
    v[k].as_str()
        .map(String::from)
        .unwrap_or_else(|| v[k].as_i64().map(|n| n.to_string()).unwrap_or_default())
}

fn open_file(job: &Job) -> Result<File, PublishError> {
    let f = File::open(&job.video_path).map_err(|_| {
        PublishError::rejected("file_missing", "Không mở được file video trên máy.")
    })?;
    if f.metadata().map(|m| m.len()).unwrap_or(0) != job.video_size {
        return Err(PublishError::rejected(
            "file_changed",
            "File video đã đổi từ lúc quét kho. Quét lại Kho video rồi đặt lịch lại.",
        ));
    }
    Ok(f)
}

fn upload_agent(size: u64) -> Agent {
    agent(Some(Duration::from_secs((size / 50_000).max(600))))
}

/// Tải file lên rupload.facebook.com (dùng chung cho Reels Page và Instagram).
fn rupload(url: &str, token: &str, job: &Job) -> Result<(), PublishError> {
    let file = open_file(job)?;
    let resp = upload_agent(job.video_size)
        .post(url)
        .header("Authorization", &format!("OAuth {token}"))
        .header("offset", "0")
        .header("file_size", &job.video_size.to_string())
        .header("Content-Length", &job.video_size.to_string())
        .header("Content-Type", "application/octet-stream")
        .send(ureq::SendBody::from_owned_reader(file))
        .map_err(|e| before(net(e)))?;
    read(resp).map(|_| ()).map_err(before)
}

/// Địa chỉ tải lên do Meta trả về; chỉ nhận địa chỉ rupload.facebook.com, không có thì dùng mặc định.
fn upload_target(v: &serde_json::Value, field: &str, fallback: &str) -> String {
    v[field]
        .as_str()
        .filter(|u| u.starts_with("https://rupload.facebook.com/"))
        .map(String::from)
        .unwrap_or_else(|| fallback.to_string())
}

fn local(e: crate::CoreError) -> PublishError {
    PublishError::unknown("local_db", &e.to_string())
}

fn load(store: &Arc<dyn SecretStore>, key: &str) -> Result<StoredToken, PublishError> {
    let raw = store
        .get(key)
        .map_err(|e| PublishError::rejected("secret_store", &e.to_string()))?
        .ok_or_else(|| {
            PublishError::rejected(
                "auth_missing",
                "Chưa có quyền đăng trên máy này, hãy kết nối lại.",
            )
        })?;
    serde_json::from_str(&raw).map_err(|_| {
        PublishError::rejected(
            "auth_missing",
            "Quyền đăng lưu trên máy bị hỏng, hãy kết nối lại.",
        )
    })
}

/// Chờ nền tảng xử lý xong. `check` trả Ok(true) khi xong, Ok(false) khi chưa, Err khi lỗi.
fn wait_ready(mut check: impl FnMut() -> Result<bool, PublishError>) -> Result<(), PublishError> {
    let start = Instant::now();
    loop {
        if check()? {
            return Ok(());
        }
        if start.elapsed() > PROCESS_WAIT {
            return Err(PublishError::rejected(
                "processing_timeout",
                "Nền tảng xử lý video quá 15 phút. Thử đăng lại sau.",
            ));
        }
        std::thread::sleep(POLL_EVERY);
    }
}

// ---------- Facebook Page ----------

pub struct Facebook {
    pub store: Arc<dyn SecretStore>,
}

impl Facebook {
    fn reel(
        &self,
        job: &Job,
        token: &str,
        p: &mut dyn Progress,
    ) -> Result<Published, PublishError> {
        let a = agent(None);
        let page = &job.account_external_id;
        let url = format!("{GRAPH}/{GRAPH_VERSION}/{page}/video_reels");
        let start = post_form(
            &a,
            &url,
            &[("upload_phase", "start"), ("access_token", token)],
        )
        .map_err(before)?;
        let video_id = s(&start, "video_id");
        if video_id.is_empty() {
            return Err(PublishError::transient(
                "no_video_id",
                "Facebook không trả mã video",
            ));
        }
        p.step(Step::Started, Some(&video_id), None)
            .map_err(local)?;
        let up = upload_target(
            &start,
            "upload_url",
            &format!("{RUPLOAD}/video-upload/{GRAPH_VERSION}/{video_id}"),
        );
        rupload(&up, token, job)?;
        p.step(Step::Uploaded, None, None).map_err(local)?;
        p.mark_publish_requested().map_err(local)?;
        post_form(
            &a,
            &url,
            &[
                ("upload_phase", "finish"),
                ("video_id", &video_id),
                ("video_state", "PUBLISHED"),
                ("description", &job.caption),
                ("access_token", token),
            ],
        )
        .map_err(after)?;
        Ok(Published {
            external_url: Some(format!("https://www.facebook.com/reel/{video_id}")),
            external_post_id: video_id,
            note: None,
        })
    }

    /// Video Page (không đủ điều kiện Reels): tải theo từng phần (upload_phase start/transfer/finish) tới
    /// graph-video. 0.0.32: trước đây gửi cả file trong một yêu cầu, video lớn bị Meta trả HTTP 413.
    /// Mốc đăng ghi ngay trước `finish`, nên lỗi khi tải phần vẫn được thử lại an toàn.
    fn video(
        &self,
        job: &Job,
        token: &str,
        p: &mut dyn Progress,
    ) -> Result<Published, PublishError> {
        let mut file = open_file(job)?;
        let a = agent(None);
        let url = format!(
            "{GRAPH_VIDEO}/{GRAPH_VERSION}/{}/videos",
            job.account_external_id
        );
        let size = job.video_size.to_string();
        let start = post_form(
            &a,
            &url,
            &[
                ("upload_phase", "start"),
                ("file_size", &size),
                ("access_token", token),
            ],
        )
        .map_err(before)?;
        let session = s(&start, "upload_session_id");
        let video_id = s(&start, "video_id");
        if session.is_empty() || video_id.is_empty() {
            return Err(PublishError::transient(
                "no_upload_session",
                "Facebook không mở phiên tải lên.",
            ));
        }
        p.step(Step::Started, Some(&video_id), None)
            .map_err(local)?;
        let (mut from, mut to) = offsets(&start)?;
        let up = upload_agent(CHUNK_MAX);
        while from < to {
            let len = (to - from).min(CHUNK_MAX);
            let mut chunk = Vec::with_capacity(len as usize);
            file.seek(SeekFrom::Start(from))
                .and_then(|_| (&mut file).take(len).read_to_end(&mut chunk))
                .map_err(|_| {
                    PublishError::rejected("file_read", "Không đọc được file video trên máy.")
                })?;
            let next = transfer_chunk(&up, &url, token, &session, from, chunk).map_err(before)?;
            (from, to) = offsets(&next)?;
        }
        p.step(Step::Uploaded, None, None).map_err(local)?;
        p.mark_publish_requested().map_err(local)?;
        let v = post_form(
            &a,
            &url,
            &[
                ("upload_phase", "finish"),
                ("upload_session_id", &session),
                ("description", &job.caption),
                ("published", "true"),
                ("access_token", token),
            ],
        )
        .map_err(after)?;
        if v["success"].as_bool() == Some(false) {
            return Err(PublishError::unknown(
                "finish_not_success",
                "Facebook nhận video nhưng không xác nhận đăng.",
            ));
        }
        Ok(Published {
            external_url: Some(format!("https://www.facebook.com/{video_id}")),
            external_post_id: video_id,
            note: None,
        })
    }
}

/// Phần lớn nhất gửi mỗi lần (Meta tự chọn khoảng `start_offset..end_offset`; ta không gửi quá mức này).
const CHUNK_MAX: u64 = 50 * 1024 * 1024;

/// Đọc `start_offset`, `end_offset` Meta trả (chuỗi số).
fn offsets(v: &serde_json::Value) -> Result<(u64, u64), PublishError> {
    let n = |k: &str| s(v, k).parse::<u64>().ok();
    match (n("start_offset"), n("end_offset")) {
        (Some(a), Some(b)) if a <= b => Ok((a, b)),
        _ => Err(PublishError::transient(
            "bad_offsets",
            "Facebook trả vị trí tải lên không hợp lệ.",
        )),
    }
}

/// Gửi một phần video (multipart, trường `video_file_chunk`).
fn transfer_chunk(
    a: &Agent,
    url: &str,
    token: &str,
    session: &str,
    from: u64,
    chunk: Vec<u8>,
) -> Result<serde_json::Value, GraphError> {
    let mut b = [0u8; 12];
    OsRng.fill_bytes(&mut b);
    let boundary = format!(
        "cp{}",
        b.iter().map(|x| format!("{x:02x}")).collect::<String>()
    );
    let from = from.to_string();
    let mut body = Vec::with_capacity(chunk.len() + 1024);
    for (k, v) in [
        ("access_token", token),
        ("upload_phase", "transfer"),
        ("upload_session_id", session),
        ("start_offset", from.as_str()),
    ] {
        body.extend_from_slice(
            format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n")
                .as_bytes(),
        );
    }
    body.extend_from_slice(
        format!("--{boundary}\r\nContent-Disposition: form-data; name=\"video_file_chunk\"; filename=\"chunk\"\r\nContent-Type: application/octet-stream\r\n\r\n").as_bytes(),
    );
    body.extend_from_slice(&chunk);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    read(
        a.post(url)
            .header(
                "Content-Type",
                &format!("multipart/form-data; boundary={boundary}"),
            )
            .send(&body[..])
            .map_err(net)?,
    )
}

impl Publisher for Facebook {
    fn publish(&self, job: &Job, p: &mut dyn Progress) -> Result<Published, PublishError> {
        let t = load(&self.store, &job.credential_key)?;
        if job.format == "reel" {
            self.reel(job, &t.token, p)
        } else {
            self.video(job, &t.token, p)
        }
    }
}

// ---------- Instagram (Reels) ----------

pub struct Instagram {
    pub store: Arc<dyn SecretStore>,
    /// Địa chỉ hàm đổi mã (cần cho Instagram Login: cấp kho tạm để có địa chỉ video công khai).
    pub exchange_url: Option<String>,
}

impl Publisher for Instagram {
    fn publish(&self, job: &Job, p: &mut dyn Progress) -> Result<Published, PublishError> {
        let stored = load(&self.store, &job.credential_key)?;
        if stored.instagram_login {
            return self.publish_ig_login(job, p);
        }
        let token = stored.token;
        // Unified login và Instagram gắn Page: gửi địa chỉ công khai (như Threads). Tải thẳng lên
        // rupload.facebook.com bị Meta trả "Request processing failed" với token người dùng hệ thống.
        if let Some(exchange) = self.exchange_url.as_deref() {
            let a = agent(None);
            let copy = public_copy(&a, exchange, "instagram_fb", &token, job)?;
            return publish_by_url(&a, GRAPH, &token, copy, job, p);
        }
        let a = agent(None);
        let ig = &job.account_external_id;
        let c = post_form(
            &a,
            &format!("{GRAPH}/{GRAPH_VERSION}/{ig}/media?upload_type=resumable"),
            &[
                ("media_type", "REELS"),
                ("caption", &job.caption),
                ("share_to_feed", "true"),
                ("access_token", &token),
            ],
        )
        .map_err(before)?;
        let container = s(&c, "id");
        if container.is_empty() {
            return Err(PublishError::transient(
                "no_container",
                "Instagram không trả mã container",
            ));
        }
        p.step(Step::Started, None, Some(&container))
            .map_err(local)?;
        let up = upload_target(
            &c,
            "uri",
            &format!("{RUPLOAD}/ig-api-upload/{GRAPH_VERSION}/{container}"),
        );
        rupload(&up, &token, job)?;
        p.step(Step::Uploaded, None, None).map_err(local)?;
        wait_ready(|| {
            let v = get(
                &a,
                &format!("{GRAPH}/{GRAPH_VERSION}/{container}?fields=status_code,status"),
                &token,
            )
            .map_err(before)?;
            match v["status_code"].as_str().unwrap_or("") {
                "FINISHED" => Ok(true),
                "ERROR" | "EXPIRED" => Err(PublishError::rejected(
                    "ig_processing",
                    &format!(
                        "Instagram không xử lý được video: {}",
                        v["status"].as_str().unwrap_or("không rõ lý do")
                    ),
                )),
                _ => Ok(false),
            }
        })?;
        p.step(Step::Ready, None, None).map_err(local)?;
        p.mark_publish_requested().map_err(local)?;
        let v = post_form(
            &a,
            &format!("{GRAPH}/{GRAPH_VERSION}/{ig}/media_publish"),
            &[("creation_id", &container), ("access_token", &token)],
        )
        .map_err(after)?;
        let id = s(&v, "id");
        if id.is_empty() {
            return Err(PublishError::unknown(
                "no_post_id",
                "Instagram không trả mã bài.",
            ));
        }
        let url = get(
            &a,
            &format!("{GRAPH}/{GRAPH_VERSION}/{id}?fields=permalink"),
            &token,
        )
        .ok()
        .and_then(|v| v["permalink"].as_str().map(String::from));
        Ok(Published {
            external_post_id: id,
            external_url: url,
            note: None,
        })
    }
}

impl Instagram {
    /// Instagram Login: tải video lên kho tạm, đưa địa chỉ công khai cho graph.instagram.com.
    fn publish_ig_login(&self, job: &Job, p: &mut dyn Progress) -> Result<Published, PublishError> {
        let exchange = self.exchange_url.as_deref().ok_or_else(|| {
            PublishError::rejected(
                "not_configured",
                "Bản này chưa gắn địa chỉ hàm đổi mã. Cài bản mới rồi đăng lại.",
            )
        })?;
        let a = agent(None);
        let token = fresh_token(
            &self.store,
            &a,
            &job.credential_key,
            "https://graph.instagram.com/refresh_access_token?grant_type=ig_refresh_token&access_token=",
            "Quyền Instagram đã hết hạn. Vào Tài khoản và kết nối lại Instagram.",
        )?;
        let copy = public_copy(&a, exchange, "instagram", &token, job)?;
        publish_by_url(&a, IG_GRAPH, &token, copy, job, p)
    }
}

/// Instagram Reels từ địa chỉ công khai trong kho tạm: tạo container `video_url`, chờ xử lý, xóa bản tạm, đăng.
/// `base`: graph.instagram.com (Instagram Login) hoặc graph.facebook.com (Unified login, gắn Page).
fn publish_by_url(
    a: &Agent,
    base: &str,
    token: &str,
    copy: TempCopy,
    job: &Job,
    p: &mut dyn Progress,
) -> Result<Published, PublishError> {
    let video_url = copy.video_url.clone();
    p.step(Step::Uploaded, None, None).map_err(local)?;
    let ig = &job.account_external_id;
    let c = post_form(
        a,
        &format!("{base}/{GRAPH_VERSION}/{ig}/media"),
        &[
            ("media_type", "REELS"),
            ("video_url", &video_url),
            ("caption", &job.caption),
            ("share_to_feed", "true"),
            ("access_token", token),
        ],
    );
    let c = match c {
        Ok(c) => c,
        Err(e) => {
            drop_copy(a, &copy);
            return Err(before(e));
        }
    };
    let container = s(&c, "id");
    if container.is_empty() {
        drop_copy(a, &copy);
        return Err(PublishError::transient(
            "no_container",
            "Instagram không trả mã container",
        ));
    }
    p.step(Step::Started, None, Some(&container))
        .map_err(local)?;
    let ready = wait_ready(|| {
        let v = get(
            a,
            &format!("{base}/{GRAPH_VERSION}/{container}?fields=status_code,status"),
            token,
        )
        .map_err(before)?;
        match v["status_code"].as_str().unwrap_or("") {
            "FINISHED" => Ok(true),
            "ERROR" | "EXPIRED" => Err(PublishError::rejected(
                "ig_processing",
                &format!(
                    "Instagram không xử lý được video: {}",
                    v["status"].as_str().unwrap_or("không rõ lý do")
                ),
            )),
            _ => Ok(false),
        }
    });
    // Nền tảng đã lấy xong video (hoặc đã báo lỗi): xóa bản tạm ngay.
    drop_copy(a, &copy);
    ready?;
    p.step(Step::Ready, None, None).map_err(local)?;
    p.mark_publish_requested().map_err(local)?;
    let v = post_form(
        a,
        &format!("{base}/{GRAPH_VERSION}/{ig}/media_publish"),
        &[("creation_id", &container), ("access_token", token)],
    )
    .map_err(after)?;
    let id = s(&v, "id");
    if id.is_empty() {
        return Err(PublishError::unknown(
            "no_post_id",
            "Instagram không trả mã bài.",
        ));
    }
    let url = get(
        a,
        &format!("{base}/{GRAPH_VERSION}/{id}?fields=permalink"),
        token,
    )
    .ok()
    .and_then(|v| v["permalink"].as_str().map(String::from));
    Ok(Published {
        external_post_id: id,
        external_url: url,
        note: None,
    })
}

// ---------- Threads (video) ----------

/// Threads chỉ nhận video qua địa chỉ công khai: xin hàm cloud một cặp địa chỉ ký tạm (tải lên và đọc),
/// tải file lên kho cloud, đưa địa chỉ đọc cho Threads. Kho xóa file sau 1 ngày (ADR-B-05).
pub struct Threads {
    pub store: Arc<dyn SecretStore>,
    pub exchange_url: String,
}

const REFRESH_BEFORE: i64 = 7 * 24 * 3600;

/// Token dài hạn 60 ngày (Threads, Instagram Login): còn dưới 7 ngày thì gia hạn (không cần App Secret)
/// và lưu lại; đã hết hạn thì báo kết nối lại.
fn fresh_token(
    store: &Arc<dyn SecretStore>,
    a: &Agent,
    key: &str,
    refresh_prefix: &str,
    expired_msg: &str,
) -> Result<String, PublishError> {
    let t = load(store, key)?;
    let now = OffsetDateTime::now_utc().unix_timestamp();
    match t.expires_at {
        Some(exp) if exp < now => Err(PublishError::rejected("auth_expired", expired_msg)),
        Some(exp) if exp - now < REFRESH_BEFORE => {
            let url = format!("{refresh_prefix}{}", super::youtube::enc(&t.token));
            let v = a
                .get(&url)
                .call()
                .map_err(net)
                .and_then(read)
                .map_err(before)?;
            let fresh = StoredToken {
                token: s(&v, "access_token"),
                expires_at: Some(now + v["expires_in"].as_i64().unwrap_or(0)),
                instagram_login: t.instagram_login,
            };
            if fresh.token.is_empty() {
                return Ok(t.token);
            }
            let json = serde_json::to_string(&fresh).expect("token luôn ra JSON");
            store
                .set(key, &json)
                .map_err(|e| PublishError::transient("secret_store", &e.to_string()))?;
            Ok(fresh.token)
        }
        _ => Ok(t.token),
    }
}

/// Bản sao tạm trên kho cloud: địa chỉ đọc công khai đưa cho nền tảng, và địa chỉ xóa (nếu hàm cấp).
struct TempCopy {
    video_url: String,
    delete_url: Option<String>,
}

/// Xóa bản sao tạm ngay khi nền tảng đã nhận xong video. Lỗi thì bỏ qua: kho tự xóa sau 1 ngày.
fn drop_copy(a: &Agent, c: &TempCopy) {
    if let Some(u) = &c.delete_url {
        let _ = a.delete(u).call();
    }
}

/// Xin hàm cloud các địa chỉ ký tạm (tải lên, đọc, xóa), tải file lên kho tạm, trả bản sao tạm.
/// `platform` cho hàm biết kiểm token với nền tảng nào ("threads" hoặc "instagram").
fn public_copy(
    a: &Agent,
    exchange_url: &str,
    platform: &str,
    token: &str,
    job: &Job,
) -> Result<TempCopy, PublishError> {
    let url = format!("{}/threads-upload", exchange_url.trim_end_matches('/'));
    let mut resp = a
        .post(&url)
        .header("Authorization", &format!("Bearer {token}"))
        .send_json(serde_json::json!({ "size": job.video_size, "platform": platform }))
        .map_err(|e| {
            PublishError::transient("network", &format!("Không gọi được hàm cloud: {e}"))
        })?;
    let status = resp.status().as_u16();
    let body = resp.body_mut().read_to_string().unwrap_or_default();
    if status != 200 {
        let msg = if status == 400 {
            "Hàm cloud chưa nhận kiểu tải này. Chạy lại cloud/trien-khai.sh để cập nhật hàm rồi đăng lại.".to_string()
        } else {
            format!("Hàm cloud từ chối cấp chỗ tải video (HTTP {status}).")
        };
        return Err(if status >= 500 {
            PublishError::transient("cloud", &msg)
        } else {
            PublishError::rejected("cloud", &msg)
        });
    }
    let v: serde_json::Value = serde_json::from_str(&body).unwrap_or_default();
    let (put, get_url) = (s(&v, "upload_url"), s(&v, "video_url"));
    if !put.starts_with("https://") || !get_url.starts_with("https://") {
        return Err(PublishError::transient(
            "cloud",
            "Hàm cloud trả địa chỉ không hợp lệ.",
        ));
    }
    let file = open_file(job)?;
    let resp = upload_agent(job.video_size)
        .put(&put)
        .header("Content-Type", "video/mp4")
        .send(ureq::SendBody::from_owned_reader(file))
        .map_err(|e| {
            PublishError::transient(
                "network",
                &format!("Mất kết nối khi tải video lên kho tạm: {e}"),
            )
        })?;
    if !resp.status().is_success() {
        return Err(PublishError::transient(
            "cloud_upload",
            &format!("Kho tạm báo lỗi HTTP {}", resp.status().as_u16()),
        ));
    }
    let del = s(&v, "delete_url");
    Ok(TempCopy {
        video_url: get_url,
        delete_url: del.starts_with("https://").then_some(del),
    })
}

impl Publisher for Threads {
    fn publish(&self, job: &Job, p: &mut dyn Progress) -> Result<Published, PublishError> {
        let a = agent(None);
        let token = fresh_token(
            &self.store,
            &a,
            &job.credential_key,
            "https://graph.threads.net/refresh_access_token?grant_type=th_refresh_token&access_token=",
            "Quyền Threads đã hết hạn. Vào Tài khoản và kết nối lại Threads.",
        )?;
        // Caption dài hơn giới hạn: bài chính (phần đầu + hashtag) rồi bình luận nối tiếp (P-0.0.27).
        let parts = crate::compose::threads_parts(&job.caption).ok_or_else(|| {
            PublishError::rejected(
                "threads_caption",
                "Hashtag quá dài, bài chính Threads không còn chỗ cho nội dung. Bớt hashtag rồi đăng lại.",
            )
        })?;
        let copy = public_copy(&a, &self.exchange_url, "threads", &token, job)?;
        let video_url = copy.video_url.clone();
        p.step(Step::Uploaded, None, None).map_err(local)?;
        let uid = &job.account_external_id;
        let c = post_form(
            &a,
            &format!("{THREADS}/{uid}/threads"),
            &[
                ("media_type", "VIDEO"),
                ("video_url", &video_url),
                ("text", &parts[0]),
                ("access_token", &token),
            ],
        )
        .map_err(before)?;
        let container = s(&c, "id");
        if container.is_empty() {
            return Err(PublishError::transient(
                "no_container",
                "Threads không trả mã container",
            ));
        }
        p.step(Step::Started, None, Some(&container))
            .map_err(local)?;
        let ready = wait_ready(|| {
            let v = get(
                &a,
                &format!("{THREADS}/{container}?fields=status,error_message"),
                &token,
            )
            .map_err(before)?;
            match v["status"].as_str().unwrap_or("") {
                "FINISHED" => Ok(true),
                "ERROR" | "EXPIRED" => Err(PublishError::rejected(
                    "threads_processing",
                    &format!(
                        "Threads không xử lý được video: {}",
                        v["error_message"].as_str().unwrap_or("không rõ lý do")
                    ),
                )),
                _ => Ok(false),
            }
        });
        // Nền tảng đã lấy xong video (hoặc đã báo lỗi): xóa bản tạm ngay.
        drop_copy(&a, &copy);
        ready?;
        p.step(Step::Ready, None, None).map_err(local)?;
        p.mark_publish_requested().map_err(local)?;
        let v = post_form(
            &a,
            &format!("{THREADS}/{uid}/threads_publish"),
            &[("creation_id", &container), ("access_token", &token)],
        )
        .map_err(after)?;
        let id = s(&v, "id");
        if id.is_empty() {
            return Err(PublishError::unknown(
                "no_post_id",
                "Threads không trả mã bài.",
            ));
        }
        let url = get(&a, &format!("{THREADS}/{id}?fields=permalink"), &token)
            .ok()
            .and_then(|v| v["permalink"].as_str().map(String::from));
        // Bài chính đã lên: bình luận phần tiếp. Lỗi ở đây không làm bài chính thành lỗi và không đăng lại
        // (tránh trùng), chỉ ghi chú để người dùng tự bình luận phần còn thiếu.
        let note = threads_replies(&a, uid, &token, &id, &parts[1..]).err();
        Ok(Published {
            external_post_id: id,
            external_url: url,
            note,
        })
    }
}

/// Đăng lần lượt các phần còn lại thành chuỗi bình luận dưới bài `root` (mỗi phần trả lời phần trước).
/// Cần quyền `threads_manage_replies`. Mỗi bình luận chỉ gửi lệnh đăng một lần, không thử lại.
/// Lỗi: trả câu báo cho người dùng, nói rõ đã đăng được bao nhiêu phần.
fn threads_replies(
    a: &Agent,
    uid: &str,
    token: &str,
    root: &str,
    rest: &[String],
) -> Result<(), String> {
    let mut parent = root.to_string();
    for (i, text) in rest.iter().enumerate() {
        let fail = |why: &str| {
            format!(
                "Bài chính đã lên, nhưng bình luận phần tiếp {}/{} chưa đăng được ({why}). Mở bài trên Threads và tự bình luận phần còn lại của caption.",
                i + 1,
                rest.len()
            )
        };
        let c = post_form(
            a,
            &format!("{THREADS}/{uid}/threads"),
            &[
                ("media_type", "TEXT"),
                ("text", text),
                ("reply_to_id", &parent),
                ("access_token", token),
            ],
        )
        .map_err(|e| {
            // 10, 200: thiếu quyền (bản kết nối cũ chưa có threads_manage_replies); 190: token hết hạn.
            if matches!(e.code, 10 | 190 | 200) || (200..=299).contains(&e.code) {
                fail(&format!(
                    "{}. Vào Tài khoản, kết nối lại Threads để cấp quyền bình luận",
                    e.message
                ))
            } else {
                fail(&e.message)
            }
        })?;
        let container = s(&c, "id");
        if container.is_empty() {
            return Err(fail("Threads không trả mã container"));
        }
        wait_ready(|| {
            let v = get(
                a,
                &format!("{THREADS}/{container}?fields=status,error_message"),
                token,
            )
            .map_err(before)?;
            match v["status"].as_str().unwrap_or("") {
                "FINISHED" => Ok(true),
                "ERROR" | "EXPIRED" => Err(PublishError::rejected(
                    "threads_processing",
                    v["error_message"].as_str().unwrap_or("không rõ lý do"),
                )),
                _ => Ok(false),
            }
        })
        .map_err(|e| fail(&e.message))?;
        let v = post_form(
            a,
            &format!("{THREADS}/{uid}/threads_publish"),
            &[("creation_id", &container), ("access_token", token)],
        )
        .map_err(|e| fail(&e.message))?;
        parent = s(&v, "id");
        if parent.is_empty() {
            return Err(fail("Threads không trả mã bình luận"));
        }
    }
    Ok(())
}

// ---------- Lấy danh sách Page / hồ sơ sau khi đăng nhập ----------

#[derive(Clone, Serialize)]
pub struct PageChoice {
    pub page_id: String,
    pub page_name: String,
    #[serde(skip)]
    pub page_token: String,
    pub instagram_id: Option<String>,
    pub instagram_username: Option<String>,
    /// Tên Facebook cá nhân đã đăng nhập (sở hữu hoặc quản trị Page), để hiện ở mục Tài khoản.
    pub login_name: Option<String>,
}

impl std::fmt::Debug for PageChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "PageChoice({}, token đã che)", self.page_id)
    }
}

/// Các Page người dùng quản lý (token Page lấy từ token người dùng dài hạn nên không hết hạn).
pub fn pages(user_token: &str) -> Result<Vec<PageChoice>, PublishError> {
    let a = agent(None);
    let v = get(
        &a,
        &format!("{GRAPH}/{GRAPH_VERSION}/me/accounts?fields=id,name,access_token,instagram_business_account{{id,username}}&limit=100"),
        user_token,
    )
    .map_err(before)?;
    Ok(v["data"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|p| {
                    let token = p["access_token"].as_str()?.to_string();
                    Some(PageChoice {
                        page_id: s(p, "id"),
                        page_name: s(p, "name"),
                        page_token: token,
                        instagram_id: p["instagram_business_account"]["id"]
                            .as_str()
                            .map(String::from),
                        instagram_username: p["instagram_business_account"]["username"]
                            .as_str()
                            .map(String::from),
                        login_name: None,
                    })
                })
                .collect()
        })
        .unwrap_or_default())
}

/// Tên tài khoản Facebook cá nhân của token người dùng. Chỉ để hiện; lỗi thì bỏ qua (None).
pub fn user_name(user_token: &str) -> Option<String> {
    let a = agent(None);
    let v = get(
        &a,
        &format!("{GRAPH}/{GRAPH_VERSION}/me?fields=name"),
        user_token,
    )
    .ok()?;
    v["name"]
        .as_str()
        .map(String::from)
        .filter(|n| !n.is_empty())
}

/// Mã tài khoản chuyên nghiệp Instagram (dùng cho /media) và tên người dùng, từ token Instagram Login.
pub fn instagram_me(token: &str) -> Result<(String, String), PublishError> {
    let v = get(
        &agent(None),
        &format!("{IG_GRAPH}/{GRAPH_VERSION}/me?fields=user_id,username"),
        token,
    )
    .map_err(before)?;
    Ok(parse_ig_me(&v))
}

/// /me trả thẳng {user_id, username} hoặc bọc trong {data:[...]} tùy phiên bản tài liệu.
fn parse_ig_me(v: &serde_json::Value) -> (String, String) {
    let o = v["data"].get(0).unwrap_or(v);
    let id = o["user_id"]
        .as_str()
        .map(String::from)
        .or_else(|| o["user_id"].as_i64().map(|n| n.to_string()))
        .unwrap_or_default();
    (id, s(o, "username"))
}

/// Tài khoản Instagram mà người dùng cấp cho app khi đăng nhập Unified Login (mã tài khoản, tên người dùng).
/// Token là token người dùng hệ thống, gọi graph.facebook.com như token Page.
pub fn assigned_instagram_accounts(token: &str) -> Result<Vec<(String, String)>, PublishError> {
    let v = get(
        &agent(None),
        &format!(
            "{GRAPH}/{GRAPH_VERSION}/me/assigned_instagram_accounts?fields=id,username&limit=100"
        ),
        token,
    )
    .map_err(before)?;
    Ok(parse_assigned(&v))
}

fn parse_assigned(v: &serde_json::Value) -> Vec<(String, String)> {
    v["data"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|o| {
                    let id = o["id"]
                        .as_str()
                        .map(String::from)
                        .or_else(|| o["id"].as_i64().map(|n| n.to_string()))?;
                    Some((id, s(o, "username")))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Tên hiển thị của hồ sơ Threads.
pub fn threads_me(token: &str) -> Result<(String, String), PublishError> {
    let v = get(
        &agent(None),
        &format!("{THREADS}/me?fields=id,username"),
        token,
    )
    .map_err(before)?;
    Ok((s(&v, "id"), s(&v, "username")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graph_errors() {
        let e = graph_error(400, r#"{"error":{"message":"Invalid","code":100}}"#);
        assert!(!e.transient);
        assert!(before(e.clone()).definitive);
        assert!(after(e).definitive);
        let e = graph_error(400, r#"{"error":{"message":"Rate","code":4}}"#);
        assert!(before(e.clone()).transient);
        assert!(
            !after(e.clone()).definitive && !after(e).transient,
            "sau mốc: cần xem lại"
        );
        let e = graph_error(401, r#"{"error":{"message":"Expired","code":190}}"#);
        assert_eq!(before(e).code, "auth_expired");
        assert!(graph_error(502, "rác").transient);
        assert!(graph_error(400, r#"{"error":{"code":9007,"is_transient":true}}"#).transient);
    }

    #[test]
    fn chunk_offsets() {
        let v = serde_json::json!({"start_offset": "0", "end_offset": "1048576"});
        assert_eq!(offsets(&v).unwrap(), (0, 1_048_576));
        let done = serde_json::json!({"start_offset": "500", "end_offset": "500"});
        assert_eq!(offsets(&done).unwrap(), (500, 500));
        assert!(offsets(&serde_json::json!({"start_offset": "9", "end_offset": "3"})).is_err());
        assert!(offsets(&serde_json::json!({})).unwrap_err().transient);
    }

    #[test]
    fn rupload_errors_have_reason() {
        let e = graph_error(
            400,
            r#"{"debug_info":{"retriable":false,"type":"OAuthException","message":"Request has invalid authorization header"}}"#,
        );
        assert_eq!(e.message, "Request has invalid authorization header");
        assert!(!e.transient);
        assert!(graph_error(500, r#"{"debug_info":{"retriable":true,"message":"x"}}"#).transient);
        let e = graph_error(413, "<html>Too large</html>");
        assert!(e.message.contains("HTTP 413") && e.message.contains("Too large"));
        let tok = "EAAB".to_string() + &"x".repeat(60);
        assert!(!graph_error(400, &format!("bad {tok}"))
            .message
            .contains(&tok));
        assert!(graph_error(400, "").message.contains("HTTP 400"));
    }

    #[test]
    fn stored_token_old_format_reads_as_page_token() {
        let t: StoredToken = serde_json::from_str(r#"{"token":"x","expires_at":null}"#).unwrap();
        assert!(!t.instagram_login);
        let t = StoredToken {
            token: "x".into(),
            expires_at: None,
            instagram_login: false,
        };
        assert!(!serde_json::to_string(&t)
            .unwrap()
            .contains("instagram_login"));
    }

    #[test]
    fn assigned_accounts_parse() {
        let v = serde_json::json!({"data":[{"id":"1784","username":"shop"},{"id":17_850_i64,"username":"b"},{"username":"thieu_id"}]});
        assert_eq!(
            parse_assigned(&v),
            vec![("1784".into(), "shop".into()), ("17850".into(), "b".into())]
        );
        assert!(parse_assigned(&serde_json::json!({})).is_empty());
    }

    #[test]
    fn ig_me_both_shapes() {
        let a = serde_json::json!({"user_id":"1789","username":"nang"});
        let b = serde_json::json!({"data":[{"user_id":"1789","username":"nang"}]});
        assert_eq!(parse_ig_me(&a), ("1789".into(), "nang".into()));
        assert_eq!(parse_ig_me(&b), ("1789".into(), "nang".into()));
    }

    #[test]
    fn tokens_never_in_debug() {
        let t = StoredToken {
            token: "EAAsecret".into(),
            expires_at: None,
            instagram_login: true,
        };
        assert!(!format!("{t:?}").contains("EAAsecret"));
        let p = PageChoice {
            page_id: "1".into(),
            page_name: "P".into(),
            page_token: "EAAsecret".into(),
            instagram_id: None,
            instagram_username: None,
            login_name: Some("Tên".into()),
        };
        assert!(!format!("{p:?}").contains("EAAsecret"));
        assert!(!serde_json::to_string(&p).unwrap().contains("EAAsecret"));
    }
}
