# Product Spec — AI Ops OS · V1 Content Publisher

Cập nhật: 06/12/2026 10:40 (giờ Việt Nam) · **Giai đoạn: đang bàn ý tưởng**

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

Sơ đồ luồng hoạt động (bản 0.0.13): [`so-do/luong-hoat-dong.png`](so-do/luong-hoat-dong.png), nguồn HTML cạnh đó.

## 1b. Lộ trình phát hành (đã chốt 06/12/2026)

| Bản | Cho ai | Nội dung |
| --- | --- | --- |
| **v0.0 · nội bộ (làm trước)** | Chủ dự án và nhân viên trong danh sách | **Phần mềm PC độc lập** (mô hình B): mỗi người cài trên máy, dữ liệu và token nằm trên máy; tự kết nối social; được thêm làm tester trên Meta App và Google Project. Không cần App Review. Không có webapp điện thoại |
| v1.0 · cho người ngoài | Khách hàng | Cùng phần mềm, thêm: App Review Meta, xác minh doanh nghiệp và Google, chính sách quyền riêng tư, điều khoản, đăng ký/quên mật khẩu/xóa tài khoản, có thể thanh toán, trang hỗ trợ |
| V2, V3 | | Marketing Automation, AI Business Operations (`future/`) |

## 1c. Bảo mật

Lộ trình bảo mật theo số người dùng và 4 mức báo động đã chuyển sang file riêng [`SECURITY.md`](SECURITY.md).

## 2. Bảng tính năng V1

| Mã | Tính năng | Trạng thái | Ghi chú / quyết định | Cập nhật |
| --- | --- | --- | --- | --- |
| P-001 | Đăng nhập: 1 admin, link qua email, danh sách email cho phép | Đã chốt · code nháp xong | Chưa thử với Supabase thật | 06/12 |
| P-010 | Kho video **nằm trong thư mục trên máy**, chọn thư mục một lần, liệt kê MP4, tìm theo tên | Đã chốt · code xong trên phần mềm PC | Đọc thẳng thư mục, không phải hỏi quyền như bản web | 06/12 |
| P-011 | Huy hiệu tương thích từng nền tảng (Reels hay video, quá 5 phút với Threads…) | Đã chốt · code nháp xong | | 06/12 |
| P-012 | Chỉ đưa video lên cloud khi **chọn để đăng**; cùng file không đẩy hai lần | Đã chốt · code nháp xong | Cần vì Instagram/Threads tải video qua link và để đăng khi máy tắt | 06/12 |
| P-013 | Tự xóa bản cloud sau khi đăng xong N ngày (mặc định 7) | Đã chốt · chưa code | Làm cùng worker ở bước Hàng đợi | 06/12 |
| P-014 | **Nhập caption từ file Excel** đặt cạnh thư mục video, ghép theo tên video; quét lại mỗi ngày và khi file đổi; báo video thiếu caption, caption thiếu video, caption đổi sau khi đã soạn bài | Code xong 0.0.3 (07/12) | **Đã chốt: một caption chung cho mọi nền tảng.** Phần mềm tự chuyển cho từng nền tảng: YouTube lấy dòng đầu làm tiêu đề (≤100 ký tự), Instagram giữ 5 hashtag đầu, Threads dài hơn 500 ký tự thì báo và gợi ý bản rút gọn để duyệt (không tự cắt im lặng). 0.0.3 làm theo file mẫu `shared/mau-caption.xlsx` (Tên video, Caption, Tiêu đề YouTube, Nền tảng, Giờ đăng); chủ dự án gửi file thật sau thì chỉnh cột. Tự lên lịch hay chờ duyệt làm ở 0.0.4 (Hàng đợi) | 06/12 |
| P-020 | Soạn bài: brief + metadata riêng từng nền tảng (title, caption, description, hashtag, CTA/link) | Code xong 0.0.3: caption chung + tiêu đề YouTube, kiểm luật từng nền tảng, lưu nháp | | 06/12 |
| P-015 | **Caption và video từ Google Drive công khai**: một thư mục Drive chứa video hoàn chỉnh và file caption (Excel hoặc Google Sheet: Tên video, Caption, Hashtag, Title); chỉ dán link file caption (đổi khi cần; mỗi dòng có link public của video), link thư mục tùy chọn; bấm Đồng bộ thì phần mềm đọc caption, tải video về máy, tạo bài nháp | Code xong 0.0.7 (07/12). 0.0.13 (08/12): chọn thư mục lưu video tải về (mặc định Videos\Content Publisher - Drive, đổi được sang ổ khác; video đã tải không tải lại); Google giới hạn lượt tải (403) thì chờ 20 s/1 phút/2 phút rồi thử lại, vẫn chặn thì dừng và báo số video còn lại; báo cáo gọn (một dòng tóm tắt, chi tiết gập) | Chủ dự án chốt 07/12: chia sẻ công khai thư mục, khóa API Google (ADR-B-13). Ghép theo tên video (hoặc link nếu có); hashtag nối cuối caption. Hướng dẫn: `huong-dan-google-drive.md`. Khóa API tạo trong project Google `content-publisher`, giới hạn Drive API + Sheets API | 08/12 |
| P-021 | AI gợi ý metadata từ brief người dùng nhập | **Hoãn** (07/12): caption đã có sẵn trong file kịch bản | Không nghe/xem video ở V1; transcript để V1.1 hoặc V2 | 06/12 |
| P-022 | Code kiểm giới hạn từng nền tảng, có nguồn và ngày kiểm | Đã chốt · chưa code | Bảng giới hạn ở `DECISIONS.md` ADR-V1-08 | 06/12 |
| P-030 | Chọn nền tảng, đăng ngay hoặc đặt lịch | Đã chốt · chưa code | App tự giữ lịch cho cả 4 nền tảng | 06/12 |
| P-031 | Hàng đợi đăng tự động, làm tiếp khi sập, không tự đăng lại khi không chắc (needs_review) | Đã chốt · chưa code | | 06/12 |
| P-035 | **Cài đặt đăng bài** chỉnh được: số bài tối đa mỗi ngày từng nền tảng (không vượt giới hạn API), khoảng cách tối thiểu giữa 2 bài, khung giờ đăng, nền tảng mặc định, chế độ YouTube mặc định | Một phần, code 0.0.10 (08/12): khung giờ đăng mỗi ngày (số khung = số bài tối đa/ngày, tối đa 12) và chế độ YouTube mặc định. Chưa có: giới hạn riêng từng nền tảng, khoảng cách tối thiểu, nền tảng mặc định | Đề xuất mặc định an toàn thấp hơn nhiều so với giới hạn API | 06/12 |
| P-036 | **Hai chế độ đăng: Thủ công và Tự động** | Đã chốt (06/12) · một phần 0.0.10: màn **Lịch** (tuần, 1/2/4 tuần, kéo đổi giờ, + Thêm ở ô trống) và **Tự xếp lịch** (xem trước rồi đặt lịch; bài có Giờ đăng trong Excel giữ giờ, bài khác lấp ô trống; file mẫu có trang nhờ Claude lên lịch). Chưa có: nút Chạy/Tạm dừng/Dừng riêng cho lượt tự động (Tạm dừng chung ở Hàng đợi vẫn dùng được) | **Thủ công:** người dùng tự tạo nội dung và tự bấm Đăng (ngay hoặc đặt giờ). **Tự động:** chỉnh cài đặt (P-035) rồi bấm Chạy; phần mềm lấy video có caption từ Excel (P-014), xếp lịch và tự đăng. Có màn theo dõi; **Tạm dừng** (giữ hàng đợi, sửa được caption/giờ/thứ tự, bấm Tiếp tục để chạy lại); **Dừng** (kết thúc lượt chạy, bài chưa đăng trả về danh sách chờ, không mất). Bài đang gửi dở lúc bấm Tạm dừng/Dừng được làm nốt để tránh đăng nửa vời hoặc trùng | 06/12 |
| P-037 | **Bài lỡ giờ khi máy tắt** | Đã chốt (06/12) · chưa code | Trễ dưới 15 phút: đăng luôn. Trễ hơn: theo cài đặt, chọn 1 trong 2 cách. **(1) Chuyển sang thủ công:** bài vào danh sách chờ, người dùng tự chọn giờ đăng. **(2) Dồn lịch:** bài lỡ được xếp lần lượt vào các ô giờ tiếp theo theo cài đặt đăng (P-035), các bài đã lên lịch phía sau lùi lại để giữ đúng thứ tự. Đề xuất mặc định (1). Facebook/YouTube có thể giao lịch cho nền tảng nên ít bị lỡ (ADR-B-07) | 06/12 |
| P-040 | Kết nối 1 Page, 1 Instagram, 1 Threads, 1 kênh YouTube | Đã chốt · code xong (0.0.4–0.0.12). **Threads chạy thật từ 0.0.12 (08/12)**: hàm đổi mã trên Firebase (asia-southeast1), video qua kho tạm US và xóa ngay khi Threads nhận xong. **Instagram**: Instagram Login (0.0.11) không còn mở cho app mới; Meta chỉ cho "API setup with Unified login" (cần app gắn hồ sơ doanh nghiệp, không cần Page) hoặc qua Facebook Login (cần Page). Chọn Unified login, đang chờ gắn hồ sơ doanh nghiệp. **Facebook**: chờ cấu hình đăng nhập (login config) | Meta App và Google Cloud Project thuộc chủ dự án | 06/12 |
| P-044 | YouTube: chọn public / unlisted / private | Đã chốt · chưa code | Không cần audit từ 02/11/2026 | 06/12 |
| P-050 | Theo dõi trạng thái và link bài từng nền tảng | Đã chốt · chưa code | | 06/12 |
| P-052 | Cài webapp như app trên desktop từ Chrome/Edge | Thay bằng phần mềm PC (P-060) | Có thể thay bằng phần mềm PC (P-060) | 06/12 |
| P-060 | **Phần mềm PC** có nút tự cập nhật | Đã chốt (06/12) · chờ chọn hệ điều hành | Đề xuất Tauri bọc giao diện web; đọc thư mục không cần hỏi quyền, tự thấy video mới. Chờ chọn hệ điều hành | 06/12 |
| P-062 | **Nhiều người dùng:** mỗi người có tài khoản đăng nhập riêng, tự kết nối tài khoản social của mình; dữ liệu mỗi người tách biệt | Đã chốt cho bản demo v0.0 (dùng nội bộ) | Đổi quyết định "1 admin" (ADR-V1-02). Kéo theo: tách dữ liệu theo người dùng (P0), Meta App Review + Business Verification, Google OAuth verification, quota YouTube chung, chính sách quyền riêng tư và xóa dữ liệu. Bản demo v0.0 **dùng nội bộ**: nhân viên được thêm làm tester trên Meta App và Google Project, chưa cần App Review. Mở cho khách hàng là bước sau | 06/12 |
| P-063 | **Phần mềm độc lập (local-first):** dữ liệu, token, lịch nằm trên máy người dùng; nhà phát triển không lưu thông tin cá nhân | Đã chốt cho v0.0 (mô hình B, 06/12) | Vướng: Instagram/Threads cần video có link công khai (người dùng phải có kho cloud riêng); chỉ đăng đúng giờ khi máy bật (chủ dự án bật máy khoảng 16/24 giờ: đề xuất chạy nền, tự khởi động cùng máy, chặn ngủ khi có bài sắp đăng, cảnh báo khi đặt lịch ngoài giờ bật máy, bài lỡ giờ thì hỏi trước khi đăng; Facebook/YouTube có thể giao lịch cho nền tảng giữ); xem trên điện thoại cần server hoặc bỏ tính năng này; App Review vẫn cần nếu dùng Meta App của nhà phát triển, trừ khi mỗi người tự tạo app riêng. Xem 3 phương án ở mục 3 | 06/12 |
| P-064 | **Khóa phần mềm:** mã PIN riêng của app (6 số) hoặc Windows Hello, chọn trong Cài đặt; quên PIN thì mở bằng **mã khôi phục** (cấp 2, hiện một lần lúc cài đặt) hoặc Windows Hello rồi đặt PIN mới; sai 5 lần thì chờ, thời gian chờ tăng dần. Token vẫn do kho khóa Windows giữ để lịch đăng chạy cả khi chưa mở khóa | Đã chốt (06/12) · code xong | Thay câu hỏi mở 10. Mã PIN và mã khôi phục chỉ lưu dạng băm (Argon2id). Bản đầu: PIN luôn bật, Hello là nút mở thêm (chưa có công tắc chọn); quên PIN chỉ đặt lại bằng mã khôi phục, chưa đặt lại qua Hello | 06/12 |
| P-061 | Xem tiến độ trên **điện thoại** qua trình duyệt | Hoãn (không có ở mô hình B) | Cùng server với phần mềm PC nên số liệu khớp; làm giao diện gọn cho màn hình nhỏ ở trang Hàng đợi | 06/12 |

---

## 3. Câu hỏi đang mở

1. Phần mềm PC chạy hệ điều hành nào: chỉ Windows (đề xuất), Windows và macOS, hay chỉ macOS? (thẻ quyết định trong thread)
2. Phần mềm PC làm trước hay sau khi xong phần lõi trên web? Đề xuất: sau khi soạn bài, hàng đợi và đăng thử 4 mạng chạy được.
3. Trên điện thoại cần làm được những gì: chỉ xem tiến độ, hay cả xử lý bài lỗi và đặt lịch?
4. Hạn giữ bản cloud sau khi đăng: 7 ngày có hợp không?
5. ~~Người dùng là ai~~ → đã chốt: bản demo v0.0 dùng nội bộ (06/12/2026).
7. ~~Mô hình triển khai~~ → đã chốt B: phần mềm PC độc lập (06/12/2026).
8. **Đổi mã OAuth của Meta cần app secret**, mà secret không được nằm trong phần mềm cài trên máy (ai cũng mở ra lấy được; trái chính sách Meta). Cần một hàm nhỏ trên cloud chỉ để đổi mã, không lưu gì, hoặc mỗi máy tự nhập app riêng (thẻ quyết định trong thread).
9. Video cho Threads cần link công khai: mỗi người cần kho cloud riêng, hoặc dùng chung một bucket của công ty với link tạm. Instagram có thể upload thẳng từ máy nếu dùng Facebook Login for Business (cần kiểm khi làm).
10. Phần mềm có cần khóa bằng mật khẩu/PIN khi mở không, hay dùng tài khoản Windows là đủ?
6. Có cần nhóm/workspace (nhiều người cùng quản lý một bộ tài khoản social) hay mỗi người một bộ riêng?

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
| 06/12/2026 | Ý tưởng: phần mềm đóng gói, mỗi người dùng có tài khoản riêng, tự kết nối social (đang bàn) | Thread |
| 06/12/2026 | Chốt: bản demo v0.0 dùng nội bộ, mỗi người tự đăng nhập và kết nối tài khoản social của mình | Thread |
| 06/12/2026 | Chốt lộ trình: làm bản nội bộ v0.0 trước, bản cho người ngoài sau | Thread |
| 06/12/2026 | Chốt mô hình v0.0: B, phần mềm PC độc lập, không server, không webapp điện thoại | Thẻ quyết định |
| 06/12/2026 | Chủ dự án sẽ bật máy khoảng 16/24 giờ trong thời gian hoạt động | Thread |
| 06/12/2026 | Chốt hướng: bảo mật nâng dần theo số người dùng (4 bậc) và 4 mức báo động; mốc số người là đề xuất | Thread |
| 06/12/2026 | Ý tưởng: nhập caption từ Excel theo tên video, quét hằng ngày (đang bàn) | Thread |
| 06/12/2026 | Chốt: caption trong Excel dùng chung cho mọi nền tảng | Thread |
| 06/12/2026 | Chốt: bài lỡ giờ dưới 15 phút đăng luôn; trễ hơn thì chuyển sang thủ công hoặc dồn lịch theo cài đặt | Thread |
| 06/12/2026 | Chốt: 2 chế độ Thủ công (tự soạn, tự bấm đăng) và Tự động (chỉnh cài đặt rồi chạy, theo dõi, tạm dừng để sửa, dừng) | Thread |
| 06/12/2026 | Ý tưởng: phần mềm cài độc lập, dữ liệu ở máy người dùng, nhà phát triển không lưu thông tin cá nhân (đang bàn) | Thread |
| 08/12/2026 | Instagram dùng "API setup with Unified login" (không cần Page). Tài khoản Facebook của chủ dự án bị vô hiệu hóa thanh toán nên không tạo được hồ sơ doanh nghiệp: người quản lý khác tạo hồ sơ và gắn app | Thẻ quyết định |
| 08/12/2026 | Hàm đổi mã chạy trên Firebase (Blaze, tín dụng dùng thử đến 15/01/2027), kho tạm ở US (miễn phí lưu trữ); video tạm xóa ngay sau khi nền tảng nhận | Thread |
| 08/12/2026 | Phát hành 0.0.12 (Kết nối Threads). 0.0.13: chọn thư mục video Drive, xử lý Google giới hạn, báo cáo gọn; chọn nền tảng hàng loạt và từng bài trên danh sách nháp; khung giờ chọn bằng ô giờ; Tự xếp lịch tick từng bài | Thread |
| 08/12/2026 | Chống đăng trùng: một video đã chờ đăng, đang đăng, đã đăng hoặc cần xem lại trên một nền tảng thì bài khác cùng video không đặt lịch được trên nền tảng đó (lõi từ chối, Tự xếp lịch báo lý do). Nhập lại Excel bỏ qua video đã lên lịch/đã đăng, báo số dòng bỏ qua. Bài lỗi (failed) không tính. Video cùng dung lượng và thời lượng coi là cùng nội dung (đổi tên, chép). Caption trùng chỉ cảnh báo. Không có quy tắc đặt tên video (mọi dòng có link Drive); quy tắc file caption: `QUY_TAC_EXCEL.md`. Thêm nút Đăng ngay cho bài đang chờ lịch. Thêm tab Lịch sử đăng (chỉ đọc: bài đã đăng và cần xem lại, tìm kiếm, lọc nền tảng) | Thread |
| 08/12/2026 | 0.0.14: nhập lại Excel cập nhật cả bài từ Excel đã lên lịch nhưng chưa đăng (kiểm trước, lỗi thì giữ bài cũ; dưới 5 phút trước giờ đăng thì không đổi). Cột Nền tảng trống thì giữ nền tảng đã chọn trong phần mềm | Thread |
| 08/12/2026 | Đề xuất 0.0.14: tùy chọn đăng theo nền tảng làm mặc định trong Cài đặt (YouTube: dành cho trẻ em, danh mục, báo người đăng ký, khai báo nội dung AI; Instagram: hiện trên lưới; Threads: ai được trả lời). Hiện đặt cứng: YouTube không dành cho trẻ em, danh mục 22; Instagram share_to_feed | Thread |

---

## 5. Tiến độ kỹ thuật

| Hạng mục | Trạng thái |
| --- | --- |
| Tài liệu V1 (kiến trúc, schema, quyết định, kế hoạch, test) | Xong, cập nhật theo các quyết định trên |
| Tài liệu kỹ thuật cho mô hình B | Xong 06/12: ARCHITECTURE, DECISIONS (ADR-B-01…09), DATABASE_SCHEMA (SQLite), FEATURES (D-100…108), IMPLEMENTATION_PLAN (D0–D9), TEST-PLAN, CLAUDE.md. Bản server lưu ở `future/v1-server/` |
| Code phần mềm PC | **D0–D1 xong phần code 06/12**: khung Tauri, lõi Rust (SQLite, state machine, giới hạn nền tảng), màn Kho video đọc thư mục trên máy; 27 test Rust + 3 test giao diện qua. Chờ repo GitHub để CI build bộ cài Windows. D2 xong phần code 06/12: chạy nền ở khay, tự chạy cùng Windows, sao lưu hằng ngày giữ 7 bản và khôi phục, khóa bằng Windows Hello, màn Cài đặt. Tiếp theo: D3 soạn bài + AI, D4 engine đăng; P-014 (Excel) chờ file mẫu. Code nháp mô hình server lưu ở tag `nhap-server-a` |
| Repo GitHub `ai-ops-os` | Chưa có: chủ dự án cần tạo repo private và cấp quyền cho Claude. Code tạm ở `code/ai-ops-os/` |
| Soạn bài, AI, hàng đợi, kết nối 4 nền tảng | Chưa làm |
