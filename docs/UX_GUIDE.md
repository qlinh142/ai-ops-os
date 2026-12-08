# Hướng dẫn giao diện và luồng sử dụng (chốt 08/12/2026)

Nguồn: bản "Phong cách thiết kế, giao diện và luồng sử dụng" chủ dự án gửi 08/12, cùng các điều chỉnh đã thống nhất. Màu, chữ, khoảng cách cụ thể xem `style.md`. Tài liệu này là tiêu chí nghiệm thu cho các bản 0.0.20–0.0.23.

## 1. Tinh thần

Content Publisher là **bảng điều hành vận hành nội dung**: sạch, tin cậy, có tổ chức, thao tác nhanh, ít căng thẳng khi xử lý vài chục đến vài trăm video. Không phải dashboard analytics, không phải form đăng bài lớn, không phải wizard nhiều bước. Không gradient, không hình minh họa trang trí, không thẻ KPI không dẫn tới hành động.

Mở app lên, người dùng trả lời được ngay: **Hệ thống có ổn không? Có việc gì cần tôi xử lý không? Tôi đang có bao nhiêu nội dung? Tuần này sẽ đăng gì?**

## 2. Bốn câu hỏi = bốn màn chính

| Màn | Câu hỏi | Chứa |
|---|---|---|
| Nội dung | Tôi có gì? | Nguồn nội dung, đồng bộ, bài nháp, lỗi kiểm tra, chọn nền tảng, bàn giao sang Lịch |
| Lịch đăng | Cái gì sẽ xảy ra? | Trạng thái hệ thống, Hôm nay, Cần xử lý, lịch tuần, Tự xếp lịch, xem trước |
| Hàng đợi | Cái gì đang diễn ra? | Chờ đăng, đang đăng, lỗi, cần kiểm tra, lỡ giờ |
| Lịch sử | Cái gì đã xảy ra? | Bài đã đăng: tìm, lọc nền tảng, link bài |

Điều hướng theo mô hình của người dùng, không theo bảng trong database.

## 3. Khung màn hình

- **Chỉ một sidebar** bên trái (không thêm thanh menu trên): Nội dung, Lịch đăng, Hàng đợi, Lịch sử | Tài khoản, Cài đặt. Cuối sidebar: phiên bản, nút Khóa.
- **Trạng thái bộ đăng** luôn hiện ở góc phải trên: "● Bộ đăng đang hoạt động" (xanh lá) hoặc "⏸ Bộ đăng đang tạm dừng" (vàng). Có sự cố tài khoản thì đổi màu cảnh báo.
- Không chuông thông báo, không avatar: app chạy trên một máy một người; điều cần báo nằm ở Cần xử lý.

## 4. Màu theo nghĩa

Teal: thương hiệu, điều hướng đang chọn, nút chính. Xanh lá: thành công, đã đăng, hệ thống bình thường. Xanh dương: chờ đăng, thông tin trung tính. Vàng: cảnh báo, cần kiểm tra, lỡ giờ, cần quyết định. Đỏ: lỗi. Xám: phụ, tắt, metadata. Đang chọn = viền và nền nhạt, không dùng màu trạng thái.

## 5. Màn Nội dung

- **Nguồn nội dung là một khối gọn**, không phải hai thẻ Excel và Drive. Khi đã thiết lập, chỉ cần:
  - File: tên file Excel/Sheet · Google Drive: ✓ Sẵn sàng · Đồng bộ gần nhất: giờ
  - Một dòng số liệu: mới · không đổi · thiếu video · cần kiểm tra
  - [Đồng bộ ngay] [Chi tiết]
  - Thư mục video, khóa API, link Sheet/thư mục Drive nằm trong **Chi tiết** hoặc **Cài đặt**. Mục tiêu: **Bài nháp xuất hiện sớm trên màn hình**.
- **Bài nháp dạng hàng ngang**: chọn · tên video · đoạn đầu caption · nền tảng · trạng thái · [Sửa]. Lỗi hiện ngay trên hàng (ví dụ "Threads: 613/500 ký tự", "+2 lỗi khác"), không chỉ "1 lỗi".
- **Mặc định không chọn bài nào** ("0/71 đã chọn", nút "Chọn tất cả 71").
- **Nút chính "Tự xếp lịch N bài" chỉ đếm bài hợp lệ.** Có 71 bài mà 8 bài lỗi thì nút ghi "Tự xếp lịch 63 bài", bên cạnh "8 bài chưa sẵn sàng" bấm được để lọc ra xem lỗi. Hệ thống nói thật ngay từ đầu.
- "Áp dụng thay đổi" (đổi nền tảng hàng loạt) là nút phụ, tắt khi chưa đổi gì; bấm xong phải báo đã làm gì.
- **Bàn giao sang Lịch**: bấm "Tự xếp lịch N bài" chuyển thẳng sang Lịch đăng với Tự xếp lịch đã mở cho đúng các bài đó. Người dùng không phải nhớ chuyển tab.

## 6. Màn Lịch đăng (0.0.21)

- Thứ tự: trạng thái hệ thống → Hôm nay → Cần xử lý → lịch.
- Sức chứa: đầu tuần "9/21 khung đã dùng"; mỗi ngày "2/3 bài · còn 1 chỗ".
- Lưới theo khung giờ mặc định (09:00 · 12:00 · 19:00) **nhưng bài có giờ lẻ từ Excel (ví dụ 10:30) hiện đúng giờ đó**, không ép về khung.
- Tự xếp lịch là khung trượt bên phải, chỉ mở khi bấm; cấu hình ít dùng có link "Chỉnh trong Cài đặt". Hướng dẫn nâng cao (nhập giờ từ Excel, nhờ Claude) nằm sau nút "?".
- **Xem trước không bao giờ bị nhầm là lịch thật**: thẻ viền nét đứt, nền nhạt, nhãn "Dự kiến", băng báo cố định "Đây là lịch xem trước", nút rõ "Đặt lịch N bài". Chỉ sau khi bấm mới thành lịch thật.
- Lịch trống nói đúng tình hình: "Chưa có bài nào được lên lịch tuần này. 71 bài đang sẵn sàng. [Tự xếp lịch 71 bài] [+ Thêm thủ công]".

## 7. Hàng đợi (0.0.22)

- Gom theo bài: một bài một hàng, mỗi nền tảng một trạng thái (✓ đã đăng xanh lá, ◷ chờ đăng xanh dương, ⚠ cần kiểm tra vàng, ✕ lỗi đỏ).
- **Gom ở phần hiển thị, thao tác vẫn theo từng nền tảng**: bấm "Threads · Lỗi" thì xử lý riêng Threads. Không gộp 4 lượt đăng thành một trạng thái chung.
- Không có ô "đã đăng 7 ngày": bài đã đăng thuộc Lịch sử.

## 8. Ngoại lệ

- Mọi lỗi đi kèm hành động ngay cạnh. Không trang lỗi rời rạc.
- Lỗi (failed) = chắc chắn chưa đăng: Đăng lại, Đổi giờ, Hủy.
- Cần kiểm tra (needs_review): hướng dẫn kiểm tra trên nền tảng → "Bài đã lên" (dán link) hoặc "Chưa lên" (mới được đăng lại). Không bao giờ tự đăng lại.
- Lỡ giờ quá 15 phút: không tự đăng; "Đăng tất cả ngay" / "Xếp lại lịch" do người dùng bấm.
- Xung đột đồng bộ: không bật popup; vào Cần xử lý; giữ bản trong phần mềm cho tới khi người dùng chọn.

## 9. Quy tắc chung

Một màn một mục đích chính. Một lỗi luôn có hành động xử lý. CTA mô tả đúng chuyện sẽ xảy ra. Không bắt người dùng nhớ bước tiếp theo. Không lặp thông tin giữa các tab nếu không cần. Không lộ thuật ngữ kỹ thuật. Tự động chỉ dừng ở chỗ cần người quyết định.

## 10. Lộ trình

| Bản | Mục tiêu | Tiêu chí thành công |
|---|---|---|
| 0.0.19 | Độ tin cậy | Chuyển/ghép lại video không làm bài lỗi |
| 0.0.20 | Chuẩn bị nội dung | Hiểu nguồn nội dung, đưa bài sang Lịch tự nhiên (mục 3, 5) |
| 0.0.21 | Lên lịch | Nhìn tuần, sức chứa, xem trước, xác nhận dễ (mục 6) |
| 0.0.22 | Vận hành | Theo dõi đăng và xử lý ngoại lệ không cần hiểu target/backend (mục 7); Cài đặt, Tài khoản theo nhóm |
| 0.0.23 | Polish | Ảnh thu nhỏ video (cần quyết định quyền đọc file hoặc giải mã trong lõi), chỉ làm nếu sau khi dùng vẫn khó phân biệt video |
