//! Vỏ Tauri (ADR-B-01): mở DB, đăng ký lệnh, plugin, khay hệ thống, tự chạy cùng Windows, sao lưu.
//! Không chứa nghiệp vụ; mọi quyết định ở `ai_ops_core`.

mod calendar_cmds;
mod commands;
mod drive_cmds;
mod hello;
mod publishing;
mod queue_cmds;
mod relink_cmds;
mod secrets;
mod tiktok_cmds;

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ai_ops_core::db::Connection;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

/// Tham số khi Windows tự mở phần mềm lúc khởi động máy: chạy ẩn ở khay.
pub const AUTOSTART_ARG: &str = "--khoi-dong-cung-may";

pub struct AppState {
    /// Một kết nối SQLite dùng chung. Việc nặng chạy trên luồng riêng để không treo giao diện.
    pub db: Arc<Mutex<Connection>>,
    pub data_dir: PathBuf,
    /// Đã qua Windows Hello trong phiên này chưa. Lệnh nhạy cảm kiểm cờ này ở phía Rust.
    pub unlocked: AtomicBool,
    /// Kho bí mật (Windows Credential Manager). Không lệnh nào trả giá trị trong đó.
    pub secrets: Arc<dyn ai_ops_core::platforms::SecretStore>,
    /// Page Facebook vừa đăng nhập, chờ người dùng chọn. Chứa token Page: chỉ trong bộ nhớ, không gửi lên giao diện.
    pub pending_pages: Mutex<Vec<ai_ops_core::platforms::meta::PageChoice>>,
    /// Đang đồng bộ Google Drive (chỉ một lần một lúc) và tiến độ hiện tại.
    pub drive_running: AtomicBool,
    pub drive_progress: Arc<Mutex<Option<ai_ops_core::drive_sync::SyncProgress>>>,
    /// Cờ Tạm dừng/Dừng hẳn của lần đồng bộ đang chạy (None khi không chạy).
    pub drive_stop: Mutex<Option<Arc<ai_ops_core::drive_sync::Stop>>>,
}

impl AppState {
    pub fn backups_dir(&self) -> PathBuf {
        self.data_dir.join("backups")
    }
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Mở Content Publisher", true, None::<&str>)?;
    let quit = MenuItem::with_id(
        app,
        "quit",
        "Thoát hẳn (không đăng bài theo lịch)",
        true,
        None::<&str>,
    )?;
    let menu = Menu::with_items(app, &[&open, &quit])?;
    let mut tray = TrayIconBuilder::with_id("main")
        .tooltip("Content Publisher đang chạy nền")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| match e.id.as_ref() {
            "open" => show_main(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = e
            {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

/// Lần chạy đầu bật tự chạy cùng Windows (D-102); sau đó tôn trọng lựa chọn của người dùng.
fn init_autostart(app: &AppHandle, db: &Arc<Mutex<Connection>>) {
    let Ok(conn) = db.lock() else { return };
    let done: bool = conn
        .query_row(
            "SELECT autostart_initialized FROM settings WHERE id = 1",
            [],
            |r| r.get(0),
        )
        .unwrap_or(true);
    if !done && app.autolaunch().enable().is_ok() {
        let _ = conn.execute(
            "UPDATE settings SET autostart_initialized = 1 WHERE id = 1",
            [],
        );
    }
}

/// Sao lưu cuối ngày (D-104, 0.0.33: lúc 23:50 giờ Việt Nam; máy tắt qua đêm thì lưu khi mở lại): kiểm lúc mở và mỗi 5 phút.
fn spawn_daily_backup(db: Arc<Mutex<Connection>>, dir: PathBuf) {
    std::thread::spawn(move || loop {
        let now = time::OffsetDateTime::now_utc();
        if ai_ops_core::backup::needs_daily(&dir, now).unwrap_or(false) {
            if let Ok(conn) = db.lock() {
                if let Err(e) = ai_ops_core::backup::backup_now(&conn, &dir, now) {
                    eprintln!("sao lưu thất bại: {e}");
                }
            }
        }
        std::thread::sleep(Duration::from_secs(300));
    });
}

/// P-014: file Excel caption đã chọn có đổi thì nhập lại (kiểm lúc mở và mỗi 10 phút).
fn spawn_excel_watch(db: Arc<Mutex<Connection>>) {
    std::thread::spawn(move || loop {
        if let Ok(mut conn) = db.lock() {
            match ai_ops_core::excel::auto_import(&mut conn) {
                Ok(Some(r)) => eprintln!(
                    "đã nhập lại Excel caption: {} mới, {} cập nhật",
                    r.created, r.updated
                ),
                Ok(None) => {}
                Err(e) => eprintln!("nhập Excel caption thất bại: {e}"),
            }
        }
        std::thread::sleep(Duration::from_secs(600));
    });
}

pub fn run() {
    tauri::Builder::default()
        // Một phiên duy nhất (D-103): mở lần hai thì đưa cửa sổ cũ lên, không chạy thêm scheduler.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main(app)
        }))
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec![AUTOSTART_ARG]),
        ))
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            let data = dir.join("data.db");
            if ai_ops_core::backup::apply_pending_restore(&data)? {
                eprintln!("đã khôi phục dữ liệu từ bản sao lưu");
            }
            let db = Arc::new(Mutex::new(ai_ops_core::db::open(&data)?));
            let handle = app.handle().clone();
            init_autostart(&handle, &db);
            spawn_daily_backup(db.clone(), dir.join("backups"));
            spawn_excel_watch(db.clone());
            let secrets = secrets::store();
            if let Ok(conn) = db.lock() {
                let _ =
                    ai_ops_core::tiktok::fail_interrupted(&conn, time::OffsetDateTime::now_utc());
            }
            publishing::spawn_scheduler(db.clone(), secrets.clone());
            app.manage(AppState {
                db,
                data_dir: dir,
                unlocked: AtomicBool::new(false),
                secrets,
                pending_pages: Mutex::new(Vec::new()),
                drive_running: AtomicBool::new(false),
                drive_progress: drive_cmds::new_progress(),
                drive_stop: Mutex::new(None),
            });
            drive_cmds::spawn_retry(handle.clone());
            build_tray(&handle)?;
            // Windows tự mở lúc khởi động máy thì chạy ẩn ở khay; người dùng tự mở thì hiện cửa sổ.
            if !std::env::args().any(|a| a == AUTOSTART_ARG) {
                show_main(&handle);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // Đóng cửa sổ = ẩn xuống khay (D-102), để lịch đăng vẫn chạy. Thoát hẳn qua menu khay.
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            tiktok_cmds::tiktok_get,
            tiktok_cmds::tiktok_connect,
            tiktok_cmds::tiktok_disconnect,
            tiktok_cmds::tiktok_send,
            tiktok_cmds::tiktok_send_again,
            tiktok_cmds::tiktok_creator_info,
            tiktok_cmds::tiktok_direct_post,
            tiktok_cmds::tiktok_open_video,
            tiktok_cmds::tiktok_open_policy,
            tiktok_cmds::tiktok_refresh_status,
            commands::app_info,
            commands::open_post_url,
            commands::open_release_page,
            commands::lock_status,
            commands::lock_setup,
            commands::unlock_pin,
            commands::unlock_recovery,
            commands::unlock_hello,
            commands::lock_now,
            commands::pin_change,
            commands::recovery_regenerate,
            commands::library_folders,
            commands::library_add_folder,
            commands::library_remove_folder,
            commands::library_scan,
            commands::library_videos,
            commands::backup_list,
            commands::backup_now,
            commands::backup_restore,
            commands::autostart_status,
            commands::autostart_set,
            commands::update_scan,
            commands::compose_check,
            commands::compose_list,
            commands::compose_create,
            commands::compose_update,
            commands::compose_set_platforms,
            commands::compose_delete,
            commands::excel_source,
            commands::excel_choose,
            commands::excel_reimport,
            commands::excel_save_template,
            calendar_cmds::calendar_range,
            calendar_cmds::calendar_settings,
            calendar_cmds::calendar_set_settings,
            calendar_cmds::calendar_plan,
            calendar_cmds::calendar_apply,
            calendar_cmds::calendar_move_post,
            calendar_cmds::calendar_post,
            calendar_cmds::calendar_edit_scheduled,
            drive_cmds::drive_get,
            drive_cmds::drive_set_api_key,
            drive_cmds::drive_google_login,
            drive_cmds::drive_google_logout,
            drive_cmds::drive_set_daily_scan,
            drive_cmds::drive_set_sheet_auto,
            drive_cmds::drive_mark_posted,
            drive_cmds::drive_set_source,
            drive_cmds::drive_set_download_dir,
            drive_cmds::drive_progress,
            drive_cmds::drive_sync,
            drive_cmds::drive_stop,
            drive_cmds::drive_set_auto_retry,
            drive_cmds::drive_open_dir,
            relink_cmds::relink_preview,
            relink_cmds::relink_apply,
            relink_cmds::videos_missing,
            commands::update_check_file,
            commands::update_install,
            queue_cmds::accounts_list,
            queue_cmds::account_connect_youtube,
            queue_cmds::account_disconnect,
            queue_cmds::account_connect_meta,
            queue_cmds::account_choose_page,
            queue_cmds::account_connect_threads,
            queue_cmds::account_connect_instagram,
            queue_cmds::queue_list,
            queue_cmds::history_list,
            queue_cmds::sync_conflicts,
            queue_cmds::sync_conflict_resolve,
            queue_cmds::sync_conflict_resolve_all,
            queue_cmds::queue_schedule,
            queue_cmds::queue_cancel,
            queue_cmds::queue_reschedule,
            queue_cmds::queue_retry,
            queue_cmds::queue_review_published,
            queue_cmds::queue_review_not_published,
            queue_cmds::queue_paused,
            queue_cmds::queue_set_paused,
        ])
        .run(tauri::generate_context!())
        .expect("không khởi động được phần mềm");
}
