//! Kho bí mật của máy (ADR-B-02): Windows Credential Manager. Token chỉ nằm ở đây.
//! Máy không phải Windows (chỉ để phát triển) dùng bộ nhớ tạm, tắt phần mềm là mất.

use ai_ops_core::platforms::SecretStore;
use ai_ops_core::{CoreError, Result};

#[cfg(windows)]
const SERVICE: &str = "Content Publisher";

#[cfg(windows)]
pub struct CredentialManager;

#[cfg(windows)]
impl SecretStore for CredentialManager {
    fn get(&self, key: &str) -> Result<Option<String>> {
        let entry = keyring::Entry::new(SERVICE, key).map_err(err)?;
        match entry.get_password() {
            Ok(v) => Ok(Some(v)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(err(e)),
        }
    }
    fn set(&self, key: &str, value: &str) -> Result<()> {
        keyring::Entry::new(SERVICE, key)
            .and_then(|e| e.set_password(value))
            .map_err(err)
    }
    fn delete(&self, key: &str) -> Result<()> {
        match keyring::Entry::new(SERVICE, key).and_then(|e| e.delete_credential()) {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(err(e)),
        }
    }
}

/// Lỗi kho bí mật không bao giờ chứa giá trị bí mật (keyring chỉ báo loại lỗi).
#[cfg(windows)]
fn err(e: keyring::Error) -> CoreError {
    CoreError::Invalid(format!("kho mật khẩu Windows báo lỗi: {e}"))
}

#[cfg(not(windows))]
#[derive(Default)]
pub struct MemoryStore(std::sync::Mutex<std::collections::HashMap<String, String>>);

#[cfg(not(windows))]
impl SecretStore for MemoryStore {
    fn get(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .0
            .lock()
            .map_err(|_| CoreError::Conflict)?
            .get(key)
            .cloned())
    }
    fn set(&self, key: &str, value: &str) -> Result<()> {
        self.0
            .lock()
            .map_err(|_| CoreError::Conflict)?
            .insert(key.into(), value.into());
        Ok(())
    }
    fn delete(&self, key: &str) -> Result<()> {
        self.0.lock().map_err(|_| CoreError::Conflict)?.remove(key);
        Ok(())
    }
}

pub fn store() -> std::sync::Arc<dyn SecretStore> {
    #[cfg(windows)]
    {
        std::sync::Arc::new(CredentialManager)
    }
    #[cfg(not(windows))]
    {
        std::sync::Arc::new(MemoryStore::default())
    }
}
