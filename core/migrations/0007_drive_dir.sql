-- 0.0.13: chọn thư mục chứa video tải từ Google Drive. NULL = mặc định (Videos\Content Publisher - Drive).
-- Không sửa 0001–0006 đã phát hành.
ALTER TABLE settings ADD COLUMN drive_download_dir TEXT;
