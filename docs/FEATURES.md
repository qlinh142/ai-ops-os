# Danh sách tính năng

Nguồn sự thật cho tính năng (playbook nguyên tắc 17). Sửa tính năng nào thì cập nhật dòng đó trong cùng PR. Tính năng V2/V3 chi tiết: `future/FEATURES-v2-v3.md`.

## v0.0 — Content Publisher, phần mềm PC (đang triển khai)

Mô hình B (ADR-B-01). Test dạng `core::…` là `cargo test` trong crate `core`. Code nháp của mô hình server lưu ở tag `nhap-server-a`, không còn trong cây chính.

| Mã | Hành vi | Tiêu chí đúng | Test | Trạng thái |
| --- | --- | --- | --- | --- |
| P-001 | Mở phần mềm bằng Windows Hello (thay đăng nhập email, ADR-B-03). Từ P-064: Hello là cách mở thêm bên cạnh PIN | Không qua PIN hoặc Windows Hello thì không vào màn chính; máy không có Hello vẫn dùng PIN; thao tác kết nối tài khoản và đăng hỏi lại | kiểm tay (D2) | Code xong (D2): lõi chặn mọi lệnh dữ liệu khi chưa mở khóa; chờ kiểm tay trên Windows |
| P-064 | Mở phần mềm bằng mã PIN riêng của app, quên PIN thì dùng mã khôi phục cấp 2; Windows Hello là cách mở thêm | Lần đầu bắt buộc tạo PIN (6–12 số, chặn số lặp và dãy liên tiếp) và xác nhận đã lưu mã khôi phục; chỉ lưu bản băm Argon2id; sai 5 lần phải chờ 30 giây, mỗi lần sai thêm gấp đôi, tối đa 1 giờ, tắt mở lại app không xóa bộ đếm; mã khôi phục dùng xong hết hiệu lực và app cấp mã mới; đổi PIN và tạo mã khôi phục mới đều cần PIN; nút Khóa trên thanh trên cùng | core::applock (3 test đơn vị, 7 test tích hợp), api.test (attemptText) | Code xong, chờ kiểm tay trên Windows |
| P-010 | Kho video trong thư mục trên máy | Chọn thư mục một lần; liệt kê MP4 (độ sâu 5, tối đa 3.000); bỏ file ẩn và không phải MP4; một file chỉ một dòng; tìm theo tên | core::library (6 test) | Xong phần code (D1), chạy thử trên Linux; chờ kiểm tay trên Windows |
| P-011 | Huy hiệu tương thích | Mỗi video hiện hợp/không hợp từng nền tảng kèm lý do (ví dụ Reels > 90 giây) | core::compat (7 test) | Xong (D1) |
| P-020 | Soạn bài: một caption chung, chọn nền tảng, lưu nháp | Chọn video trong kho; bộ đếm ký tự, hashtag, link; lõi kiểm luật từng nền tảng theo `shared/platform-limits.json` khi gõ và khi lưu (lỗi chặn đặt lịch, lưu ý không chặn); video không hợp nền tảng (huy hiệu chặn) là lỗi; tiêu đề YouTube để trống thì lấy dòng đầu caption (≤100 ký tự, bỏ < >); giờ đăng dự kiến theo giờ Việt Nam; xóa nháp cần xác nhận; bài đã vào hàng đợi thì không sửa ở đây | core::compose (6 test), compose_excel (tích hợp) | Code xong 0.0.3, chờ kiểm tay trên Windows |
| P-014 | Nhập caption từ Excel theo file mẫu | Nút "Tải file mẫu" lưu `Mau-caption-Content-Publisher.xlsx` vào Tải về; đọc trang tính đầu, tìm dòng tiêu đề trong 10 dòng đầu (cần cột Tên video và Caption, tên cột không phân biệt dấu); ghép tên video không phân biệt hoa thường, có hoặc không đuôi .mp4; nền tảng để trống = mọi nền tảng video hợp; giờ Việt Nam (chữ hoặc ngày Excel) đổi sang UTC; mỗi video một nháp từ Excel, nhập lại thì cập nhật hoặc giữ nguyên, không tạo trùng; báo video không có trong kho và dòng lỗi; tự nhập lại khi file đổi (kiểm 10 phút một lần) | core::excel (test đơn vị), compose_excel (8 test, gồm file mẫu thật) | Code xong 0.0.3; chờ file Excel thật của chủ dự án để chỉnh cột |
| P-021 | AI gợi ý metadata | JSON đúng schema; vượt luật hiện lỗi, không tự sửa im lặng; không có URL lạ | unit/ai-metadata.test, eval/metadata | Kế hoạch |
| P-022 | Validator luật nền tảng | Chặn khi vượt giới hạn (ADR-V1-08) ở cả UI và backend | unit/validators.test | Kế hoạch |
| P-030 | Đăng ngay / đặt lịch | Mỗi nền tảng một target; không tạo được hai target cùng nền tảng cho một bài | core::queue, tests/queue_scheduler | Code xong 0.0.4: Soạn bài có “Lưu và đưa vào hàng đợi” (đăng ngay hoặc theo giờ dự kiến); lõi chặn bài còn lỗi, nền tảng chưa kết nối, giờ đã qua; một bài chỉ vào hàng đợi một lần; hủy lịch thì bài về Soạn bài |
| P-031 | Worker đăng theo lịch | Target đến giờ được đăng đúng một lần, kể cả khi hai worker chạy cùng lúc | core::scheduler, tests/queue_scheduler (adapter giả) | Code xong 0.0.4: luồng nền kiểm mỗi 20 giây, đăng tuần tự từng target; không giữ khóa DB khi gọi nền tảng; thử lại tối đa 3 lần chỉ với lỗi tạm thời trước mốc đăng; trễ hơn 15 phút không tự đăng (hiện “Lỡ giờ”) |
| P-032 | Resume sau khi sập | Sập trước mốc đăng thì làm tiếp từ bước đã lưu; sập sau mốc thì `needs_review` | scheduler::recover_interrupted (test) | Code xong 0.0.4 (bản rút gọn): mở lại phần mềm thì target kẹt chưa tới mốc → `failed` (đăng lại an toàn), đã tới mốc → `needs_review`. Chưa làm tiếp tục phiên tải lên dở |
| P-033 | Xử lý failed / needs_review | Thử lại, xác nhận đã đăng (dán URL), xác nhận chưa đăng; mọi thao tác ghi audit | queue (test review_published/not_published, retry) | Code xong 0.0.4: màn Hàng đợi có Đăng lại ngay/vào giờ khác, “Bài đã lên” (dán địa chỉ đúng tên miền nền tảng), “Chưa lên, đăng lại”; ghi audit |
| P-034 | Tạm dừng toàn bộ việc đăng | Bật công tắc thì tick kế tiếp không đăng gì | tests/queue_scheduler | Code xong 0.0.4: nút Tạm dừng/Tiếp tục đăng ở Hàng đợi; bài đang gửi dở được làm nốt |
| P-040 | Kết nối tài khoản 4 nền tảng | OAuth có `state`; token mã hóa; hiện hạn token; làm mới token Meta trước khi hết hạn | platforms::youtube (test PKCE, URL), kiểm tay | YouTube code xong 0.0.4: đăng nhập Google trên trình duyệt thật (PKCE S256, `state`, cổng loopback 127.0.0.1, chờ 5 phút); token cất ở Windows Credential Manager, DB chỉ giữ tên mục; Ngắt kết nối xóa token. Meta (FB/IG/Threads) ở 0.0.5 |
| P-041 | Adapter Facebook (Reels + video Page) | Đăng thử lên Page test thành công, lưu ID/URL | integration/facebook.test (fake) + kiểm tay | Kế hoạch |
| P-042 | Adapter Instagram (Reels) | Như trên với tài khoản IG test | integration/instagram.test + kiểm tay | Kế hoạch |
| P-043 | Adapter Threads (video) | Như trên với tài khoản Threads test | integration/threads.test + kiểm tay | Kế hoạch |
| P-044 | Adapter YouTube | Như trên với kênh test | platforms::youtube (test phân loại lỗi, metadata), kiểm tay | Code xong 0.0.4: tải lên resumable, chọn công khai/không công khai/riêng tư; mốc đăng ghi ngay trước khi gửi file; tự làm mới token; chờ kiểm tay trên kênh thật |
| P-050 | Hàng đợi và chi tiết bài | Lọc theo trạng thái/nền tảng; hiện ID/URL, timeline lần thử, lỗi tiếng Việt | kiểm tay, demo | Code xong 0.0.4 (bản đầu): nhóm Cần xử lý / Đang đăng / Chờ đăng / Đã đăng 7 ngày, link xem bài, lỗi tiếng Việt, tự tải lại 15 giây. Chưa có lọc và timeline lần thử |
| P-052 | Cài app trên desktop qua Chrome/Edge | Thay bằng D-100 | | Bỏ (mô hình B) |
| D-100 | Bộ cài Windows | Cài được trên Windows 10/11, mở cửa sổ chính | CI Windows build + kiểm tay | Khung xong; bộ cài build trên CI Windows khi có repo |
| D-101 | State machine bằng Rust trên SQLite | Chỉ 9 bước chuyển hợp lệ; đổi khi trạng thái đã khác thì báo xung đột; ràng buộc DB chặn dữ liệu sai | core::targets, tests/schema_state (11 test) | Xong (D1) |
| D-102 | Chạy nền ở khay, tự chạy cùng Windows | Đóng cửa sổ thì vẫn chạy ở khay; bật máy thì tự mở (ẩn ở khay) | kiểm tay | Code xong (D2), chờ kiểm tay trên Windows |
| D-103 | Một phiên duy nhất | Mở lần hai thì đưa cửa sổ cũ lên, không chạy scheduler thứ hai | kiểm tay | Code xong (D0), chờ kiểm tay trên Windows |
| D-104 | Sao lưu và khôi phục DB | Mỗi ngày một bản, giữ 7; khôi phục được; từ chối file không phải bản sao lưu | core::backup (4 test) | Xong (D2) |
| D-105 | Chặn ngủ khi sắp có bài | Có bài trong 10 phút tới thì máy không tự ngủ | kiểm tay | Kế hoạch (dời sang D4, làm cùng scheduler) |
| D-106 | Bài quá hạn không tự đăng | Trễ hơn 15 phút thì hỏi đăng ngay / đổi giờ / hủy | core::scheduler | Kế hoạch (D4) |
| D-107 | Hàm đổi mã Meta | Không lưu gì; token mã hóa bằng khóa tạm; bộ cài không chứa App Secret | test hàm + quét bộ cài | Kế hoạch (D6) |
| D-108 | Cập nhật có chữ ký từ gói tải về | Repo riêng tư nên không tự tải được: người dùng tải `Content-Publisher_<bản>_cap-nhat.zip` (bộ cài + chữ ký minisign) từ trang phát hành vào thư mục Tải về; mở app tự quét, chỉ mời cài gói chữ ký đúng (khóa công khai gắn lúc dựng), có ghi phiên bản trong phần đã ký và mới hơn bản đang chạy; gói giả hoặc hỏng bị bỏ qua và báo số lượng; chạy đúng bộ cài vừa kiểm (chép vào thư mục dữ liệu), không chạy file trong Tải về; không cài khi có bài đang đăng hoặc sắp đăng trong 15 phút; chọn tay file gói khác được; bản thử từ CI không có khóa thì tắt cập nhật | core::update_file (6 test, gồm gói giả đổi tên), core::update_guard (3 test), kiểm tay | Code xong (làm sớm theo yêu cầu chủ dự án 06/12); chờ tạo khóa ký trên GitHub |
| P-051 | Cài đặt mặc định | CTA/link/hashtag mặc định điền sẵn vào bài mới | e2e/settings.spec | Kế hoạch |

## V2 — Marketing Automation (roadmap, chưa triển khai)
Campaign · Content Calendar · Content Library · AI content generation · edit video tự động (học từ auto-content) · analytics từ API nền tảng · quản lý nội dung đa kênh · creative render chữ lên ảnh · Facebook Group assisted posting (nếu cần) · research agent · n8n.

## V3 — AI Business Operations (roadmap, chưa triển khai)
Zalo OA · Facebook Messenger · AI tư vấn khách hàng · CRM · lead tracking · attribution · conversion · weekly business report · multi-business · Viral ID · Phòng chờ và các business khác.
