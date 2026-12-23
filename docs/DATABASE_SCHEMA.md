# Content Publisher v0.0 — Database schema (SQLite trên máy)

Phiên bản 2.0 · 06/12/2026 · ADR-B-02. Bản Postgres của mô hình server: `future/v1-server/DATABASE_SCHEMA-v1-server.md`. Bản V2/V3: `future/DATABASE_SCHEMA-v2-v3.md`.

Quy ước: `id TEXT` là UUID v4; thời gian `TEXT` ISO-8601 UTC (`2026-12-06T08:00:00Z`), hiển thị theo Asia/Ho_Chi_Minh; trạng thái `TEXT` + `CHECK`; `PRAGMA foreign_keys=ON`, `journal_mode=WAL`. Một DB là một người dùng (ADR-B-03), không có cột tenant. Token **không** nằm trong DB, chỉ có `credential_key` trỏ vào Windows Credential Manager.

Migration thật: `core/migrations/0001_v0.sql`. Bảng `schema_migrations` ghi migration đã chạy; migration đã phát hành không được sửa, chỉ thêm file mới.

| Bảng | Vai trò |
| --- | --- |
| `library_folders` | Thư mục video người dùng chọn (có thể nhiều) |
| `videos` | Video tìm thấy khi quét thư mục: đường dẫn, dung lượng, ngày sửa, thời lượng, kích thước khung; bản cloud nếu đã đẩy lên |
| `platform_accounts` | Tài khoản đã kết nối: nền tảng, id ngoài, tên hiển thị, `credential_key`, hạn token. Từ 0013: `login_name` (tên Facebook cá nhân đã đăng nhập khi kết nối, chỉ để hiện) |
| `tiktok_sends` | Từ 0014: mỗi lần gửi video vào hộp thư TikTok (`video_id`, `post_id`, `publish_id`, `status` uploading/sent/posted/failed, `error`). Dùng để chống gửi trùng và đếm giới hạn 5 video/24 giờ. Tài khoản TikTok ở `settings.tiktok_open_id/tiktok_name/tiktok_connected_at`; token ở Credential Manager khóa `content-publisher/tiktok/<open_id>` |
| `posts` | Bài đăng: video, brief, CTA. Từ 0004: `platforms` (JSON nền tảng đã chọn khi còn nháp), `youtube_title`, `source` (`manual`/`excel`), `planned_at` (UTC). Nháp = bài chưa có `post_targets` nào ngoài `draft` |
| `post_targets` | Mỗi nền tảng của một bài; là hàng đợi đăng; có state machine |
| `publish_attempts` | Các lần thử đăng và từng bước, đã che token và link ký |
| `ai_calls` | Mỗi lần gọi AI: model, prompt version, token, chi phí, độ trễ |
| `settings` | Một dòng: CTA/hashtag mặc định, múi giờ, công tắc tạm dừng, giới hạn AI, số ngày giữ bản cloud, khung giờ máy bật. Từ 0003: `pin_hash`, `recovery_hash` (bản băm Argon2id, P-064), `unlock_failures`, `unlock_blocked_until`. Từ 0004: `caption_excel_path`, `caption_excel_imported_mtime`, `caption_excel_last_report` (JSON báo cáo lần nhập gần nhất). Từ 0005: `caption_sheet_id`, `video_drive_folder_id` (mã Google, không phải bí mật), `drive_last_report` (JSON lần đồng bộ gần nhất). Từ 0006: `post_slots` (JSON mảng "HH:MM" giờ Việt Nam, mặc định 09:00, 12:00, 19:00), `default_youtube_privacy` (public/unlisted/private, dùng khi Tự xếp lịch). Từ 0007: `drive_download_dir` (thư mục chứa video tải từ Drive, NULL = Videos\\Content Publisher - Drive). Từ 0009: `drive_retry_at` (giờ tự đồng bộ lại khi còn video bị Google chặn, NULL = không hẹn), `drive_retry_round` (số lần liên tiếp không tải thêm được video nào; chờ 15 phút, 1 giờ, 6 giờ, 24 giờ, rồi thôi), `drive_auto_retry` (bật/tắt tự tải tiếp, mặc định bật). `videos.drive_id` (mã Drive ghép cho video có sẵn trên máy trùng tên và dung lượng) |
| `audit_log` | Nhật ký thao tác, chỉ thêm (trigger chặn sửa và xóa) |

Ràng buộc chính (giữ từ bản server):

- `videos`: chỉ `video/mp4`; một file (đường dẫn + dung lượng + ngày sửa) chỉ có một dòng đang dùng.
- `post_targets`: `UNIQUE(post_id, platform_account_id)`; `scheduled` phải có `scheduled_at`; YouTube khác `draft` phải có `privacy_status`; `published` phải có `external_post_id`; trigger kiểm `platform` khớp tài khoản.
- `audit_log`: trigger `BEFORE UPDATE/DELETE` báo lỗi.

## Đồng bộ an toàn (0008, 0.0.15, P-066)

- `sync_base(post_id PK → posts, caption, youtube_title, platforms JSON, planned_at, updated_at)`: mốc đồng bộ, giá trị từng trường sau lần đồng bộ gần nhất. Bài tạo trước 0.0.15 không có dòng.
- `sync_conflicts(post_id → posts, field ∈ caption|youtube_title|platforms|planned_at, file_value, detected_at)`, khóa (post_id, field): trường bị sửa ở cả file và phần mềm, chờ người dùng chọn. Logic ở `core/src/sync_base.rs`.

## Bước chuyển hợp lệ của `post_targets.status`

Giữ nguyên bản server. Kiểm ở `core/src/targets.rs` bằng `UPDATE … WHERE id = ? AND status = ?` trong giao dịch `BEGIN IMMEDIATE` (đổi 0 dòng thì trả lỗi xung đột).

| Từ | Sang | Ai | Điều kiện |
| --- | --- | --- | --- |
| draft | scheduled | user | Metadata qua validator, tài khoản còn bật, `scheduled_at` không ở quá khứ |
| scheduled | draft | user | Hủy |
| scheduled | publishing | system | Đến giờ, không tạm dừng, trễ không quá 15 phút (ADR-B-04) |
| publishing | published | system | Có `external_post_id` |
| publishing | failed | system | Lỗi khi `publish_requested_at` còn null, hoặc nền tảng từ chối rõ ràng |
| publishing | needs_review | system | Lỗi không rõ sau `publish_requested_at` |
| failed | scheduled | user | Thử lại; xóa id trung gian và lỗi cũ |
| needs_review | published | user | Dán URL/ID đã kiểm trên nền tảng |
| needs_review | scheduled | user | Xác nhận chưa có bài; ghi audit |
