# Luồng tính năng — Content Publisher 0.0.31

Cập nhật: 10/12/2026. Chủ dự án tạm chấp nhận bản v0.0 ở 0.0.31 (10/12/2026). File này mô tả phần mềm **đang chạy thế nào**, theo từng luồng người dùng đi qua. Tiêu chí và test từng tính năng ở `FEATURES.md`, quyết định ở `PRODUCT_SPEC.md`.

Nguyên tắc chung (PRODUCT_SPEC mục 1d): phần mềm bán tự động, tự chuẩn bị và tự đăng; người dùng chỉ duyệt lịch và xử lý ngoại lệ. Năm luật bất biến không bao giờ bị phá: không tự đăng lại khi không chắc (`needs_review`); một video không đăng hai lần trên cùng nền tảng; đồng bộ không âm thầm xóa chỉnh sửa; trễ quá 15 phút không tự đăng; việc bình thường không gọi người dùng.

---

## 1. Lần đầu mở phần mềm

1. Cài bộ cài `Content-Publisher_<bản>_x64-setup.exe` (Windows 10/11, cần WebView2).
2. **Đặt mã PIN** 6–12 số, rồi lưu **mã khôi phục** (hiện một lần). Sai PIN 5 lần phải chờ, thời gian chờ tăng dần, tối đa 1 giờ. Có thể mở bằng Windows Hello.
3. **Tài khoản**: kết nối Facebook Page, Instagram, Threads, YouTube (hướng dẫn: `huong-dan-nguoi-dung-ket-noi.md`).
4. **Lịch đăng → Cài đặt lịch**: khung giờ đăng mỗi ngày (mặc định 09:00, 12:00, 19:00; số khung = số bài tối đa/ngày), chế độ YouTube mặc định.
5. **Nội dung → Nguồn nội dung** (0.0.32: một khung duy nhất, 4 bước): (1) đăng nhập Google (0.0.36; trước đó là khóa API, vẫn dùng được), (2) file caption: chọn file Excel trên máy hoặc dán link Google Sheet, (3) thư mục video tải về, (4) tự động: quét lại nguồn mỗi ngày vào giờ chọn (0.0.37) và tự tải tiếp khi Google chặn tạm. Có khóa API thì chọn file xong phần mềm đọc caption và tải video luôn.

Phần mềm chạy nền ở khay, tự mở cùng Windows, chỉ có một phiên (mở lần hai thì đưa cửa sổ cũ lên).

## 2. Đưa nội dung vào

**Nguồn caption** (P-014, P-015, P-066):
- Excel trên máy hoặc Google Sheet/Excel trên Drive. Cột bắt buộc: **Tên video** (hoặc Link video) và **Caption**. Tùy chọn: Hashtag (nối vào cuối caption), Title (tiêu đề YouTube), Nền tảng, Giờ đăng.
- Mỗi video một bài nháp. Nhập lại không tạo trùng; bài đã đăng thì bỏ qua.
- **Đồng bộ an toàn**: so ba bên (file lần trước, file bây giờ, phần mềm). Chỉ một bên đổi thì lấy bên đó; cả hai cùng đổi thì hỏi người dùng chọn bản ("Giữ bản phần mềm" / "Dùng bản file").
- Tự kiểm file Excel trên máy đổi mỗi 10 phút (chỉ đọc caption); nút **Đồng bộ ngay** đọc caption và tải video còn thiếu. Bỏ nút "Tải file mẫu" và "Nhập lại" (0.0.32): cột cần có ghi ngay ở bước 2.
- **Cột Trạng thái** (0.0.38, quy ước 0.0.41): "Đã đăng" thì bỏ qua dòng. Bật **Tự đăng theo cột "Trạng thái"** (bước 4, mặc định tắt) thì phần mềm quét nguồn 10 phút/lần: "Đăng ngay" được đăng ngay lên Facebook, Instagram, YouTube; "Lên lịch" được tự xếp lịch lên Instagram, YouTube (cột Nền tảng có ghi thì theo cột, từ 0.0.42) (tối đa 2 bài/ngày, cách bài khác ít nhất 3 tiếng); dòng trống chỉ là bài nháp; đăng xong mọi nền tảng thì ghi "Đã đăng" vào ô Trạng thái (chỉ Google Sheet). Luồng: người làm nội dung ghi trạng thái trong Sheet, không cần mở phần mềm. Máy phải bật, phần mềm phải mở.

**Nguồn video** (P-010, P-015):
- Video Drive tải về `Videos\Content Publisher - Drive` (hoặc thư mục đã chọn), tên file có mã Drive trong ngoặc vuông. Không tải lại video đã có. Google chặn vì tải nhiều thì tự thử lại sau.
- **Thư mục video** (tab Nội dung): thêm thư mục trên máy, liệt kê MP4 (độ sâu 5, tối đa 3.000 file). Nút **Quét lại**.
- Mỗi video có **mã ngắn V-0001…** (0.0.29), tìm được theo mã hoặc tên.
- Thẻ video hiện huy hiệu tương thích từng nền tảng (✓ hợp, ! lưu ý, ✕ không đăng được) và **trạng thái bài**: Chưa có bài, Bài nháp, Đã lên lịch x/y, Đã đăng x/y, Cần xử lý.
- **Bấm video**: chưa có bài thì mở Bài mới với video đó; có nháp thì mở nháp; đã lên lịch hoặc đã đăng thì mở trang bài. Đóng thì quay lại Thư mục video.
- Cùng một video ở nhiều thư mục (cùng tên bỏ mã Drive, đúng dung lượng) chỉ hiện một lần, kèm "Có N bản" (0.0.30).
- Thư mục lồng nhau: thư mục cha bỏ qua thư mục con đang được theo dõi riêng, không đếm hai lần (0.0.30).
- Nút **✕** trên từng thư mục: bỏ khỏi danh sách, không xóa file. Còn bài dùng video trong thư mục đó thì phần mềm từ chối.
- **Chọn lại thư mục video…** (Bài nháp): khi chép hoặc chuyển video sang thư mục khác, chọn thư mục mới; mọi bài chưa đăng có video trùng tên và đúng dung lượng được ghép sang, có xem trước, bấm Áp dụng mới đổi. Video bị cắt dán sang thư mục đang theo dõi thì Quét lại tự nhận.

## 3. Soạn bài

- Một **caption chung** cho mọi nền tảng, phần mềm tự chuyển theo luật từng nền tảng (`shared/platform-limits.json`, mỗi giới hạn có nguồn và ngày kiểm):
  - **YouTube**: tiêu đề để trống thì lấy dòng đầu caption (≤100 ký tự, bỏ `< >`).
  - **Instagram**: giữ 5 hashtag đầu, bỏ phần còn lại; màn soạn báo trước hashtag nào bị bỏ.
  - **Threads** (0.0.27–0.0.28): ≤500 ký tự thì đăng nguyên. Dài hơn: bài chính gồm phần đầu nội dung (cắt ở cuối câu), dòng "(tiếp ở bình luận 👇)", toàn bộ hashtag và chân bài ngắn sau hashtag (ví dụ câu cảnh báo rượu bia); phần nội dung còn lại đăng thành chuỗi bình luận ngay dưới bài. Threads chỉ lấy hashtag đầu làm chủ đề.
  - **Facebook**: giữ nguyên.
- Bộ đếm ký tự, hashtag, link; lỗi (đỏ) chặn đặt lịch, lưu ý (vàng) không chặn.
- Nút chính đổi theo lựa chọn **Đăng ngay / Đặt lịch**; **Lưu nháp** lưu rồi quay về danh sách (0.0.29). Thanh **← Quay lại danh sách** dính đầu màn.

## 4. Lên lịch

- **Lịch đăng**: lưới tuần (1/2/4 tuần) theo khung giờ, đầu ngày ghi "1/3 · còn 2 chỗ".
- **Tự xếp lịch N bài**: chọn bài ở Bài nháp, phần mềm đề xuất giờ vào khung trống, hiện "Dự kiến" viền nét đứt trên lịch; bỏ bài nào thì bấm vào; **Đặt lịch N bài** mới tạo lịch thật.
- Bấm khung trống để thêm bài; kéo thẻ sang ngày khác để đổi ngày (giữ giờ); ✎ để sửa nội dung và giờ.
- **🗑 trên thẻ** (0.0.31): hủy lịch bài đang chờ, hỏi lại một lần, bài về Bài nháp. Bài đã đăng không có nút này.
- **Đưa về nháp…** (0.0.35, Lịch đăng): chọn nhiều bài đã lên lịch trong khoảng đang xem (1/2/4 tuần), đưa cùng lúc về Bài nháp để đổi nền tảng hàng loạt rồi Tự xếp lịch lại. Bài đã bắt đầu đăng trên một nền tảng thì không đưa về được.
- **🗑 trên Bài nháp** (0.0.33): xóa bài nháp ngay trong danh sách, hỏi lại một lần; video trên máy giữ nguyên.
- **Nhập file nhận bản tải lại** (0.0.33): video tải lại thành file mới (cùng dung lượng, cùng thời lượng) được coi là cùng video với bài nháp hoặc bài đã lên lịch cũ, không tạo nháp thứ hai; hai dòng trong file trỏ tới cùng một video thì giữ dòng đầu và báo dòng sau.
- Chống trùng (P-016): một video đã chờ đăng, đang đăng, đã đăng hoặc cần kiểm tra trên một nền tảng thì không đặt lịch lại được trên nền tảng đó.

## 5. Bộ đăng (chạy trên máy)

- Kiểm mỗi 20 giây. **0.0.32: mỗi nền tảng một luồng, bốn nền tảng đăng song song** (trước đây lần lượt); trong một nền tảng vẫn từng bài một. Máy tắt thì không đăng; trễ quá 15 phút thì không tự đăng, bài thành "Lỡ giờ".
- Mỗi lượt ghi bước (tải lên, tạo container, sẵn sàng) và **mốc đăng** `publish_requested_at` ngay trước lệnh đăng cuối. Lỗi tạm thời **trước** mốc thì thử lại tối đa 3 lần; **sau** mốc thì không bao giờ thử lại: biết chắc chưa đăng thì `failed`, không rõ thì `needs_review`.
- Cách đăng từng nền tảng:

| Nền tảng | Cách gửi video | Ghi chú |
| --- | --- | --- |
| Facebook Page | Tải thẳng từ máy lên `rupload.facebook.com` (Reels) hoặc graph-video (video thường) | Token Page không hết hạn |
| Instagram (Unified login) | Tải video lên **kho tạm** Firebase (link ký, tự xóa), đưa `video_url` cho Instagram tự lấy, chờ xử lý tối đa 15 phút, rồi `media_publish` (0.0.26) | Token system user không hết hạn |
| Threads | Kho tạm như Instagram, container VIDEO rồi `threads_publish`; phần caption dư đăng thành bình luận (`reply_to_id`) | Token 60 ngày, tự gia hạn khi còn dưới 7 ngày |
| YouTube | Tải lên resumable từ máy, chọn Công khai / Không công khai / Riêng tư | Tự làm mới token |

- Bình luận Threads lỗi sau khi bài chính đã lên: bài vẫn **Đã đăng**, kèm ghi chú vàng để người dùng tự bình luận phần còn lại; không đăng lại.
- Bản tạm trên kho cloud bị xóa ngay khi nền tảng nhận xong (kho tự xóa sau 1 ngày nếu lỡ).

## 6. Theo dõi và xử lý ngoại lệ

- **Hàng đợi**: Cần xử lý / Đang đăng / Chờ đăng; lỗi tiếng Việt ngay trên thẻ; tự tải lại.
- **Cần xử lý**: `failed` (Đăng lại ngay / vào giờ khác), `needs_review` (mở nền tảng kiểm tra rồi bấm "Bài đã lên" kèm link hoặc "Chưa lên, đăng lại"), lỡ giờ, tài khoản hết hạn, xung đột đồng bộ. Mọi thao tác ghi audit.
- **Tạm dừng / Tiếp tục đăng**: dừng toàn bộ bộ đăng; lượt đang gửi dở được làm nốt.
- **Lịch sử**: bài đã đăng, lọc theo nền tảng, nút **Xem bài** mở trình duyệt (0.0.25). 0.0.33: mặc định xem **dạng lịch tuần** (1/2/4 tuần, mỗi thẻ là một bài, bấm tên nền tảng mở bài), vẫn chuyển được sang Danh sách. 0.0.34: bấm tên bài trên lịch để xem toàn bộ nội dung (caption, tiêu đề YouTube, link từng nền tảng), chỉ xem, không sửa. Bài đã đăng xong mọi nền tảng không còn hiện ở Lịch đăng (vẫn tính vào sức chứa ngày).

## 7. Vận hành

- **Cập nhật**: tải `Content-Publisher_<bản>_cap-nhat.zip` vào thư mục Tải về, phần mềm tự thấy, chỉ cài gói có chữ ký đúng và mới hơn; không cài khi có bài sắp đăng trong 15 phút.
- **Sao lưu**: tự sao lưu lúc **23:50 mỗi ngày** (0.0.33; máy tắt lúc đó thì lưu ngay khi mở lại), giữ 7 bản; khôi phục trong Cài đặt.
- Token, khóa API ở **Windows Credential Manager**; DB không giữ token.

## 8. Chưa có trong 0.0.31

Lọc và lịch sử từng lần thử ở Hàng đợi; tiếp tục phiên tải lên dở sau khi tắt máy; giới hạn riêng từng nền tảng và khoảng cách tối thiểu giữa hai bài; ảnh thu nhỏ video; AI gợi ý caption (hoãn); xem trên điện thoại (không có ở mô hình B).
