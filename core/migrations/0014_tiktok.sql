-- 0.0.44: TikTok ở chế độ gửi vào hộp thư (video.upload). Tài khoản TikTok là một dòng trong settings
-- (token ở Windows Credential Manager, không ở đây). Mỗi lần gửi một dòng tiktok_sends để chống gửi trùng
-- và đếm giới hạn 5 video chờ trong 24 giờ của TikTok.
ALTER TABLE settings ADD COLUMN tiktok_open_id TEXT;
ALTER TABLE settings ADD COLUMN tiktok_name TEXT;
ALTER TABLE settings ADD COLUMN tiktok_connected_at TEXT;

CREATE TABLE tiktok_sends (
  id TEXT PRIMARY KEY,
  video_id TEXT NOT NULL REFERENCES videos(id),
  post_id TEXT REFERENCES posts(id) ON DELETE SET NULL,
  publish_id TEXT,
  -- uploading: đang tải; sent: đã vào hộp thư; posted: người dùng đã đăng; failed: lỗi (gửi lại được).
  status TEXT NOT NULL CHECK (status IN ('uploading', 'sent', 'posted', 'failed')),
  error TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
CREATE INDEX tiktok_sends_video ON tiktok_sends(video_id);
