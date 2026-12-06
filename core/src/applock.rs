//! Khóa phần mềm bằng mã PIN riêng của app và mã khôi phục cấp 2 (P-064).
//!
//! - Chỉ lưu bản băm Argon2id (có muối) của PIN và của mã khôi phục, không lưu mã gốc, không log.
//! - Nhập sai liên tiếp quá `FREE_ATTEMPTS` lần thì phải chờ, thời gian chờ gấp đôi mỗi lần sai thêm
//!   (tối đa 1 giờ). Bộ đếm lưu trong DB nên tắt mở lại app không xóa được.
//! - Mã khôi phục chỉ hiện một lần lúc tạo; dùng nó để đặt PIN mới thì mã cũ hết hiệu lực và app cấp mã mới.
//! - Windows Hello (P-001) là cách mở khóa thêm, do vỏ Tauri xử lý; lõi không biết về nó.

use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use rand_core::{OsRng, RngCore};
use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;
use time::{Duration, OffsetDateTime};

use crate::audit::{self, Actor, AuditEntry};
use crate::clock::{parse_iso, to_iso};
use crate::{CoreError, Result};

pub const PIN_MIN: usize = 6;
pub const PIN_MAX: usize = 12;
pub const FREE_ATTEMPTS: i64 = 5;
const BASE_WAIT_SECS: i64 = 30;
const MAX_WAIT_SECS: i64 = 3600;
/// Bảng chữ Crockford base32: bỏ I, L, O, U để khỏi đọc nhầm với 1, 0, V.
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const RECOVERY_LEN: usize = 20; // 100 bit ngẫu nhiên

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LockConfig {
    pub pin_set: bool,
    /// Còn bị chặn nhập đến thời điểm này (ISO UTC), nếu có.
    pub blocked_until: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Attempt<T> {
    Ok {
        value: T,
    },
    /// Sai mã. `attempts_left` là số lần còn được thử trước khi phải chờ.
    Wrong {
        attempts_left: i64,
        blocked_until: Option<String>,
    },
    Blocked {
        until: String,
    },
}

struct Row {
    pin_hash: Option<String>,
    recovery_hash: Option<String>,
    failures: i64,
    blocked_until: Option<String>,
}

fn row(conn: &Connection) -> Result<Row> {
    Ok(conn.query_row(
        "SELECT pin_hash, recovery_hash, unlock_failures, unlock_blocked_until FROM settings WHERE id = 1",
        [],
        |r| {
            Ok(Row {
                pin_hash: r.get(0)?,
                recovery_hash: r.get(1)?,
                failures: r.get(2)?,
                blocked_until: r.get(3)?,
            })
        },
    )?)
}

fn active_block(r: &Row, now: OffsetDateTime) -> Option<String> {
    r.blocked_until
        .as_deref()
        .and_then(parse_iso)
        .filter(|t| *t > now)
        .map(to_iso)
}

pub fn config(conn: &Connection, now: OffsetDateTime) -> Result<LockConfig> {
    let r = row(conn)?;
    Ok(LockConfig {
        pin_set: r.pin_hash.is_some(),
        blocked_until: active_block(&r, now),
    })
}

/// PIN: 6–12 chữ số, không phải một số lặp lại (111111) hay dãy liên tiếp (123456, 987654).
pub fn validate_pin(pin: &str) -> Result<()> {
    let digits: Vec<u8> = pin.bytes().collect();
    if digits.len() < PIN_MIN || digits.len() > PIN_MAX || !digits.iter().all(u8::is_ascii_digit) {
        return Err(CoreError::Invalid(format!(
            "mã PIN phải gồm {PIN_MIN} đến {PIN_MAX} chữ số"
        )));
    }
    let steps: Vec<i16> = digits
        .windows(2)
        .map(|w| w[1] as i16 - w[0] as i16)
        .collect();
    if steps.iter().all(|&s| s == 0)
        || steps.iter().all(|&s| s == 1)
        || steps.iter().all(|&s| s == -1)
    {
        return Err(CoreError::Invalid(
            "mã PIN quá dễ đoán (số lặp lại hoặc dãy liên tiếp), hãy chọn mã khác".into(),
        ));
    }
    Ok(())
}

fn hash(secret: &str) -> Result<String> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(secret.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| CoreError::Invalid(format!("không tạo được bản băm ({e})")))
}

fn matches(secret: &str, stored: &str) -> bool {
    PasswordHash::new(stored)
        .map(|h| {
            Argon2::default()
                .verify_password(secret.as_bytes(), &h)
                .is_ok()
        })
        .unwrap_or(false)
}

fn new_recovery_code() -> String {
    let mut bytes = [0u8; RECOVERY_LEN];
    OsRng.fill_bytes(&mut bytes);
    let raw: String = bytes
        .iter()
        .map(|b| ALPHABET[(b & 31) as usize] as char)
        .collect();
    raw.as_bytes()
        .chunks(4)
        .map(|c| std::str::from_utf8(c).expect("ASCII"))
        .collect::<Vec<_>>()
        .join("-")
}

/// Bỏ khoảng trắng và gạch, viết hoa, đổi chữ dễ nhầm (O→0, I/L→1) như Crockford.
pub fn normalize_recovery(code: &str) -> String {
    code.chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .map(|c| match c.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            other => other,
        })
        .collect()
}

fn store_secrets(conn: &Connection, pin_hash: &str, recovery_hash: &str) -> Result<()> {
    conn.execute(
        "UPDATE settings SET pin_hash = ?1, recovery_hash = ?2, unlock_failures = 0,
         unlock_blocked_until = NULL WHERE id = 1",
        (pin_hash, recovery_hash),
    )?;
    Ok(())
}

fn log(conn: &Connection, action: &str) -> Result<()> {
    audit::write(
        conn,
        AuditEntry {
            actor: Actor::User,
            action,
            entity_type: "app_lock",
            entity_id: None,
            before: None,
            after: None,
            reason: None,
        },
    )
}

/// Lần đầu dùng app: đặt PIN. Trả mã khôi phục (chỉ hiện một lần). Đã có PIN thì từ chối.
pub fn setup(conn: &mut Connection, pin: &str) -> Result<String> {
    validate_pin(pin)?;
    let code = new_recovery_code();
    let (ph, rh) = (hash(pin)?, hash(&normalize_recovery(&code))?);
    let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let has_pin: Option<String> = tx
        .query_row("SELECT pin_hash FROM settings WHERE id = 1", [], |r| {
            r.get(0)
        })
        .optional()?
        .flatten();
    if has_pin.is_some() {
        return Err(CoreError::Conflict);
    }
    store_secrets(&tx, &ph, &rh)?;
    log(&tx, "app_lock.pin_set")?;
    tx.commit()?;
    Ok(code)
}

fn wait_after(failures: i64) -> Option<Duration> {
    if failures < FREE_ATTEMPTS {
        return None;
    }
    let exp = (failures - FREE_ATTEMPTS).min(10) as u32;
    Some(Duration::seconds(
        (BASE_WAIT_SECS * 2i64.pow(exp)).min(MAX_WAIT_SECS),
    ))
}

/// Kiểm một mã (PIN hoặc mã khôi phục) có tính lượt sai chung. `check` trả true nếu khớp.
fn guarded<T>(
    conn: &mut Connection,
    now: OffsetDateTime,
    check: impl FnOnce(&Row) -> bool,
    on_ok: impl FnOnce(&Connection) -> Result<T>,
) -> Result<Attempt<T>> {
    let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let r = row(&tx)?;
    if r.pin_hash.is_none() {
        return Err(CoreError::Invalid("chưa đặt mã PIN".into()));
    }
    if let Some(until) = active_block(&r, now) {
        return Ok(Attempt::Blocked { until });
    }
    let out = if check(&r) {
        tx.execute(
            "UPDATE settings SET unlock_failures = 0, unlock_blocked_until = NULL WHERE id = 1",
            [],
        )?;
        Attempt::Ok { value: on_ok(&tx)? }
    } else {
        let failures = r.failures + 1;
        let until = wait_after(failures).map(|d| to_iso(now + d));
        tx.execute(
            "UPDATE settings SET unlock_failures = ?1, unlock_blocked_until = ?2 WHERE id = 1",
            (failures, until.as_deref()),
        )?;
        Attempt::Wrong {
            attempts_left: (FREE_ATTEMPTS - failures).max(0),
            blocked_until: until,
        }
    };
    tx.commit()?;
    Ok(out)
}

pub fn verify_pin(conn: &mut Connection, pin: &str, now: OffsetDateTime) -> Result<Attempt<()>> {
    if pin.len() > PIN_MAX * 4 {
        return Err(CoreError::Invalid("mã PIN quá dài".into()));
    }
    guarded(
        conn,
        now,
        |r| r.pin_hash.as_deref().is_some_and(|h| matches(pin, h)),
        |_| Ok(()),
    )
}

/// Quên PIN: nhập mã khôi phục + PIN mới. Thành công thì trả mã khôi phục MỚI (mã cũ hết hiệu lực).
pub fn reset_with_recovery(
    conn: &mut Connection,
    code: &str,
    new_pin: &str,
    now: OffsetDateTime,
) -> Result<Attempt<String>> {
    validate_pin(new_pin)?;
    if code.len() > 64 {
        return Err(CoreError::Invalid("mã khôi phục quá dài".into()));
    }
    let normalized = normalize_recovery(code);
    let next = new_recovery_code();
    let (ph, rh) = (hash(new_pin)?, hash(&normalize_recovery(&next))?);
    guarded(
        conn,
        now,
        |r| {
            r.recovery_hash
                .as_deref()
                .is_some_and(|h| matches(&normalized, h))
        },
        |tx| {
            store_secrets(tx, &ph, &rh)?;
            log(tx, "app_lock.pin_reset_with_recovery")?;
            Ok(next)
        },
    )
}

/// Đổi PIN khi nhớ PIN cũ. Mã khôi phục giữ nguyên.
pub fn change_pin(
    conn: &mut Connection,
    current: &str,
    new_pin: &str,
    now: OffsetDateTime,
) -> Result<Attempt<()>> {
    validate_pin(new_pin)?;
    let ph = hash(new_pin)?;
    guarded(
        conn,
        now,
        |r| r.pin_hash.as_deref().is_some_and(|h| matches(current, h)),
        |tx| {
            tx.execute("UPDATE settings SET pin_hash = ?1 WHERE id = 1", [&ph])?;
            log(tx, "app_lock.pin_changed")
        },
    )
}

/// Làm mất mã khôi phục: nhập PIN để nhận mã mới (mã cũ hết hiệu lực).
pub fn new_recovery(
    conn: &mut Connection,
    pin: &str,
    now: OffsetDateTime,
) -> Result<Attempt<String>> {
    let next = new_recovery_code();
    let rh = hash(&normalize_recovery(&next))?;
    guarded(
        conn,
        now,
        |r| r.pin_hash.as_deref().is_some_and(|h| matches(pin, h)),
        |tx| {
            tx.execute("UPDATE settings SET recovery_hash = ?1 WHERE id = 1", [&rh])?;
            log(tx, "app_lock.recovery_regenerated")?;
            Ok(next)
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pin_rules() {
        assert!(validate_pin("482915").is_ok());
        assert!(validate_pin("48291573").is_ok());
        for bad in [
            "12345",
            "1234567890123",
            "48291a",
            "111111",
            "123456",
            "987654",
            "",
            "４８２９１５",
        ] {
            assert!(validate_pin(bad).is_err(), "{bad} phải bị từ chối");
        }
    }

    #[test]
    fn recovery_code_shape() {
        let c = new_recovery_code();
        assert_eq!(c.len(), 24);
        assert_eq!(c.matches('-').count(), 4);
        assert!(normalize_recovery(&c)
            .bytes()
            .all(|b| ALPHABET.contains(&b)));
        assert_ne!(c, new_recovery_code());
        assert_eq!(normalize_recovery(" ab0o-il1 "), "AB00111");
    }

    #[test]
    fn wait_grows_and_caps() {
        assert_eq!(wait_after(4), None);
        assert_eq!(wait_after(5), Some(Duration::seconds(30)));
        assert_eq!(wait_after(6), Some(Duration::seconds(60)));
        assert_eq!(wait_after(50), Some(Duration::seconds(3600)));
    }
}
