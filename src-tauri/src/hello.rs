//! Mở khóa thêm bằng Windows Hello (P-001), bên cạnh PIN của app (P-064). Lõi không biết gì về việc này; vỏ giữ cờ đã mở khóa
//! và các lệnh nhạy cảm kiểm cờ ở phía Rust, không tin giao diện (nguyên tắc 5).

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[cfg_attr(not(windows), allow(dead_code))]
#[serde(rename_all = "snake_case")]
pub enum HelloResult {
    Verified,
    Canceled,
    /// Máy chưa bật Windows Hello (chưa đặt PIN, vân tay hoặc khuôn mặt).
    NotConfigured,
    /// Không phải Windows (chỉ gặp khi dev trên Linux/macOS). Không mở khóa; dùng PIN.
    #[cfg_attr(windows, allow(dead_code))]
    Unsupported,
    Failed,
}

#[cfg(windows)]
pub fn verify(message: &str) -> HelloResult {
    use windows::core::HSTRING;
    use windows::Security::Credentials::UI::{
        UserConsentVerificationResult as R, UserConsentVerifier,
        UserConsentVerifierAvailability as A,
    };

    let available = UserConsentVerifier::CheckAvailabilityAsync().and_then(|op| op.join());
    match available {
        Ok(A::Available) => {}
        Ok(A::NotConfiguredForUser) | Ok(A::DeviceNotPresent) | Ok(A::DisabledByPolicy) => {
            return HelloResult::NotConfigured
        }
        _ => return HelloResult::Failed,
    }
    match UserConsentVerifier::RequestVerificationAsync(&HSTRING::from(message))
        .and_then(|op| op.join())
    {
        Ok(R::Verified) => HelloResult::Verified,
        Ok(R::Canceled) | Ok(R::RetriesExhausted) => HelloResult::Canceled,
        Ok(R::NotConfiguredForUser) | Ok(R::DeviceNotPresent) | Ok(R::DisabledByPolicy) => {
            HelloResult::NotConfigured
        }
        _ => HelloResult::Failed,
    }
}

#[cfg(not(windows))]
pub fn verify(_message: &str) -> HelloResult {
    HelloResult::Unsupported
}
