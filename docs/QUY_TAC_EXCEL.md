# Quy tắc file caption (chống đăng trùng)

Áp dụng cho file Excel/Google Sheet caption (P-014) và thư mục video. Cùng nội dung có trong file mẫu (`shared/mau-caption.xlsx`, trang "Hướng dẫn") và khung "Caption từ Excel" trong phần mềm.

## Quy tắc cho người điền file

1. **Bắt buộc: luôn điền cột Link video** (link Google Drive). Phần mềm khớp video theo mã trong link; tên file đặt thế nào cũng không gây lỗi hay đăng trùng (file tải về kèm mã Drive trong tên, ký tự lạ được thay).
2. **Mỗi video chỉ một dòng** trong file (kể cả nhiều tab). Muốn đăng lại video cũ thì tạo bài tay ở màn Nội dung.
3. **Giữ nguyên dòng của video đã đăng**, không cần xóa.
4. **Caption mỗi dòng viết khác nhau**, nhất là dòng đầu (cũng là tiêu đề YouTube khi để trống cột tiêu đề).

## Phần mềm tự kiểm (từ 0.0.13)

| Tình huống | Xử lý |
| --- | --- |
| Hai dòng cùng một video | Giữ dòng đầu, bỏ dòng sau, ghi vào báo cáo |
| Nhập lại file, bài từ Excel còn là nháp | Từ 0.0.15: so từng trường với lần đồng bộ trước. Chỉ trường file đổi mà phần mềm chưa sửa mới lấy theo file |
| Sửa trong phần mềm rồi nhập lại file (từ 0.0.15) | File không đổi trường đó: giữ bản phần mềm. File cũng đổi (khác): bài vào "Cần chọn phiên bản" ở màn Lịch, giữ bản phần mềm tới khi bạn chọn; lần nhập sau không tự đổi trường đó |
| Nhập lại file, bài từ Excel đã lên lịch nhưng chưa đăng (từ 0.0.14) | Trường file đổi mà phần mềm chưa sửa (0.0.15) thì cập nhật theo file: rút lịch, lưu nội dung mới, đặt lại giờ cũ (hoặc giờ mới nếu cột Giờ đăng là giờ tương lai). Kiểm trước, nội dung mới lỗi hoặc nền tảng chưa kết nối thì giữ nguyên bài cũ và ghi lý do. Dưới 5 phút trước giờ đăng thì không đổi |
| Cột Nền tảng để trống mà bài đã có (từ 0.0.14) | Giữ nền tảng đang chọn trong phần mềm |
| Video đã đăng, đang đăng, cần xem lại, hoặc lên lịch từ bài soạn tay | Không tạo nháp mới, không sửa, báo "N bỏ qua vì video đã đăng hoặc đang đăng" |
| Video đổi tên, chuyển thư mục, chép thêm bản, tải lại từ Drive | Coi là cùng nội dung nếu cùng dung lượng và thời lượng: bỏ qua khi nhập, chặn khi đặt lịch |
| Đặt lịch (tay, "+ Thêm", Tự xếp lịch, Đăng ngay) cho video đã chờ đăng, đang đăng, đã đăng hoặc cần xem lại trên cùng nền tảng | Lõi từ chối, báo lý do; nền tảng khác vẫn đặt được |
| Kho có nhiều video cùng tên, dòng không có link | Chọn bản mới nhất, cảnh báo nên đặt tên khác hoặc thêm link |
| Caption giống hệt dòng khác, hoặc giống bài đã lên lịch/đã đăng | Cảnh báo (vẫn nhập), không chặn |
| Video đăng lỗi (failed) | Không tính là đã đăng, đặt lại được |

Không có quy tắc đặt tên video (chủ dự án quyết định 08/12): mọi dòng đều có link Drive nên tên không ảnh hưởng.

Ghi chú: so caption bỏ khoảng trắng thừa và không phân biệt hoa thường. Hai video khác nhau trùng đúng từng byte dung lượng và thời lượng gần như không xảy ra.
