//! Lõi nghiệp vụ Content Publisher v0.0 (ADR-B-01).
//! Crate này không phụ thuộc Tauri để test được bằng `cargo test` trên mọi máy.

pub mod accounts;
pub mod applock;
pub mod audit;
pub mod backup;
pub mod calendar;
pub mod clock;
pub mod compat;
pub mod compose;
pub mod db;
pub mod drive_sync;
pub mod excel;
pub mod history;

pub mod library;
pub mod limits;
pub mod mp4info;
pub mod platforms;
pub mod queue;
pub mod relink;
pub mod scheduler;
pub mod sheet_auto;
pub mod sync_base;
pub mod targets;
pub mod tiktok;
pub mod update_file;
pub mod update_guard;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("lỗi cơ sở dữ liệu: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("lỗi đọc ghi file: {0}")]
    Io(#[from] std::io::Error),
    #[error("dữ liệu không hợp lệ: {0}")]
    Invalid(String),
    #[error("không tìm thấy: {0}")]
    NotFound(String),
    #[error("trạng thái đã thay đổi, hãy tải lại")]
    Conflict,
    #[error("bước chuyển không hợp lệ: {from} → {to}")]
    IllegalTransition { from: String, to: String },
}

pub type Result<T> = std::result::Result<T, CoreError>;
