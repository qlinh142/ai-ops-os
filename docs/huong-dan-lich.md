# Hướng dẫn: Lịch và Tự xếp lịch (bản 0.0.10)

Màn **Lịch** hiện bài theo tuần: hàng là khung giờ đăng, cột là ngày. Bài có biểu tượng nền tảng (FB, IG, TH, YT) và trạng thái (Chờ đăng, Đã đăng, Lỗi, Cần kiểm tra).

![Lịch tuần](hinh/lich/2-lich-tuan.png)

## Cách 1. Tự xếp lịch (nhanh nhất)

1. Nhập caption ở **Soạn bài** (file Excel trên máy, hoặc Đồng bộ ngay từ Google Drive).
2. Vào **Lịch**, bấm **Tự xếp lịch**.
3. Lần đầu: sửa **Khung giờ đăng mỗi ngày** (ví dụ `09:00, 12:00, 19:00`), chọn chế độ YouTube, bấm **Lưu khung giờ**. Số khung giờ là số bài tối đa mỗi ngày.
4. Chọn **Bắt đầu từ** Hôm nay hoặc Ngày mai, bấm **Xem trước**.
5. Xem danh sách: bài có cột **Giờ đăng** trong Excel giữ đúng giờ đó; bài khác được rải lần lượt vào các khung giờ còn trống, theo thứ tự dòng trong Excel. Bài còn lỗi hoặc nền tảng chưa kết nối hiện lý do và không được xếp.
6. Bấm **Đặt lịch N bài**.

![Tự xếp lịch](hinh/lich/1-tu-xep-lich.png)

## Cách 2. Lên lịch sẵn trong file (tự làm hoặc nhờ Claude)

1. Trong **Tự xếp lịch**, bấm **Tải file mẫu lịch đăng**. File `Mau-caption-Content-Publisher.xlsx` lưu vào thư mục Tải về.
2. Điền trang **Caption**: Tên video, Link video, Caption, Hashtag, Tiêu đề YouTube, Nền tảng, **Giờ đăng** (giờ Việt Nam, dạng `08/12/2026 19:00`).
   - Nhờ Claude: mở trang **Nhờ Claude lên lịch** trong file, chép đoạn nhờ vào Claude cùng danh sách video, rồi dán bảng Claude trả về vào trang Caption.
3. Chọn file ở **Soạn bài → Caption từ Excel** (hoặc bấm **Đồng bộ ngay** ở khung Google Drive để tải video theo link).
4. Vào **Lịch → Tự xếp lịch → Xem trước → Đặt lịch N bài**. Bài có Giờ đăng được đặt đúng giờ trong file.

## Sửa lịch

- **Kéo** bài sang ô khác để đổi giờ (chỉ bài còn Chờ đăng).
- **Bấm vào bài** để xem từng nền tảng, đổi giờ bất kỳ, hoặc **Hủy lịch** (bài quay lại Soạn bài).
- Ô trống bấm **+ Thêm** để chọn một bài nháp đăng vào giờ đó.
- Bài đặt giờ lẻ (không trùng khung giờ) hiện ở hàng **Giờ khác**.

## Lưu ý

- Phần mềm phải đang chạy (bật **Tự chạy cùng Windows** ở Cài đặt → Chạy nền) thì bài mới đăng đúng giờ. Máy tắt quá 15 phút sau giờ đăng thì bài không tự đăng, hiện "Lỡ giờ" ở Hàng đợi để bạn chọn giờ mới.
- Tạm dừng mọi bài: **Hàng đợi → Tạm dừng**.
