//! Cổng gọi nền tảng (CLAUDE.md luật 3). Mỗi nền tảng một module con; lõi chỉ biết trait `Publisher`.
//! Adapter không đụng DB và không đổi trạng thái: nó báo tiến độ qua `Progress`, scheduler ghi DB.

pub mod fake;
pub mod gdrive;
pub mod meta;
pub mod meta_login;
pub mod tiktok;
pub mod youtube;

use serde::Serialize;

/// Những gì adapter cần để đăng một target. Không có token: adapter tự lấy từ kho bí mật của máy.
#[derive(Debug, Clone)]
pub struct Job {
    pub target_id: String,
    pub platform: String,
    pub account_external_id: String,
    pub credential_key: String,
    pub format: String,
    pub video_path: String,
    pub video_size: u64,
    pub title: Option<String>,
    pub caption: String,
    pub privacy_status: Option<String>,
    /// Id upload hoặc container của lần trước (nếu đã có), để tiếp tục thay vì tải lại.
    pub external_upload_id: Option<String>,
    pub external_container_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Published {
    pub external_post_id: String,
    pub external_url: Option<String>,
    /// Bài đã lên nhưng còn việc người dùng cần biết (ví dụ Threads: bình luận phần tiếp chưa đăng được).
    /// Không bao giờ dẫn tới đăng lại.
    pub note: Option<String>,
}

/// Lỗi từ adapter. `definitive`: nền tảng từ chối rõ ràng (ví dụ metadata sai), chắc chắn chưa có bài.
/// `transient`: lỗi mạng hoặc 5xx, thử lại được nếu chưa tới mốc đăng.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublishError {
    pub code: String,
    pub message: String,
    pub definitive: bool,
    pub transient: bool,
}

impl PublishError {
    pub fn transient(code: &str, message: &str) -> Self {
        PublishError {
            code: code.into(),
            message: message.into(),
            definitive: false,
            transient: true,
        }
    }
    pub fn rejected(code: &str, message: &str) -> Self {
        PublishError {
            code: code.into(),
            message: message.into(),
            definitive: true,
            transient: false,
        }
    }
    pub fn unknown(code: &str, message: &str) -> Self {
        PublishError {
            code: code.into(),
            message: message.into(),
            definitive: false,
            transient: false,
        }
    }
}

/// Bước trung gian adapter báo về.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Started,
    Uploaded,
    Ready,
}

impl Step {
    pub fn as_str(self) -> &'static str {
        match self {
            Step::Started => "started",
            Step::Uploaded => "uploaded",
            Step::Ready => "ready",
        }
    }
}

/// Scheduler cài trait này để ghi tiến độ vào DB ngay khi adapter báo.
pub trait Progress {
    fn step(
        &mut self,
        step: Step,
        upload_id: Option<&str>,
        container_id: Option<&str>,
    ) -> crate::Result<()>;
    /// Gọi NGAY TRƯỚC lời gọi tạo bài trên nền tảng. Ghi xong thì mọi lỗi không rõ sau đó là `needs_review`.
    /// Trả lỗi thì adapter phải dừng, không được gọi đăng.
    fn mark_publish_requested(&mut self) -> crate::Result<()>;
}

pub trait Publisher: Send + Sync {
    fn publish(&self, job: &Job, progress: &mut dyn Progress) -> Result<Published, PublishError>;
}

/// Kho bí mật của máy (Windows Credential Manager, do vỏ cài). Lõi không biết nơi lưu thật.
/// Giá trị là token: không log, không trả qua lệnh Tauri, không ghi DB (CLAUDE.md luật 6).
pub trait SecretStore: Send + Sync {
    fn get(&self, key: &str) -> crate::Result<Option<String>>;
    fn set(&self, key: &str, value: &str) -> crate::Result<()>;
    fn delete(&self, key: &str) -> crate::Result<()>;
}
