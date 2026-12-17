-- 0.0.37: quét nguồn nội dung mỗi ngày vào giờ người dùng chọn.
-- Không sửa 0001–0010 đã phát hành.
--
-- daily_scan_time: "HH:MM" giờ Việt Nam; NULL = tắt.
-- daily_scan_last: lần quét theo lịch gần nhất (UTC ISO), để mỗi mốc chỉ quét một lần. Máy tắt lúc tới giờ
-- thì quét ngay khi mở lại (chỉ đọc caption, tạo nháp và tải video; không đăng gì).
ALTER TABLE settings ADD COLUMN daily_scan_time TEXT;
ALTER TABLE settings ADD COLUMN daily_scan_last TEXT;
