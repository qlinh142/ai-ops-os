# Quy trình bảo mật — AI Ops OS · Content Publisher

Cập nhật: 06/12/2026 · Áp dụng từ bản v0.0 nội bộ (phần mềm PC độc lập, mô hình B) · Trạng thái: đang bàn, chờ chốt cách xử lý khóa bí mật Meta (phương án 1: hàm đổi mã trên cloud)

Sơ đồ luồng đăng nhập: [`so-do/4-dang-nhap-meta-ham-doi-ma.png`](so-do/4-dang-nhap-meta-ham-doi-ma.png)

## 1. Các thành phần và mức nguy hiểm khi lộ

| Thành phần | Vai trò | Nằm ở đâu | Nếu lộ | Cách xử lý |
| --- | --- | --- | --- | --- |
| App ID (Meta), Client ID (Google) | Định danh app của công ty | Trong phần mềm, công khai | Gần như không sao | Không cần |
| Token đăng nhập Google cho Nguồn nội dung (0.0.36) | Đọc Sheet và tải video Drive mà tài khoản đó xem được (quyền `drive.readonly`, không sửa xóa file Drive). Từ 0.0.38 thêm quyền `spreadsheets` để ghi "Đã đăng" vào cột Trạng thái: token sửa được mọi Google Sheet tài khoản đó có quyền sửa; phần mềm chỉ ghi ô Trạng thái của file caption | Windows Credential Manager (`google-drive-login`), cùng email | Trung bình: lộ token thì người khác đọc được Drive của tài khoản đó tới khi thu hồi | Đăng xuất trong Nguồn nội dung, thu hồi ở myaccount.google.com/permissions |
| Khóa API Google (0.0.7) | Đọc Sheet và tải video công khai | Windows Credential Manager | Thấp: chỉ đọc file đã công khai, tốn hạn mức miễn phí của project | Xóa khóa, tạo khóa mới trong Google Cloud |
| Mã tạm | Bằng chứng người dùng vừa bấm "Cho phép" | Đi qua phần mềm và hàm đổi mã vài giây | Rủi ro rất thấp: dùng 1 lần, hết hạn sau vài phút, cần khóa bí mật mới đổi được | Không cần |
| App Secret (khóa bí mật Meta) | Chứng minh đúng là app công ty khi đổi mã lấy token | Chỉ trong kho bí mật của hàm cloud | Nghiêm trọng: mạo danh app để lừa người khác cấp quyền, Meta có thể khóa app | Đổi khóa mới trên Meta (vài phút) |
| Token Meta (~60 ngày), refresh token Google | Chìa khóa đăng bài lên Page/kênh của một người | Kho khóa Windows trên máy người đó | Nghiêm trọng với tài khoản đó: đăng, xóa bài cho tới khi hết hạn | Gỡ quyền app trong cài đặt Facebook/Google, token chết ngay |

Token chỉ xin quyền đăng và quản lý bài: không đổi được mật khẩu, không chiếm quyền admin Page, không đọc tin nhắn, không chạy quảng cáo.

## 2. Kẻ xấu có thể làm gì

- **Có token một Page/kênh:** đăng bài lừa đảo, cờ bạc, link độc; xóa nội dung; đăng nội dung vi phạm để Page/kênh bị phạt hoặc khóa; làm mất uy tín thương hiệu.
- **Có khóa bí mật:** dựng trang giả mang tên app công ty để lừa người khác cấp quyền; nếu Meta phát hiện, app bị khóa và cả công ty ngừng đăng. Riêng khóa không mở được Page nào của công ty.
- **Chiếm cả máy nhân viên (mã độc):** nặng nhất, lấy được cả mật khẩu trình duyệt, ngân hàng trên máy; không riêng gì phần mềm này.
- Thực tế, mất Page chủ yếu do bấm link giả hoặc tải file "hợp đồng quảng cáo" chứa mã độc, ít khi do lộ token của app.

## 3. Điểm có thể bị tấn công và cách phòng

| Điểm | Nguy cơ | Cách phòng |
| --- | --- | --- |
| Hàm đổi mã trên cloud | Bị gọi liên tục hoặc gửi mã tạm lấy trộm | Chỉ đổi mã kèm chuỗi kiểm tra do phần mềm vừa tạo; Meta chỉ trả mã về địa chỉ khai báo trước; giới hạn số lần gọi; không lưu dữ liệu. Kẻ xấu tự gọi cũng chỉ nhận token của chính họ |
| Khóa bí mật | Tài khoản cloud hoặc Meta Developers bị chiếm | Cất trong kho bí mật của cloud, không nằm trong code; xác thực 2 lớp; ít người giữ quyền quản trị; đổi khóa định kỳ |
| Token trên máy | Mã độc, mất máy, nhân viên nghỉ | Kho khóa Windows mã hóa theo tài khoản Windows; mật khẩu máy và BitLocker; chỉ xin quyền đăng bài; nút Ngắt kết nối |
| Bản cập nhật | Bản cập nhật giả chứa mã độc | Ký số mọi bản cập nhật (minisign), phần mềm từ chối gói sai chữ ký, không ghi phiên bản trong phần đã ký, hoặc cũ hơn bản đang chạy (chặn hạ cấp). Khóa công khai gắn vào phần mềm lúc dựng bản phát hành; khóa bí mật và mật khẩu được tạo ngay trên máy GitHub (workflow tao-khoa-ky) và chỉ nằm ở GitHub Secrets, không ai nhìn thấy, không nằm trong repo. Mất khóa thì không phát hành cập nhật được nữa (người dùng phải cài lại bằng tay); lộ khóa thì đổi khóa và phát hành bản cài tay |
| Đăng nhập Google (YouTube) | Lấy trộm mã tạm qua cổng loopback | PKCE S256 + `state` ngẫu nhiên mỗi lần; cổng chỉ nghe 127.0.0.1, đóng sau một lần chuyển về hoặc 5 phút; mã ứng dụng Google (Client ID/secret loại Desktop app) chỉ đến từ GitHub Secrets lúc dựng, không nằm trong repo; secret không bao giờ nằm trong địa chỉ mở trình duyệt |
| Hàm đổi mã (Firebase) | Gọi trái phép đường cấp chỗ tải video | Chỉ cấp khi token Threads hợp lệ (hỏi lại Threads); giới hạn 1 GB, địa chỉ ký hết hạn 1 giờ (ghi) và 3 giờ (đọc); file tự xóa sau 1 ngày; tối đa 3 phiên chạy; triển khai từ Cloud Shell, không có khóa tài khoản dịch vụ |
| Hàm đổi mã TikTok (`/tiktok-token`, `/tiktok-refresh`) | Dùng hàm để đổi mã của người khác | Client secret chỉ ở Secret Manager; phần mềm chỉ có Client key (không bí mật). Đổi mã cần `code_verifier` PKCE chỉ máy người dùng biết; `redirect_uri` phải là `http://127.0.0.1:<cổng>/callback/`; hàm không lưu và không log token |
| Khóa API Google (Drive, Sheets) | Lộ khóa: người khác dùng hạn mức của project để đọc file công khai | Giới hạn khóa đúng 2 API; chỉ đọc được file đã công khai, không mở được file riêng tư; cất trong Credential Manager, không trả giao diện, không ghi log; lộ thì xóa khóa trong Google Cloud và tạo khóa mới |
| Thư mục Drive công khai (ADR-B-13) | Ai có link xem được video chưa đăng | Chỉ gửi link trong team; campaign cần giữ kín để ngoài thư mục chung; phần mềm chỉ đọc, không sửa Drive |
| Video tải từ Drive | Link trỏ tới file lạ | Chỉ nhận link tên miền Google, mã file kiểm ký tự; chỉ tải `.mp4`/`video/mp4`, tối đa 4 GB; tên file trên máy được làm sạch, luôn nằm trong thư mục tải về |
| Nhân viên | Trang đăng nhập Facebook giả | Mở trình duyệt thật tới đúng facebook.com, không tự vẽ khung đăng nhập; hướng dẫn kiểm tra địa chỉ trang |

## 4. Lộ trình bảo mật theo số người dùng

Hướng đã chốt 06/12/2026. Mốc số người là đề xuất.

Bảo mật nâng dần theo lượng người dùng. Mỗi bậc giữ nguyên mọi thứ của bậc trước.

| Bậc | Khi nào | Thêm gì | Đánh đổi |
| --- | --- | --- | --- |
| **Bậc 1 · Nền** | v0.0 nội bộ, dưới khoảng 10 người | Khóa bí mật Meta chỉ ở hàm đổi mã trên cloud, hàm không lưu gì, có chuỗi kiểm tra chống giả mạo và giới hạn số lần gọi · Token cất trong kho khóa Windows · Cập nhật có chữ ký số · Mở trình duyệt thật để đăng nhập · Nút Ngắt kết nối và Tạm dừng đăng · Nhật ký thao tác | Không |
| **Bậc 2 · Nền+** | Cùng v0.0, làm ngay | Nhân viên chỉ có quyền "nội dung" trên Page (Meta Business) · Mở phần mềm bằng mã PIN riêng (băm Argon2id, sai 5 lần phải chờ tăng dần) + mã khôi phục cấp 2, Windows Hello là cách mở thêm · Cảnh báo bài lạ không do phần mềm đăng · Bắt buộc xác thực 2 lớp cho Meta Business và Google | Gần như không |
| **Bậc 3 · Khách hàng đầu** | v1.0, khoảng 10–100 người dùng ngoài | System User của Meta Business cho Page công ty khách (cấp, thu hồi token tập trung) · Đổi khóa bí mật định kỳ · Giám sát hàm cloud, báo khi gọi bất thường · Quy trình xử lý sự cố bằng văn bản theo 4 mức báo động · Rà soát bảo mật trước khi phát hành | Cần người quản trị Business ở phía khách |
| **Bậc 4 · Tăng trưởng** | Trên khoảng 100 người dùng hoặc có khách doanh nghiệp | Bật "Require App Secret" (mỗi lần đăng có chữ ký từ khóa bí mật, token bị trộm vô dụng) · Kiểm thử xâm nhập định kỳ bởi bên ngoài · Tự động đổi khóa · Chứng chỉ ký phần mềm loại cao (EV) | Mọi lần đăng phụ thuộc cloud, không còn độc lập hoàn toàn; tốn phí |

## 5. Bốn mức báo động

| Mức | Dấu hiệu | Việc làm ngay | Nhớ nhanh |
| --- | --- | --- | --- |
| 🟢 Xanh · bình thường | Không có cảnh báo | Giữ các biện pháp Bậc 1–2 | Giữ thói quen |
| 🟡 Vàng · dấu hiệu lạ | Bài lạ, đăng nhập lạ, lỡ bấm link đáng ngờ, mất hoặc thay máy, nhân viên nghỉ | Ngắt kết nối tài khoản liên quan, đổi mật khẩu, quét virus, xem nhật ký | Ngắt kết nối |
| 🟠 Cam · một tài khoản bị chiếm | Bài đăng hoặc xóa không ai làm | Tạm dừng đăng, gỡ quyền app trong cài đặt Facebook/Google (token chết ngay), xóa bài lạ, kiểm tra admin Page, kết nối lại khi máy sạch | Gỡ quyền |
| 🔴 Đỏ · lộ khóa hoặc tấn công diện rộng | Nhiều tài khoản cùng có bài lạ, Meta cảnh báo app, tài khoản cloud hoặc Meta Developers bị đăng nhập lạ | Tắt hàm cloud, dừng đăng mọi máy, đổi khóa bí mật, đổi mật khẩu và kiểm tra quyền quản trị, hủy bài lên lịch đáng ngờ, cho từng người kết nối lại | Đổi khóa |

## 6. Phương án dự phòng

- **Lộ khóa bí mật:** đổi khóa trên Meta rồi cập nhật lên cloud. Token cũ vẫn chạy, nhân viên không bị gián đoạn.
- **Lộ token một tài khoản:** gỡ quyền app trong cài đặt Facebook/Google của tài khoản đó, rồi kết nối lại.
- **Nghi bị tấn công diện rộng:** Tạm dừng đăng, tắt hàm cloud, hủy bài lên lịch sẵn trên Facebook/YouTube nếu cần.
- **Hàm cloud hỏng lâu ngày:** vẫn đăng bằng token có sẵn; nếu cần chuyển sang phương án mỗi người tự tạo Meta App mà không viết lại phần mềm.
- **Tra cứu:** nhật ký ghi mọi lần kết nối, đăng, ngắt kết nối.

## 7. Việc cần làm khi phát triển

- Đưa các biện pháp Bậc 1–2 vào FEATURES.md và tiêu chí nghiệm thu của v0.0 khi chốt phương án khóa bí mật.
- Ghi quyết định vào DECISIONS.md (ADR) khi chốt.
- Rà lại file này mỗi khi lên bậc mới hoặc Meta/Google đổi chính sách.
