//! Ảnh thu nhỏ video (0.0.23). Lấy ảnh Windows Explorer đã có cho file (Windows Shell, không cần ffmpeg,
//! không mở thêm quyền webview); trả về ảnh `data:` qua lệnh. Giao diện chỉ gửi mã video, không gửi đường dẫn.

use std::collections::HashMap;

use tauri::State;

use crate::commands::{require_unlocked, with_db, CmdResult, CommandError};
use crate::AppState;

/// Chiều rộng ảnh thu nhỏ yêu cầu (Windows có thể trả to hơn một chút, tối đa `thumb::MAX_SIDE`).
#[cfg_attr(not(windows), allow(dead_code))]
const SIZE: i32 = 160;
const MAX_IDS: usize = 200;

/// Ảnh thu nhỏ cho các video theo mã. Video không có ảnh (máy không phải Windows, file mất, Windows chưa tạo ảnh) thì bỏ qua.
#[tauri::command]
pub async fn video_thumbs(state: State<'_, AppState>, ids: Vec<String>) -> CmdResult<HashMap<String, String>> {
    require_unlocked(&state)?;
    if ids.len() > MAX_IDS || ids.iter().any(|i| i.is_empty() || i.len() > 64) {
        return Err(CommandError("Danh sách video không hợp lệ.".into()));
    }
    let paths = with_db(&state, move |c| {
        let mut out = Vec::new();
        for id in ids {
            if let Ok(v) = ai_ops_core::library::get_video(c, &id) {
                out.push((id, v.source_path));
            }
        }
        Ok(out)
    })
    .await?;
    // COM cần luồng riêng (STA); chạy ngoài luồng async.
    let thumbs = tauri::async_runtime::spawn_blocking(move || {
        std::thread::spawn(move || shell::thumbs(&paths)).join().unwrap_or_default()
    })
    .await
    .unwrap_or_default();
    Ok(thumbs)
}

#[cfg(not(windows))]
mod shell {
    use std::collections::HashMap;
    pub fn thumbs(_paths: &[(String, String)]) -> HashMap<String, String> {
        HashMap::new()
    }
}

#[cfg(windows)]
mod shell {
    use std::collections::HashMap;
    use std::ffi::c_void;

    use windows::core::HSTRING;
    use windows::Win32::Foundation::SIZE;
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW, BITMAP, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HGDIOBJ,
    };
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF};

    pub fn thumbs(paths: &[(String, String)]) -> HashMap<String, String> {
        let mut out = HashMap::new();
        // SAFETY: luồng riêng do lệnh tạo, khởi tạo và giải phóng COM trong cùng luồng.
        let init = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        for (id, path) in paths {
            if let Some(url) = one(path) {
                out.insert(id.clone(), url);
            }
        }
        if init.is_ok() {
            unsafe { CoUninitialize() };
        }
        out
    }

    fn one(path: &str) -> Option<String> {
        // SAFETY: gọi API Windows Shell/GDI theo tài liệu; mọi HBITMAP/HDC tạo ra đều được giải phóng.
        unsafe {
            let factory: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(path), None).ok()?;
            // 1 = BIGGERSIZEOK, 8 = THUMBNAILONLY (không lấy biểu tượng chung khi file chưa có ảnh).
            let hbmp = factory.GetImage(SIZE { cx: super::SIZE, cy: super::SIZE }, SIIGBF(1 | 8)).ok()?;
            let obj: HGDIOBJ = hbmp.into();
            let mut bm = BITMAP::default();
            let got = GetObjectW(obj, std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut BITMAP as *mut c_void));
            let (w, h) = (bm.bmWidth, bm.bmHeight.abs());
            let mut result = None;
            if got != 0 && w > 0 && h > 0 && w as u32 <= ai_ops_core::thumb::MAX_SIDE && h as u32 <= ai_ops_core::thumb::MAX_SIDE {
                let mut info = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: w,
                        biHeight: -h,
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB.0,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                let mut buf = vec![0u8; (w * h * 4) as usize];
                let dc = CreateCompatibleDC(None);
                let lines = GetDIBits(dc, hbmp, 0, h as u32, Some(buf.as_mut_ptr() as *mut c_void), &mut info, DIB_RGB_COLORS);
                let _ = DeleteDC(dc);
                if lines == h {
                    // Ảnh Shell có kênh alpha 0 ở nhiều máy; đặt đục để trình duyệt không vẽ trong suốt.
                    for px in buf.chunks_exact_mut(4) {
                        px[3] = 255;
                    }
                    result = ai_ops_core::thumb::bmp_data_url(w as u32, h as u32, &buf);
                }
            }
            let _ = DeleteObject(obj);
            result
        }
    }
}
