-- D3 (P-020, P-014): bài nháp lưu nền tảng đã chọn ở cấp bài, vì target cần tài khoản đã kết nối
-- (target chỉ tạo khi đặt lịch, bản 0.0.4). Caption dùng chung mọi nền tảng (PRODUCT_SPEC P-014).
-- Không sửa 0001–0003 đã phát hành.
ALTER TABLE posts ADD COLUMN platforms TEXT NOT NULL DEFAULT '[]';      -- JSON mảng tên nền tảng
ALTER TABLE posts ADD COLUMN youtube_title TEXT;
ALTER TABLE posts ADD COLUMN source TEXT NOT NULL DEFAULT 'manual' CHECK (source IN ('manual','excel'));
ALTER TABLE posts ADD COLUMN planned_at TEXT;                           -- giờ đăng mong muốn (từ Excel), ISO UTC
CREATE INDEX posts_by_video ON posts (video_id, source);

ALTER TABLE settings ADD COLUMN caption_excel_path TEXT;
ALTER TABLE settings ADD COLUMN caption_excel_imported_mtime TEXT;      -- mtime file lần nhập gần nhất
ALTER TABLE settings ADD COLUMN caption_excel_last_report TEXT;          -- JSON tóm tắt lần nhập gần nhất
