//! Lệnh Tauri cho đồng bộ Google Drive (0.0.7). Từ 0.0.36 đọc bằng đăng nhập Google (quyền chỉ đọc
//! Drive); khóa API vẫn dùng được nếu chưa đăng nhập. Token và khóa chỉ ở kho bí mật của máy, không lệnh nào
//! trả lại chúng (chỉ báo đã có hay chưa, và email đã đăng nhập).

use std::sync::atomic::Ordering;
use std::sync::Arc;

use ai_ops_core::drive_sync::{self, DriveSource, Stop, SyncProgress, SyncReport};
use ai_ops_core::platforms::gdrive::{Auth, DriveLogin, API_KEY_SECRET, LOGIN_SECRET};
use ai_ops_core::platforms::SecretStore;
use serde::Serialize;
use tauri::{Manager, State};

use crate::commands::{lock, require_unlocked, CmdResult, CommandError};
use crate::AppState;

#[derive(Serialize)]
pub struct DriveView {
    #[serde(flatten)]
    source: DriveSource,
    has_api_key: bool,
    /// Email Google đã đăng nhập cho Nguồn nội dung, nếu có.
    google_email: Option<String>,
    running: bool,
    /// Thư mục trên máy chứa video tải về.
    download_dir: String,
    /// Người dùng đã tự chọn thư mục (không phải mặc định).
    custom_download_dir: bool,
    /// Chế độ tự động theo cột Trạng thái đang bật.
    sheet_auto: bool,
}

/// Thư mục chứa video tải về: thư mục người dùng chọn, nếu không thì Videos\Content Publisher - Drive.
fn download_dir(
    app: &tauri::AppHandle,
    state: &State<'_, AppState>,
) -> CmdResult<std::path::PathBuf> {
    if let Some(dir) = drive_sync::download_dir(&*lock(state)?)? {
        return Ok(dir.into());
    }
    Ok(default_download_dir(app, state))
}

fn default_download_dir(app: &tauri::AppHandle, state: &AppState) -> std::path::PathBuf {
    app.path()
        .video_dir()
        .map(|d| d.join("Content Publisher - Drive"))
        .unwrap_or_else(|_| state.data_dir.join("video-drive"))
}

#[tauri::command]
pub fn drive_get(app: tauri::AppHandle, state: State<'_, AppState>) -> CmdResult<DriveView> {
    require_unlocked(&state)?;
    // Đọc mọi thứ trong DB dưới một lần khóa, trong câu lệnh riêng. Hai `lock()` tạm trong cùng một câu
    // lệnh giữ khóa tới hết câu lệnh, lần thứ hai chờ mãi (bản 0.0.38 bị treo vì vậy).
    let (source, custom_download_dir, sheet_auto) = {
        let conn = lock(&state)?;
        (
            drive_sync::source(&conn)?,
            drive_sync::download_dir(&conn)?.is_some(),
            ai_ops_core::sheet_auto::enabled(&conn)?,
        )
    };
    let download_dir = download_dir(&app, &state)?.to_string_lossy().into_owned();
    Ok(DriveView {
        source,
        has_api_key: state.secrets.get(API_KEY_SECRET)?.is_some(),
        google_email: stored_login(state.secrets.as_ref()).map(|l| l.email),
        running: state.drive_running.load(Ordering::SeqCst),
        download_dir,
        custom_download_dir,
        sheet_auto,
    })
}

/// Đổi thư mục chứa video tải từ Drive. Chuỗi rỗng = về mặc định. Không đổi khi đang đồng bộ.
#[tauri::command]
pub fn drive_set_download_dir(state: State<'_, AppState>, path: String) -> CmdResult<()> {
    require_unlocked(&state)?;
    if path.len() > 1024 {
        return Err(CommandError("Đường dẫn quá dài.".into()));
    }
    if state.drive_running.load(Ordering::SeqCst) {
        return Err(CommandError(
            "Đang đồng bộ, chờ lần này xong rồi đổi thư mục.".into(),
        ));
    }
    drive_sync::set_download_dir(&*lock(&state)?, &path)?;
    Ok(())
}

fn stored_login(store: &dyn SecretStore) -> Option<DriveLogin> {
    let json = store.get(LOGIN_SECRET).ok()??;
    serde_json::from_str(&json).ok()
}

/// Đăng nhập Google để đọc Sheet và Drive (mở trình duyệt, chờ tối đa 5 phút). Trả email đã đăng nhập.
#[tauri::command]
pub async fn drive_google_login(state: State<'_, AppState>) -> CmdResult<String> {
    require_unlocked(&state)?;
    let secrets = state.secrets.clone();
    tauri::async_runtime::spawn_blocking(move || {
        crate::publishing::connect_google_drive(secrets.as_ref())
    })
    .await
    .map_err(|_| CommandError("Thao tác bị gián đoạn. Thử lại.".into()))?
    .map_err(CommandError)
}

/// Đăng xuất Google khỏi Nguồn nội dung (xóa token trên máy).
#[tauri::command]
pub fn drive_google_logout(state: State<'_, AppState>) -> CmdResult<()> {
    require_unlocked(&state)?;
    state.secrets.delete(LOGIN_SECRET)?;
    Ok(())
}

/// Cách xác thực cho lần gọi Google tiếp theo: đăng nhập Google (làm mới token nếu còn dưới 2 phút), nếu
/// chưa đăng nhập thì khóa API.
fn current_auth(store: &dyn SecretStore) -> Result<Auth, String> {
    if let Some(mut login) = stored_login(store) {
        let now = time::OffsetDateTime::now_utc().unix_timestamp();
        if login.tokens.expires_at - now < 120 {
            let app = crate::publishing::google_app()
                .ok_or("Bản này chưa gắn mã ứng dụng Google. Báo người quản trị phần mềm.")?;
            login.tokens = ai_ops_core::platforms::youtube::refresh(
                &ai_ops_core::platforms::youtube::agent(None),
                &app,
                &login.tokens,
            )
            .map_err(|e| {
                if e.code == "auth_expired" {
                    "Đăng nhập Google đã hết hạn hoặc bị thu hồi. Bấm Đăng nhập Google lại ở bước 1.".to_string()
                } else {
                    e.message
                }
            })?;
            let json = serde_json::to_string(&login).map_err(|e| e.to_string())?;
            store.set(LOGIN_SECRET, &json).map_err(|e| e.to_string())?;
        }
        return Ok(Auth::Bearer(login.tokens.access_token));
    }
    match store.get(API_KEY_SECRET).map_err(|e| e.to_string())? {
        Some(k) => Ok(Auth::Key(k)),
        None => {
            Err("Chưa đăng nhập Google. Bấm Đăng nhập Google ở bước 1 của Nguồn nội dung.".into())
        }
    }
}

/// Khóa API Google: 20–200 ký tự chữ, số, `-`, `_`. Chuỗi rỗng thì xóa khóa.
#[tauri::command]
pub fn drive_set_api_key(state: State<'_, AppState>, key: String) -> CmdResult<()> {
    require_unlocked(&state)?;
    let key = key.trim();
    if key.is_empty() {
        state.secrets.delete(API_KEY_SECRET)?;
        return Ok(());
    }
    let ok = (20..=200).contains(&key.len())
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !ok {
        return Err(CommandError(
            "Khóa API không đúng dạng. Chép lại khóa trong Google Cloud (bắt đầu bằng AIza)."
                .into(),
        ));
    }
    state.secrets.set(API_KEY_SECRET, key)?;
    Ok(())
}

#[tauri::command]
pub fn drive_set_source(
    state: State<'_, AppState>,
    sheet_link: String,
    folder_link: String,
) -> CmdResult<DriveSource> {
    require_unlocked(&state)?;
    if sheet_link.len() > 500 || folder_link.len() > 500 {
        return Err(CommandError("Link quá dài.".into()));
    }
    Ok(drive_sync::set_source(
        &*lock(&state)?,
        &sheet_link,
        &folder_link,
    )?)
}

#[tauri::command]
pub fn drive_progress(state: State<'_, AppState>) -> CmdResult<Option<SyncProgress>> {
    require_unlocked(&state)?;
    Ok(state
        .drive_progress
        .lock()
        .map(|p| p.clone())
        .unwrap_or_default())
}

/// Đồng bộ một lần: đọc Sheet, tải video còn thiếu, nhập caption. Chạy trên luồng riêng; giao diện hỏi
/// `drive_progress` để hiện tiến độ. Hai lần bấm cùng lúc thì lần sau bị từ chối.
#[tauri::command]
pub async fn drive_sync(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> CmdResult<SyncReport> {
    require_unlocked(&state)?;
    tauri::async_runtime::spawn_blocking(move || run_sync(&app))
        .await
        .map_err(|_| CommandError("Thao tác bị gián đoạn. Thử lại.".into()))?
}

/// Ghi "Đã đăng" vào cột Trạng thái của Google Sheet cho video đã đăng xong. Không đặt lịch, không đăng.
#[tauri::command]
pub async fn drive_mark_posted(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> CmdResult<usize> {
    require_unlocked(&state)?;
    current_auth(state.secrets.as_ref()).map_err(CommandError)?;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let tmp = download_dir(&app, &state)?;
        let secrets = state.secrets.clone();
        let api = drive_sync::Google {
            auth: Box::new(move || {
                current_auth(secrets.as_ref()).map_err(ai_ops_core::CoreError::Invalid)
            }),
            stop: Arc::new(Stop::default()),
        };
        drive_sync::mark_posted(&state.db, &api, &tmp)
            .map_err(|e| CommandError(drive_sync::plain(&e)))
    })
    .await
    .map_err(|_| CommandError("Thao tác bị gián đoạn. Thử lại.".into()))?
}

/// Mở thư mục chứa video tải về trong File Explorer. Chỉ mở đúng thư mục đã lưu trong cài đặt (không nhận
/// đường dẫn từ giao diện), nên không cần mở thêm quyền trong capabilities.
#[tauri::command]
pub fn drive_open_dir(app: tauri::AppHandle, state: State<'_, AppState>) -> CmdResult<()> {
    require_unlocked(&state)?;
    let dir = download_dir(&app, &state)?;
    std::fs::create_dir_all(&dir)
        .map_err(|_| CommandError("Không tạo được thư mục tải về.".into()))?;
    #[cfg(windows)]
    let opener = "explorer";
    #[cfg(target_os = "macos")]
    let opener = "open";
    #[cfg(all(unix, not(target_os = "macos")))]
    let opener = "xdg-open";
    std::process::Command::new(opener)
        .arg(&dir)
        .spawn()
        .map_err(|_| CommandError("Không mở được thư mục.".into()))?;
    Ok(())
}

/// Bật/tắt tự tải tiếp video bị Google chặn.
#[tauri::command]
pub fn drive_set_auto_retry(state: State<'_, AppState>, on: bool) -> CmdResult<()> {
    require_unlocked(&state)?;
    drive_sync::set_auto_retry(&*lock(&state)?, on)?;
    Ok(())
}

/// Tạm dừng (`cancel` = false: tải nốt video đang tải rồi dừng) hoặc Dừng hẳn (cắt ngay).
/// Không có lần đồng bộ nào đang chạy thì không làm gì.
#[tauri::command]
pub fn drive_stop(state: State<'_, AppState>, cancel: bool) -> CmdResult<()> {
    require_unlocked(&state)?;
    if let Some(stop) = state
        .drive_stop
        .lock()
        .map_err(|_| CommandError("Thử lại.".into()))?
        .as_ref()
    {
        let flag = if cancel { &stop.cancel } else { &stop.pause };
        flag.store(true, Ordering::SeqCst);
    }
    Ok(())
}

/// 0.0.57: tải một video theo link Drive vào thư mục tải về và thêm vào kho, trả mã video. Chạy chặn (gọi trên
/// luồng riêng). Dùng cho "Gửi lại vào TikTok" với link video mới.
pub fn fetch_video(app: &tauri::AppHandle, link: &str) -> Result<String, String> {
    let state = app.state::<AppState>();
    current_auth(state.secrets.as_ref())?;
    let dest = download_dir(app, &state).map_err(|e| e.0)?;
    let secrets = state.secrets.clone();
    let api = drive_sync::Google {
        auth: Box::new(move || {
            current_auth(secrets.as_ref()).map_err(ai_ops_core::CoreError::Invalid)
        }),
        stop: Arc::new(Stop::default()),
    };
    drive_sync::fetch_video(&state.db, &api, &dest, link, &mut |_, _| {})
        .map_err(|e| drive_sync::plain(&e))
}

/// Thân một lần đồng bộ, chạy chặn (gọi trên luồng riêng). Dùng chung cho nút bấm và lần tự tải lại.
fn run_sync(app: &tauri::AppHandle) -> CmdResult<SyncReport> {
    let state = app.state::<AppState>();
    // Kiểm trước khi chạy để báo lỗi rõ ngay (chưa đăng nhập, đăng nhập hết hạn).
    current_auth(state.secrets.as_ref()).map_err(CommandError)?;
    let secrets = state.secrets.clone();
    let dest = download_dir(app, &state)?;
    if state.drive_running.swap(true, Ordering::SeqCst) {
        return Err(CommandError("Đang đồng bộ, chờ lần này xong.".into()));
    }
    let stop = Arc::new(Stop::default());
    if let Ok(mut slot) = state.drive_stop.lock() {
        *slot = Some(stop.clone());
    }
    let progress = state.drive_progress.clone();
    let api = drive_sync::Google {
        auth: Box::new(move || {
            current_auth(secrets.as_ref()).map_err(ai_ops_core::CoreError::Invalid)
        }),
        stop: stop.clone(),
    };
    let result = drive_sync::sync_with_stop(&state.db, &api, &dest, &stop, &mut |p| {
        if let Ok(mut slot) = progress.lock() {
            *slot = Some(p);
        }
    });
    if let Ok(mut slot) = state.drive_stop.lock() {
        *slot = None;
    }
    if let Ok(mut slot) = state.drive_progress.lock() {
        *slot = None;
    }
    state.drive_running.store(false, Ordering::SeqCst);
    let report = result.map_err(|e| CommandError(drive_sync::plain(&e)))?;
    if let Some(auto) = &report.auto {
        crate::tiktok_cmds::auto_send(
            state.db.clone(),
            state.secrets.clone(),
            auto.tiktok_post_ids.clone(),
        );
    }
    Ok(report)
}

/// Bật/tắt chế độ tự động theo cột Trạng thái (đăng "Đăng ngay", tự xếp bài trống, ghi "Đã đăng").
/// Bật cần đăng nhập Google hoặc khóa API, để quét được 10 phút/lần.
#[tauri::command]
pub fn drive_set_sheet_auto(state: State<'_, AppState>, on: bool) -> CmdResult<()> {
    require_unlocked(&state)?;
    if on {
        current_auth(state.secrets.as_ref()).map_err(CommandError)?;
    }
    ai_ops_core::sheet_auto::set_enabled(&*lock(&state)?, on)?;
    if on {
        // Quét ngay ở vòng kiểm kế tiếp (trong 1 phút), không chờ đủ 10 phút.
        LAST_AUTO_SCAN.store(0, Ordering::SeqCst);
    }
    Ok(())
}

/// Lần quét theo chế độ tự động gần nhất (giây Unix). 0 = chưa quét từ khi mở phần mềm.
static LAST_AUTO_SCAN: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

/// Cho chế độ tự động quét lại ở vòng kiểm kế tiếp (trong 1 phút), vd. để ghi kết quả TikTok vào Sheet.
/// Chế độ tự động đang tắt thì không làm gì.
pub fn scan_soon() {
    LAST_AUTO_SCAN.store(0, Ordering::SeqCst);
}

/// Đặt giờ quét nguồn nội dung mỗi ngày ("HH:MM" giờ Việt Nam). Chuỗi rỗng = tắt.
#[tauri::command]
pub fn drive_set_daily_scan(state: State<'_, AppState>, time: String) -> CmdResult<()> {
    require_unlocked(&state)?;
    if time.len() > 10 {
        return Err(CommandError("Giờ quét không hợp lệ.".into()));
    }
    drive_sync::set_daily_scan(&*lock(&state)?, &time, time::OffsetDateTime::now_utc())?;
    Ok(())
}

/// Quét theo lịch hằng ngày: có đăng nhập Google hoặc khóa API thì đồng bộ đủ (đọc caption, tải video);
/// không có thì chỉ đọc lại file Excel trên máy. Ghi mốc trước khi quét để lỗi không làm quét lặp.
fn run_daily(app: &tauri::AppHandle) {
    let state = app.state::<AppState>();
    let now = time::OffsetDateTime::now_utc();
    if let Ok(conn) = state.db.lock() {
        if let Err(e) = drive_sync::mark_daily_scan(&conn, now) {
            eprintln!("không ghi được mốc quét hằng ngày: {e}");
            return;
        }
    } else {
        return;
    }
    if current_auth(state.secrets.as_ref()).is_ok() {
        match run_sync(app) {
            Ok(r) => eprintln!(
                "quét hằng ngày: tải {} video, còn {} bị chặn",
                r.downloaded.len(),
                r.retry_later
            ),
            Err(e) => eprintln!("quét hằng ngày thất bại: {}", e.0),
        }
        return;
    }
    let result = match state.db.lock() {
        Ok(mut conn) => ai_ops_core::excel::reimport(&mut conn),
        Err(_) => return,
    };
    match result {
        Ok(r) => eprintln!(
            "quét hằng ngày (Excel): {} mới, {} cập nhật",
            r.created, r.updated
        ),
        Err(e) => eprintln!("quét hằng ngày (Excel) thất bại: {e}"),
    }
}

/// Tự đồng bộ lại khi tới giờ hẹn (còn video bị Google chặn), quét theo giờ đã chọn mỗi ngày, và quét
/// 10 phút/lần khi bật chế độ tự động. Kiểm mỗi phút, chỉ khi phần mềm đang mở và không có lần đồng bộ nào
/// đang chạy. Không cần mở khóa: chỉ chế độ tự động (người dùng bật khi đã mở khóa) mới đặt lịch đăng.
pub fn spawn_retry(app: tauri::AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(60));
        let state = app.state::<AppState>();
        if state.drive_running.load(Ordering::SeqCst) {
            continue;
        }
        let now = time::OffsetDateTime::now_utc();
        let (due, daily, auto) = match state.db.lock() {
            Ok(conn) => (
                drive_sync::retry_due(&conn, now).unwrap_or(false),
                drive_sync::daily_scan_due(&conn, now).unwrap_or(false),
                ai_ops_core::sheet_auto::enabled(&conn).unwrap_or(false),
            ),
            Err(_) => (false, false, false),
        };
        let unix = now.unix_timestamp();
        let auto_due = auto
            && unix - LAST_AUTO_SCAN.load(Ordering::SeqCst)
                >= ai_ops_core::sheet_auto::SCAN_MINUTES * 60
            && current_auth(state.secrets.as_ref()).is_ok();
        if daily {
            run_daily(&app);
            LAST_AUTO_SCAN.store(unix, Ordering::SeqCst);
            continue;
        }
        if auto_due || due {
            LAST_AUTO_SCAN.store(unix, Ordering::SeqCst);
            match run_sync(&app) {
                Ok(r) => eprintln!(
                    "tự đồng bộ: tải được {}, còn {} bị chặn, tự động: {}",
                    r.downloaded.len(),
                    r.retry_later,
                    r.auto.as_ref().map_or("tắt".to_string(), |a| format!(
                        "đăng ngay {}, tự xếp {}, lỗi {}, ghi Đã đăng {}",
                        a.posted_now.len(),
                        a.planned.len(),
                        a.errors.len(),
                        a.written
                    ))
                ),
                Err(e) => eprintln!("tự đồng bộ thất bại: {}", e.0),
            }
        }
    });
}

pub fn new_progress() -> Arc<std::sync::Mutex<Option<SyncProgress>>> {
    Arc::new(std::sync::Mutex::new(None))
}
