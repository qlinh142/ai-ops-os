//! Chạy scheduler trên luồng nền và luồng đăng nhập YouTube (loopback). Nghiệp vụ ở `ai_ops_core`.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ai_ops_core::compat::Platform;
use ai_ops_core::db::Connection;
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
        let pick = move |platform: &str| match platform {
            "youtube" => yt.clone(),
            _ => None,
        };
        loop {
            let now = time::OffsetDateTime::now_utc();
            match scheduler::run_once(&db, now, &pick, &|n| {
                std::thread::sleep(Duration::from_secs(5 * n as u64))
            }) {
                Ok(Some(o)) => eprintln!("đăng xong lượt: {} → {:?}", o.target_id, o.status),
                Ok(None) => std::thread::sleep(Duration::from_secs(20)),
                Err(e) => {
                    eprintln!("lượt đăng lỗi: {e}");
                    std::thread::sleep(Duration::from_secs(20));
                }
            }
        }
    });
}

const PAGE_OK: &str = "<!doctype html><meta charset=utf-8><title>Content Publisher</title><body style=\"font-family:sans-serif;padding:40px\"><h2>Đã kết nối YouTube</h2><p>Bạn có thể đóng trang này và quay lại Content Publisher.</p>";
const PAGE_FAIL: &str = "<!doctype html><meta charset=utf-8><title>Content Publisher</title><body style=\"font-family:sans-serif;padding:40px\"><h2>Chưa kết nối được</h2><p>Quay lại Content Publisher để thử lại.</p>";

fn query_param(query: &str, name: &str) -> Option<String> {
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

/// Kết nối YouTube: mở trang đăng nhập Google trên trình duyệt, chờ Google chuyển về cổng loopback
/// (tối đa 5 phút), đổi mã lấy token, cất token vào kho bí mật, lưu tài khoản. Chạy trên luồng chặn.
pub fn connect_youtube(
    db: &Mutex<Connection>,
    store: &dyn SecretStore,
) -> Result<accounts::Account, String> {
    let app =
        google_app().ok_or("Bản này chưa gắn mã ứng dụng Google. Cài bản phát hành mới nhất.")?;
    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|e| format!("Không mở được cổng đăng nhập: {e}"))?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let redirect = format!("http://127.0.0.1:{port}/");
    let (verifier, challenge) = youtube::pkce();
    let state = youtube::new_state();
    open::that_detached(youtube::auth_url(&app, &redirect, &challenge, &state))
        .map_err(|_| "Không mở được trình duyệt.".to_string())?;

    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let deadline = Instant::now() + Duration::from_secs(300);
    let code = loop {
        if Instant::now() > deadline {
            return Err("Hết 5 phút chờ đăng nhập. Bấm Kết nối YouTube để thử lại.".into());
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
        // "GET /?state=..&code=.. HTTP/1.1"; yêu cầu khác (favicon...) thì bỏ qua.
        let path = line.split_whitespace().nth(1).unwrap_or("");
        let Some(query) = path.strip_prefix("/?") else {
            let _ = stream.write_all(
                b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
            continue;
        };
        let ok = query_param(query, "state").as_deref() == Some(state.as_str());
        let code = query_param(query, "code").filter(|_| ok);
        let page = if code.is_some() { PAGE_OK } else { PAGE_FAIL };
        let _ = stream.write_all(
            format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}",
                page.len()
            )
            .as_bytes(),
        );
        if !ok {
            return Err("Phiên đăng nhập không khớp. Bấm Kết nối YouTube để thử lại.".into());
        }
        match code {
            Some(c) => break c,
            None => return Err("Bạn đã hủy hoặc chưa cho phép quyền YouTube.".into()),
        }
    };

    let agent = youtube::agent(None);
    let tokens =
        youtube::exchange_code(&agent, &app, &code, &verifier, &redirect).map_err(|e| e.message)?;
    let (channel_id, channel_name) =
        youtube::my_channel(&agent, &tokens.access_token).map_err(|e| e.message)?;
    let key = format!("content-publisher/youtube/{channel_id}");
    let json = serde_json::to_string(&tokens).map_err(|e| e.to_string())?;
    store.set(&key, &json).map_err(|e| e.to_string())?;
    let conn = db
        .lock()
        .map_err(|_| "Cơ sở dữ liệu bị khóa.".to_string())?;
    accounts::upsert(
        &conn,
        Platform::Youtube,
        &channel_id,
        &channel_name,
        &key,
        &youtube::SCOPES
            .split(' ')
            .map(String::from)
            .collect::<Vec<_>>(),
        None,
    )
    .map_err(|e| e.to_string())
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
