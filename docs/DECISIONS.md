# Quyết định kỹ thuật (ADR)

Phần đầu là quyết định cho **V1 Content Publisher** (06/12/2026). Phần sau giữ các ADR của thiết kế AI Ops OS đầy đủ, ghi rõ áp dụng ở phiên bản nào.

## Quyết định v0.0 · phần mềm PC độc lập (06/12/2026)

Mô hình B thay một phần các ADR-V1 bên dưới. ADR-V1 nào bị thay thì ghi rõ ở đây; phần còn lại vẫn áp dụng.

| ADR-V1 | Với v0.0 |
| --- | --- |
| 02 (một workspace, allowlist email) | Thay bằng ADR-B-03 |
| 03 (cron gọi `/api/jobs/tick`) | Thay bằng scheduler trong phần mềm (ADR-B-04) |
| 05 (mốc chống trùng), 07 (AI), 08 (giới hạn có nguồn), 09, 11, 12 | **Giữ nguyên** |
| 06 (video trên object storage) | Thu hẹp: chỉ dùng kho cloud khi nền tảng bắt buộc link công khai (ADR-B-05) |
| 13 (production trên cloud), 14 (`pg`), 15 (PWA) | Không áp dụng cho v0.0; lưu ở `future/v1-server/` |

### ADR-B-01 · Vỏ Tauri 2, lõi Rust là nơi quyết định
- **Bối cảnh:** chủ dự án chọn mô hình B (thẻ quyết định 06/12/2026): mỗi người cài phần mềm trên máy, dữ liệu ở máy, có nút cập nhật.
- **Lựa chọn:** Tauri 2.x (kiểm 2.13 ngày 06/12/2026), giao diện React + Vite + TypeScript. Toàn bộ nghiệp vụ, trạng thái, lời gọi nền tảng, token nằm ở crate Rust `core`, test được bằng `cargo test` không cần giao diện. Giao diện chỉ gọi lệnh Tauri.
- **Lý do:** bộ cài nhỏ (dùng WebView2 có sẵn trên Windows), đọc thư mục không cần hỏi quyền, có sẵn updater ký số, khay hệ thống, autostart. Đặt nghiệp vụ ở Rust giữ nguyên tắc 5 (backend quyết định) dù không có server.
- **Đánh đổi:** phần nghiệp vụ TypeScript đã viết cho mô hình A (state machine, giới hạn, tương thích) phải viết lại bằng Rust; giao diện React và `style.md` dùng lại. Electron bị loại vì bộ cài lớn hơn nhiều và phải tự lo cập nhật ký số.

### ADR-B-02 · SQLite cục bộ, token trong Windows Credential Manager
- **Lựa chọn:** SQLite (`rusqlite` bundled, WAL, `BEGIN IMMEDIATE` khi đổi trạng thái) ở `%APPDATA%\ai-ops-os\data.db`. Token Meta/Google, key Anthropic, key kho cloud nằm trong Windows Credential Manager qua crate `keyring`; DB chỉ lưu tên khóa và hạn token. Sao lưu DB mỗi ngày giữ 7 bản.
- **Lý do:** không cần server; Credential Manager mã hóa theo tài khoản Windows (DPAPI), an toàn hơn tự mã hóa với khóa nằm cạnh dữ liệu.
- **Đánh đổi:** dữ liệu không đồng bộ giữa các máy; đổi máy thì dùng sao lưu và kết nối lại tài khoản.

### ADR-B-03 · Mỗi bản cài là một người dùng, khóa bằng Windows Hello
- **Bối cảnh:** P-062 (mỗi nhân viên có tài khoản riêng) trong mô hình không server.
- **Lựa chọn:** mỗi máy, mỗi tài khoản Windows là một người dùng; không có tài khoản đăng nhập do nhà phát triển quản lý. Mở phần mềm và các thao tác nhạy cảm (kết nối tài khoản, đăng) yêu cầu Windows Hello (vân tay, khuôn mặt hoặc PIN). Câu hỏi mở 10 được trả lời theo hướng này, chờ chủ dự án xác nhận.
- **Lý do:** đúng tinh thần nhà phát triển không giữ dữ liệu; tận dụng cơ chế an toàn sẵn của Windows.

### ADR-B-04 · Scheduler trong phần mềm, không tự đăng bài quá hạn
- **Lựa chọn:** vòng lặp trong lõi mỗi 30 giây; phần mềm chạy nền ở khay, tự chạy cùng Windows, single-instance, chặn ngủ khi có bài trong 10 phút tới. Bài trễ hơn 15 phút không tự đăng: hiện thông báo để người dùng chọn đăng ngay, đổi giờ hoặc hủy.
- **Lý do:** máy chỉ bật khoảng 16/24 giờ; đăng một bài cũ bất ngờ có thể sai ngữ cảnh. Mốc chống trùng ADR-V1-05 giữ nguyên.

### ADR-B-05 · Video gửi thẳng từ máy khi nền tảng cho phép
- **Lựa chọn:** Facebook và YouTube tải thẳng từ file. Threads cần link công khai nên dùng kho cloud S3-compatible với link ký 1 giờ, tự xóa sau N ngày. Instagram thử resumable upload từ file ở bước làm Instagram; không được thì dùng kho cloud như Threads.
- **Còn mở:** ai tạo kho và chia key thế nào (câu hỏi 9).

### ADR-B-06 · Cập nhật tự động có chữ ký
- **Lựa chọn:** Tauri updater, khóa ký minisign do chủ dự án giữ (không nằm trong repo, chỉ trong secret của CI). File `latest.json` và bộ cài đặt ở nơi phát hành công khai đọc được không cần đăng nhập: repo phát hành riêng (public, chỉ chứa bộ cài) hoặc bucket. Ký Authenticode để Bậc 4.
- **Lý do:** repo code private thì updater không đọc được release.

### ADR-B-07 · Lịch do phần mềm giữ, lịch phía nền tảng để dành
- **Lựa chọn:** v0.0 giữ ADR-V1-04 (phần mềm tự đăng đúng giờ cả 4 nền tảng). Giao lịch cho Facebook/YouTube giữ (để đăng được khi máy tắt) là tùy chọn sau, khi thấy cần.

### ADR-B-08 · Khóa bí mật Meta ở hàm đổi mã không lưu trạng thái (chốt 07/12: Firebase trước, chuyển được)
- **Lựa chọn:** hàm cloud nhỏ giữ App Secret, chỉ đổi mã lấy token dài hạn, mã hóa token bằng khóa công khai tạm do phần mềm sinh cho lần đăng nhập đó rồi trả về qua loopback. Không lưu token, không có DB. Chi tiết `ARCHITECTURE.md` mục 5, rủi ro và cách phòng ở `SECURITY.md`.
- **Chốt 07/12/2026:** chủ dự án chọn "Hàm đổi mã trên cloud", chạy trước trên Firebase Functions (gói Blaze, phải gắn thẻ, đặt cảnh báo ngân sách thấp), sau có thể chuyển sang nơi khác như Cloudflare Workers (gói miễn phí không cần thẻ). Code hàm viết dạng dùng chung được cho cả hai. Chuyển nơi chạy = đưa code lên nơi mới, chép App Secret vào secret ở đó, sửa redirect URI trong Meta App, phát hành bản phần mềm có địa chỉ hàm mới; token đã cấp nằm trên máy người dùng nên không phải kết nối lại. App Secret chỉ nằm trong secret của hàm, không vào repo, bộ cài hay máy người dùng.
- **Phương án thay thế:** mỗi người tự tạo Meta App (không cần cloud, khó dùng).
- **Cần kiểm khi làm:** Meta chấp nhận redirect URI là địa chỉ HTTPS của hàm; Threads dùng cùng cơ chế với endpoint riêng.

### ADR-B-10 · Kết nối YouTube trước, gộp với Hàng đợi trong 0.0.4 (07/12/2026)
- **Lựa chọn:** Hàng đợi cần tài khoản đã kết nối mới đặt lịch được, nên 0.0.4 gồm Hàng đợi + YouTube; Facebook/Instagram/Threads (cần hàm đổi mã) sang 0.0.5. Gọi HTTP bằng `ureq` 3 (chặn, nhẹ) với TLS của Windows (schannel, dùng kho chứng chỉ của máy, chạy được sau proxy công ty); không thêm runtime async. Kho bí mật qua crate `keyring` (Windows Credential Manager). Mở trình duyệt bằng crate `open` từ phía Rust, không mở thêm quyền trong capabilities.
- **Phát hành:** workflow Phát hành bỏ qua nếu thiếu secret `GOOGLE_CLIENT_ID`/`GOOGLE_CLIENT_SECRET`, để không ra bản không kết nối được YouTube.
- **Hạn chế còn lại:** chưa tiếp tục phiên tải lên dở sau khi mất mạng (đang chuyển `needs_review`); YouTube giới hạn `videos.insert` 100 lần/ngày theo mặc định, tính riêng với 10.000 đơn vị cho các lệnh khác ([Quota calculator](https://developers.google.com/youtube/v3/determine_quota_cost), kiểm 07/12/2026), đủ dùng cho một kênh.

### ADR-B-11 · Tài khoản quản trị Google và Meta cho v0.0 (chốt 07/12/2026)
- **Google Cloud:** một project dùng chung cho YouTube API và Firebase. Chủ sở hữu là tài khoản có credit Google Cloud (chỉ dùng cho thanh toán, ít người giữ mật khẩu); Gmail team là Owner thứ hai để không bị khóa ngoài và để làm việc hằng ngày. Cả hai bật xác minh 2 bước; đặt cảnh báo ngân sách; theo dõi hạn credit.
- **Meta:** app tạo bằng Facebook thật của chủ dự án, thuộc Business Portfolio của công ty; thêm một quản trị viên dự phòng. Tài khoản đăng bài (Page, Instagram chuyên nghiệp, Threads) thuộc Business Portfolio, được thêm vai trò Tester khi app chưa qua App Review.
- **v1.0:** chuyển chủ sở hữu sang email tên miền công ty (Google Workspace) để xác minh app; tách project thử và thật.

### ADR-B-12 · Đăng Facebook/Instagram/Threads (0.0.5, 07/12/2026)
- **Facebook + Instagram:** một lần đăng nhập Facebook Login for Business (cấu hình `config_id`); hàm đổi mã trả token người dùng dài hạn, phần mềm lấy token Page (không hết hạn) rồi bỏ token người dùng. Instagram dùng token Page của Page gắn với nó. Video tải thẳng từ máy qua rupload.facebook.com, không cần kho cloud.
- **Threads:** đăng nhập riêng (Threads Login), token 60 ngày tự gia hạn không cần App Secret. Threads chỉ nhận video có địa chỉ công khai, nên hàm cấp địa chỉ ký tạm trên kho Firebase Storage cùng project (ghi 1 giờ, đọc 3 giờ, xóa sau 1 ngày). Đúng ADR-B-05.
- **Triển khai hàm:** chạy script trong Google Cloud Shell (đã đăng nhập sẵn), App Secret gõ vào Secret Manager qua lời nhắc; không tạo khóa tài khoản dịch vụ, không để App Secret ở GitHub.
- **Phát hành:** thiếu cấu hình Meta thì bản vẫn phát hành, chỉ tắt nút kết nối Meta.

### ADR-B-13 · Caption và video từ Google Drive công khai (0.0.7, 07/12/2026)
- **Bối cảnh:** quy trình thật của chủ dự án: caption nằm trong file kịch bản chung trên Google Sheets; video thô và video edit nằm trong thư mục Drive theo campaign; mỗi dòng caption có link Drive tới video edit.
- **Lựa chọn (chủ dự án chốt 07/12):** chia sẻ công khai **một thư mục gốc** ("Bất kỳ ai có liên kết · Người xem"); phần mềm đọc Sheet và tải video bằng **khóa API Google** (Drive API + Sheets API, giới hạn đúng 2 API), không OAuth, không xin quyền đọc Drive của người dùng.
- **Cách dùng chốt lại (07/12, chủ dự án):** một thư mục Drive chứa video hoàn chỉnh và file caption (Excel .xlsx hoặc Google Sheet; cột Tên video, Caption, Hashtag, Title). Cách chính: người dùng chỉ dán **link file caption** (Excel .xlsx hoặc Google Sheet trên Drive, đổi khi cần); mỗi dòng có **link public của video**. Link thư mục video là tùy chọn, chỉ để tìm video theo tên cho dòng thiếu link (hoặc tự tìm file caption mới nhất khi không dán link file caption).
- **Ghép video:** theo tên file với video trong thư mục và thư mục con; dòng có link video thì ghép theo mã file trong link. Nếu có thư mục con tên "Edit" thì chỉ lấy video trong "Edit". Cột Hashtag được nối vào cuối caption. Video tải về `Videos\Content Publisher - Drive\<tên> [<mã Drive>].mp4`; mã nằm trong tên nên không cần thêm cột vào bảng `videos`.
- **Lý do:** quyền đọc Drive (`drive.readonly`) là quyền "hạn chế" của Google, phải qua kiểm tra bảo mật; khóa API với file công khai không cần. Google Drive for desktop vẫn dùng được (chọn thư mục Drive làm Kho video) nhưng không bắt buộc.
- **Đánh đổi:** ai có link thư mục gốc xem được video chưa đăng. Campaign cần giữ kín để ngoài thư mục chung. Phương án riêng tư (tài khoản dịch vụ được share thư mục) để sau nếu cần.
- **Khóa API:** người dùng dán vào phần mềm, cất trong Windows Credential Manager (CLAUDE.md luật 6), không trả lại giao diện, không ghi log.

### ADR-B-14 · Instagram kết nối riêng bằng Instagram Login, không cần Page (0.0.11, 08/12/2026)
- **Bối cảnh:** chủ dự án dùng Instagram và Threads không gắn fanpage, muốn kết nối hai nền tảng này trước Facebook.
- **Lựa chọn:** thêm đường "Instagram API with Instagram Login" (graph.instagram.com, quyền `instagram_business_basic`, `instagram_business_content_publish`). Đổi mã ở hàm cloud (`/instagram`, App Secret Instagram trong Secret Manager); token dài hạn 60 ngày tự gia hạn không cần secret. Đường này không có tải lên tiếp tục từ máy, nên video đi qua kho tạm như Threads (`/threads-upload` nhận thêm `platform: "instagram"`, kiểm token với graph.instagram.com). Đường cũ qua Facebook Page giữ nguyên; token lưu có cờ `instagram_login` để chọn đường đăng. Mỗi mã app (META_APP_ID + META_LOGIN_CONFIG_ID, INSTAGRAM_APP_ID, THREADS_APP_ID) bật riêng nút Kết nối của nền tảng đó.
- **Nguồn (kiểm 08/12/2026):** [Business Login for Instagram](https://developers.facebook.com/documentation/instagram-platform/instagram-api-with-instagram-login/business-login), [Content Publishing](https://developers.facebook.com/docs/instagram-platform/instagram-api-with-instagram-login/content-publishing).
- **Hạn chế:** Instagram cần tài khoản chuyên nghiệp (Business hoặc Creator); chưa qua App Review thì tài khoản phải có vai trò Instagram Tester trong app.

### ADR-B-09 · Giới hạn nền tảng ở một file JSON dùng chung
- **Lựa chọn:** `shared/platform-limits.json` giữ mọi giá trị trong bảng ADR-V1-08 kèm nguồn và ngày kiểm; lõi Rust nhúng file lúc build. Giao diện không giữ bản luật riêng, hỏi lõi để kiểm (nguyên tắc 3).

---

## Quyết định V1 (mô hình server, 06/12/2026)

### ADR-V1-01 · Thu hẹp V1 thành Content Publisher
- **Bối cảnh:** yêu cầu làm rõ ngày 06/12/2026: V1 chỉ chọn video, chuẩn bị metadata, đăng lên 4 nền tảng, theo dõi trạng thái.
- **Lựa chọn:** CRM, Zalo, sales agent, seeding Facebook Group, multi-business, Phòng chờ chuyển sang V2/V3. Thiết kế cũ lưu ở `future/`, không xóa.
- **Lý do:** nguyên tắc 1 (Problem First) và 15 (không trừu tượng hóa sớm).

### ADR-V1-02 · Một workspace, không cột tenant, chỉ backend đọc ghi DB
- **Lựa chọn:** không `business_id`, không bảng membership/vai trò. Đăng nhập bằng allowlist email. RLS bật nhưng không có policy cho client.
- **Đánh đổi:** lên V3 multi-business phải thêm migration `business_id`; chấp nhận vì V1 chỉ 8 bảng.
- **Xem lại khi:** có người thứ hai cần quyền khác, hoặc có business thứ hai.

### ADR-V1-03 · `post_targets` là hàng đợi, không có bảng jobs chung
- **Lựa chọn:** worker lấy `post_targets` đến giờ bằng `FOR UPDATE SKIP LOCKED`; cron của nơi deploy gọi `/api/jobs/tick` mỗi phút. Không dùng n8n ở V1.

### ADR-V1-04 · App tự giữ lịch cho cả 4 nền tảng
- **Bối cảnh:** Facebook và YouTube có hẹn giờ phía nền tảng; Instagram và Threads không có.
- **Lựa chọn:** đăng đúng giờ từ worker cho cả 4, không dùng hẹn giờ phía nền tảng.
- **Lý do:** một đường code, một nghĩa cho `scheduled`/`published`, không phải theo dõi bài "đã giao cho nền tảng" chuyển sang công khai lúc nào.
- **Đánh đổi:** worker phải chạy liên tục. Nếu sau này thấy cần, bật hẹn giờ phía nền tảng cho YouTube/Facebook như một tùy chọn của adapter.

### ADR-V1-05 · Chống đăng trùng bằng mốc `publish_requested_at`
- **Lựa chọn:** ghi mốc và commit trước lời gọi đăng cuối. Lỗi trước mốc thì `failed` (an toàn để thử lại); lỗi không rõ sau mốc thì `needs_review`, không retry tự động.
- **Lý do:** học từ auto-content (để nguyên `inprogress` khi lỗi giữa chừng), làm chặt hơn bằng mốc rõ ràng; nguyên tắc 8 (Idempotency) và 10 (Failure Is Normal).

### ADR-V1-06 · Video trên object storage S3-compatible, nền tảng tải qua signed URL
- **Bối cảnh:** Instagram và Threads tạo container từ `video_url` công khai; Facebook Reels nhận `file_url`. Chốt 06/12/2026: cloud storage ngay từ V1, ưu tiên MP4, không local-only.
- **Lựa chọn:** bucket private, truy cập qua presigned URL (S3 API): trình duyệt upload thẳng (PUT ký sẵn), nền tảng tải về bằng GET ký sẵn hết hạn sau 1 giờ. Code chỉ nói chuyện với interface `VideoStorage`; mặc định cài đặt S3-compatible nên dùng được Cloudflare R2, Google Cloud Storage (interop) hoặc Supabase Storage (S3 endpoint).
- **Đề xuất nhà cung cấp:** Cloudflare R2 (không tính phí egress khi 4 nền tảng tải video). Đổi nhà cung cấp chỉ là đổi biến môi trường.
- **Chỉ nhận MP4** (`video/mp4`) ở V1; định dạng khác báo lỗi rõ ràng.

### ADR-V1-07 · AI gợi ý metadata bằng một provider, code kiểm luật
- **Lựa chọn:** Claude Sonnet 5.5 (`claude-sonnet-5-5`) qua `src/server/ai/`, structured output + zod, validator từng nền tảng. Không định tuyến model qua DB ở V1.
- **Lý do:** đủ cho việc viết caption tiếng Việt; dễ đổi model sau bằng một biến môi trường. Đo chi phí qua `ai_calls` trước khi tối ưu (nguyên tắc 14).

### ADR-V1-08 · Giới hạn nền tảng: có nguồn, phiên bản API, ngày kiểm
- **Lựa chọn:** mọi giới hạn nằm trong một file (v0.0: `shared/platform-limits.json`, ADR-B-09; bản server: `src/shared/platforms/limits.ts`), mỗi giá trị có comment trỏ về dòng tương ứng trong bảng dưới. Không giá trị nào được hard-code ở chỗ khác. Kiểm lại mỗi quý hoặc khi nâng phiên bản API; đổi giá trị thì sửa bảng này trong cùng PR.

| Nền tảng | Giới hạn | Giá trị | API / phiên bản | Nguồn | Kiểm ngày |
| --- | --- | --- | --- | --- | --- |
| Facebook | Thời lượng Reels | 3–90 giây | Graph API v26.0, Reels Publishing API | [Reels Publishing](https://developers.facebook.com/documentation/video-api/guides/reels-publishing) | 06/12/2026 |
| Facebook | Tỉ lệ Reels | 9:16, tối thiểu 540×960 | như trên | như trên | 06/12/2026 |
| Facebook | Bài đăng qua API | 30 / Page / 24 giờ cuộn | như trên | như trên | 06/12/2026 |
| Instagram | Hashtag | ≤ 5 / bài (Instagram áp từ 12/2025) | Instagram Graph API v26.0 | [Social Media Today](https://www.socialmediatoday.com/news/instagram-implements-new-limits-on-hashtag-use/808309/), [BetaNews](https://betanews.com/2025/12/19/instagram-puts-a-limit-on-hashtag-usage/); tài liệu API chưa ghi, cần kiểm bằng đăng thử ở B5 | 06/12/2026 |
| Instagram | Caption | ≤ 2.200 ký tự | Instagram Graph API v26.0 | [Instagram Content Publishing](https://developers.facebook.com/docs/instagram-platform/content-publishing/) (trang không ghi số; giá trị theo giới hạn ứng dụng Instagram, kiểm bằng đăng thử ở B5) | 06/12/2026 |
| Instagram | Bài đăng qua API | 100 / 24 giờ cuộn (trang có chỗ ghi 50; đọc thật từ `content_publishing_limit`) | Instagram Graph API v26.0 | [Instagram Content Publishing](https://developers.facebook.com/docs/instagram-platform/content-publishing/) | 06/12/2026 |
| Instagram | Container hết hạn | 24 giờ | như trên | như trên | 06/12/2026 |
| Threads | Text | ≤ 500 ký tự (emoji tính theo byte UTF-8) | Threads API v1.0 | [Threads Posts](https://developers.facebook.com/documentation/threads/posts) | 06/12/2026 |
| Threads | Link | ≤ 5 link khác nhau (lỗi `THREADS_API__LINK_LIMIT_EXCEEDED` từ 22/12/2025) | Threads API v1.0 | như trên | 06/12/2026 |
| Threads | Topic tag | 1 tag, 1–50 ký tự, không có `.` hay `&` | Threads API v1.0 | như trên | 06/12/2026 |
| Threads | Video | MP4/MOV, H.264/HEVC, AAC, ≤ 5 phút, ≤ 1 GB | Threads API v1.0 | như trên | 06/12/2026 |
| Threads | Bài đăng | 250 / 24 giờ | Threads API v1.0 | như trên | 06/12/2026 |
| YouTube | Title | ≤ 100 ký tự | YouTube Data API v3 | [codewords.ai](https://www.codewords.ai/blog/automatic-youtube-uploader.md); kiểm lại với [videos resource](https://developers.google.com/youtube/v3/docs/videos) ở B4 | 06/12/2026 |
| YouTube | Description | ≤ 5.000 ký tự | YouTube Data API v3 | như trên | 06/12/2026 |
| YouTube | Tags | ≤ 500 ký tự tổng (cách đếm của YouTube) | YouTube Data API v3 | như trên | 06/12/2026 |
| YouTube | Upload | 100 lần `videos.insert` / ngày / project | YouTube Data API v3 | [Quota cost](https://developers.google.com/youtube/v3/determine_quota_cost) | 06/12/2026 |
| YouTube | Quyền riêng tư | public/unlisted/private đều được với project chưa audit (từ 02/11/2026) | YouTube Data API v3 | [Revision history](https://developers.google.com/youtube/data/revision_history) | 06/12/2026 |

### ADR-V1-09 · Facebook: Reels cho video dọc ngắn, video Page cho phần còn lại
- **Lựa chọn:** video ≤ 90 giây và dọc 9:16 thì đăng Reels; ngoài ra đăng video Page. Người dùng thấy định dạng trước khi xác nhận.

### ADR-V1-10 · Quyết định sản phẩm chốt ngày 06/12/2026
Cloud storage + MP4; production trên cloud, Mac chỉ để dev; repo riêng `ai-ops-os`, không fork/copy auto-content; 1 admin và 1 tài khoản mỗi nền tảng (schema chừa nhiều tài khoản, không làm UI); AI metadata dựa trên brief người dùng nhập. Chi tiết: `V1_SCOPE.md` mục 7.

### ADR-V1-11 · Meta App và Google Cloud Project thuộc chủ dự án
- **Lựa chọn:** Meta App tạo trong Meta Business Portfolio của chủ dự án; Google Cloud Project nằm trong tài khoản/tổ chức Google của chủ dự án. Developer chỉ được thêm làm vai trò (developer/tester, IAM editor), không đứng tên.
- **Lý do:** token và quyền đăng không mất khi đổi developer; App Review và quota gắn với business.
- **Hệ quả:** client secret do chủ dự án tạo và nhập vào secret manager của nơi deploy; tài liệu cài đặt (B4–B6) viết theo hướng chủ dự án tự bấm.

### ADR-V1-12 · YouTube cho chọn public / unlisted / private
- **Bối cảnh:** YouTube bỏ hạn chế khóa private với project chưa audit từ 02/11/2026 ([revision history](https://developers.google.com/youtube/data/revision_history)); mặc định là public nếu không chỉ định.
- **Lựa chọn:** `post_targets.privacy_status` bắt buộc chọn cho YouTube, mặc định trên UI là `private` để tránh công khai nhầm khi thử; người dùng đổi trước khi xác nhận. Không làm audit ở V1; chỉ xin quota extension khi chạm 100 upload/ngày.
- **Lưu ý:** kênh có thể có thiết lập khiến một số upload mặc định private; adapter đọc lại `status.privacyStatus` sau khi upload và báo nếu khác lựa chọn.

### ADR-V1-13 · Nơi chạy production
- **Lựa chọn:** app Next.js chạy trên cloud (đề xuất Vercel; Cloud Run cũng được vì app không phụ thuộc nền tảng), Supabase cho Postgres + Auth, object storage theo ADR-V1-06. Cron gọi `/api/jobs/tick` mỗi phút (Vercel Cron cần gói có lịch theo phút; hoặc Cloud Scheduler, hoặc dịch vụ cron ngoài gọi kèm HMAC).
- **Dev:** chạy trên Mac với Supabase local và MinIO hoặc bucket dev; adapter `fake` cho 4 nền tảng.

---

### ADR-V1-14 · Backend dùng `pg` trực tiếp, Supabase chỉ cho Auth
- **Lựa chọn:** route handler đọc ghi Postgres bằng `pg` (pool, transaction, `UPDATE … WHERE status = …`, sau này `FOR UPDATE SKIP LOCKED`). Supabase JS chỉ dùng để đăng nhập magic link.
- **Lý do:** supabase-js không có transaction và khóa dòng, mà worker đăng bài cần cả hai; test tích hợp chạy được trên Postgres thường.
- **Đánh đổi:** không dùng tiện ích PostgREST/realtime; chấp nhận vì V1 không cần.

### ADR-V1-15 · Dùng trên desktop: webapp cài được như phần mềm (PWA)
- **Bối cảnh:** chủ dự án dùng chủ yếu trên desktop (06/12/2026).
- **Lựa chọn:** có `manifest.webmanifest` để cài từ Chrome/Edge thành app có icon và cửa sổ riêng. Không đóng gói Tauri/Electron ở V1.
- **Xem lại khi:** cần đọc thư mục video trên máy và tự đẩy lên kho.

---

## ADR của thiết kế AI Ops OS đầy đủ (05/12/2026)

| ADR | Nội dung | Áp dụng |
| --- | --- | --- |
| 001 | Postgres (Supabase) làm nguồn sự thật | **V1** |
| 002 | Backend quyết định, frontend không gọi DB trực tiếp | **V1** |
| 003 | n8n chỉ là scheduler | V2 (V1 dùng cron nơi deploy) |
| 004 | Hàng đợi job trong Postgres | **V1, rút gọn** thành ADR-V1-03 |
| 005 | Content version bất biến sau khi LOCKED | V2 |
| 006 | Chữ quan trọng trên ảnh render bằng code | V2 |
| 007 | AI gateway, định tuyến model theo task trong DB | V1 rút gọn (ADR-V1-07); định tuyến DB để V2 |
| 008 | Tiền lưu số nguyên VND | V3 (V1 không có tiền) |
| 009 | Tracking bằng short link nội bộ | V3 |
| 010 | Học pattern từ `hoangtungai/auto-content` | **V1** (adapter, queue, không retry mù, AI viết code kiểm); module edit video để V2 |

Chi tiết các ADR 001–009 xem `future/DECISIONS-v2-v3.md`.

### ADR-010 · Tham khảo `hoangtungai/auto-content` (05/12/2026)
- Repo Next.js + Python tự edit video, viết caption bằng Claude, đăng YouTube/TikTok/Facebook/Instagram qua API chính thức. Một kênh, Excel thay database, không auth, không test. **Không có file LICENSE**, nên chỉ học ý tưởng, không chép code.
- Lấy: adapter riêng từng nền tảng; vòng đời đăng rõ ràng, lỗi giữa chừng không tự retry; AI viết rồi code ép luật, thiếu dữ kiện để `[CẦN ĐIỀN]`; dịch mã lỗi API sang hướng dẫn tiếng Việt.
- Không lấy: Excel, token trong `.env`/file JSON, scheduler `setInterval` trong tiến trình web, gọi Claude qua CLI.
