-- 0.0.18: tải video Drive không trùng và tự tải lại khi Google chặn.
-- Không sửa 0001–0008 đã phát hành.
--
-- videos.drive_id: video có sẵn trên máy (người dùng tự tải hoặc tự chép, tên không có mã Drive) được
-- nhận là cùng file trên Drive khi trùng tên và dung lượng. Ghi mã ở đây để lần sau không tải lại.
ALTER TABLE videos ADD COLUMN drive_id TEXT;
CREATE INDEX videos_by_drive_id ON videos (drive_id);

-- Video bị Google chặn (giới hạn lượt gọi, hoặc file bị tải quá nhiều): tự đồng bộ lại lúc drive_retry_at.
-- drive_retry_round đếm số lần liên tiếp không tải thêm được video nào (tối đa 4, sau đó dừng tự thử).
-- 0 = không chờ gì. drive_auto_retry: người dùng bật/tắt việc tự tải tiếp (mặc định bật).
ALTER TABLE settings ADD COLUMN drive_retry_at TEXT;
ALTER TABLE settings ADD COLUMN drive_retry_round INTEGER NOT NULL DEFAULT 0;
ALTER TABLE settings ADD COLUMN drive_auto_retry INTEGER NOT NULL DEFAULT 1;
