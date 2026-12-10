# Sự cố khi kết nối và đăng lên mạng xã hội (nhật ký 06–10/12/2026)

Ghi lại các vấn đề đã gặp thật khi thiết lập và đăng bài, nguyên nhân và cách xử lý, để lần sau (máy mới, người dùng mới, app Meta mới) không mất thời gian lại. Hướng dẫn từng bước ở `huong-dan-ket-noi-meta.md` (chủ phần mềm) và `huong-dan-nguoi-dung-ket-noi.md` (người dùng).

Quy ước bảo mật áp dụng cho mọi bước: không bao giờ gửi mật khẩu; App Secret chỉ dán vào Cloud Shell; token chỉ nằm trong Windows Credential Manager; không nhập thông tin giả (quốc gia, thanh toán).

## 1. Meta: tài khoản, Business Portfolio, vai trò

| Triệu chứng | Nguyên nhân | Cách xử lý |
| --- | --- | --- |
| App Meta mới không có mục "API setup with Instagram login" | Meta bỏ Instagram Login cho app tạo từ cuối 10/2026 | Dùng **API setup with Unified login** (cần Business Portfolio, không cần gắn Instagram với Page) |
| Không tạo được Business Portfolio bằng Facebook của chủ dự án | Tài khoản Facebook bị vô hiệu hóa thanh toán | Tạo portfolio bằng tài khoản Facebook khác (tài khoản B), mời các tài khoản khác vào |
| Kết nối Instagram báo **"Feature Unavailable"** | Trình duyệt đang đăng nhập Facebook không có quyền trên app/portfolio | Đăng xuất Facebook trên trình duyệt, đăng nhập tài khoản có quyền (tài khoản B hoặc tài khoản đã là Tester) rồi bấm Kết nối lại |
| Màn cho phép quyền ép chọn **tài khoản quảng cáo**, chỉ có "Tạo mới" | Configuration của Instagram tick cả tài sản quảng cáo và quyền thừa | Sửa configuration: chỉ tài sản **Instagram accounts**, quyền `instagram_basic`, `instagram_content_publish`. Configuration ID giữ nguyên, không cần build lại |
| Thêm người làm **Tester** trong app báo lỗi hoặc không gõ được tên | (1) Người đó chưa đăng ký tài khoản nhà phát triển Meta; (2) app thuộc Business Portfolio nên vai trò app phải gán trong Business Suite | (1) Người đó vào developers.facebook.com bấm đăng ký nhà phát triển trước. (2) **Business Suite → Cài đặt → Ứng dụng → chọn app → Thử nghiệm ứng dụng (Tester) → Thêm người**. Người đó chấp nhận ở developers.facebook.com/requests |
| Hỏi: đăng Page có cần **toàn quyền** Page không | | Không. Quyền **Nội dung** trên Page là đủ để đăng, miễn tài khoản đó kết nối qua config Facebook có `pages_manage_posts` |
| Facebook và Instagram dùng hai tài khoản khác nhau | | Được. Mỗi nền tảng kết nối riêng; Instagram (Unified login) chỉ cần tài khoản Instagram nằm trong portfolio |
| Threads bình luận phần tiếp báo thiếu quyền | Kết nối Threads trước 0.0.27 chưa xin `threads_manage_replies` | Thêm quyền ở **Use cases → Access the Threads API → Customize → Permissions → threads_manage_replies → Add** (tài khoản sở hữu app), rồi trong phần mềm **Tài khoản → kết nối lại Threads** |

## 2. Hàm đổi mã (Firebase / Cloud Shell)

| Triệu chứng | Nguyên nhân | Cách xử lý |
| --- | --- | --- |
| Hàm chạy bản cũ dù đã upload `cloud.zip` | Cloud Shell còn `cloud.zip` hoặc thư mục `cloud/` cũ, `unzip` không ghi đè đúng | `rm -rf cloud cloud.zip` trước khi Upload; sau khi giải nén kiểm bằng `grep` có chuỗi mới (ví dụ `instagram_fb`) |
| Lệnh triển khai treo, không trả dấu nhắc | Vòng `gcloud` chạy nền bị kẹt | Gõ `kill %1` rồi chạy lại |
| Không biết `PROJECT_ID` | | Mã dự án Google Cloud (không phải tên hiển thị), ví dụ `content-publisher-4a54f`; xem ở góc trên console hoặc `gcloud projects list` |
| Instagram báo **"Hàm cloud chưa nhận kiểu tải này"** (0.0.26+) | Hàm chưa được cập nhật bản có kiểu `instagram_fb` | Chạy lại `cloud/trien-khai.sh` với `cloud.zip` mới; App Secret bấm Enter để giữ khóa đã lưu |
| "Hàm chưa thiết lập Instagram/Threads/Facebook" | Lúc triển khai bỏ trống App ID của mạng đó | Chạy lại `trien-khai.sh`, điền đủ App ID |
| Tài khoản Google Cloud dùng thử hết hạn 15/01/2027 | Gói Blaze chạy bằng credit dùng thử | Trước ngày đó: **Billing → Overview → Upgrade** (đã đặt nhắc 05/01/2027) |

## 3. GitHub và bộ cài

| Triệu chứng | Nguyên nhân | Cách xử lý |
| --- | --- | --- |
| Bộ cài không kết nối được Facebook/Instagram dù đã cấu hình Meta | Thiếu secret GitHub (`META_APP_ID`, `META_LOGIN_CONFIG_ID`, `INSTAGRAM_CONFIG_ID`) lúc build | Thêm secret rồi phát hành bản mới (chỉ đổi số bản cũng được). Kiểm bộ cài: giải nén bằng 7z, tìm App ID trong `ai-ops-desktop.exe` |
| Workflow Phát hành bỏ qua | Thiếu `GOOGLE_CLIENT_ID`/`GOOGLE_CLIENT_SECRET` | Thêm secret; workflow cố ý không ra bản thiếu YouTube |

## 4. Khi đăng bài

| Triệu chứng | Nguyên nhân | Cách xử lý |
| --- | --- | --- |
| Facebook và Instagram báo **"Meta báo lỗi"** không rõ lý do (≤0.0.24) | `rupload.facebook.com` cần header `Content-Length`; lỗi trả về dạng `debug_info` mà phần mềm chưa đọc | Sửa ở 0.0.25: gửi `Content-Length`, đọc `debug_info.message`, lỗi `retriable` coi là tạm thời. Facebook đăng được từ 0.0.25 |
| Instagram báo **"Request processing failed"** (0.0.25) | Đường tải thẳng `rupload` của Instagram không nhận token system user (suy luận, chưa xác nhận từ Meta) | 0.0.26: Instagram tải video qua kho tạm và đưa `video_url`, giống Threads. **Chờ kiểm thật** sau khi cập nhật hàm cloud |
| Threads báo caption quá 500 ký tự, không đặt lịch được (≤0.0.26) | Giới hạn 500 ký tự mỗi bài của Threads | 0.0.27: tự chia bài chính + chuỗi bình luận; 0.0.28: giữ chân bài (cảnh báo rượu bia, "Nội dung hợp tác") ở bài chính |
| Instagram bỏ bớt hashtag | Instagram nhận tối đa 5 hashtag | Phần mềm giữ 5 hashtag đầu và báo trước; muốn giữ hashtag nào thì đưa lên đầu |
| Bấm "Xem bài" không mở gì (≤0.0.24) | Khung web của phần mềm không mở link `target=_blank` | 0.0.25: lệnh `open_post_url` mở trình duyệt mặc định, chỉ nhận link đúng tên miền 4 nền tảng |
| "Chưa đọc được thời lượng video" | File chưa tải xong (Drive) hoặc header MP4 không đọc được | Mở file một lần cho tải hẳn rồi bấm Quét lại; chỉ là lưu ý, vẫn đăng được |
| Số video gấp đôi ("Thấy 220 video") | Theo dõi cả thư mục cha và thư mục Drive nằm bên trong | 0.0.30: thư mục cha bỏ qua thư mục con được theo dõi; có thể bấm ✕ bỏ thư mục thừa |

## 5. Bài học

- Mỗi bước trên Meta ghi rõ **dùng tài khoản nào**; phần lớn lỗi là do trình duyệt đang đăng nhập nhầm tài khoản.
- App thuộc Business Portfolio thì vai trò (Tester, Developer) gán trong **Business Suite**, không gán ở trang app.
- Sau mỗi lần sửa hàm cloud, kiểm bằng `grep` trước khi triển khai; sau mỗi bản phát hành, kiểm bộ cài có đủ mã.
- Khi Meta trả lỗi chung chung, đọc thêm `debug_info` và nội dung thô (đã che chuỗi dài giống token) trước khi đoán.
