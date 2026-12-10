-- 0.0.29: mỗi video một mã số ngắn (hiện là V-0012) để tìm và đối chiếu video với bài đăng.
-- Không sửa 0001–0009 đã phát hành.
ALTER TABLE videos ADD COLUMN code INTEGER;

-- Video đã có: đánh số theo thứ tự phần mềm thấy lần đầu.
UPDATE videos SET code = (
  SELECT n FROM (SELECT id, ROW_NUMBER() OVER (ORDER BY first_seen_at, id) AS n FROM videos) x
  WHERE x.id = videos.id
);
CREATE UNIQUE INDEX videos_by_code ON videos (code);

-- Video mới: lấy số kế tiếp (video thiếu file chỉ đổi trạng thái, không xóa dòng, nên mã giữ nguyên).
CREATE TRIGGER videos_code_assign AFTER INSERT ON videos WHEN NEW.code IS NULL
BEGIN
  UPDATE videos SET code = (SELECT COALESCE(MAX(code), 0) + 1 FROM videos) WHERE id = NEW.id;
END;
