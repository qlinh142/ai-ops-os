-- 0.0.38: chế độ tự động theo cột "Trạng thái" trong file caption.
-- Không sửa 0001–0011 đã phát hành.
--
-- sheet_auto: 1 = bật. Khi bật: quét nguồn nội dung 15 phút/lần; dòng "Đăng ngay" được đăng ngay, dòng
-- trống được tự xếp lịch (tối đa 2 bài/ngày, cách bài khác 3 tiếng); bài đăng xong được ghi "Đã đăng"
-- vào cột Trạng thái của Google Sheet. Mặc định tắt: phần mềm vẫn chỉ tạo bài nháp như trước.
ALTER TABLE settings ADD COLUMN sheet_auto INTEGER NOT NULL DEFAULT 0;
