//! Đăng nhập Meta (Facebook + Instagram qua Facebook Login for Business; Instagram riêng qua Instagram Login,
//! không cần Page; Threads qua Threads Login) bằng
//! hàm đổi mã trên cloud (ADR-B-08, ARCHITECTURE mục 5). App Secret chỉ nằm ở hàm.
//!
//! Luồng: phần mềm sinh cặp khóa X25519 tạm và `nonce`, mở cổng loopback, đưa {cổng, khóa công khai, nonce}
//! vào `state`. Meta chuyển mã về hàm (HTTPS cố định); hàm đổi mã lấy token dài hạn, mã hóa bằng
//! `crypto_box` (X25519 + XSalsa20-Poly1305, tương thích tweetnacl `nacl.box`) tới khóa công khai tạm,
//! rồi chuyển trình duyệt về `http://127.0.0.1:<cổng>/cb?d=…`. Chỉ phần mềm đang chờ giải mã được.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use crypto_box::aead::Aead;
use crypto_box::{PublicKey, SalsaBox, SecretKey};
use rand_core::{OsRng, RngCore};
use serde::{Deserialize, Serialize};

use super::youtube::enc;
use crate::{CoreError, Result};

pub const GRAPH_VERSION: &str = "v27.0";

/// Cấu hình gắn lúc dựng (không bí mật): mã app Meta và cấu hình Facebook Login for Business (cho Facebook),
/// mã app Instagram (Instagram Login), mã app Threads, địa chỉ hàm đổi mã. Thiếu phần nào thì nền tảng đó
/// chưa kết nối được, các nền tảng khác vẫn dùng được.
#[derive(Debug, Clone, Default)]
pub struct MetaApp {
    pub app_id: Option<String>,
    pub login_config_id: Option<String>,
    pub instagram_app_id: Option<String>,
    /// Cấu hình Facebook Login for Business của "Instagram API with Unified Login" (app Meta mới từ 10/2026
    /// không còn Instagram Login). Dùng chung mã app Meta và đường chuyển về `/meta`.
    pub instagram_config_id: Option<String>,
    pub threads_app_id: Option<String>,
    pub exchange_url: String,
}

impl MetaApp {
    /// Facebook (và Instagram gắn Page) kết nối được.
    pub fn facebook_ready(&self) -> bool {
        self.app_id.is_some() && self.login_config_id.is_some()
    }
    /// Instagram kết nối riêng được (Instagram Login hoặc Unified Login), không cần Page.
    pub fn instagram_ready(&self) -> bool {
        self.instagram_app_id.is_some() || self.unified_ready()
    }
    /// Instagram qua Unified Login (cần mã app Meta và mã cấu hình Instagram).
    pub fn unified_ready(&self) -> bool {
        self.app_id.is_some() && self.instagram_config_id.is_some()
    }
    pub fn threads_ready(&self) -> bool {
        self.threads_app_id.is_some()
    }
    pub fn instagram_redirect(&self) -> String {
        format!("{}/instagram", self.exchange_url.trim_end_matches('/'))
    }
    pub fn meta_redirect(&self) -> String {
        format!("{}/meta", self.exchange_url.trim_end_matches('/'))
    }
    pub fn threads_redirect(&self) -> String {
        format!("{}/threads", self.exchange_url.trim_end_matches('/'))
    }
}

/// Phiên đăng nhập đang chờ. Khóa bí mật chỉ nằm trong bộ nhớ, hết phiên là bỏ.
pub struct Pending {
    secret: SecretKey,
    pub nonce: String,
    pub state: String,
}

#[derive(Serialize, Deserialize)]
struct StateBody {
    /// cổng loopback
    p: u16,
    /// khóa công khai tạm, base64url
    k: String,
    /// chuỗi ngẫu nhiên, phải trùng trong bản giải mã
    n: String,
}

pub fn begin(port: u16) -> Pending {
    let secret = SecretKey::generate(&mut OsRng);
    let mut n = [0u8; 16];
    OsRng.fill_bytes(&mut n);
    let nonce = URL_SAFE_NO_PAD.encode(n);
    let body = StateBody {
        p: port,
        k: URL_SAFE_NO_PAD.encode(secret.public_key().as_bytes()),
        n: nonce.clone(),
    };
    let state = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&body).expect("state luôn ra JSON"));
    Pending {
        secret,
        nonce,
        state,
    }
}

/// Trang đăng nhập Facebook Login for Business (quyền nằm trong cấu hình `config_id`).
pub fn facebook_auth_url(app: &MetaApp, p: &Pending) -> String {
    format!(
        "https://www.facebook.com/{GRAPH_VERSION}/dialog/oauth?client_id={}&redirect_uri={}&config_id={}&response_type=code&override_default_response_type=true&state={}",
        enc(app.app_id.as_deref().unwrap_or_default()),
        enc(&app.meta_redirect()),
        enc(app.login_config_id.as_deref().unwrap_or_default()),
        enc(&p.state)
    )
}

/// Trang đăng nhập Instagram API with Unified Login: cùng hộp thoại Facebook Login for Business nhưng cấu hình
/// riêng cho Instagram (token người dùng hệ thống, tài sản là tài khoản Instagram). Mã về `/meta` như Facebook.
pub fn unified_auth_url(app: &MetaApp, p: &Pending) -> String {
    format!(
        "https://www.facebook.com/{GRAPH_VERSION}/dialog/oauth?client_id={}&redirect_uri={}&config_id={}&response_type=code&override_default_response_type=true&state={}",
        enc(app.app_id.as_deref().unwrap_or_default()),
        enc(&app.meta_redirect()),
        enc(app.instagram_config_id.as_deref().unwrap_or_default()),
        enc(&p.state)
    )
}

/// Quyền đặt trong cấu hình Unified Login (để ghi vào tài khoản đã kết nối).
pub const UNIFIED_SCOPES: &str = "instagram_basic,instagram_content_publish";

pub const THREADS_SCOPES: &str = "threads_basic,threads_content_publish,threads_manage_replies";

pub const INSTAGRAM_SCOPES: &str = "instagram_business_basic,instagram_business_content_publish";

/// Trang đăng nhập Instagram (Instagram API with Instagram Login): tài khoản chuyên nghiệp, không cần Page.
pub fn instagram_auth_url(app: &MetaApp, p: &Pending) -> String {
    format!(
        "https://www.instagram.com/oauth/authorize?client_id={}&redirect_uri={}&scope={}&response_type=code&state={}",
        enc(app.instagram_app_id.as_deref().unwrap_or_default()),
        enc(&app.instagram_redirect()),
        enc(INSTAGRAM_SCOPES),
        enc(&p.state)
    )
}

pub fn threads_auth_url(app: &MetaApp, p: &Pending) -> String {
    format!(
        "https://threads.net/oauth/authorize?client_id={}&redirect_uri={}&scope={}&response_type=code&state={}",
        enc(app.threads_app_id.as_deref().unwrap_or_default()),
        enc(&app.threads_redirect()),
        enc(THREADS_SCOPES),
        enc(&p.state)
    )
}

/// Nội dung hàm gửi về (sau khi giải mã).
#[derive(Deserialize, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Delivered {
    /// Token người dùng dài hạn của Facebook (dùng để lấy token Page, không lưu).
    Meta { n: String, user_token: String },
    /// Token Threads dài hạn (60 ngày, tự gia hạn được không cần App Secret).
    Threads {
        n: String,
        user_id: String,
        token: String,
        expires_in: i64,
    },
    /// Token Instagram dài hạn (60 ngày, tự gia hạn được không cần App Secret).
    Instagram {
        n: String,
        user_id: String,
        token: String,
        expires_in: i64,
    },
    /// Người dùng hủy hoặc Meta báo lỗi.
    Error { n: String, message: String },
}

impl std::fmt::Debug for Delivered {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Delivered(đã che)")
    }
}

impl Delivered {
    fn nonce(&self) -> &str {
        match self {
            Delivered::Meta { n, .. }
            | Delivered::Threads { n, .. }
            | Delivered::Instagram { n, .. }
            | Delivered::Error { n, .. } => n,
        }
    }
}

/// Giải mã tham số `d` = base64url(khóa công khai tạm của hàm 32 byte | nonce 24 byte | bản mã).
pub fn open(p: &Pending, d: &str) -> Result<Delivered> {
    let bad = || CoreError::Invalid("dữ liệu đăng nhập không hợp lệ".into());
    let raw = URL_SAFE_NO_PAD.decode(d.trim()).map_err(|_| bad())?;
    if raw.len() < 32 + 24 + 16 {
        return Err(bad());
    }
    let their = PublicKey::from_slice(&raw[..32]).map_err(|_| bad())?;
    let nonce = crypto_box::Nonce::from_slice(&raw[32..56]);
    let plain = SalsaBox::new(&their, &p.secret)
        .decrypt(nonce, &raw[56..])
        .map_err(|_| bad())?;
    let out: Delivered = serde_json::from_slice(&plain).map_err(|_| bad())?;
    if out.nonce() != p.nonce {
        return Err(bad());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Giả lập hàm: mã hóa tới khóa công khai lấy từ `state`.
    fn seal(state: &str, body: &serde_json::Value) -> String {
        let s: StateBody = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(state).unwrap()).unwrap();
        let app_pk = PublicKey::from_slice(&URL_SAFE_NO_PAD.decode(&s.k).unwrap()).unwrap();
        let eph = SecretKey::generate(&mut OsRng);
        let mut nonce = [0u8; 24];
        OsRng.fill_bytes(&mut nonce);
        let ct = SalsaBox::new(&app_pk, &eph)
            .encrypt(
                crypto_box::Nonce::from_slice(&nonce),
                body.to_string().as_bytes(),
            )
            .unwrap();
        let mut out = eph.public_key().as_bytes().to_vec();
        out.extend_from_slice(&nonce);
        out.extend_from_slice(&ct);
        URL_SAFE_NO_PAD.encode(out)
    }

    #[test]
    fn round_trip_and_nonce_binding() {
        let p = begin(51234);
        let d = seal(
            &p.state,
            &serde_json::json!({"kind":"meta","n":p.nonce,"user_token":"EAAB"}),
        );
        assert!(
            matches!(open(&p, &d).unwrap(), Delivered::Meta { user_token, .. } if user_token == "EAAB")
        );
        let d = seal(
            &p.state,
            &serde_json::json!({"kind":"instagram","n":p.nonce,"user_id":"1789","token":"IGAA","expires_in":5183944}),
        );
        assert!(
            matches!(open(&p, &d).unwrap(), Delivered::Instagram { user_id, token, .. } if user_id == "1789" && token == "IGAA")
        );

        // Nonce khác (phiên khác) bị từ chối.
        let d = seal(
            &p.state,
            &serde_json::json!({"kind":"meta","n":"khac","user_token":"EAAB"}),
        );
        assert!(open(&p, &d).is_err());

        // Phiên khác (khóa khác) không giải mã được.
        let other = begin(51234);
        let d = seal(
            &other.state,
            &serde_json::json!({"kind":"meta","n":other.nonce,"user_token":"x"}),
        );
        assert!(open(&p, &d).is_err());

        // Sửa một byte bản mã bị từ chối.
        let d = seal(
            &p.state,
            &serde_json::json!({"kind":"meta","n":p.nonce,"user_token":"EAAB"}),
        );
        let mut raw = URL_SAFE_NO_PAD.decode(&d).unwrap();
        let last = raw.len() - 1;
        raw[last] ^= 1;
        assert!(open(&p, &URL_SAFE_NO_PAD.encode(raw)).is_err());
        assert!(open(&p, "rac").is_err());
    }

    /// Vector tạo bằng tweetnacl (thư viện hàm cloud dùng): bảo đảm hai bên tương thích.
    #[test]
    fn decrypts_tweetnacl_vector() {
        let p = Pending {
            secret: SecretKey::from_bytes([7u8; 32]),
            nonce: "vector-nonce-0001".into(),
            state: String::new(),
        };
        let d = "V9tLNZ8jrl4Ubk4lEgVnBHIlBjSMFQwUdT0Mkz0E1CEDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwOUcK24rAq-WFsDe2oPb9gpBWoSb4H1YmrKR2fm6xQXqoydQXE8MSLIrcZwT0o3x2go1UZQ9pHTofHJLkeAdYlPc_3Eiq4UkOwOciJFSMkRHvzi4D-T7eBiElBIECNbGMHa7Y7unmJpBCIvWA81Nxk";
        match open(&p, d).unwrap() {
            Delivered::Threads {
                user_id,
                token,
                expires_in,
                ..
            } => {
                assert_eq!(
                    (user_id.as_str(), token.as_str(), expires_in),
                    ("123", "THtok", 5183944)
                );
            }
            _ => panic!("sai loại"),
        }
    }

    #[test]
    fn state_carries_port_and_key_only() {
        let p = begin(40001);
        let s: StateBody =
            serde_json::from_slice(&URL_SAFE_NO_PAD.decode(&p.state).unwrap()).unwrap();
        assert_eq!(s.p, 40001);
        assert_eq!(URL_SAFE_NO_PAD.decode(&s.k).unwrap().len(), 32);
        let app = MetaApp {
            app_id: Some("123".into()),
            login_config_id: Some("456".into()),
            instagram_app_id: Some("321".into()),
            instagram_config_id: Some("654".into()),
            threads_app_id: Some("789".into()),
            exchange_url: "https://asia-southeast1-x.cloudfunctions.net/doima/".into(),
        };
        let un = unified_auth_url(&app, &p);
        assert!(un.starts_with("https://www.facebook.com/v27.0/dialog/oauth?client_id=123&"));
        assert!(un.contains("config_id=654"));
        assert!(un.contains("%2Fdoima%2Fmeta"));
        let u = facebook_auth_url(&app, &p);
        assert!(u.contains("config_id=456"));
        assert!(u.contains(
            "redirect_uri=https%3A%2F%2Fasia-southeast1-x.cloudfunctions.net%2Fdoima%2Fmeta"
        ));
        assert!(
            threads_auth_url(&app, &p).contains("scope=threads_basic%2Cthreads_content_publish")
        );
        let ig = instagram_auth_url(&app, &p);
        assert!(ig.starts_with("https://www.instagram.com/oauth/authorize?client_id=321&"));
        assert!(ig.contains(
            "redirect_uri=https%3A%2F%2Fasia-southeast1-x.cloudfunctions.net%2Fdoima%2Finstagram"
        ));
        assert!(ig.contains("scope=instagram_business_basic%2Cinstagram_business_content_publish"));
        let only_ig = MetaApp {
            instagram_app_id: Some("321".into()),
            exchange_url: "https://x".into(),
            ..Default::default()
        };
        assert!(only_ig.instagram_ready() && !only_ig.facebook_ready() && !only_ig.threads_ready());
        // Unified Login: cần cả mã app Meta và mã cấu hình Instagram; không có cấu hình Facebook vẫn được.
        let unified = MetaApp {
            app_id: Some("123".into()),
            instagram_config_id: Some("654".into()),
            exchange_url: "https://x".into(),
            ..Default::default()
        };
        assert!(unified.unified_ready() && unified.instagram_ready() && !unified.facebook_ready());
        let half = MetaApp {
            instagram_config_id: Some("654".into()),
            exchange_url: "https://x".into(),
            ..Default::default()
        };
        assert!(!half.instagram_ready());
        assert!(!format!(
            "{:?}",
            Delivered::Meta {
                n: "a".into(),
                user_token: "SECRET".into()
            }
        )
        .contains("SECRET"));
    }
}
