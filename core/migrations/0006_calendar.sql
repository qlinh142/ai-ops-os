-- 0.0.9: màn Lịch và Tự xếp lịch (P-035 phần khung giờ, P-036 phần xếp lịch).
-- Không sửa 0001–0005 đã phát hành.
-- Khung giờ đăng mỗi ngày, giờ Việt Nam, mảng JSON "HH:MM" tăng dần. Số khung = số bài tối đa mỗi ngày.
ALTER TABLE settings ADD COLUMN post_slots TEXT NOT NULL DEFAULT '["09:00","12:00","19:00"]';
-- Chế độ hiển thị YouTube mặc định khi tự xếp lịch: public | unlisted | private.
ALTER TABLE settings ADD COLUMN default_youtube_privacy TEXT NOT NULL DEFAULT 'public'
  CHECK (default_youtube_privacy IN ('public','unlisted','private'));
