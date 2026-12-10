# Product Spec — AI Ops OS · V1 Content Publisher

Cập nhật: 10/12/2026 12:30 (giờ Việt Nam) · **Giai đoạn: v0.0 nội bộ, 0.0.31 phát hành 10/12 — chủ dự án tạm chấp nhận (10/12)**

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

## 1a. Trạng thái 10/12/2026: v0.0 tạm chấp nhận ở 0.0.31

Chủ dự án xác nhận phần mềm "tạm thời OK" (10/12/2026). Đăng thật thành công trên **Facebook Page, YouTube, Threads**; Instagram có bản sửa 0.0.26 (tải qua kho tạm), chờ một lần đăng thật; chuỗi bình luận Threads (0.0.27) chờ một lần đăng thật sau khi kết nối lại Threads.

Tài liệu đi kèm:
- [`LUONG_TINH_NANG.md`](LUONG_TINH_NANG.md): mô tả các luồng tính năng đang chạy.
- [`huong-dan-ket-noi-meta.md`](huong-dan-ket-noi-meta.md): thiết lập một lần cho chủ phần mềm (Meta App, Business Portfolio, Firebase, Google Cloud, GitHub secrets).
- [`huong-dan-nguoi-dung-ket-noi.md`](huong-dan-nguoi-dung-ket-noi.md): từng người dùng tự kết nối tài khoản mạng xã hội của mình.
- [`SU_CO_KET_NOI_MXH.md`](SU_CO_KET_NOI_MXH.md): nhật ký sự cố khi kết nối và đăng, nguyên nhân, cách xử lý.

Còn lại của v0.0 (chưa làm): bước D9 nghiệm thu chính thức; lọc và lịch sử lần thử ở Hàng đợi; tiếp tục phiên tải lên dở; giới hạn riêng từng nền tảng; ảnh thu nhỏ video.

## 1b. Lộ trình phát hành (đã chốt 06/12/2026)

| Bản | Cho ai | Nội dung |
| --- | --- | --- |
| **v0.0 · nội bộ (làm trước)** | Chủ dự án và nhân viên trong danh sách | **Phần mềm PC độc lập** (mô hình B): mỗi người cài trên máy, dữ liệu và token nằm trên máy; tự kết nối social; được thêm làm tester trên Meta App và Google Project. Không cần App Review. Không có webapp điện thoại |
| v1.0 · cho người ngoài | Khách hàng | Cùng phần mềm, thêm: App Review Meta, xác minh doanh nghiệp và Google, chính sách quyền riêng tư, điều khoản, đăng ký/quên mật khẩu/xóa tài khoản, có thể thanh toán, trang hỗ trợ |
| V2, V3 | | Marketing Automation, AI Business Operations (`future/`) |

## 1c. Bảo mật

Lộ trình bảo mật theo số người dùng và 4 mức báo động đã chuyển sang file riêng [`SECURITY.md`](SECURITY.md).

## 1d. Định vị, nguyên tắc vận hành và luồng chuẩn (đã chốt 08/12/2026)

**Định vị V1: bán tự động.** Phần mềm tự chuẩn bị và tự đăng; người dùng duyệt những quyết định ảnh hưởng tới lịch đăng (Tự xếp lịch → Xem trước → Đặt lịch). Không có "chế độ tự động" riêng với nút Chạy/Dừng; Tạm dừng toàn bộ bộ đăng là đủ.

**Nguyên tắc sản phẩm:** tự động hóa phải giảm việc cho người vận hành, nhưng không tự quyết ở những điểm có nguy cơ mất dữ liệu, đăng trùng hoặc làm sai lịch. Tính năng tự động mới chỉ thêm khi giảm việc mà vẫn giữ đủ 5 luật bất biến.

**Nguyên tắc vận hành:** trong trạng thái bình thường người dùng chỉ đồng bộ, duyệt lịch và để phần mềm chạy. Phần mềm chỉ gọi người dùng khi cần quyết định hoặc có ngoại lệ. Phần mềm là hệ thống vận hành hàng đợi nội dung (các danh sách việc ổn định), không phải wizard từng bước.

**Thuật ngữ** (khớp dữ liệu hiện có, không đổi code):

| Tên gọi | Là gì | Trong dữ liệu |
| --- | --- | --- |
| Nội dung (bài) | Video + caption + tiêu đề YouTube + giờ đăng dự kiến | `posts` |
| Lượt đăng | Một nền tảng của một bài, có trạng thái riêng | `post_targets` |
| Trạng thái lượt đăng | draft, scheduled, publishing, published, failed, needs_review | chuyển trạng thái chỉ qua `targets.rs` |
| Lỡ giờ | Trạng thái giao diện, **không phải trạng thái lưu**: scheduled và đã quá giờ hơn 15 phút | suy ra khi đọc |
| Cần xử lý | Danh sách tổng hợp (truy vấn, không phải bảng mới): failed, needs_review, lỡ giờ, tài khoản hết hạn/mất kết nối, bài cần chọn phiên bản khi đồng bộ | truy vấn |
| Mốc đồng bộ | Giá trị từng trường (caption, tiêu đề YouTube, nền tảng, giờ đăng) của file nguồn ở lần đồng bộ thành công gần nhất. So với bản file hiện tại và bản trong phần mềm để biết file đổi, phần mềm đổi hay cả hai đổi (P-066). Người dùng không thấy | bảng mới ở 0.0.15 |

**Luật bất biến** (mỗi luật có test; tính năng mới không được phá):

1. `needs_review` (không biết đã đăng hay chưa) không bao giờ tự thử lại. Chỉ `failed` (biết chắc chưa đăng) mới an toàn để thử lại.
2. Không có hai lượt đăng đang hoạt động hoặc đã đăng của cùng một video trên cùng một nền tảng (P-016).
3. Đồng bộ không được âm thầm làm mất chỉnh sửa trong phần mềm (0.0.15, P-066).
4. Bài trễ quá 15 phút không tự đăng (P-037).
5. Thao tác bình thường không cần người dùng can thiệp; chỉ ngoại lệ và điểm quyết định mới gọi người dùng.

**Ba luồng chuẩn.** Tính năng mới phải chỉ ra nó nằm ở luồng nào.

| Luồng | Các bước |
| --- | --- |
| Lần đầu | Cài → đặt PIN → kết nối tài khoản → cấu hình khung giờ đăng → dán link file caption (Drive) hoặc chọn thư mục → sẵn sàng |
| Hằng ngày | Đồng bộ → xử lý ngoại lệ (Cần xử lý) → Tự xếp lịch → xem trước → duyệt → bộ đăng tự chạy |
| Ngoại lệ | Cần xử lý → biết vấn đề (lỗi / chưa rõ kết quả / lỡ giờ / tài khoản / xung đột đồng bộ) → hành động phù hợp (thử lại, kiểm tra trên nền tảng, đăng ngay, xếp lại lịch, kết nối lại, chọn phiên bản) → trở lại bình thường |

## 2. Bảng tính năng V1

| Mã | Tính năng | Trạng thái | Ghi chú / quyết định | Cập nhật |
| --- | --- | --- | --- | --- |
| P-001 | ~~Đăng nhập: 1 admin, link qua email, danh sách email cho phép~~ | **Thay thế** bởi P-063, P-064 (08/12) | v0.0 là phần mềm local-first: không có đăng nhập máy chủ; mỗi người cài trên máy mình, khóa bằng PIN/Windows Hello (P-064), tự kết nối tài khoản social. Mô hình 1 admin + email chỉ còn ở thiết kế server `future/` | 08/12 |
| P-010 | Kho video **nằm trong thư mục trên máy**, chọn thư mục một lần, liệt kê MP4, tìm theo tên | Đã chốt · code xong trên phần mềm PC | Đọc thẳng thư mục, không phải hỏi quyền như bản web | 06/12 |
| P-011 | Huy hiệu tương thích từng nền tảng (Reels hay video, quá 5 phút với Threads…) | Đã chốt · code nháp xong | | 06/12 |
| P-012 | Chỉ đưa video lên cloud khi **chọn để đăng**; cùng file không đẩy hai lần | Đã chốt · code nháp xong | Bản cloud chỉ để có **link công khai** cho nền tảng tự tải video về (Instagram, Threads). Không làm phần mềm đăng được khi máy tắt: bộ đăng chạy trên máy, máy tắt thì bài lỡ giờ xử lý theo P-037 | 08/12 |
| P-013 | Tự xóa bản cloud sau khi đăng xong N ngày (mặc định 7) | Đã chốt · chưa code | Làm cùng worker ở bước Hàng đợi | 06/12 |
| P-014 | **Nhập caption từ file Excel** đặt cạnh thư mục video, ghép theo tên video; quét lại mỗi ngày và khi file đổi; báo video thiếu caption, caption thiếu video, caption đổi sau khi đã soạn bài | Code xong 0.0.3 (07/12). 0.0.13: mỗi video một bài từ Excel; nhập lại không tạo trùng, bỏ qua video đã đăng; cảnh báo caption trùng và tên trùng. 0.0.14: sửa file thì cập nhật cả bài đã lên lịch chưa đăng (kiểm trước, lỗi thì giữ bài cũ; dưới 5 phút trước giờ đăng thì không đổi); cột Nền tảng trống giữ nền tảng đã chọn trong phần mềm. 0.0.17: Instagram tự giữ 5 hashtag đầu khi đăng (trước đó bị chặn nhầm), màn sửa báo hashtag bị bỏ. Quy tắc: `QUY_TAC_EXCEL.md` | **Đã chốt: một caption chung cho mọi nền tảng.** Phần mềm tự chuyển cho từng nền tảng: YouTube lấy dòng đầu làm tiêu đề (≤100 ký tự), Instagram giữ 5 hashtag đầu, Threads dài hơn 500 ký tự: **0.0.27 (10/12, chủ dự án chốt)** bài chính đăng phần đầu nội dung (cắt ở cuối câu) + dòng "(tiếp ở bình luận 👇)" + toàn bộ hashtag, phần nội dung còn lại đăng thành chuỗi bình luận ngay dưới bài (cần quyền `threads_manage_replies`); màn soạn báo trước, hashtag quá dài thì chặn. Bình luận lỗi thì bài vẫn là đã đăng, kèm ghi chú để người dùng tự bình luận, không đăng lại. 0.0.3 làm theo file mẫu `shared/mau-caption.xlsx` (Tên video, Caption, Tiêu đề YouTube, Nền tảng, Giờ đăng); chủ dự án gửi file thật sau thì chỉnh cột. Tự lên lịch hay chờ duyệt làm ở 0.0.4 (Hàng đợi) | 06/12 |
| P-020 | Soạn bài: brief + metadata riêng từng nền tảng (title, caption, description, hashtag, CTA/link) | Code xong 0.0.3: caption chung + tiêu đề YouTube, kiểm luật từng nền tảng, lưu nháp | | 06/12 |
| P-015 | **Caption và video từ Google Drive công khai**: một thư mục Drive chứa video hoàn chỉnh và file caption (Excel hoặc Google Sheet: Tên video, Caption, Hashtag, Title); chỉ dán link file caption (đổi khi cần; mỗi dòng có link public của video), link thư mục tùy chọn; bấm Đồng bộ thì phần mềm đọc caption, tải video về máy, tạo bài nháp | Code xong 0.0.7 (07/12). 0.0.13 (08/12): chọn thư mục lưu video tải về (mặc định Videos\Content Publisher - Drive, đổi được sang ổ khác; video đã tải không tải lại); Google giới hạn lượt tải (403) thì chờ 20 s/1 phút/2 phút rồi thử lại, vẫn chặn thì dừng và báo số video còn lại; báo cáo gọn (một dòng tóm tắt, chi tiết gập). 0.0.18 (08/12): lần đầu hỏi nơi lưu video; video có sẵn trên máy trùng tên và dung lượng thì không tải (ghép mã Drive vào `videos.drive_id`); nút Tạm dừng (tải nốt video đang tải) và Dừng hẳn (cắt ngay); video bị Google chặn tự tải tiếp từng đợt cho tới hết (chờ 15 phút; có tải thêm được thì lặp lại, liên tiếp không được gì thì giãn 1 giờ, 6 giờ, 24 giờ rồi thôi; bật/tắt được). 0.0.19 (08/12): video chuyển thư mục thì bài đi theo; nút Chọn lại thư mục video (xem trước, ghép theo tên + dung lượng, chỉ bài chưa đăng); báo sớm ở Cần xử lý khi bài chờ đăng mất file video | Chủ dự án chốt 07/12: chia sẻ công khai thư mục, khóa API Google (ADR-B-13). Ghép theo tên video (hoặc link nếu có); hashtag nối cuối caption. Hướng dẫn: `huong-dan-google-drive.md`. Khóa API tạo trong project Google `content-publisher`, giới hạn Drive API + Sheets API | 08/12 |
| P-016 | **Chống đăng trùng lên mạng xã hội** | Code xong 0.0.13 (08/12) | Cùng một video (khớp theo link Drive, hoặc cùng dung lượng và thời lượng khi đổi tên, chép, chuyển thư mục) đã chờ đăng, đang đăng, đã đăng hoặc cần xem lại trên một nền tảng thì không đặt lịch lại được trên nền tảng đó, mọi đường (tay, + Thêm, Tự xếp lịch, Đăng ngay). Bài lỗi (failed) không tính. Không có quy tắc đặt tên video (chủ dự án quyết định 08/12): bắt buộc duy nhất là cột Link video. Lỗ hổng còn lại: video xuất lại (khác dung lượng) không nhận ra; caption trùng chỉ cảnh báo | 08/12 |
| P-021 | AI gợi ý metadata từ brief người dùng nhập | **Hoãn** (07/12): caption đã có sẵn trong file kịch bản | Không nghe/xem video ở V1; transcript để V1.1 hoặc V2 | 06/12 |
| P-022 | Code kiểm giới hạn từng nền tảng, có nguồn và ngày kiểm | Code xong 0.0.3 | `shared/platform-limits.json` (ADR-V1-08), lõi kiểm khi soạn và khi đặt lịch | 06/12 |
| P-030 | Chọn nền tảng, đăng ngay hoặc đặt lịch | Code xong 0.0.4. 0.0.13: chọn nền tảng hàng loạt (tick nhiều bài, Áp dụng) và bật/tắt từng bài bằng nhãn FB/IG/Threads/YT; nút **Đăng ngay** cho bài đang chờ lịch (hỏi lại một lần) và cho bài nháp trong hộp + Thêm | App tự giữ lịch cho cả 4 nền tảng | 08/12 |
| P-031 | Hàng đợi đăng tự động, làm tiếp khi sập, không tự đăng lại khi không chắc (needs_review) | Code xong 0.0.4–0.0.5 | Không retry sau khi đã gọi đăng; lỗi không rõ → cần xem lại | 06/12 |
| P-035 | **Cài đặt đăng bài** chỉnh được: số bài tối đa mỗi ngày từng nền tảng (không vượt giới hạn API), khoảng cách tối thiểu giữa 2 bài, khung giờ đăng, nền tảng mặc định, chế độ YouTube mặc định | Một phần, code 0.0.10 (08/12): khung giờ đăng mỗi ngày (số khung = số bài tối đa/ngày, tối đa 12) và chế độ YouTube mặc định. Chưa có: nền tảng mặc định (0.0.15, P1: mặc định = các nền tảng đang kết nối), giới hạn riêng từng nền tảng và khoảng cách tối thiểu (làm sau nếu thực tế cần) | Đề xuất mặc định an toàn thấp hơn nhiều so với giới hạn API | 06/12 |
| P-036 | **Hai cách lên lịch: Thủ công và Có hỗ trợ (bán tự động)** | Đã chốt 08/12 (thay bản 06/12, lịch sử ở mục 4) · code 0.0.10–0.0.13: màn **Lịch** (1/2/4 tuần, mỗi ngày một ô, bài xếp theo giờ, thẻ gọn có nút ✎ sửa, kéo sang ngày khác giữ giờ; + Thêm mở danh sách nội dung: tìm, Sửa chi tiết, Đặt giờ, Đăng ngay) và **Tự xếp lịch** (tick từng bài, xem trước rồi đặt lịch; bài có Giờ đăng trong Excel giữ giờ, bài khác lấp ô trống) | **Thủ công:** người dùng tự chọn bài và thời gian (hoặc Đăng ngay). **Có hỗ trợ:** phần mềm đề xuất lịch → người dùng xem trước → xác nhận → bộ đăng tự thực hiện. Không có chế độ Tự động với nút Chạy/Dừng; Tạm dừng toàn bộ bộ đăng là đủ | 08/12 |
| P-037 | **Bài lỡ giờ khi máy tắt** | Đã chốt (06/12) · code cách (1) ở 0.0.4: trễ hơn 15 phút không tự đăng, bài vào mục cần xử lý để chọn giờ mới hoặc hủy. 0.0.15 (P0): xử lý hàng loạt bài lỡ giờ ở khối Cần xử lý (Đăng tất cả ngay / Xếp lại lịch). Cách (2) dồn lịch tự động để P2 | Trễ dưới 15 phút: đăng luôn. Trễ hơn: theo cài đặt, chọn 1 trong 2 cách. **(1) Chuyển sang thủ công:** bài vào danh sách chờ, người dùng tự chọn giờ đăng. **(2) Dồn lịch:** bài lỡ được xếp lần lượt vào các ô giờ tiếp theo theo cài đặt đăng (P-035), các bài đã lên lịch phía sau lùi lại để giữ đúng thứ tự. Đề xuất mặc định (1). Facebook/YouTube có thể giao lịch cho nền tảng nên ít bị lỡ (ADR-B-07) | 06/12 |
| P-040 | Kết nối 1 Page, 1 Instagram, 1 Threads, 1 kênh YouTube | Đã chốt · **chạy thật 10/12**: Facebook (0.0.25), YouTube, Threads (0.0.12); Instagram Unified login kết nối được, đăng qua kho tạm từ 0.0.26 (chờ đăng thật). Hướng dẫn: `huong-dan-ket-noi-meta.md`, `huong-dan-nguoi-dung-ket-noi.md`; sự cố: `SU_CO_KET_NOI_MXH.md`. Ghi chú cũ: code xong (0.0.4–0.0.12). **Threads chạy thật từ 0.0.12 (08/12)**: hàm đổi mã trên Firebase (asia-southeast1), video qua kho tạm US và xóa ngay khi Threads nhận xong. **Instagram**: Instagram Login (0.0.11) không còn mở cho app mới; Meta chỉ cho "API setup with Unified login" (cần app gắn hồ sơ doanh nghiệp, không cần Page) hoặc qua Facebook Login (cần Page). Chọn Unified login, đang chờ gắn hồ sơ doanh nghiệp. **Facebook**: chờ cấu hình đăng nhập (login config) | Meta App và Google Cloud Project thuộc chủ dự án | 06/12 |
| P-044 | YouTube: chọn public / unlisted / private | Code xong 0.0.4 (mặc định trong Cài đặt lịch, chọn lại khi đặt từng bài) | Không cần audit từ 02/11/2026. Tùy chọn khác (dành cho trẻ em, danh mục…) đề xuất ở 0.0.15 | 06/12 |
| P-050 | Theo dõi trạng thái và link bài từng nền tảng | Code xong 0.0.4 (Danh sách: chờ, đang đăng, cần xử lý, đã đăng 7 ngày). 0.0.13: tab **Lịch sử đăng** (mọi bài đã đăng và cần xem lại, mới nhất trước, link xem bài, tìm theo tên/caption/tiêu đề/link, lọc và đếm theo nền tảng) | Dùng để tra video nào đã đăng khi nhập file Excel mới | 08/12 |
| P-052 | Cài webapp như app trên desktop từ Chrome/Edge | Thay bằng phần mềm PC (P-060) | Có thể thay bằng phần mềm PC (P-060) | 06/12 |
| P-060 | **Phần mềm PC** có nút tự cập nhật | Đã chốt (06/12) · chờ chọn hệ điều hành | Đề xuất Tauri bọc giao diện web; đọc thư mục không cần hỏi quyền, tự thấy video mới. Chờ chọn hệ điều hành | 06/12 |
| P-062 | **Nhiều người dùng:** mỗi người có tài khoản đăng nhập riêng, tự kết nối tài khoản social của mình; dữ liệu mỗi người tách biệt | Đã chốt cho bản demo v0.0 (dùng nội bộ) | Đổi quyết định "1 admin" (ADR-V1-02). Kéo theo: tách dữ liệu theo người dùng (P0), Meta App Review + Business Verification, Google OAuth verification, quota YouTube chung, chính sách quyền riêng tư và xóa dữ liệu. Bản demo v0.0 **dùng nội bộ**: nhân viên được thêm làm tester trên Meta App và Google Project, chưa cần App Review. Mở cho khách hàng là bước sau | 06/12 |
| P-063 | **Phần mềm độc lập (local-first):** dữ liệu, token, lịch nằm trên máy người dùng; nhà phát triển không lưu thông tin cá nhân | Đã chốt cho v0.0 (mô hình B, 06/12) | Vướng: Instagram/Threads cần video có link công khai (người dùng phải có kho cloud riêng); chỉ đăng đúng giờ khi máy bật (chủ dự án bật máy khoảng 16/24 giờ: đề xuất chạy nền, tự khởi động cùng máy, chặn ngủ khi có bài sắp đăng, cảnh báo khi đặt lịch ngoài giờ bật máy, bài lỡ giờ thì hỏi trước khi đăng; Facebook/YouTube có thể giao lịch cho nền tảng giữ); xem trên điện thoại cần server hoặc bỏ tính năng này; App Review vẫn cần nếu dùng Meta App của nhà phát triển, trừ khi mỗi người tự tạo app riêng. Xem 3 phương án ở mục 3 | 06/12 |
| P-064 | **Khóa phần mềm:** mã PIN riêng của app (6 số) hoặc Windows Hello, chọn trong Cài đặt; quên PIN thì mở bằng **mã khôi phục** (cấp 2, hiện một lần lúc cài đặt) hoặc Windows Hello rồi đặt PIN mới; sai 5 lần thì chờ, thời gian chờ tăng dần. Token vẫn do kho khóa Windows giữ để lịch đăng chạy cả khi chưa mở khóa | Đã chốt (06/12) · code xong | Thay câu hỏi mở 10. Mã PIN và mã khôi phục chỉ lưu dạng băm (Argon2id). Bản đầu: PIN luôn bật, Hello là nút mở thêm (chưa có công tắc chọn); quên PIN chỉ đặt lại bằng mã khôi phục, chưa đặt lại qua Hello | 06/12 |
| P-065 | **Bản demo trên trình duyệt** để người khác thử và góp ý luồng dùng | Xong 08/12 (0.0.14): giao diện thật chạy với dữ liệu mẫu (12 video, 4 tài khoản, bài nháp có lỗi, bài đã lên lịch, đã đăng, cần xem lại, lỗi), không đăng thật; tải lại trang về dữ liệu đầu; mở `?trong` để bắt đầu từ trống | Link Artifact riêng tư, chủ dự án mời người thử bằng Share; người thử bình luận trên trang. Build: `npx vite build -c vite.demo.config.ts` | 08/12 |
| P-066 | **Đồng bộ an toàn Excel/Sheet ↔ phần mềm** (luật bất biến 3) | Đã chốt 08/12 · **code xong 0.0.15** (bảng `sync_base`, `sync_conflicts`, migration 0008; 9 test) | So ba bên theo từng trường (caption, tiêu đề YouTube, nền tảng, giờ đăng) với giá trị lần đồng bộ trước: file không đổi thì giữ bản phần mềm; phần mềm không đổi thì lấy bản file; cả hai đổi cùng một trường thì bài vào "Cần chọn phiên bản", trong lúc chờ giữ bản phần mềm. Một trường đang xung đột **không bị các lần đồng bộ sau tự đổi** cho tới khi người dùng chọn; lần đồng bộ sau chỉ cập nhật "bản từ file" đang chờ chọn (luôn là bản mới nhất). Không bật hộp thoại khi đồng bộ; báo cáo ghi số bài cần chọn. "Áp dụng cho tất cả" chỉ áp cho các xung đột **cùng loại trường** đang hiện (ví dụ giữ caption trong phần mềm cho 8 bài), không lan sang giờ, nền tảng, tiêu đề. Cần migration mới lưu giá trị mốc (không sửa migration cũ) | 08/12 |
| P-067 | **Màn điều hành đầu màn Lịch**: trạng thái hệ thống (bộ đăng chạy/tạm dừng, tài khoản), Hôm nay (sắp đăng, đã đăng, sẵn sàng, cần xử lý, bài tiếp theo), khối Cần xử lý | Đã chốt 08/12 · **code xong 0.0.15** (khối điều hành, đăng hàng loạt bài lỡ giờ, chọn phiên bản) | Thứ tự ưu tiên hiển thị: **trạng thái hệ thống nghiêm trọng** (bộ đăng tạm dừng, tài khoản mất kết nối) > **Cần xử lý** > **Hôm nay** > lịch tuần; "Hôm nay 4 bài" không bao giờ nổi hơn "Instagram mất kết nối". Không thêm màn Home riêng. Cần xử lý là truy vấn tổng hợp (mục 1d), không thêm trạng thái. Khi tạm dừng, đầu màn đổi rõ: "Đăng bài đang tạm dừng, N bài giữ lịch nhưng không đăng" + Tiếp tục. Sau đó (P1): sức chứa lịch theo ngày, Xem thay đổi sau đồng bộ | 08/12 |
| P-068 | **Làm rõ giao diện theo góp ý soát 14 màn (08/12)** | Đã chốt 08/12 · phần 0.0.15 code xong; 0.0.16 (P1) chưa làm | **0.0.15:** màn sửa bài có nút chính đổi theo lựa chọn (Đăng ngay / Đặt lịch), ô giờ chỉ hiện khi đặt giờ, vẫn có Lưu nháp; màu theo nghĩa (teal = nút/điều hướng, xanh lá = đã đăng, trung tính = chờ đăng, vàng = cần kiểm tra, đỏ = lỗi; cập nhật `style.md`); bài lỗi hiện lý do và nút xử lý; needs_review chỉ ở Cần xử lý, Lịch sử chỉ còn bài đã đăng. **0.0.16:** Danh sách bỏ "Đã đăng 7 ngày" và gộp theo bài (một thẻ, bên trong từng nền tảng; chỉ là cách hiển thị); thanh nguồn nội dung thu gọn sau khi cài xong; lỗi chính hiện ngay trên thẻ, nút bị khóa ghi lý do; đầu ngày trên lịch "1/3 · còn 2 chỗ"; Xem trước là nút chính trong Tự xếp lịch; màn sửa bài có tiêu đề "Tương thích với" / "Đăng lên". **P2:** ảnh thu nhỏ video, Chạy nền lên đầu Cài đặt, xác nhận rõ khi khôi phục sao lưu. Không làm: biểu đồ, gradient. **Đổi 08/12 (chủ dự án duyệt bộ UX mới, `docs/UX_GUIDE.md`):** dùng thanh bên (Nội dung, Lịch đăng, Hàng đợi, Lịch sử; Tài khoản, Cài đặt), lộ trình 0.0.20 Nội dung → 0.0.21 Lịch → 0.0.22 Vận hành → 0.0.23 ảnh thu nhỏ. 0.0.20 (08/12): thanh bên, Nguồn nội dung 3 dòng, bài nháp dạng dòng, Tự xếp lịch N bài sẵn sàng → xem trước ở Lịch đăng. 0.0.21 (08/12): lưới theo khung giờ (giờ lẻ hiện đúng giờ), sức chứa tuần/ngày, xem trước "Dự kiến" viền đứt trên lịch + băng báo + Đặt lịch N bài, Tự xếp lịch là khung trượt, lịch trống theo tình hình, Hôm nay trước Cần xử lý | Lịch tuần = sẽ xảy ra; Danh sách = đang chờ; Lịch sử = đã xảy ra | 08/12 |
| P-061 | Xem tiến độ trên **điện thoại** qua trình duyệt | Hoãn (không có ở mô hình B) | Cùng server với phần mềm PC nên số liệu khớp; làm giao diện gọn cho màn hình nhỏ ở trang Hàng đợi | 06/12 |

---

## 3. Câu hỏi đang mở

1. ~~Hệ điều hành~~ → đã chốt: chỉ Windows.
2. ~~Phần mềm PC làm trước hay sau~~ → đã làm phần mềm PC (mô hình B).
3. Trên điện thoại cần làm được những gì: chỉ xem tiến độ, hay cả xử lý bài lỗi và đặt lịch?
4. Hạn giữ bản cloud sau khi đăng: 7 ngày có hợp không?
5. ~~Người dùng là ai~~ → đã chốt: bản demo v0.0 dùng nội bộ (06/12/2026).
7. ~~Mô hình triển khai~~ → đã chốt B: phần mềm PC độc lập (06/12/2026).
8. ~~Đổi mã OAuth cần app secret~~ → đã chốt: hàm đổi mã trên Firebase (asia-southeast1), secret chỉ ở Secret Manager. Ghi chú cũ: **Đổi mã OAuth của Meta cần app secret**, mà secret không được nằm trong phần mềm cài trên máy (ai cũng mở ra lấy được; trái chính sách Meta). Cần một hàm nhỏ trên cloud chỉ để đổi mã, không lưu gì, hoặc mỗi máy tự nhập app riêng (thẻ quyết định trong thread).
9. ~~Link công khai cho Threads~~ → đã chốt: kho tạm chung của công ty ở US, xóa ngay khi nền tảng nhận. Ghi chú cũ: Video cho Threads cần link công khai: mỗi người cần kho cloud riêng, hoặc dùng chung một bucket của công ty với link tạm. Instagram có thể upload thẳng từ máy nếu dùng Facebook Login for Business (cần kiểm khi làm).
10. ~~Khóa khi mở~~ → đã chốt: mã PIN 6 số hoặc Windows Hello, có mã khôi phục (P-064).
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
| 08/12/2026 | Định vị V1 bán tự động; bỏ chế độ Tự động có nút Chạy/Dừng (P-036). Thêm mục 1d: nguyên tắc vận hành, thuật ngữ, 5 luật bất biến, 3 luồng chuẩn. "Lỡ giờ" giữ là trạng thái giao diện, không thành trạng thái lưu. Thứ tự 0.0.15: P0 đồng bộ an toàn (P-066), màn điều hành + xử lý hàng loạt bài lỡ giờ (P-067, P-037); P1 nền tảng mặc định, sức chứa lịch, xem thay đổi sau đồng bộ; P2 tùy chọn riêng từng nền tảng, dồn lịch tự động | Thread (góp ý GPT + chủ dự án chốt) |
| 08/12/2026 | P-036 bản 06/12 (đã thay): "Tự động: chỉnh cài đặt rồi bấm Chạy; phần mềm lấy video có caption từ Excel, xếp lịch và tự đăng; Tạm dừng (giữ hàng đợi) và Dừng (kết thúc lượt, bài chưa đăng về danh sách chờ)". Thay bằng Có hỗ trợ (mục 1d). P-001 thay bằng P-063/P-064. P-012 sửa: cloud chỉ để có link công khai, không giúp đăng khi máy tắt. P-066 thêm: trường đang xung đột không bị đồng bộ sau tự đổi; "áp dụng cho tất cả" chỉ cùng loại trường. P-067 thêm thứ tự ưu tiên hiển thị. Thêm P-068 (góp ý giao diện) | Thread |
| 09/12/2026 | 0.0.23–0.0.24: Instagram qua Unified login (system-user token, không hết hạn), Facebook Login for Business (config "Post Fanpage"). Business Portfolio do tài khoản B tạo; vai trò app gán qua Business Suite | Thread |
| 10/12/2026 | 0.0.25: sửa đăng Facebook (Content-Length, đọc `debug_info`), nút Xem bài mở trình duyệt. 0.0.26: Instagram tải qua kho tạm (`video_url`) | Thẻ quyết định |
| 10/12/2026 | Threads caption dài: chủ dự án chốt hashtag luôn ở bài chính, phần nội dung dư đăng thành bình luận (0.0.27); chân bài sau hashtag (cảnh báo rượu bia) giữ ở bài chính (0.0.28) | Thread |
| 10/12/2026 | 0.0.29–0.0.30: mỗi video một mã V-0001, bấm video mở bài, lưu nháp về danh sách, nút Quay lại to; bỏ thư mục, gộp video trùng, thư mục lồng không đếm hai lần. 0.0.31: hủy lịch ngay trên bảng Lịch đăng | Thẻ quyết định |
| 10/12/2026 | Chủ dự án tạm chấp nhận phần mềm ở 0.0.31; lưu luồng tính năng, hướng dẫn kết nối (chủ phần mềm, người dùng) và nhật ký sự cố | Thread |

---

## 5. Tiến độ kỹ thuật

| Hạng mục | Trạng thái |
| --- | --- |
| Tài liệu V1 (kiến trúc, schema, quyết định, kế hoạch, test) | Xong, cập nhật theo các quyết định trên |
| Tài liệu kỹ thuật cho mô hình B | Xong 06/12: ARCHITECTURE, DECISIONS (ADR-B-01…09), DATABASE_SCHEMA (SQLite), FEATURES (D-100…108), IMPLEMENTATION_PLAN (D0–D9), TEST-PLAN, CLAUDE.md. Bản server lưu ở `future/v1-server/` |
| Code phần mềm PC | **0.0.31** phát hành 10/12, chủ dự án tạm chấp nhận. Luồng tính năng: `LUONG_TINH_NANG.md` |
| Repo GitHub `ai-ops-os` | Có (private), CI kiểm tra và workflow Phát hành tạo bộ cài + gói cập nhật |
| Kết nối nền tảng | 10/12: Facebook, YouTube, Threads đăng thật thành công. Instagram kết nối được (Unified login), bản đăng qua kho tạm 0.0.26 chờ đăng thật. Threads chia caption dài thành bình luận (0.0.27–0.0.28) |
| AI gợi ý metadata | Hoãn (P-021) |
| Bản demo cho người thử | Xong 08/12 (P-065) |
