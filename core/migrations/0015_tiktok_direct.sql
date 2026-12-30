-- 0.0.55: TikTok đăng thẳng (Direct Post, quyền video.publish) bên cạnh gửi vào hộp thư.
-- inbox: vào hộp thư, người dùng bấm Đăng trong TikTok; direct: đăng thẳng lên kênh kèm caption.
-- Dòng cũ đều là inbox. Giới hạn 5 video chờ mỗi 24 giờ chỉ tính dòng inbox.
ALTER TABLE tiktok_sends ADD COLUMN mode TEXT NOT NULL DEFAULT 'inbox' CHECK (mode IN ('inbox', 'direct'));
