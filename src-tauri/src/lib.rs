//! Vỏ Tauri (ADR-B-01): mở DB, đăng ký lệnh, plugin. Không chứa nghiệp vụ; mọi quyết định ở `ai_ops_core`.

mod commands;

use std::sync::{Arc, Mutex};

use ai_ops_core::db::Connection;
use tauri::Manager;

/// Một kết nối SQLite dùng chung. Việc nặng (quét thư mục) chạy trên luồng riêng để không treo giao diện.
pub struct AppState {
    pub db: Arc<Mutex<Connection>>,
}

pub fn run() {
    tauri::Builder::default()
        // Một phiên duy nhất (D-103): mở lần hai thì đưa cửa sổ cũ lên, không chạy thêm scheduler.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            let conn = ai_ops_core::db::open(&dir.join("data.db"))?;
            app.manage(AppState {
                db: Arc::new(Mutex::new(conn)),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::library_folders,
            commands::library_add_folder,
            commands::library_scan,
            commands::library_videos,
        ])
        .run(tauri::generate_context!())
        .expect("không khởi động được phần mềm");
}
