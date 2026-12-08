# Kế hoạch kiểm thử v0.0 — phần mềm PC

Bản server: `future/v1-server/TEST-PLAN-v1-server.md`. Bản V2/V3: `future/TEST-PLAN-v2-v3.md`.

## Test bắt buộc (P0, CI chặn merge)
1. **Không đăng trùng:** hai vòng lặp scheduler cùng chạy trên một DB → adapter `publish()` được gọi đúng một lần (`core`, test tích hợp SQLite).
2. **Làm tiếp an toàn:** giả lập tắt đột ngột ở từng bước. Trước `publish_requested_at` → làm tiếp từ bước đã lưu. Sau mốc → `needs_review`, `publish()` không bị gọi lại.
3. **State machine:** mọi bước chuyển ngoài bảng ở `DATABASE_SCHEMA.md` bị từ chối; đổi trạng thái khi trạng thái thật đã khác trả lỗi xung đột.
4. **Ràng buộc DB:** `scheduled` thiếu giờ, YouTube thiếu chế độ riêng tư, `published` thiếu id, nền tảng không khớp tài khoản, sửa hoặc xóa `audit_log` đều bị SQLite chặn.
5. **Validator:** từng luật ở ADR-V1-08 có ca biên (đúng giới hạn, vượt 1 ký tự, hashtag thứ 6 Instagram, link thứ 6 Threads, tiếng Việt có dấu và emoji).
6. **Bài quá hạn:** trễ hơn 15 phút thì không tự đăng.
7. **AI đầu ra:** JSON sai schema → báo lỗi, không lưu; URL không phải CTA → bị gỡ.
8. **Token:** không lệnh Tauri nào trả token; DB không có cột token; log không có token hay link ký; gitleaks sạch; bộ cài không chứa App Secret (quét chuỗi trong file build).
9. **Tạm dừng:** bật công tắc → scheduler không gọi adapter.
10. **Khóa app (P-064):** chưa mở khóa thì mọi lệnh dữ liệu bị từ chối; DB chỉ có bản băm `$argon2id$`, không có PIN hay mã khôi phục gốc; sai 5 lần thì PIN đúng cũng bị chặn đến hết giờ chờ, kể cả sau khi mở lại DB; mã khôi phục dùng một lần.
11. **Soạn bài và Excel (P-020, P-014):** caption đúng giới hạn qua, vượt 1 ký tự bị chặn (Instagram, Threads, mô tả YouTube); hashtag thứ 6 Instagram bị chặn; tiêu đề YouTube trống lấy dòng đầu caption, quá 100 ký tự cắt kèm "…"; nhập cùng file Excel hai lần không tạo trùng; sửa caption trong file thì nháp được cập nhật; tên video không có trong kho được báo; giờ Việt Nam 08:30 thành 01:30 UTC.
12. **Hàng đợi và scheduler (0.0.4, adapter giả):** bài đến giờ đăng đúng một lần; lỗi tạm thời trước mốc đăng thử lại tối đa 3 lần rồi `failed`; lỗi sau mốc (kể cả tạm thời) → `needs_review`, không gọi đăng lần hai; từ chối rõ ràng sau mốc → `failed`; tạm dừng và trễ quá 15 phút thì không gọi adapter; tài khoản đã ngắt hoặc chưa có adapter → `failed` mà không gọi đăng; mở lại sau khi tắt giữa chừng: chưa tới mốc → `failed`, đã tới mốc → `needs_review`; địa chỉ bài khi xác nhận phải đúng tên miền nền tảng.
13. **Đăng nhập Meta (0.0.5):** bản mã do tweetnacl (thư viện của hàm) tạo được lõi Rust giải đúng (vector cố định); sai nonce, sai khóa, sửa một byte đều bị từ chối; `state` chỉ nhận cổng 1024–65535 và khóa 32 byte; địa chỉ chuyển về luôn là `http://127.0.0.1:<cổng>/cb` và không chứa token rõ; `Debug`/JSON của token và Page không lộ token; lỗi Graph phân loại đúng trước và sau mốc đăng.
14. **Google Drive công khai (P-015, Google giả):** link Sheet/thư mục ngoài tên miền Google bị từ chối; dòng có link tải đúng file theo mã; dòng không link tìm theo tên, chọn bản trong "Edit", không tải bản chỉ có ở "Source"; file không phải .mp4 và link hỏng được báo, không chặn video khác; đồng bộ lần hai không tải lại, nhập không đổi gì; tab kịch bản không có dòng tiêu đề bị bỏ qua; link file caption là .xlsx trên Drive (kể cả link docs.google.com mở từ .xlsx) được đọc qua tải file; chỉ có link thư mục thì dùng file caption .xlsx mới nhất, xóa file tạm, hashtag nối cuối caption, Title làm tiêu đề YouTube. Kiểm tay: khóa API thật, thư mục công khai thật, một video vài trăm MB, rút mạng giữa chừng thì không còn file dở mang tên thật.

15. **Lịch và Tự xếp lịch (P-035, P-036):** khung giờ nhận "H:MM"/"HH:MM", bỏ trùng, xếp tăng dần, 1–12 khung, chế độ YouTube chỉ public/unlisted/private; xem trước không ghi DB; bài nháp theo thứ tự tạo, bài có Giờ đăng ở tương lai giữ giờ đó và chiếm ô trước, bài khác lấp ô trống kế tiếp (bỏ ô đã qua, ô đã có bài chờ đăng), bắt đầu hôm nay hoặc ngày mai; bài còn lỗi hoặc chưa kết nối nền tảng được báo và không xếp; Đặt lịch đi qua `queue::schedule`, bài lỗi không chặn bài khác; xếp lần hai không dùng lại ô đã có bài; lịch tuần gom nền tảng theo bài và hiện bài nháp có giờ; đổi giờ cả bài chỉ cho nền tảng còn `scheduled`; khoảng ngày quá 62 ngày bị từ chối.

## Eval AI metadata
Giữ như bản server: 20 brief mẫu, 0 URL lạ là ngưỡng cứng.

## E2E (adapter giả)
Chọn thư mục → thấy video → tạo bài → AI gợi ý → sửa → chọn 4 nền tảng → đặt lịch → scheduler chạy → 3 published, 1 needs_review → xác nhận đã đăng → hàng đợi hiện đủ ID/URL. Chạy bằng WebDriver của Tauri trên CI Windows (D9).

## Kiểm tay trước khi dùng thật
Mỗi nền tảng một video dọc ≤ 90 giây và một video ngang dài; đăng ngay và đặt lịch 15 phút; rút mạng giữa lúc đăng; tắt máy khi có bài sắp đăng rồi bật lại sau 30 phút (phải hỏi, không tự đăng); thu hồi quyền app rồi đăng (phải `failed` kèm hướng dẫn kết nối lại); cài bản cũ rồi bấm cập nhật; tạo PIN, khóa, mở bằng PIN sai 5 lần (phải chờ), quên PIN mở bằng mã khôi phục, máy không có Windows Hello vẫn vào được.
