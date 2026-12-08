# Quy tắc đặt tên video và caption (chống đăng trùng)

Áp dụng cho file Excel/Google Sheet caption (P-014) và thư mục video. Cùng nội dung có trong file mẫu (`shared/mau-caption.xlsx`, trang "Hướng dẫn") và khung "Caption từ Excel" trong phần mềm.

## Quy tắc cho người điền file

1. **Tên video = ngày hoàn thành + mã editor + số thứ tự trong ngày**, dạng `ngàythángnăm-MÃEDITOR-số`.
   - Ví dụ: hoàn thành 25/11/2026, editor mã `ED01`, video thứ nhất trong ngày → `25112026-ED01-01.mp4`; video thứ hai → `25112026-ED01-02.mp4`.
   - Số thứ tự cần có vì một editor có thể xong nhiều video trong một ngày; thiếu nó hai video sẽ trùng tên.
   - Ngày đủ 8 chữ số (`05122026`, không viết `5122026`). Mã editor cố định cho mỗi người, viết hoa, không dấu, không khoảng trắng.
   - Không dùng tên chung như "video 1", "final", "Copy". Tên file trên Drive và cột Tên video trong Excel giống nhau.
2. **Có link Google Drive thì luôn điền cột Link video.** Phần mềm khớp theo mã link, không phụ thuộc tên file.
3. **Mỗi video chỉ một dòng** trong file (kể cả nhiều tab). Muốn đăng lại video cũ thì tạo bài tay ở màn Nội dung.
4. **Giữ nguyên dòng của video đã đăng**, không cần xóa.
5. **Caption mỗi dòng viết khác nhau**, nhất là dòng đầu (cũng là tiêu đề YouTube khi để trống cột tiêu đề).

## Phần mềm tự kiểm (từ 0.0.13)

| Tình huống | Xử lý |
| --- | --- |
| Hai dòng cùng một video | Giữ dòng đầu, bỏ dòng sau, ghi vào báo cáo |
| Nhập lại file khi video đã lên lịch hoặc đã đăng | Không tạo nháp mới, báo "N bỏ qua vì video đã lên lịch hoặc đã đăng" |
| Video đổi tên, chuyển thư mục, chép thêm bản, tải lại từ Drive | Coi là cùng nội dung nếu cùng dung lượng và thời lượng: bỏ qua khi nhập, chặn khi đặt lịch |
| Đặt lịch (tay, "+ Thêm", Tự xếp lịch, Đăng ngay) cho video đã chờ đăng, đang đăng, đã đăng hoặc cần xem lại trên cùng nền tảng | Lõi từ chối, báo lý do; nền tảng khác vẫn đặt được |
| Kho có nhiều video cùng tên, dòng không có link | Chọn bản mới nhất, cảnh báo nên đặt tên khác hoặc thêm link |
| Caption giống hệt dòng khác, hoặc giống bài đã lên lịch/đã đăng | Cảnh báo (vẫn nhập), không chặn |
| Video đăng lỗi (failed) | Không tính là đã đăng, đặt lại được |

Ghi chú: so caption bỏ khoảng trắng thừa và không phân biệt hoa thường. Hai video khác nhau trùng đúng từng byte dung lượng và thời lượng gần như không xảy ra.
