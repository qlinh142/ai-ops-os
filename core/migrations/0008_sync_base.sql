-- 0.0.15: đồng bộ an toàn Excel/Sheet ↔ phần mềm (P-066, luật bất biến 3).
-- Không sửa 0001–0007 đã phát hành.
--
-- Mốc đồng bộ: giá trị từng trường của bài sau lần đồng bộ gần nhất mà phần mềm và file khớp nhau.
-- So ba bên (mốc, bản file, bản phần mềm) để biết bên nào đổi. NULL ở một cột = giá trị rỗng
-- (không có tiêu đề, không có giờ). Bài tạo trước 0.0.15 không có dòng nào ở đây.
CREATE TABLE sync_base (
  post_id       TEXT PRIMARY KEY REFERENCES posts(id) ON DELETE CASCADE,
  caption       TEXT,
  youtube_title TEXT,
  platforms     TEXT,   -- mảng JSON đã sắp xếp
  planned_at    TEXT,   -- ISO-8601 UTC
  updated_at    TEXT NOT NULL
);

-- Trường mà cả file và phần mềm cùng sửa (khác nhau): chờ người dùng chọn. Trong lúc chờ, bài giữ
-- bản phần mềm và các lần đồng bộ sau không tự đổi trường này, chỉ cập nhật bản file mới nhất.
CREATE TABLE sync_conflicts (
  post_id     TEXT NOT NULL REFERENCES posts(id) ON DELETE CASCADE,
  field       TEXT NOT NULL CHECK (field IN ('caption','youtube_title','platforms','planned_at')),
  file_value  TEXT,     -- giá trị trong file (cùng dạng với cột ở sync_base)
  detected_at TEXT NOT NULL,
  PRIMARY KEY (post_id, field)
);
