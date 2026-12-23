//! Chạy scheduler trên luồng nền và các luồng đăng nhập (loopback). Nghiệp vụ ở `ai_ops_core`.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ai_ops_core::compat::Platform;
use ai_ops_core::db::Connection;
use ai_ops_core::platforms::gdrive;
use ai_ops_core::platforms::meta::{self, Facebook, Instagram, PageChoice, StoredToken, Threads};
use ai_ops_core::platforms::meta_login::{self, Delivered, MetaApp};
use ai_ops_core::platforms::youtube::{self, ClientApp, YouTube};
use ai_ops_core::platforms::{Publisher, SecretStore};
use ai_ops_core::{accounts, scheduler};

/// Mã ứng dụng Google gắn lúc dựng (GitHub Secrets GOOGLE_CLIENT_ID / GOOGLE_CLIENT_SECRET).
pub fn google_app() -> Option<ClientApp> {
    let id = option_env!("CP_GOOGLE_CLIENT_ID")?.trim();
    let secret = option_env!("CP_GOOGLE_CLIENT_SECRET")?.trim();
    (!id.is_empty() && !secret.is_empty()).then(|| ClientApp {
        id: id.into(),
        secret: secret.into(),
    })
}

/// Cấu hình Meta gắn lúc dựng (GitHub Secrets EXCHANGE_URL bắt buộc; META_APP_ID + META_LOGIN_CONFIG_ID cho
/// Facebook, INSTAGRAM_APP_ID cho Instagram riêng, THREADS_APP_ID cho Threads: có phần nào bật phần đó).
/// Không có App Secret: nó chỉ nằm ở hàm đổi mã trên cloud.
pub fn meta_app() -> Option<MetaApp> {
    let get =
        |v: Option<&'static str>| v.map(str::trim).filter(|x| !x.is_empty()).map(String::from);
    let exchange_url = get(option_env!("CP_EXCHANGE_URL"))?;
    if !exchange_url.starts_with("https://") {
        return None;
    }
    Some(MetaApp {
        app_id: get(option_env!("CP_META_APP_ID")),
        login_config_id: get(option_env!("CP_META_LOGIN_CONFIG_ID")),
        instagram_app_id: get(option_env!("CP_INSTAGRAM_APP_ID")),
        instagram_config_id: get(option_env!("CP_INSTAGRAM_CONFIG_ID")),
        threads_app_id: get(option_env!("CP_THREADS_APP_ID")),
        exchange_url,
    })
}

/// Nền tảng Meta nào kết nối được với bản dựng này.
pub struct MetaReady {
    pub facebook: bool,
    pub instagram: bool,
    pub threads: bool,
}

pub fn meta_ready() -> MetaReady {
    let m = meta_app();
    let f = |g: fn(&MetaApp) -> bool| m.as_ref().is_some_and(g);
    MetaReady {
        facebook: f(MetaApp::facebook_ready),
        instagram: f(MetaApp::facebook_ready) || f(MetaApp::instagram_ready),
        threads: f(MetaApp::threads_ready),
    }
}

/// Mở phần mềm: gỡ target kẹt, rồi mỗi 20 giây kiểm bài đến giờ. Đăng xong một bài thì kiểm ngay bài kế.
pub fn spawn_scheduler(db: Arc<Mutex<Connection>>, store: Arc<dyn SecretStore>) {
    std::thread::spawn(move || {
        if let Ok(mut conn) = db.lock() {
            match scheduler::recover_interrupted(&mut conn) {
                Ok(0) => {}
                Ok(n) => eprintln!("đã gỡ {n} bài kẹt ở trạng thái đang đăng"),
                Err(e) => eprintln!("không gỡ được bài kẹt: {e}"),
            }
        }
        let yt: Option<Arc<dyn Publisher>> = google_app().map(|app| {
            Arc::new(YouTube {
                app,
                store: store.clone(),
            }) as Arc<dyn Publisher>
        });
        let fb: Arc<dyn Publisher> = Arc::new(Facebook {
            store: store.clone(),
        });
        let ig: Arc<dyn Publisher> = Arc::new(Instagram {
            store: store.clone(),
            exchange_url: meta_app().map(|m| m.exchange_url),
        });
        let th: Option<Arc<dyn Publisher>> = meta_app().map(|m| {
            Arc::new(Threads {
                store: store.clone(),
                exchange_url: m.exchange_url,
            }) as Arc<dyn Publisher>
        });
        let pick = move |platform: &str| match platform {
            "youtube" => yt.clone(),
            "facebook" => Some(fb.clone()),
            "instagram" => Some(ig.clone()),
            "threads" => th.clone(),
            _ => None,
        };
        // 0.0.32: mỗi nền tảng một luồng, đăng song song (trước đây lần lượt, 4 nền tảng mất 5–10 phút).
        let pick = Arc::new(pick);
        let workers: Vec<_> = ["facebook", "instagram", "threads", "youtube"]
            .into_iter()
            .map(|platform| {
                let db = db.clone();
                let pick = pick.clone();
                std::thread::spawn(move || loop {
                    let now = time::OffsetDateTime::now_utc();
                    match scheduler::run_once_on(&db, now, Some(platform), &*pick, &|n| {
                        std::thread::sleep(Duration::from_secs(5 * n as u64))
                    }) {
                        Ok(Some(o)) => {
                            eprintln!(
                                "đăng xong lượt {platform}: {} → {:?}",
                                o.target_id, o.status
                            )
                        }
                        Ok(None) => std::thread::sleep(Duration::from_secs(20)),
                        Err(e) => {
                            eprintln!("lượt đăng {platform} lỗi: {e}");
                            std::thread::sleep(Duration::from_secs(20));
                        }
                    }
                })
            })
            .collect();
        for w in workers {
            let _ = w.join();
        }
    });
}

fn page(title: &str, text: &str) -> String {
    format!(
        "<!doctype html><meta charset=utf-8><title>Content Publisher</title><body style=\"font-family:sans-serif;padding:40px\"><h2>{title}</h2><p>{text}</p>"
    )
}

pub(crate) fn query_param(query: &str, name: &str) -> Option<String> {
    query.split('&').find_map(|kv| {
        let (k, v) = kv.split_once('=')?;
        (k == name).then(|| percent_decode(v))
    })
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() => {
                let hex = std::str::from_utf8(&b[i + 1..i + 3])
                    .ok()
                    .and_then(|h| u8::from_str_radix(h, 16).ok());
                match hex {
                    Some(v) => {
                        out.push(v);
                        i += 3;
                        continue;
                    }
                    None => out.push(b'%'),
                }
            }
            b'+' => out.push(b' '),
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Mở trang đăng nhập rồi chờ trình duyệt quay về `http://127.0.0.1:<cổng><path>?…` (tối đa 5 phút).
/// `handle(query)` trả (kết quả, tiêu đề trang, lời nhắn trang). Yêu cầu khác đường dẫn (favicon…) bị bỏ qua.
pub(crate) fn wait_callback<T>(
    listener: TcpListener,
    path: &str,
    auth_url: &str,
    mut handle: impl FnMut(&str) -> (Result<T, String>, &'static str, &'static str),
) -> Result<T, String> {
    open::that_detached(auth_url).map_err(|_| "Không mở được trình duyệt.".to_string())?;
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let deadline = Instant::now() + Duration::from_secs(300);
    let prefix = format!("{path}?");
    loop {
        if Instant::now() > deadline {
            return Err("Hết 5 phút chờ đăng nhập. Bấm Kết nối để thử lại.".into());
        }
        let (mut stream, _) = match listener.accept() {
            Ok(s) => s,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(200));
                continue;
            }
            Err(e) => return Err(format!("Lỗi cổng đăng nhập: {e}")),
        };
        let _ = stream.set_nonblocking(false);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
        let mut line = String::new();
        let _ = BufReader::new(&stream).read_line(&mut line);
        let target = line.split_whitespace().nth(1).unwrap_or("");
        let Some(query) = target.strip_prefix(&prefix) else {
            let _ = stream.write_all(
                b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
            continue;
        };
        let (result, title, text) = handle(query);
        let html = page(title, text);
        let _ = stream.write_all(
            format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{html}",
                html.len()
            )
            .as_bytes(),
        );
        return result;
    }
}

pub(crate) const OK_TITLE: &str = "Đã kết nối";
pub(crate) const OK_TEXT: &str = "Bạn có thể đóng trang này và quay lại Content Publisher.";
pub(crate) const FAIL_TITLE: &str = "Chưa kết nối được";
pub(crate) const FAIL_TEXT: &str = "Quay lại Content Publisher để xem lý do và thử lại.";

pub(crate) fn bind() -> Result<(TcpListener, u16), String> {
    let l = TcpListener::bind("127.0.0.1:0")
        .map_err(|e| format!("Không mở được cổng đăng nhập: {e}"))?;
    let port = l.local_addr().map_err(|e| e.to_string())?.port();
    Ok((l, port))
}

struct NewAccount<'a> {
    platform: Platform,
    external_id: &'a str,
    name: &'a str,
    secret_json: &'a str,
    scopes: &'a [String],
    expires_at: Option<&'a str>,
    /// Tài khoản cá nhân đã đăng nhập (tên Facebook); None nếu chính là tài khoản đăng.
    login_name: Option<&'a str>,
}

fn save_account(
    db: &Mutex<Connection>,
    store: &dyn SecretStore,
    a: NewAccount<'_>,
) -> Result<accounts::Account, String> {
    let key = format!(
        "content-publisher/{}/{}",
        a.platform.as_str(),
        a.external_id
    );
    store.set(&key, a.secret_json).map_err(|e| e.to_string())?;
    let (acc, replaced) = {
        let mut conn = db
            .lock()
            .map_err(|_| "Cơ sở dữ liệu bị khóa.".to_string())?;
        let acc = accounts::upsert(
            &conn,
            a.platform,
            a.external_id,
            a.name,
            &key,
            a.scopes,
            a.expires_at,
        )
        .map_err(|e| e.to_string())?;
        accounts::set_login_name(&conn, &acc.id, a.login_name).map_err(|e| e.to_string())?;
        let acc = accounts::Account {
            login_name: a.login_name.map(String::from),
            ..acc
        };
        // Đổi tài khoản: tắt tài khoản cũ cùng nền tảng, chuyển bài đã lên lịch sang tài khoản mới.
        let replaced = accounts::replace_others(&mut conn, &acc.id).map_err(|e| e.to_string())?;
        (acc, replaced)
    };
    for old in &replaced.credential_keys {
        // Token cũ không còn dùng; xóa lỗi thì chỉ còn sót trong kho bí mật của Windows, không ảnh hưởng đăng bài.
        let _ = store.delete(old);
    }
    Ok(acc)
}

/// Kết nối YouTube: PKCE + loopback, đổi mã ngay trên máy (Google cho phép với app loại Desktop).
pub fn connect_youtube(
    db: &Mutex<Connection>,
    store: &dyn SecretStore,
) -> Result<accounts::Account, String> {
    let app =
        google_app().ok_or("Bản này chưa gắn mã ứng dụng Google. Báo người quản trị phần mềm.")?;
    let (listener, port) = bind()?;
    let redirect = format!("http://127.0.0.1:{port}/");
    let (verifier, challenge) = youtube::pkce();
    let state = youtube::new_state();
    let url = youtube::auth_url(&app, &redirect, &challenge, &state);
    let code = wait_callback(listener, "/", &url, |q| {
        if query_param(q, "state").as_deref() != Some(state.as_str()) {
            return (
                Err("Phiên đăng nhập không khớp. Bấm Kết nối YouTube để thử lại.".into()),
                FAIL_TITLE,
                FAIL_TEXT,
            );
        }
        match query_param(q, "code") {
            Some(c) => (Ok(c), OK_TITLE, OK_TEXT),
            None => (
                Err("Bạn đã hủy hoặc chưa cho phép quyền YouTube.".into()),
                FAIL_TITLE,
                FAIL_TEXT,
            ),
        }
    })?;
    let agent = youtube::agent(None);
    let tokens =
        youtube::exchange_code(&agent, &app, &code, &verifier, &redirect).map_err(|e| e.message)?;
    let (channel_id, channel_name) =
        youtube::my_channel(&agent, &tokens.access_token).map_err(|e| e.message)?;
    let json = serde_json::to_string(&tokens).map_err(|e| e.to_string())?;
    let scopes: Vec<String> = youtube::SCOPES.split(' ').map(String::from).collect();
    save_account(
        db,
        store,
        NewAccount {
            platform: Platform::Youtube,
            external_id: &channel_id,
            name: &channel_name,
            secret_json: &json,
            scopes: &scopes,
            expires_at: None,
            login_name: None,
        },
    )
}

/// Đăng nhập Google cho Nguồn nội dung (quyền chỉ đọc Drive): PKCE + loopback như YouTube. Lưu token và
/// email vào kho bí mật, trả email để hiện.
pub fn connect_google_drive(store: &dyn SecretStore) -> Result<String, String> {
    let app =
        google_app().ok_or("Bản này chưa gắn mã ứng dụng Google. Báo người quản trị phần mềm.")?;
    let (listener, port) = bind()?;
    let redirect = format!("http://127.0.0.1:{port}/");
    let (verifier, challenge) = youtube::pkce();
    let state = youtube::new_state();
    let url = youtube::auth_url_scoped(&app, &redirect, &challenge, &state, gdrive::LOGIN_SCOPE);
    let code = wait_callback(listener, "/", &url, |q| {
        if query_param(q, "state").as_deref() != Some(state.as_str()) {
            return (
                Err("Phiên đăng nhập không khớp. Bấm Đăng nhập Google để thử lại.".into()),
                FAIL_TITLE,
                FAIL_TEXT,
            );
        }
        match query_param(q, "code") {
            Some(c) => (Ok(c), OK_TITLE, OK_TEXT),
            None => (
                Err("Bạn đã hủy hoặc chưa cho phép quyền xem Google Drive.".into()),
                FAIL_TITLE,
                FAIL_TEXT,
            ),
        }
    })?;
    let agent = youtube::agent(None);
    let tokens =
        youtube::exchange_code(&agent, &app, &code, &verifier, &redirect).map_err(|e| e.message)?;
    let email = gdrive::my_email(&tokens.access_token).map_err(|e| e.to_string())?;
    let login = gdrive::DriveLogin {
        tokens,
        email: email.clone(),
    };
    let json = serde_json::to_string(&login).map_err(|e| e.to_string())?;
    store
        .set(gdrive::LOGIN_SECRET, &json)
        .map_err(|e| e.to_string())?;
    Ok(email)
}

#[derive(Clone, Copy)]
enum MetaLogin {
    Facebook,
    Instagram,
    /// Instagram API with Unified Login (app Meta mới).
    Unified,
    Threads,
}

/// Đăng nhập Meta qua hàm đổi mã; trả token đã giải mã (chỉ trong bộ nhớ).
fn meta_round_trip(which: MetaLogin) -> Result<Delivered, String> {
    let not_ready =
        "Chưa thiết lập Meta App cho phần mềm (hướng dẫn phần 5). Báo người quản trị phần mềm.";
    let app = meta_app().ok_or(not_ready)?;
    let ready = match which {
        MetaLogin::Facebook => app.facebook_ready(),
        MetaLogin::Instagram => app.instagram_app_id.is_some(),
        MetaLogin::Unified => app.unified_ready(),
        MetaLogin::Threads => app.threads_ready(),
    };
    if !ready {
        return Err(not_ready.into());
    }
    let (listener, port) = bind()?;
    let pending = meta_login::begin(port);
    let url = match which {
        MetaLogin::Facebook => meta_login::facebook_auth_url(&app, &pending),
        MetaLogin::Instagram => meta_login::instagram_auth_url(&app, &pending),
        MetaLogin::Unified => meta_login::unified_auth_url(&app, &pending),
        MetaLogin::Threads => meta_login::threads_auth_url(&app, &pending),
    };
    let delivered = wait_callback(listener, "/cb", &url, |q| match query_param(q, "d") {
        None => (
            Err("Không nhận được kết quả đăng nhập.".into()),
            FAIL_TITLE,
            FAIL_TEXT,
        ),
        Some(d) => match meta_login::open(&pending, &d) {
            Ok(Delivered::Error { message, .. }) => (Err(message), FAIL_TITLE, FAIL_TEXT),
            Ok(x) => (Ok(x), OK_TITLE, OK_TEXT),
            Err(_) => (
                Err("Kết quả đăng nhập không hợp lệ. Thử lại.".into()),
                FAIL_TITLE,
                FAIL_TEXT,
            ),
        },
    })?;
    Ok(delivered)
}

/// Facebook + Instagram: đăng nhập, trả danh sách Page (kèm Instagram gắn với Page) để người dùng chọn.
/// Token Page giữ trong bộ nhớ của vỏ, không gửi lên giao diện.
pub fn connect_meta() -> Result<Vec<PageChoice>, String> {
    match meta_round_trip(MetaLogin::Facebook)? {
        Delivered::Meta { user_token, .. } => {
            let mut pages = meta::pages(&user_token).map_err(|e| e.message)?;
            let who = meta::user_name(&user_token);
            for p in &mut pages {
                p.login_name = who.clone();
            }
            if pages.is_empty() {
                return Err(
                    "Tài khoản Facebook này không quản lý Page nào, hoặc chưa cho phép quyền Page."
                        .into(),
                );
            }
            Ok(pages)
        }
        _ => Err("Kết quả đăng nhập không đúng loại.".into()),
    }
}

/// Lưu Page đã chọn (và Instagram gắn với Page nếu có).
pub fn save_page(
    db: &Mutex<Connection>,
    store: &dyn SecretStore,
    p: &PageChoice,
) -> Result<Vec<accounts::Account>, String> {
    let json = serde_json::to_string(&StoredToken {
        token: p.page_token.clone(),
        expires_at: None,
        instagram_login: false,
    })
    .map_err(|e| e.to_string())?;
    let mut out = vec![save_account(
        db,
        store,
        NewAccount {
            platform: Platform::Facebook,
            external_id: &p.page_id,
            name: &p.page_name,
            secret_json: &json,
            scopes: &[],
            expires_at: None,
            login_name: p.login_name.as_deref(),
        },
    )?];
    if let Some(ig) = &p.instagram_id {
        let name = p
            .instagram_username
            .clone()
            .map(|u| format!("@{u}"))
            .unwrap_or_else(|| "Instagram".into());
        out.push(save_account(
            db,
            store,
            NewAccount {
                platform: Platform::Instagram,
                external_id: ig,
                name: &name,
                secret_json: &json,
                scopes: &[],
                expires_at: None,
                login_name: p.login_name.as_deref(),
            },
        )?);
    }
    Ok(out)
}

pub fn connect_threads(
    db: &Mutex<Connection>,
    store: &dyn SecretStore,
) -> Result<accounts::Account, String> {
    match meta_round_trip(MetaLogin::Threads)? {
        Delivered::Threads {
            token, expires_in, ..
        } => {
            let (id, username) = meta::threads_me(&token).map_err(|e| e.message)?;
            let now = time::OffsetDateTime::now_utc();
            let exp = now + time::Duration::seconds(expires_in.max(0));
            let json = serde_json::to_string(&StoredToken {
                token,
                expires_at: Some(exp.unix_timestamp()),
                instagram_login: false,
            })
            .map_err(|e| e.to_string())?;
            let scopes: Vec<String> = meta_login::THREADS_SCOPES
                .split(',')
                .map(String::from)
                .collect();
            save_account(
                db,
                store,
                NewAccount {
                    platform: Platform::Threads,
                    external_id: &id,
                    name: &format!("@{username}"),
                    secret_json: &json,
                    scopes: &scopes,
                    expires_at: Some(&ai_ops_core::clock::to_iso(exp)),
                    login_name: None,
                },
            )
        }
        _ => Err("Kết quả đăng nhập không đúng loại.".into()),
    }
}

/// Instagram riêng (Instagram Login): tài khoản chuyên nghiệp, không cần Facebook Page.
pub fn connect_instagram(
    db: &Mutex<Connection>,
    store: &dyn SecretStore,
) -> Result<accounts::Account, String> {
    // App Meta mới (từ 10/2026) không còn Instagram Login: có mã cấu hình Unified Login thì dùng nó trước.
    if meta_app().is_some_and(|m| m.unified_ready()) {
        return connect_instagram_unified(db, store);
    }
    match meta_round_trip(MetaLogin::Instagram)? {
        Delivered::Instagram {
            token, expires_in, ..
        } => {
            let (id, username) = meta::instagram_me(&token).map_err(|e| e.message)?;
            if id.is_empty() {
                return Err(
                    "Instagram không trả mã tài khoản. Tài khoản cần là tài khoản chuyên nghiệp (Business hoặc Creator)."
                        .into(),
                );
            }
            let now = time::OffsetDateTime::now_utc();
            let exp = now + time::Duration::seconds(expires_in.max(0));
            let json = serde_json::to_string(&StoredToken {
                token,
                expires_at: Some(exp.unix_timestamp()),
                instagram_login: true,
            })
            .map_err(|e| e.to_string())?;
            let scopes: Vec<String> = meta_login::INSTAGRAM_SCOPES
                .split(',')
                .map(String::from)
                .collect();
            save_account(
                db,
                store,
                NewAccount {
                    platform: Platform::Instagram,
                    external_id: &id,
                    name: &format!("@{username}"),
                    secret_json: &json,
                    scopes: &scopes,
                    expires_at: Some(&ai_ops_core::clock::to_iso(exp)),
                    login_name: None,
                },
            )
        }
        _ => Err("Kết quả đăng nhập không đúng loại.".into()),
    }
}

/// Instagram qua Unified Login: token người dùng hệ thống (không hết hạn), đăng qua graph.facebook.com như
/// Instagram gắn Page. Người dùng chọn tài khoản Instagram ngay trong hộp thoại của Meta; lấy tài khoản đầu tiên.
fn connect_instagram_unified(
    db: &Mutex<Connection>,
    store: &dyn SecretStore,
) -> Result<accounts::Account, String> {
    match meta_round_trip(MetaLogin::Unified)? {
        Delivered::Meta { user_token, .. } => {
            let found = meta::assigned_instagram_accounts(&user_token).map_err(|e| e.message)?;
            let who = meta::user_name(&user_token);
            let Some((id, username)) = found.into_iter().next() else {
                return Err(
                    "Meta không cấp tài khoản Instagram nào. Kết nối lại và tích chọn tài khoản Instagram ở bước chọn tài sản; tài khoản cần là tài khoản chuyên nghiệp."
                        .into(),
                );
            };
            let json = serde_json::to_string(&StoredToken {
                token: user_token,
                expires_at: None,
                instagram_login: false,
            })
            .map_err(|e| e.to_string())?;
            let scopes: Vec<String> = meta_login::UNIFIED_SCOPES
                .split(',')
                .map(String::from)
                .collect();
            let name = if username.is_empty() {
                "Instagram".to_string()
            } else {
                format!("@{username}")
            };
            save_account(
                db,
                store,
                NewAccount {
                    platform: Platform::Instagram,
                    external_id: &id,
                    name: &name,
                    secret_json: &json,
                    scopes: &scopes,
                    expires_at: None,
                    login_name: who.as_deref(),
                },
            )
        }
        _ => Err("Kết quả đăng nhập không đúng loại.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_query() {
        assert_eq!(
            query_param("state=a%2Fb&code=4%2F0Ab+c", "code").as_deref(),
            Some("4/0Ab c")
        );
        assert_eq!(query_param("error=access_denied", "code"), None);
        assert_eq!(percent_decode("100%"), "100%");
        assert_eq!(percent_decode("%zz"), "%zz");
    }
}
