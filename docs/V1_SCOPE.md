# V1 — Multi-platform Content Publisher: phạm vi trước khi code

Phiên bản 1.0 · 06/12/2026 · Thay thế phạm vi Phase 1 cũ. Cơ sở kỹ thuật: AI App Engineering Playbook 1.4.

> **Cập nhật 06/12/2026 (mô hình B):** v0.0 là phần mềm PC độc lập. Luồng người dùng, màn hình và vòng đời target bên dưới giữ nguyên; khác ở chỗ: kho video là thư mục trên máy, đăng nhập bằng Windows Hello thay email, dữ liệu ở SQLite trên máy, worker là scheduler trong phần mềm. Xem `ARCHITECTURE.md` và `DECISIONS.md` mục ADR-B.

**Bài toán V1:** có sẵn một kho video. Chọn một video, chuẩn bị metadata, đăng lên Facebook, Instagram, Threads, YouTube ngay hoặc theo lịch, và theo dõi trạng thái từng nền tảng.

**Không có trong V1:** campaign, content calendar, content library nâng cao, analytics, seeding Facebook Group (V2); Zalo OA, Messenger, AI tư vấn, CRM, lead, attribution, báo cáo tuần, multi-business, Viral ID, Phòng chờ (V3).

---

## 1. User flow hoàn chỉnh

### 1.0 Thiết lập lần đầu (một lần)
1. Đăng nhập (chỉ email nằm trong danh sách cho phép).
2. Màn **Kết nối tài khoản**: bấm kết nối từng nền tảng (OAuth). Chọn Facebook Page, tài khoản Instagram chuyên nghiệp gắn với Page, tài khoản Threads, kênh YouTube. Hệ thống lưu token đã mã hóa và hiện hạn token.
3. Màn **Cài đặt**: CTA và link mặc định, hashtag mặc định, múi giờ (Asia/Ho_Chi_Minh).

### 1.1 Đưa video vào kho
1. Bấm **Tải video lên** → trình duyệt upload thẳng lên object storage bằng URL ký sẵn (file lớn không đi qua server app).
2. Hệ thống ghi thời lượng, kích thước, tỉ lệ khung, dung lượng, checksum; tạo ảnh thu nhỏ.
3. Mỗi video hiện **huy hiệu tương thích** từng nền tảng (ví dụ: "Facebook Reels: không hợp, dài 2:40 > 90 giây → sẽ đăng thành video Page").

### 1.2 Soạn bài đăng
1. Từ kho, bấm **Tạo bài đăng** trên một video → màn **Soạn bài**.
2. Nhập **brief** ngắn (video nói về gì, thông điệp, đối tượng).
3. (Tùy chọn) bấm **AI gợi ý** → AI trả metadata cho cả 4 nền tảng. Code kiểm luật từng nền tảng ngay; vi phạm hiện đỏ, có nút "Tự cắt cho vừa" nhưng không tự sửa im lặng.
4. Sửa metadata theo từng tab nền tảng: title (YouTube), caption/description, hashtag, CTA/link. Bộ đếm ký tự và preview thô theo nền tảng.
5. Tick các nền tảng muốn đăng. Nền tảng không tương thích bị khóa kèm lý do.
6. Chọn **Đăng ngay** hoặc **Đặt lịch** (một giờ chung, có thể chỉnh riêng từng nền tảng).
7. Bấm **Xác nhận** → backend kiểm lại toàn bộ (metadata, tương thích, tài khoản còn kết nối, giới hạn đăng trong 24 giờ, giờ hẹn ở tương lai) → mỗi nền tảng thành một **target** trạng thái `scheduled`. Lưu bản nháp bất cứ lúc nào: `draft`.

### 1.3 Hệ thống đăng
1. Mỗi phút, worker lấy các target `scheduled` đã đến giờ (khóa từng dòng, mỗi target chỉ một worker xử lý).
2. Target chuyển `publishing` và đi qua các bước của adapter. Mỗi bước xong là lưu lại (id upload, container id, post id), nên khi server sập thì làm tiếp từ bước đang dở.
3. Kết quả:
   - `published`: lưu ID và URL bài nếu API trả về.
   - `failed`: lỗi xảy ra **trước** lời gọi đăng cuối cùng, chắc chắn chưa có bài. Người dùng sửa rồi bấm **Thử lại**.
   - `needs_review`: không chắc bài đã lên hay chưa (timeout hoặc mất kết nối **sau** khi đã gửi lệnh đăng, hoặc worker sập giữa bước đăng). **Không tự retry.** Hệ thống tự hỏi lại nền tảng một lần nếu API cho phép; nếu vẫn không rõ thì chờ người kiểm.

### 1.4 Theo dõi và xử lý
1. Màn **Hàng đợi** liệt kê target theo trạng thái và ngày; đếm `failed` và `needs_review` nổi bật.
2. Màn **Chi tiết bài đăng**: trạng thái từng nền tảng, dòng thời gian các lần thử, link/ID, lỗi đã dịch sang hướng dẫn tiếng Việt.
3. Hành động theo trạng thái:
   - `scheduled`: sửa metadata/giờ, hủy (về `draft`).
   - `failed`: sửa, **Thử lại** (về `scheduled`).
   - `needs_review`: **Đã đăng rồi** (dán URL → `published`) hoặc **Chưa đăng, đăng lại** (→ `scheduled`, ghi audit ai xác nhận).
   - `publishing`, `published`: chỉ xem.

### Vòng đời target

```text
draft ──xác nhận──▶ scheduled ──đến giờ──▶ publishing ──▶ published
  ▲                   │  ▲                   │
  └──── hủy ──────────┘  │                   ├──▶ failed ──thử lại──┐
                         │                   │                      │
                         └───────────────────┼──────────────────────┘
                                             └──▶ needs_review ──người kiểm──▶ published | scheduled
```

---

## 2. Màn hình V1

| # | Màn | Nội dung chính | Hành động chính |
| --- | --- | --- | --- |
| 1 | Đăng nhập | Email magic link / Google | Đăng nhập |
| 2 | Kho video | Lưới video: thumbnail, tên, thời lượng, tỉ lệ, huy hiệu tương thích, số bài đã dùng | Tải lên, tìm, lưu trữ, **Tạo bài đăng** |
| 3 | Soạn bài | Video preview, brief, metadata chung, tab 4 nền tảng (bộ đếm, lỗi luật), chọn nền tảng, giờ đăng | AI gợi ý, Lưu nháp, **Xác nhận đăng** |
| 4 | Hàng đợi | Danh sách target nhóm theo ngày, lọc theo trạng thái/nền tảng | Mở chi tiết |
| 5 | Chi tiết bài đăng | Trạng thái từng nền tảng, timeline lần thử, ID/URL, lỗi + hướng dẫn | Sửa, Hủy, Thử lại, Xác nhận needs_review |
| 6 | Kết nối tài khoản | 4 thẻ nền tảng: tài khoản, hạn token, số bài đã đăng 24 giờ qua / giới hạn | Kết nối, Kiểm tra, Ngắt |
| 7 | Cài đặt | CTA/link mặc định, hashtag mặc định, múi giờ, công tắc **Tạm dừng toàn bộ việc đăng** | Lưu |

Mỗi màn có đủ 4 trạng thái: đang tải, trống, lỗi, có dữ liệu (playbook mục 7). Giao diện dựng theo `style.md` viết ở bước đầu V1.

---

## 3. Data model tối thiểu

7 bảng dữ liệu cộng 1 bảng `settings` một dòng. Không có cột tenant (một workspace duy nhất). Chi tiết SQL ở `DATABASE_SCHEMA.md`.

| Bảng | Vai trò | Trường chính |
| --- | --- | --- |
| `videos` | Kho video | storage_path, file_name, duration_ms, width, height, size_bytes, sha256, thumbnail_path, status (`uploading`/`ready`/`archived`) |
| `platform_accounts` | Tài khoản đã kết nối | platform, external_account_id, display_name, enabled, token_expires_at, encrypted_token, scopes |
| `posts` | Một lần "đăng video X" | video_id, brief, base_caption, base_hashtags, cta_text, cta_url |
| `post_targets` | Bài trên **một** nền tảng; cũng là hàng đợi | post_id, platform_account_id, title, caption, hashtags, link, status, scheduled_at, step, external_upload_id, external_container_id, external_post_id, external_url, publish_requested_at, last_error_code, last_error_message, locked_at |
| `publish_attempts` | Lịch sử từng lần chạy | target_id, started_at, finished_at, steps (jsonb, đã che token), outcome |
| `ai_calls` | Log gọi AI | post_id, model, prompt_version, input/output tokens, cost, latency, status |
| `audit_log` | Ghi thêm, không sửa | actor, action, entity, before, after, reason |

`post_targets.status` ∈ `draft`, `scheduled`, `publishing`, `published`, `failed`, `needs_review`, kèm `unique (post_id, platform_account_id)` để không thể có hai target cùng nền tảng cho một bài.

---

## 4. Integration cần thiết

Đã đối chiếu tài liệu chính thức ngày 06/12/2026. Tất cả đều đi qua adapter có cùng interface: `validate(meta, video)`, `start()`, `upload()`, `waitReady()`, `publish()`, `fetchResult()`, `lookup()` (dùng cho needs_review).

| | Facebook Page | Instagram | Threads | YouTube |
| --- | --- | --- | --- | --- |
| Loại bài | Video ≤ 90 giây, 9:16 → **Reels**; video khác → **video Page** | **Reels** | Bài **video** | Video (dọc ngắn thành Shorts) |
| Luồng API | Reels: `video_reels` start → upload rupload (file hoặc `file_url`) → finish | Tạo container `media_type=REELS` (`video_url` công khai) → chờ `status_code=FINISHED` → `media_publish` | Tạo container `media_type=VIDEO` (`video_url` công khai) → chờ xử lý → `threads_publish` | `videos.insert` resumable upload (OAuth) |
| Quyền | Page token: `pages_show_list`, `pages_read_engagement`, `pages_manage_posts` | `instagram_business_basic` + `instagram_business_content_publish` (Instagram Login) hoặc `instagram_basic` + `instagram_content_publish` (Facebook Login) | `threads_basic`, `threads_content_publish`, `threads_manage_replies` (0.0.27: bình luận phần tiếp của caption dài) | `youtube.upload` |
| Hẹn giờ phía nền tảng | Có (10 phút – 29 ngày với Reels) | Không | Không | Có (`publishAt`, video phải private) |
| Giới hạn | 30 bài API / Page / 24 giờ | 100 bài API / 24 giờ (tài liệu có chỗ ghi 50, cần kiểm lại) | 250 bài / 24 giờ | 100 lần `videos.insert` / ngày / project |
| Luật metadata (code kiểm) | Caption dài thoải mái | Caption ≤ 2.200 ký tự, **≤ 5 hashtag** (từ 12/2025) | Text ≤ 500 ký tự, 1 topic tag, ≤ 5 link | Title ≤ 100, description ≤ 5.000, tags ≤ 500 ký tự |
| Video | Reels 3–90 giây, 9:16 | Theo spec Reels | MP4/MOV, ≤ 5 phút, ≤ 1 GB | Rộng |
| Lưu ý lớn | | Video phải có **URL công khai** lúc tạo container | Video phải có **URL công khai**; quyền nâng cao cần App Review nếu đăng cho tài khoản không thuộc app | Từ 02/11/2026 project chưa audit **không còn bị khóa private**: người dùng chọn public/unlisted/private. OAuth ở chế độ Testing: refresh token hết hạn sau 7 ngày, nên đưa consent screen lên Production |

Hệ quả thiết kế:

- Video phải nằm trên **object storage** và phát được bằng **signed URL ngắn hạn** (Instagram, Threads, Facebook `file_url` lấy video từ URL). Kho video không thể chỉ nằm trên máy tính cá nhân.
- V1 **tự giữ lịch cho cả 4 nền tảng** (worker đăng khi đến giờ), không dùng hẹn giờ phía nền tảng của Facebook/YouTube. Một đường code, dễ test, trạng thái nhất quán. Đánh đổi: worker phải chạy liên tục (xem quyết định Q2).
- Meta: một Meta app dùng chung cho Facebook, Instagram, Threads. Ở chế độ phát triển, app đăng được cho tài khoản có vai trò trong app (admin/tester), đủ cho tài khoản của chính anh. Cần kiểm lại khi tạo app.
- Token Threads/Instagram dài hạn khoảng 60 ngày, làm mới được; worker làm mới trước khi hết hạn và cảnh báo trên màn Kết nối.

Nguồn: [Threads Posts](https://developers.facebook.com/documentation/threads/posts), [Threads long-lived tokens](https://developers.facebook.com/docs/threads/get-started/long-lived-tokens/), [Instagram Content Publishing](https://developers.facebook.com/docs/instagram-platform/content-publishing/), [Facebook Reels Publishing](https://developers.facebook.com/documentation/video-api/guides/reels-publishing), [YouTube quota](https://developers.google.com/youtube/v3/determine_quota_cost), [YouTube revision history 02/11/2026](https://developers.google.com/youtube/data/revision_history), [Instagram giới hạn 5 hashtag](https://www.socialmediatoday.com/news/instagram-implements-new-limits-on-hashtag-use/808309/).

---

## 5. Học từ `auto-content` (chỉ pattern, không chép code)

| Pattern | Cách áp vào V1 |
| --- | --- |
| Adapter riêng từng nền tảng | `src/server/platforms/{facebook,instagram,threads,youtube}` cùng một interface, kèm adapter giả cho test |
| Publishing queue | `post_targets` chính là hàng đợi; worker lấy dòng đến giờ bằng `FOR UPDATE SKIP LOCKED` (thay cho Excel + `setInterval`) |
| Trạng thái rõ ràng | 6 trạng thái ở mục 1, bước chuyển kiểm ở backend |
| Không retry mù | Mốc `publish_requested_at` ghi **trước** lời gọi đăng; lỗi sau mốc này → `needs_review` |
| AI viết, code kiểm | AI trả JSON theo schema; validator từng nền tảng quyết định hợp lệ; thiếu dữ kiện thì để `[CẦN ĐIỀN]` |
| Resume | `step` và id trung gian lưu sau mỗi bước; worker làm tiếp từ bước dở (container hết hạn thì tạo lại, vì chưa gọi đăng) |
| Secrets an toàn | Key app trong biến môi trường server; token từng tài khoản mã hóa trong DB (khác auto-content để token trong `.env` và file JSON) |

---

## 6. Giữ lại và hoãn lại từ kiến trúc cũ

Bản đầy đủ không bị xóa: lưu trong `future/`.

| Thành phần cũ | Phân loại | Ở V1 thì sao |
| --- | --- | --- |
| Next.js + TypeScript strict + Postgres (Supabase) | **V1** | Giữ nguyên |
| Backend là nơi quyết định, frontend không gọi DB trực tiếp | **V1** | Giữ |
| Adapter cho mọi tích hợp ngoài, có bản giả | **V1** | Giữ, đổi từ Zalo/Meta Messenger sang 4 nền tảng đăng bài |
| AI gateway | **V1, rút gọn** | Một provider (Claude), prompt có version, log `ai_calls`, validator. Bỏ định tuyến model trong DB |
| State machine, idempotency, không retry mù | **V1** | Áp cho `post_targets` |
| Hàng đợi job trong Postgres | **V1, rút gọn** | Dùng chính `post_targets`, không cần bảng `jobs` chung |
| Credentials mã hóa server-side | **V1** | Giữ |
| Audit log append-only | **V1, rút gọn** | Ghi khi: xác nhận đăng, hủy, thử lại, xác nhận needs_review, kết nối/ngắt tài khoản, đổi cài đặt |
| Kill-switch | **V1, rút gọn** | Một công tắc tạm dừng toàn bộ + bật/tắt từng tài khoản |
| CLAUDE.md, FEATURES, TEST-PLAN, CI, tách dev/prod, Sentry, backup | **V1** | Giữ, nội dung viết lại cho V1 |
| Campaign + content version LOCKED | V2 | Hoãn |
| Content calendar, content library, AI content generation | V2 | Hoãn |
| Creative render chữ lên ảnh | V2 | Hoãn |
| Group database + assisted posting Facebook Group | V2 (nếu cần) | Hoãn |
| Research agent, optimization agent | V2 | Hoãn |
| Analytics (lượt xem, tương tác từ API nền tảng) | V2 | Hoãn |
| n8n làm scheduler | V2 | Hoãn; V1 dùng cron của nơi deploy |
| Multi-business, `business_id`, RLS theo membership, vai trò | V3 | Hoãn; V1 một workspace, danh sách email được phép |
| Zalo OA, Messenger, sales agent, KB, bảng giá | V3 | Hoãn |
| CRM, lead, conversation, tracking link, attribution, events | V3 | Hoãn |
| Báo cáo tuần | V3 | Hoãn |
| Viral ID, Phòng chờ | V3 | Hoãn |

---

## 7. Quyết định đã chốt (06/12/2026)

1. **Kho video:** cloud storage ngay từ V1, ưu tiên MP4. Không có chế độ local-only. Phát triển trên Mac được, nhưng video production luôn có URL mà các nền tảng truy cập được khi đăng.
2. **Deployment:** production chạy trên cloud; Mac chỉ để phát triển.
3. **Repository:** repo riêng `ai-ops-os`. Không fork hay copy code từ auto-content.
4. **Người dùng và tài khoản:** 1 admin; 1 Facebook Page, 1 Instagram, 1 Threads, 1 kênh YouTube. Schema chừa khả năng nhiều tài khoản (`platform_accounts`), nhưng V1 không có UI hay workflow nhiều tài khoản.
5. **Sở hữu:** Meta App và Google Cloud Project nằm dưới tài khoản/business do chủ dự án kiểm soát, không phụ thuộc tài khoản cá nhân của developer.
6. **YouTube:** từ 02/11/2026 video upload qua project chưa audit không còn bị khóa private. V1 cho chọn public/unlisted/private. Audit/quota extension chỉ làm khi thật sự cần.
7. **AI metadata:** dựa trên brief người dùng nhập cho từng video + metadata hiện có. Transcript/video understanding để V1.1 hoặc V2.

Chi tiết và nguồn: `DECISIONS.md` (ADR-V1-10 đến ADR-V1-13, bảng giới hạn nền tảng).
