-- 0.0.7: caption từ Google Sheet công khai và video từ thư mục Drive công khai (ADR-B-13).
-- Chỉ lưu mã file/thư mục (không phải bí mật). Khóa API nằm trong kho bí mật của máy.
-- Không sửa 0001–0004 đã phát hành.
ALTER TABLE settings ADD COLUMN caption_sheet_id TEXT;
ALTER TABLE settings ADD COLUMN video_drive_folder_id TEXT;
ALTER TABLE settings ADD COLUMN drive_last_report TEXT;      -- JSON tóm tắt lần đồng bộ gần nhất
