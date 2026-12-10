//! Adapter giả cho test (CLAUDE.md luật 8): không gọi mạng, hành vi định trước.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use super::{Job, Progress, PublishError, Published, Publisher, Step};

#[derive(Debug, Clone)]
pub enum Behavior {
    /// Đăng thành công.
    Ok,
    /// Đăng thành công nhưng kèm ghi chú (ví dụ bình luận Threads phần tiếp chưa lên).
    OkWithNote(String),
    /// Lỗi trước mốc đăng (chưa gọi mark_publish_requested).
    FailBefore(PublishError),
    /// Lỗi sau mốc đăng (đã gọi mark_publish_requested).
    FailAfter(PublishError),
}

/// Mỗi lần gọi lấy hành vi kế tiếp trong danh sách; hết danh sách thì dùng hành vi cuối.
pub struct FakePublisher {
    script: Mutex<Vec<Behavior>>,
    pub calls: AtomicUsize,
    pub publish_calls: AtomicUsize,
}

impl FakePublisher {
    pub fn new(script: Vec<Behavior>) -> Self {
        FakePublisher {
            script: Mutex::new(script),
            calls: AtomicUsize::new(0),
            publish_calls: AtomicUsize::new(0),
        }
    }
    pub fn ok() -> Self {
        Self::new(vec![Behavior::Ok])
    }
    fn next(&self) -> Behavior {
        let mut s = self.script.lock().expect("khóa script");
        if s.len() > 1 {
            s.remove(0)
        } else {
            s.first().cloned().unwrap_or(Behavior::Ok)
        }
    }
}

impl Publisher for FakePublisher {
    fn publish(&self, job: &Job, progress: &mut dyn Progress) -> Result<Published, PublishError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let b = self.next();
        let io = |e: crate::CoreError| PublishError::unknown("local_db", &e.to_string());
        progress
            .step(Step::Started, Some("fake-upload"), None)
            .map_err(io)?;
        if let Behavior::FailBefore(e) = b {
            return Err(e);
        }
        progress
            .step(Step::Uploaded, Some("fake-upload"), None)
            .map_err(io)?;
        progress.mark_publish_requested().map_err(io)?;
        self.publish_calls.fetch_add(1, Ordering::SeqCst);
        match b {
            Behavior::FailAfter(e) => Err(e),
            b => Ok(Published {
                external_post_id: format!("fake-{}", job.target_id),
                external_url: Some(format!("https://example.invalid/{}", job.target_id)),
                note: match b {
                    Behavior::OkWithNote(n) => Some(n),
                    _ => None,
                },
            }),
        }
    }
}
