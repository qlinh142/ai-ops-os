# Product Spec — AI Ops OS · V1 Content Publisher

Cập nhật: 06/12/2026 09:45 (giờ Việt Nam) · **Giai đoạn: đang bàn ý tưởng**

File này lưu tiến độ chốt tính năng. Quy ước:

- **Đang bàn:** mới là ý tưởng hoặc đề xuất, chưa được chủ dự án xác nhận.
- **Đã chốt:** chủ dự án đã xác nhận trong thread. Chỉ chuyển sang trạng thái này khi có xác nhận, ghi ngày.
- **Đang làm / Xong:** đã có code. Code làm trước khi chốt chỉ là bản nháp kỹ thuật, có thể đổi.
- Khi một tính năng được chốt: cập nhật dòng ở đây, rồi `FEATURES.md` (tiêu chí và test), `ARCHITECTURE.md`/`DECISIONS.md` nếu ảnh hưởng thiết kế.

---

## 1. Tóm tắt sản phẩm (đã chốt 06/12/2026)

Có một kho video. Chọn một video, chuẩn bị metadata (AI gợi ý, code kiểm giới hạn), đăng lên **Facebook, Instagram, Threads, YouTube**, ngay hoặc theo lịch, và theo dõi trạng thái từng nền tảng: draft, scheduled, publishing, published, failed, needs_review.

Lộ trình: **V1** Content Publisher → **V2** Marketing Automation → **V3** AI Business Operations (chi tiết ở `future/`).

---

## 2. Bảng tính năng V1

| Mã | Tính năng | Trạng thái | Ghi chú / quyết định | Cập nhật |
| --- | --- | --- | --- | --- |
| P-001 | Đăng nhập: 1 admin, link qua email, danh sách email cho phép | Đã chốt · code nháp xong | Chưa thử với Supabase thật | 06/12 |
| P-010 | Kho video **nằm trong thư mục trên máy**, chọn thư mục một lần, liệt kê MP4, tìm theo tên | Đã chốt · code nháp xong | Webapp dùng Chrome/Edge; trình duyệt có thể hỏi “Cho phép” một lần mỗi phiên | 06/12 |
| P-011 | Huy hiệu tương thích từng nền tảng (Reels hay video, quá 5 phút với Threads…) | Đã chốt · code nháp xong | | 06/12 |
| P-012 | Chỉ đưa video lên cloud khi **chọn để đăng**; cùng file không đẩy hai lần | Đã chốt · code nháp xong | Cần vì Instagram/Threads tải video qua link và để đăng khi máy tắt | 06/12 |
| P-013 | Tự xóa bản cloud sau khi đăng xong N ngày (mặc định 7) | Đã chốt · chưa code | Làm cùng worker ở bước Hàng đợi | 06/12 |
| P-020 | Soạn bài: brief + metadata riêng từng nền tảng (title, caption, description, hashtag, CTA/link) | Đã chốt · chưa code | | 06/12 |
| P-021 | AI gợi ý metadata từ brief người dùng nhập | Đã chốt · chưa code | Không nghe/xem video ở V1; transcript để V1.1 hoặc V2 | 06/12 |
| P-022 | Code kiểm giới hạn từng nền tảng, có nguồn và ngày kiểm | Đã chốt · chưa code | Bảng giới hạn ở `DECISIONS.md` ADR-V1-08 | 06/12 |
| P-030 | Chọn nền tảng, đăng ngay hoặc đặt lịch | Đã chốt · chưa code | App tự giữ lịch cho cả 4 nền tảng | 06/12 |
| P-031 | Hàng đợi đăng tự động, làm tiếp khi sập, không tự đăng lại khi không chắc (needs_review) | Đã chốt · chưa code | | 06/12 |
| P-040 | Kết nối 1 Page, 1 Instagram, 1 Threads, 1 kênh YouTube | Đã chốt · chưa code | Meta App và Google Cloud Project thuộc chủ dự án | 06/12 |
| P-044 | YouTube: chọn public / unlisted / private | Đã chốt · chưa code | Không cần audit từ 02/11/2026 | 06/12 |
| P-050 | Theo dõi trạng thái và link bài từng nền tảng | Đã chốt · chưa code | | 06/12 |
| P-052 | Cài webapp như app trên desktop từ Chrome/Edge | Đang bàn · code nháp xong | Có thể thay bằng phần mềm PC (P-060) | 06/12 |
| P-060 | **Phần mềm PC** có nút tự cập nhật, chạy song song với webapp | Đang bàn | Đề xuất Tauri bọc giao diện web; đọc thư mục không cần hỏi quyền, tự thấy video mới. Chờ chọn hệ điều hành | 06/12 |
| P-061 | Xem tiến độ trên **điện thoại** qua trình duyệt | Đang bàn | Cùng server với phần mềm PC nên số liệu khớp; làm giao diện gọn cho màn hình nhỏ ở trang Hàng đợi | 06/12 |

---

## 3. Câu hỏi đang mở

1. Phần mềm PC chạy hệ điều hành nào: chỉ Windows (đề xuất), Windows và macOS, hay chỉ macOS? (thẻ quyết định trong thread)
2. Phần mềm PC làm trước hay sau khi xong phần lõi trên web? Đề xuất: sau khi soạn bài, hàng đợi và đăng thử 4 mạng chạy được.
3. Trên điện thoại cần làm được những gì: chỉ xem tiến độ, hay cả xử lý bài lỗi và đặt lịch?
4. Hạn giữ bản cloud sau khi đăng: 7 ngày có hợp không?

---

## 4. Nhật ký quyết định

| Ngày | Nội dung | Nguồn |
| --- | --- | --- |
| 05/12/2026 | Nhận spec AI Ops OS (Viral ID, Phòng chờ). Viết bộ tài liệu kiến trúc đầy đủ | Thread |
| 05/12/2026 | Tham khảo repo auto-content: chỉ học pattern, không chép code | Thread |
| 06/12/2026 | Thu hẹp V1 thành Content Publisher 4 nền tảng; CRM, Zalo, seeding, multi-business sang V2/V3 | Thread |
| 06/12/2026 | Chốt: cloud cho production, Mac chỉ để dev; repo `ai-ops-os`; 1 admin, 1 tài khoản mỗi nền tảng; Meta App và Google Project thuộc chủ dự án; YouTube 3 chế độ riêng tư; AI dựa trên brief | Thread |
| 06/12/2026 | Chốt: kho video ở thư mục trên máy, chỉ đẩy lên cloud khi chọn để đăng | Thẻ quyết định |
| 06/12/2026 | Đề xuất: phần mềm PC có tự cập nhật + webapp cho điện thoại (đang bàn) | Thread |

---

## 5. Tiến độ kỹ thuật

| Hạng mục | Trạng thái |
| --- | --- |
| Tài liệu V1 (kiến trúc, schema, quyết định, kế hoạch, test) | Xong, cập nhật theo các quyết định trên |
| Code nháp: nền móng, database, đăng nhập, kho video thư mục trên máy | Xong, 51/51 test, lint, typecheck, build đạt. **Tạm dừng** chờ chốt tính năng |
| Repo GitHub `ai-ops-os` | Chưa có: chủ dự án cần tạo repo private và cấp quyền cho Claude. Code tạm ở `code/ai-ops-os/` |
| Soạn bài, AI, hàng đợi, kết nối 4 nền tảng | Chưa làm |
| Phần mềm PC | Chưa làm, đang bàn |
