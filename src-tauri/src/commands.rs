//! Lệnh Tauri: kiểm đầu vào, kiểm đã mở khóa, gọi lõi, đổi lỗi sang câu tiếng Việt cho giao diện.
//! Không lệnh nào trả token hay secret (TEST-PLAN P0 mục 8).

use std::sync::atomic::Ordering;

use ai_ops_core::applock::{self, Attempt};
use ai_ops_core::compose::{self, Draft, DraftInput};
use ai_ops_core::excel;
use ai_ops_core::library::{self, Folder, ScanReport, Video};
use ai_ops_core::update_file;
use ai_ops_core::update_guard::{self, Verdict};
use ai_ops_core::{backup, limits, CoreError};
use serde::Serialize;
use tauri::Manager;
use tauri::State;
use tauri_plugin_autostart::ManagerExt;

use crate::hello::{self, HelloResult};
use crate::AppState;

#[derive(Debug, Serialize)]
pub struct CommandError(pub(crate) String);

impl From<CoreError> for CommandError {
    fn from(e: CoreError) -> Self {
        let msg = match e {
            CoreError::NotFound(what) => {
                format!("Không tìm thấy {what}. Kiểm tra thư mục còn tồn tại rồi thử lại.")
            }
            CoreError::Invalid(why) => format!("Dữ liệu không hợp lệ: {why}."),
            CoreError::Conflict => "Trạng thái đã thay đổi. Tải lại để xem trạng thái mới.".into(),
            CoreError::Io(io) => format!("Không đọc được file hoặc thư mục ({io})."),
            other => {
                format!("Có lỗi trong phần mềm: {other}. Thử lại, nếu vẫn lỗi hãy khởi động lại.")
            }
        };
        CommandError(msg)
    }
}

pub(crate) type CmdResult<T> = Result<T, CommandError>;

fn busy() -> CommandError {
    CommandError("Cơ sở dữ liệu bị khóa do lỗi trước đó. Hãy khởi động lại phần mềm.".into())
}

pub(crate) fn lock<'a>(
    state: &'a State<'_, AppState>,
) -> CmdResult<std::sync::MutexGuard<'a, ai_ops_core::db::Connection>> {
    state.db.lock().map_err(|_| busy())
}

/// Lệnh nào đọc hoặc đổi dữ liệu đều phải qua đây: chưa mở khóa bằng Windows Hello thì từ chối.
pub(crate) fn require_unlocked(state: &State<'_, AppState>) -> CmdResult<()> {
    if state.unlocked.load(Ordering::SeqCst) {
        Ok(())
    } else {
        Err(CommandError(
            "Phần mềm đang khóa. Nhập mã PIN để tiếp tục.".into(),
        ))
    }
}

#[derive(Debug, Serialize)]
pub struct AppInfo {
    version: String,
    limits_verified_on: String,
}

/// Mở bài đã đăng trong trình duyệt mặc định. Chỉ nhận địa chỉ bài trên bốn nền tảng (kiểm ở lõi).
#[tauri::command]
pub fn open_post_url(url: String) -> CmdResult<()> {
    let url = ai_ops_core::queue::check_open_url(&url)?;
    open::that_detached(url).map_err(|_| CommandError("Không mở được trình duyệt.".into()))
}

/// Trang tải bản phát hành mới nhất (địa chỉ cố định, giao diện không truyền địa chỉ vào).
pub const RELEASES_URL: &str = "https://github.com/qlinh142/ai-ops-os/releases/latest";

#[tauri::command]
pub fn open_release_page() -> CmdResult<()> {
    open::that_detached(RELEASES_URL)
        .map_err(|_| CommandError(format!("Không mở được trình duyệt. Mở tay: {RELEASES_URL}")))
}

#[tauri::command]
pub fn app_info(app: tauri::AppHandle) -> AppInfo {
    AppInfo {
        version: app.package_info().version.to_string(),
        limits_verified_on: limits::get().verified_on.clone(),
    }
}

#[derive(Debug, Serialize)]
pub struct LockStatus {
    unlocked: bool,
    pin_set: bool,
    blocked_until: Option<String>,
}

#[tauri::command]
pub fn lock_status(state: State<'_, AppState>) -> CmdResult<LockStatus> {
    let cfg = applock::config(&*lock(&state)?, time::OffsetDateTime::now_utc())?;
    Ok(LockStatus {
        unlocked: state.unlocked.load(Ordering::SeqCst),
        pin_set: cfg.pin_set,
        blocked_until: cfg.blocked_until,
    })
}

fn pin_input(s: &str) -> CmdResult<()> {
    if s.len() > 64 {
        return Err(CommandError("Mã nhập vào quá dài.".into()));
    }
    Ok(())
}

/// Băm Argon2 tốn vài chục mili giây nên chạy ngoài luồng giao diện.
pub(crate) async fn with_db<T: Send + 'static>(
    state: &State<'_, AppState>,
    f: impl FnOnce(&mut ai_ops_core::db::Connection) -> ai_ops_core::Result<T> + Send + 'static,
) -> CmdResult<T> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut conn = db.lock().map_err(|_| busy())?;
        f(&mut conn).map_err(CommandError::from)
    })
    .await
    .map_err(|_| CommandError("Thao tác bị gián đoạn. Thử lại.".into()))?
}

/// Lần đầu dùng: đặt PIN, trả mã khôi phục để người dùng chép lại (chỉ hiện lần này).
#[tauri::command]
pub async fn lock_setup(state: State<'_, AppState>, pin: String) -> CmdResult<String> {
    pin_input(&pin)?;
    let code = with_db(&state, move |c| applock::setup(c, &pin)).await?;
    state.unlocked.store(true, Ordering::SeqCst);
    Ok(code)
}

#[tauri::command]
pub async fn unlock_pin(state: State<'_, AppState>, pin: String) -> CmdResult<Attempt<()>> {
    pin_input(&pin)?;
    let r = with_db(&state, move |c| {
        applock::verify_pin(c, &pin, time::OffsetDateTime::now_utc())
    })
    .await?;
    if matches!(r, Attempt::Ok { .. }) {
        state.unlocked.store(true, Ordering::SeqCst);
    }
    Ok(r)
}

/// Quên PIN: mã khôi phục + PIN mới. Trả mã khôi phục mới.
#[tauri::command]
pub async fn unlock_recovery(
    state: State<'_, AppState>,
    code: String,
    new_pin: String,
) -> CmdResult<Attempt<String>> {
    pin_input(&code)?;
    pin_input(&new_pin)?;
    let r = with_db(&state, move |c| {
        applock::reset_with_recovery(c, &code, &new_pin, time::OffsetDateTime::now_utc())
    })
    .await?;
    if matches!(r, Attempt::Ok { .. }) {
        state.unlocked.store(true, Ordering::SeqCst);
    }
    Ok(r)
}

/// Cách mở khóa thêm bằng Windows Hello. Chỉ dùng được khi đã đặt PIN (để luôn có đường dự phòng).
#[tauri::command]
pub async fn unlock_hello(state: State<'_, AppState>) -> CmdResult<HelloResult> {
    if !applock::config(&*lock(&state)?, time::OffsetDateTime::now_utc())?.pin_set {
        return Err(CommandError("Hãy tạo mã PIN của phần mềm trước.".into()));
    }
    let result =
        tauri::async_runtime::spawn_blocking(|| hello::verify("Mở khóa Content Publisher"))
            .await
            .map_err(|_| CommandError("Không mở được hộp thoại Windows Hello. Thử lại.".into()))?;
    if result == HelloResult::Verified {
        state.unlocked.store(true, Ordering::SeqCst);
    }
    Ok(result)
}

#[tauri::command]
pub fn lock_now(state: State<'_, AppState>) {
    state.unlocked.store(false, Ordering::SeqCst);
}

#[tauri::command]
pub async fn pin_change(
    state: State<'_, AppState>,
    current: String,
    new_pin: String,
) -> CmdResult<Attempt<()>> {
    require_unlocked(&state)?;
    pin_input(&current)?;
    pin_input(&new_pin)?;
    with_db(&state, move |c| {
        applock::change_pin(c, &current, &new_pin, time::OffsetDateTime::now_utc())
    })
    .await
}

#[tauri::command]
pub async fn recovery_regenerate(
    state: State<'_, AppState>,
    pin: String,
) -> CmdResult<Attempt<String>> {
    require_unlocked(&state)?;
    pin_input(&pin)?;
    with_db(&state, move |c| {
        applock::new_recovery(c, &pin, time::OffsetDateTime::now_utc())
    })
    .await
}

#[tauri::command]
pub fn library_folders(state: State<'_, AppState>) -> CmdResult<Vec<Folder>> {
    require_unlocked(&state)?;
    Ok(library::list_folders(&*lock(&state)?)?)
}

#[tauri::command]
pub fn library_add_folder(state: State<'_, AppState>, path: String) -> CmdResult<Folder> {
    require_unlocked(&state)?;
    if path.len() > 1024 {
        return Err(CommandError("Đường dẫn quá dài.".into()));
    }
    Ok(library::add_folder(&*lock(&state)?, &path)?)
}

/// Bỏ thư mục khỏi danh sách theo dõi; không xóa file. Trả số video rời danh sách.
#[tauri::command]
pub fn library_remove_folder(state: State<'_, AppState>, folder_id: String) -> CmdResult<usize> {
    require_unlocked(&state)?;
    if !uuid_like(&folder_id) {
        return Err(CommandError("Mã thư mục không hợp lệ.".into()));
    }
    Ok(library::remove_folder(&mut *lock(&state)?, &folder_id)?)
}

#[tauri::command]
pub async fn library_scan(state: State<'_, AppState>, folder_id: String) -> CmdResult<ScanReport> {
    require_unlocked(&state)?;
    if !uuid_like(&folder_id) {
        return Err(CommandError("Mã thư mục không hợp lệ.".into()));
    }
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut conn = db.lock().map_err(|_| busy())?;
        library::scan(&mut conn, &folder_id).map_err(CommandError::from)
    })
    .await
    .map_err(|_| CommandError("Quét thư mục bị gián đoạn. Thử lại.".into()))?
}

#[tauri::command]
pub fn library_videos(state: State<'_, AppState>, query: Option<String>) -> CmdResult<Vec<Video>> {
    require_unlocked(&state)?;
    let q = query.filter(|q| q.len() <= 200);
    Ok(library::list_videos(&*lock(&state)?, q.as_deref())?)
}

#[derive(Debug, Serialize)]
pub struct BackupFile {
    name: String,
    size_bytes: u64,
}

#[tauri::command]
pub fn backup_list(state: State<'_, AppState>) -> CmdResult<Vec<BackupFile>> {
    require_unlocked(&state)?;
    Ok(backup::list(&state.backups_dir())?
        .into_iter()
        .filter_map(|p| {
            Some(BackupFile {
                name: p.file_name()?.to_str()?.to_string(),
                size_bytes: p.metadata().ok()?.len(),
            })
        })
        .collect())
}

#[tauri::command]
pub fn backup_now(state: State<'_, AppState>) -> CmdResult<String> {
    require_unlocked(&state)?;
    let path = backup::backup_now(
        &*lock(&state)?,
        &state.backups_dir(),
        time::OffsetDateTime::now_utc(),
    )?;
    Ok(path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_string())
}

/// Chỉ nhận TÊN một bản trong thư mục sao lưu (không nhận đường dẫn tùy ý), đặt sẵn rồi khởi động lại.
#[tauri::command]
pub fn backup_restore(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    name: String,
) -> CmdResult<()> {
    require_unlocked(&state)?;
    let dir = state.backups_dir();
    let chosen = backup::list(&dir)?
        .into_iter()
        .find(|p| p.file_name().and_then(|n| n.to_str()) == Some(name.as_str()))
        .ok_or_else(|| CommandError("Không thấy bản sao lưu này.".into()))?;
    backup::stage_restore(&state.data_dir.join("data.db"), &chosen)?;
    app.restart();
}

#[tauri::command]
pub fn autostart_status(app: tauri::AppHandle) -> bool {
    app.autolaunch().is_enabled().unwrap_or(false)
}

#[tauri::command]
pub fn autostart_set(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> CmdResult<bool> {
    require_unlocked(&state)?;
    let al = app.autolaunch();
    let r = if enabled { al.enable() } else { al.disable() };
    r.map_err(|e| CommandError(format!("Không đổi được chế độ tự chạy cùng Windows ({e}).")))?;
    Ok(al.is_enabled().unwrap_or(enabled))
}

pub(crate) fn uuid_like(s: &str) -> bool {
    s.len() == 36 && s.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

// ---- Cập nhật từ file tải về (D-108) ----
// Gói `Content-Publisher_<bản>_cap-nhat.zip` tải về thư mục Tải về. Lõi kiểm chữ ký minisign bằng khóa
// công khai gắn lúc dựng bản phát hành (biến CP_UPDATE_PUBKEY); bản dựng không có khóa thì tắt cập nhật.
// Không cài khi đang đăng hoặc sắp đăng.

const UPDATE_PUBKEY: Option<&str> = option_env!("CP_UPDATE_PUBKEY");

#[derive(Debug, Serialize)]
pub struct UpdateFound {
    version: String,
    path: String,
    file_name: String,
    verdict: Verdict,
}

#[derive(Debug, Serialize)]
pub struct UpdateScan {
    /// false nếu bản dựng này không có khóa kiểm chữ ký (bản thử từ CI, bản dev).
    enabled: bool,
    folder: Option<String>,
    found: Option<UpdateFound>,
    /// Số gói cập nhật bị từ chối (sai chữ ký, hỏng).
    rejected: usize,
}

fn pubkey() -> CmdResult<&'static str> {
    UPDATE_PUBKEY.ok_or_else(|| {
        CommandError("Bản thử này không tự cập nhật được. Cài bản phát hành chính thức.".into())
    })
}

fn found(
    state: &State<'_, AppState>,
    path: std::path::PathBuf,
    version: String,
) -> CmdResult<UpdateFound> {
    let verdict = update_guard::can_install(&*lock(state)?, time::OffsetDateTime::now_utc())?;
    Ok(UpdateFound {
        version,
        file_name: path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        path: path.to_string_lossy().into_owned(),
        verdict,
    })
}

/// Quét thư mục Tải về tìm gói cập nhật mới hơn bản đang chạy.
#[tauri::command]
pub async fn update_scan(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> CmdResult<UpdateScan> {
    let Some(key) = UPDATE_PUBKEY else {
        return Ok(UpdateScan {
            enabled: false,
            folder: None,
            found: None,
            rejected: 0,
        });
    };
    let dir = app
        .path()
        .download_dir()
        .map_err(|_| CommandError("Không tìm thấy thư mục Tải về của Windows.".into()))?;
    let current = app.package_info().version.to_string();
    let scan_dir = dir.clone();
    let (hit, rejected) =
        tauri::async_runtime::spawn_blocking(move || update_file::scan(&scan_dir, &current, key))
            .await
            .map_err(|_| CommandError("Quét gói cập nhật bị gián đoạn. Thử lại.".into()))??;
    Ok(UpdateScan {
        enabled: true,
        folder: Some(dir.to_string_lossy().into_owned()),
        found: hit
            .map(|h| found(&state, h.path, h.version.to_string()))
            .transpose()?,
        rejected,
    })
}

/// Người dùng tự chọn file gói cập nhật (khi không để trong Tải về).
#[tauri::command]
pub async fn update_check_file(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> CmdResult<UpdateFound> {
    let key = pubkey()?;
    if path.len() > 1024 {
        return Err(CommandError("Đường dẫn quá dài.".into()));
    }
    let p = std::path::PathBuf::from(&path);
    let pkg = tauri::async_runtime::spawn_blocking(move || update_file::read_package(&p, key))
        .await
        .map_err(|_| CommandError("Đọc gói cập nhật bị gián đoạn. Thử lại.".into()))??;
    if !update_file::is_newer(&pkg.version, &app.package_info().version.to_string()) {
        return Err(CommandError(format!(
            "Gói này là bản {}, không mới hơn bản đang dùng.",
            pkg.version
        )));
    }
    found(&state, path.into(), pkg.version.to_string())
}

/// Kiểm lại gói, chép bộ cài đã kiểm ra thư mục dữ liệu rồi chạy nó; bộ cài tự đóng phần mềm và mở lại.
#[tauri::command]
pub async fn update_install(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> CmdResult<()> {
    require_unlocked(&state)?;
    let key = pubkey()?;
    match update_guard::can_install(&*lock(&state)?, time::OffsetDateTime::now_utc())? {
        Verdict::Ok => {}
        Verdict::Publishing { .. } => {
            return Err(CommandError(
                "Đang có bài đang đăng. Chờ đăng xong rồi cập nhật.".into(),
            ))
        }
        Verdict::ScheduledSoon { .. } => {
            return Err(CommandError(
                "Có bài sắp đến giờ đăng trong 15 phút tới. Cập nhật sau khi bài đã đăng.".into(),
            ))
        }
    }
    let current = app.package_info().version.to_string();
    let updates_dir = state.data_dir.join("updates");
    // Kiểm lại ngay trước khi cài và chạy đúng các byte vừa kiểm (không chạy file trong Tải về).
    let installer =
        tauri::async_runtime::spawn_blocking(move || -> CmdResult<std::path::PathBuf> {
            let pkg = update_file::read_package(std::path::Path::new(&path), key)?;
            if !update_file::is_newer(&pkg.version, &current) {
                return Err(CommandError("Gói này không mới hơn bản đang dùng.".into()));
            }
            std::fs::create_dir_all(&updates_dir).map_err(ai_ops_core::CoreError::from)?;
            let out = updates_dir.join(format!("Content-Publisher_{}_setup.exe", pkg.version));
            std::fs::write(&out, &pkg.installer).map_err(ai_ops_core::CoreError::from)?;
            Ok(out)
        })
        .await
        .map_err(|_| CommandError("Chuẩn bị cài bị gián đoạn. Thử lại.".into()))??;
    std::process::Command::new(&installer)
        .args(["/P", "/R", "/UPDATE"])
        .spawn()
        .map_err(|e| {
            CommandError(format!(
                "Không mở được bộ cài ({e}). Phần mềm vẫn chạy bản cũ, thử lại sau."
            ))
        })?;
    app.exit(0);
    Ok(())
}

// ---- Soạn bài (P-020) và nhập caption từ Excel (P-014) ----
// Giao diện chỉ gửi dữ liệu; kiểm luật nền tảng và lưu đều ở lõi (compose.rs, excel.rs).

#[derive(Debug, Serialize)]
pub struct DraftCheck {
    counts: compose::Counts,
    issues: Vec<compose::Issue>,
    /// Tiêu đề YouTube sẽ dùng nếu ô tiêu đề để trống (dòng đầu caption).
    suggested_title: Option<String>,
}

pub(crate) fn id_ok(id: &str) -> CmdResult<()> {
    if uuid_like(id) {
        Ok(())
    } else {
        Err(CommandError("Mã bài không hợp lệ.".into()))
    }
}

/// Kiểm thử khi đang gõ (không lưu), để bộ đếm và cảnh báo theo đúng luật ở lõi.
#[tauri::command]
pub fn compose_check(state: State<'_, AppState>, input: DraftInput) -> CmdResult<DraftCheck> {
    require_unlocked(&state)?;
    if input.caption.len() > compose::CAPTION_INPUT_MAX * 4 {
        return Err(CommandError("Caption quá dài.".into()));
    }
    let conn = lock(&state)?;
    let video = library::get_video(&conn, &input.video_id).ok();
    Ok(DraftCheck {
        counts: compose::counts(&input.caption),
        suggested_title: compose::suggest_title(&input.caption),
        issues: compose::validate(
            &input.caption,
            input.youtube_title.as_deref(),
            &input.platforms,
            video.as_ref(),
        ),
    })
}

#[tauri::command]
pub fn compose_list(state: State<'_, AppState>) -> CmdResult<Vec<Draft>> {
    require_unlocked(&state)?;
    Ok(compose::list(&*lock(&state)?)?)
}

#[tauri::command]
pub fn compose_create(state: State<'_, AppState>, input: DraftInput) -> CmdResult<Draft> {
    require_unlocked(&state)?;
    Ok(compose::create(&*lock(&state)?, &input, "manual")?)
}

#[tauri::command]
pub fn compose_update(
    state: State<'_, AppState>,
    id: String,
    input: DraftInput,
) -> CmdResult<Draft> {
    require_unlocked(&state)?;
    id_ok(&id)?;
    Ok(compose::update(&*lock(&state)?, &id, &input)?)
}

/// Đổi nền tảng cho nhiều bài nháp (chọn nhiều bài, hoặc bấm nền tảng trên một thẻ).
#[tauri::command]
pub fn compose_set_platforms(
    state: State<'_, AppState>,
    ids: Vec<String>,
    platforms: Vec<ai_ops_core::compat::Platform>,
) -> CmdResult<compose::BulkReport> {
    require_unlocked(&state)?;
    if ids.len() > 1000 || platforms.len() > 8 {
        return Err(CommandError(
            "Quá nhiều bài hoặc nền tảng trong một lần.".into(),
        ));
    }
    for id in &ids {
        id_ok(id)?;
    }
    Ok(compose::set_platforms(
        &mut *lock(&state)?,
        &ids,
        &platforms,
    )?)
}

#[tauri::command]
pub fn compose_delete(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    require_unlocked(&state)?;
    id_ok(&id)?;
    Ok(compose::delete(&mut *lock(&state)?, &id)?)
}

#[tauri::command]
pub fn excel_source(state: State<'_, AppState>) -> CmdResult<excel::ExcelSource> {
    require_unlocked(&state)?;
    Ok(excel::source(&*lock(&state)?)?)
}

/// Người dùng chọn file Excel caption: nhớ đường dẫn và nhập ngay.
#[tauri::command]
pub async fn excel_choose(
    state: State<'_, AppState>,
    path: String,
) -> CmdResult<excel::ImportReport> {
    require_unlocked(&state)?;
    if path.len() > 1024 {
        return Err(CommandError("Đường dẫn quá dài.".into()));
    }
    with_db(&state, move |c| {
        excel::set_and_import(c, std::path::Path::new(&path))
    })
    .await
}

#[tauri::command]
pub async fn excel_reimport(state: State<'_, AppState>) -> CmdResult<excel::ImportReport> {
    require_unlocked(&state)?;
    with_db(&state, excel::reimport).await
}

const TEMPLATE: &[u8] = include_bytes!("../../shared/mau-caption.xlsx");

/// Lưu file Excel mẫu vào thư mục Tải về (không ghi đè file đã có). Trả đường dẫn.
#[tauri::command]
pub fn excel_save_template(app: tauri::AppHandle, dir: Option<String>) -> CmdResult<String> {
    // Thư mục người dùng chọn (hộp chọn thư mục có sẵn, không cần thêm quyền lưu file); không chọn thì Tải về.
    let dir = match dir.filter(|d| !d.trim().is_empty()) {
        Some(d) => {
            let p = std::path::PathBuf::from(&d);
            if d.len() > 1024 || !p.is_absolute() || !p.is_dir() {
                return Err(CommandError("Thư mục lưu không hợp lệ.".into()));
            }
            p
        }
        None => app
            .path()
            .download_dir()
            .map_err(|_| CommandError("Không tìm thấy thư mục Tải về của Windows.".into()))?,
    };
    let mut path = dir.join("Mau-caption-Content-Publisher.xlsx");
    let mut n = 2;
    while path.exists() && n < 100 {
        path = dir.join(format!("Mau-caption-Content-Publisher ({n}).xlsx"));
        n += 1;
    }
    std::fs::write(&path, TEMPLATE)
        .map_err(|e| CommandError(format!("Không lưu được file mẫu ({e}).")))?;
    Ok(path.to_string_lossy().into_owned())
}
