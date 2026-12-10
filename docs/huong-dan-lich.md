# Hướng dẫn: Lịch và Tự xếp lịch (bản 0.0.10)

Màn **Lịch đăng bài** có hai tab. **Lịch tuần** hiện bài theo tuần: hàng là khung giờ đăng, cột là ngày. Bài có biểu tượng nền tảng (FB, IG, TH, YT) và trạng thái (Chờ đăng, Đã đăng, Lỗi, Cần kiểm tra).

![Lịch tuần](hinh/lich/2-lich-tuan.png)

## Cách 1. Tự xếp lịch (nhanh nhất)

1. Nhập caption ở **Nội dung** (file Excel trên máy, hoặc Đồng bộ ngay từ Google Drive).
2. Vào **Lịch đăng bài**, bấm **Tự xếp lịch**.
3. Lần đầu: sửa **Khung giờ đăng mỗi ngày** (ví dụ `09:00, 12:00, 19:00`), chọn chế độ YouTube, bấm **Lưu khung giờ**. Số khung giờ là số bài tối đa mỗi ngày.
4. Chọn **Bắt đầu từ** Hôm nay hoặc Ngày mai, bấm **Xem trước**.
5. Xem danh sách: bài có cột **Giờ đăng** trong Excel giữ đúng giờ đó; bài khác được rải lần lượt vào các khung giờ còn trống, theo thứ tự dòng trong Excel. Bài còn lỗi hoặc nền tảng chưa kết nối hiện lý do và không được xếp.
6. Bấm **Đặt lịch N bài**.

![Tự xếp lịch](hinh/lich/1-tu-xep-lich.png)

## Cách 2. Lên lịch sẵn trong file (tự làm hoặc nhờ Claude)

1. Trong **Tự xếp lịch**, bấm **Tải file mẫu lịch đăng**. File `Mau-caption-Content-Publisher.xlsx` lưu vào thư mục Tải về.
2. Điền trang **Caption**: Tên video, Link video, Caption, Hashtag, Tiêu đề YouTube, Nền tảng, **Giờ đăng** (giờ Việt Nam, dạng `08/12/2026 19:00`).
   - Nhờ Claude: mở trang **Nhờ Claude lên lịch** trong file, chép đoạn nhờ vào Claude cùng danh sách video, rồi dán bảng Claude trả về vào trang Caption.
3. Chọn file ở **Nội dung → Nguồn nội dung → Cài đặt, bước 2** (có khóa API Google thì phần mềm tải luôn video theo link).
4. Vào **Lịch đăng bài → Tự xếp lịch → Xem trước → Đặt lịch N bài**. Bài có Giờ đăng được đặt đúng giờ trong file.

## Sửa lịch

- **Kéo** bài sang ô khác để đổi giờ (chỉ bài còn Chờ đăng).
- **Bấm vào bài** để mở màn sửa: đổi video, caption, nền tảng, tiêu đề YouTube, giờ đăng và chế độ YouTube, rồi bấm **Lưu thay đổi**. Hoặc **Hủy lịch, đưa về bài nháp**. Bấm **← Quay lại** để về lịch.
- Bài đã bắt đầu đăng trên một nền tảng thì không sửa nội dung được nữa (tránh đăng hai bản khác nhau); màn sửa chỉ hiện trạng thái từng nền tảng.

![Sửa bài đã lên lịch](hinh/lich/5-sua-bai-da-len-lich.png)

Ở **Nội dung → Bài nháp**, sau khi nhập Excel hoặc đồng bộ Drive, bấm vào từng bài để sửa chi tiết như trên, rồi **Lưu nháp** hoặc **Lưu và lên lịch**.

![Sửa bài nháp](hinh/lich/6-sua-bai-nhap.png)
- Ô trống bấm **+ Thêm** để chọn một bài nháp đăng vào giờ đó.
- Bài đặt giờ lẻ (không trùng khung giờ) hiện ở hàng **Giờ khác**.

## Bài cần xử lý

Tab **Danh sách** liệt kê mọi bài đã lên lịch theo nền tảng. Bài lỡ giờ (máy tắt quá 15 phút sau giờ đăng), đăng lỗi hoặc cần kiểm tra nằm ở nhóm **Cần bạn xử lý** trên cùng, kèm nút Đăng ngay, Đổi giờ, Đăng lại hoặc Bài đã lên. Khi có bài như vậy, tab Lịch tuần hiện dòng báo đỏ.

![Danh sách](hinh/lich/4-danh-sach.png)

## Lưu ý

- Phần mềm phải đang chạy (bật **Tự chạy cùng Windows** ở Cài đặt → Chạy nền) thì bài mới đăng đúng giờ. Máy tắt quá 15 phút sau giờ đăng thì bài không tự đăng, hiện "Lỡ giờ" ở Lịch đăng bài → Danh sách để bạn chọn giờ mới.
- Tạm dừng mọi bài: **Lịch đăng bài → Danh sách → Tạm dừng**.

## Tên màn hình từ bản 0.0.10

| Trước | Từ 0.0.10 |
| --- | --- |
| Soạn bài | **Nội dung → Bài nháp** |
| Kho video | **Nội dung → Thư mục video** |
| Hàng đợi | **Lịch đăng bài → Danh sách** (có bài cần xử lý: lỡ giờ, lỗi, cần kiểm tra; nút Tạm dừng) |
