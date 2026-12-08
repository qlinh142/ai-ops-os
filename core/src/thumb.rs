//! Ảnh thu nhỏ video (0.0.23): đóng gói điểm ảnh BGRA thành ảnh BMP dạng `data:` để giao diện hiện bằng `<img>`
//! (CSP đã cho `img-src data:`). Lấy điểm ảnh từ hệ điều hành nằm ở src-tauri (Windows Shell), không ở lõi.

use base64::Engine;

/// Cạnh lớn nhất chấp nhận (điểm ảnh). Ảnh to hơn bị từ chối để lệnh không trả dữ liệu quá lớn.
pub const MAX_SIDE: u32 = 512;

/// BMP 32 bit, hàng từ trên xuống (`bgra` dài đúng `w * h * 4`). Sai kích thước thì trả `None`.
pub fn bmp_data_url(w: u32, h: u32, bgra: &[u8]) -> Option<String> {
    if w == 0 || h == 0 || w > MAX_SIDE || h > MAX_SIDE {
        return None;
    }
    let data_len = (w as usize) * (h as usize) * 4;
    if bgra.len() != data_len {
        return None;
    }
    let mut out = Vec::with_capacity(54 + data_len);
    // BITMAPFILEHEADER (14 byte)
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&((54 + data_len) as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&54u32.to_le_bytes());
    // BITMAPINFOHEADER (40 byte); chiều cao âm = hàng từ trên xuống.
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(w as i32).to_le_bytes());
    out.extend_from_slice(&(-(h as i32)).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    out.extend_from_slice(&(data_len as u32).to_le_bytes());
    out.extend_from_slice(&2835i32.to_le_bytes());
    out.extend_from_slice(&2835i32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(bgra);
    Some(format!("data:image/bmp;base64,{}", base64::engine::general_purpose::STANDARD.encode(out)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_header_and_pixels() {
        let url = bmp_data_url(2, 1, &[1, 2, 3, 255, 4, 5, 6, 255]).unwrap();
        let raw = base64::engine::general_purpose::STANDARD.decode(url.strip_prefix("data:image/bmp;base64,").unwrap()).unwrap();
        assert_eq!(&raw[0..2], b"BM");
        assert_eq!(raw.len(), 54 + 8);
        assert_eq!(i32::from_le_bytes(raw[22..26].try_into().unwrap()), -1);
        assert_eq!(&raw[54..], &[1, 2, 3, 255, 4, 5, 6, 255]);
    }

    #[test]
    fn rejects_bad_sizes() {
        assert!(bmp_data_url(0, 1, &[]).is_none());
        assert!(bmp_data_url(2, 2, &[0; 8]).is_none());
        assert!(bmp_data_url(MAX_SIDE + 1, 1, &vec![0; (MAX_SIDE as usize + 1) * 4]).is_none());
    }
}
