# Danh sách tính năng

Nguồn sự thật cho tính năng (playbook nguyên tắc 17). Sửa tính năng nào thì cập nhật dòng đó trong cùng PR. Tính năng V2/V3 chi tiết: `future/FEATURES-v2-v3.md`.

## V1 — Content Publisher (triển khai ngay)

| Mã | Hành vi | Tiêu chí đúng | Test | Trạng thái |
| --- | --- | --- | --- | --- |
| P-001 | Đăng nhập | Email ngoài allowlist bị từ chối; mọi API không có phiên trả 401 | unit/auth-crypto.test (allowlist); e2e/login.spec (B7) | Xong phần code (B1); chưa kiểm với Supabase thật |
| P-010 | Tải video vào kho | Upload thẳng lên storage bằng URL ký; chỉ MP4; xác nhận kiểm file có thật, đúng dung lượng; ghi audit | integration/videos.test, unit/s3-presign.test | Xong phần code (B1); chưa thử với bucket thật. Cảnh báo trùng file để sau |
| P-011 | Huy hiệu tương thích | Mỗi video hiện hợp/không hợp từng nền tảng kèm lý do (ví dụ Reels > 90 giây) | unit/compat-state.test | Xong (B1) |
| P-020 | Soạn bài, metadata từng nền tảng | Lưu nháp; bộ đếm ký tự đúng cách đếm của từng nền tảng | e2e/compose.spec | Kế hoạch |
| P-021 | AI gợi ý metadata | JSON đúng schema; vượt luật hiện lỗi, không tự sửa im lặng; không có URL lạ | unit/ai-metadata.test, eval/metadata | Kế hoạch |
| P-022 | Validator luật nền tảng | Chặn khi vượt giới hạn (ADR-V1-08) ở cả UI và backend | unit/validators.test | Kế hoạch |
| P-030 | Đăng ngay / đặt lịch | Mỗi nền tảng một target; không tạo được hai target cùng nền tảng cho một bài | integration/schedule.test | Kế hoạch |
| P-031 | Worker đăng theo lịch | Target đến giờ được đăng đúng một lần, kể cả khi hai worker chạy cùng lúc | integration/worker.test | Kế hoạch |
| P-032 | Resume sau khi sập | Sập trước mốc đăng thì làm tiếp từ bước đã lưu; sập sau mốc thì `needs_review` | integration/resume.test | Kế hoạch |
| P-033 | Xử lý failed / needs_review | Thử lại, xác nhận đã đăng (dán URL), xác nhận chưa đăng; mọi thao tác ghi audit | e2e/review.spec | Kế hoạch |
| P-034 | Tạm dừng toàn bộ việc đăng | Bật công tắc thì tick kế tiếp không đăng gì | integration/pause.test | Kế hoạch |
| P-040 | Kết nối tài khoản 4 nền tảng | OAuth có `state`; token mã hóa; hiện hạn token; làm mới token Meta trước khi hết hạn | integration/oauth.test | Kế hoạch |
| P-041 | Adapter Facebook (Reels + video Page) | Đăng thử lên Page test thành công, lưu ID/URL | integration/facebook.test (fake) + kiểm tay | Kế hoạch |
| P-042 | Adapter Instagram (Reels) | Như trên với tài khoản IG test | integration/instagram.test + kiểm tay | Kế hoạch |
| P-043 | Adapter Threads (video) | Như trên với tài khoản Threads test | integration/threads.test + kiểm tay | Kế hoạch |
| P-044 | Adapter YouTube | Như trên với kênh test | integration/youtube.test + kiểm tay | Kế hoạch |
| P-050 | Hàng đợi và chi tiết bài | Lọc theo trạng thái/nền tảng; hiện ID/URL, timeline lần thử, lỗi tiếng Việt | e2e/queue.spec | Kế hoạch |
| P-052 | Cài app trên desktop | Cài được từ Chrome/Edge thành app riêng (manifest) | kiểm tay | Xong phần code (B1) |
| P-051 | Cài đặt mặc định | CTA/link/hashtag mặc định điền sẵn vào bài mới | e2e/settings.spec | Kế hoạch |

## V2 — Marketing Automation (roadmap, chưa triển khai)
Campaign · Content Calendar · Content Library · AI content generation · edit video tự động (học từ auto-content) · analytics từ API nền tảng · quản lý nội dung đa kênh · creative render chữ lên ảnh · Facebook Group assisted posting (nếu cần) · research agent · n8n.

## V3 — AI Business Operations (roadmap, chưa triển khai)
Zalo OA · Facebook Messenger · AI tư vấn khách hàng · CRM · lead tracking · attribution · conversion · weekly business report · multi-business · Viral ID · Phòng chờ và các business khác.
