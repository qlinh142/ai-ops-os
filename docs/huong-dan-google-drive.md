# Hướng dẫn: caption và video từ Google Drive (bản 0.0.7)

Bạn để **video hoàn chỉnh** trong một thư mục Google Drive và ghi caption trong một **file caption** (Excel `.xlsx` hoặc Google Sheet). Trong phần mềm, bạn dán **link file caption** (đổi được khi cần) và **link thư mục video** (dán một lần, cố định). Phần mềm đọc caption, tải video về máy và tạo bài nháp ở màn **Soạn bài**. Không cần tải video bằng tay, không cần Google Drive for desktop.

![Quy trình video từ quay đến đăng](hinh/drive/1-quy-trinh.png)

Phần A làm **một lần**. Phần B là việc **hằng ngày**.

---

## A. Thiết lập một lần

### A1. Tạo thư mục trên Drive

![Thư mục Drive](hinh/drive/2-cau-truc-thu-muc.png)

- Tạo một thư mục, ví dụ `Nàng thử & thích – Video đăng`, để **các video hoàn chỉnh** (`.mp4`) vào đó. Video để trong thư mục con cũng được (tối đa 4 tầng).
- File caption (Excel `.xlsx` hoặc Google Sheet) để ở đâu trên Drive cũng được, miễn là đã chia sẻ công khai. Để ngay trong thư mục video là tiện nhất: file mới cũng tự công khai theo.
- Thêm editor với quyền **Người chỉnh sửa** để họ up video.

### A2. File caption: các cột

| Cột | Bắt buộc | Ghi chú |
| --- | --- | --- |
| **Tên video** | Có | Tên file video trên Drive, có hoặc không có `.mp4`, hoa thường không quan trọng |
| **Caption** | Có | Caption dùng chung mọi nền tảng |
| **Hashtag** | Không | `#a #b`, `a, b` hay `a b` đều được; phần mềm thêm `#` nếu thiếu và nối vào cuối caption |
| **Title** | Không | Tiêu đề YouTube. Bỏ trống thì lấy dòng đầu caption |
| Nền tảng, Giờ đăng, Link Drive video | Không | Giống file Excel mẫu. Có link video thì phần mềm ghép theo link thay vì theo tên |

Dòng tiêu đề nằm trong 10 dòng đầu. Tên cột có dấu hay không dấu, hoa hay thường đều được; cột khác (Ghi chú…) được bỏ qua.

Nếu bạn để trống ô link file caption, phần mềm tự tìm file caption **sửa gần nhất** trong thư mục video (ưu tiên file ở ngoài cùng) và báo tên file đã dùng.

### A3. Chia sẻ công khai thư mục

Chỉ làm **một lần ở thư mục này**. File và thư mục con up sau tự công khai theo.

![Chia sẻ thư mục](hinh/drive/3-chia-se-thu-muc.png)

1. Chuột phải vào thư mục, chọn **Chia sẻ**.
2. Ở **Quyền truy cập chung**, chọn **Bất kỳ ai có đường liên kết**, vai trò **Người xem**. Không chọn "Người chỉnh sửa".
3. Bấm **Sao chép đường liên kết**.

Lấy link file caption: mở file caption trên Drive rồi chép địa chỉ trên thanh trình duyệt, hoặc chuột phải file → **Chia sẻ → Sao chép đường liên kết**. File caption để ngoài thư mục video thì chia sẻ công khai file đó theo cách trên.

> **Lưu ý:** ai có link thư mục đều xem được video **chưa đăng**. Chỉ gửi link cho người trong team và đừng dán ở nơi công khai. Video cần giữ kín tới giờ đăng thì để ngoài thư mục này.

### A4. Tạo khóa API Google

Khóa này cho phép phần mềm đọc file **đã để công khai**. Nó không mở được file riêng tư và việc đọc file công khai không tốn tiền.

1. Vào [Google Cloud Console](https://console.cloud.google.com/), chọn dự án **content-publisher**.
2. **APIs & Services → Library**: bật **Google Drive API** và **Google Sheets API**.
3. **APIs & Services → Credentials → Create credentials → API key**.
4. Bấm vào khóa vừa tạo. Ở **API restrictions** chọn **Restrict key**, tích đúng **Google Drive API** và **Google Sheets API**, rồi bấm **Save**.
5. Chép khóa (bắt đầu bằng `AIza`). **Không gửi khóa qua chat hay email.**

### A5. Nhập vào phần mềm

Mở phần mềm, vào **Soạn bài**, tìm khung **Caption và video từ Google Drive**.

![Khung Google Drive lúc chưa thiết lập](hinh/drive/4-phan-mem-chua-cai.png)

1. Dán khóa API vào ô **Khóa API Google**, bấm **Lưu khóa**. Khóa được cất trong Windows Credential Manager và không hiện lại.
2. Dán link file caption vào **Link file caption**. Khi sang file caption mới (ví dụ tháng sau), chỉ cần dán link mới vào ô này.
3. Dán link thư mục vào **Link thư mục video**. Ô này dán một lần, không cần đổi. **Nếu mọi dòng trong file caption đều có link video thì để trống ô này cũng được**: chỉ cần link file caption.
4. Bấm **Lưu link**.

![Khung Google Drive đã điền](hinh/drive/5-phan-mem-da-dien.png)

---

## B. Hằng ngày

1. Ghi caption vào file caption; editor up video vào thư mục video với **tên đúng như cột Tên video**.
2. Trong phần mềm, bấm **Đồng bộ ngay**. Phần mềm đọc file caption, tải video còn thiếu về `Videos\Content Publisher - Drive` trên máy, rồi tạo hoặc cập nhật bài nháp.

![Đang tải video](hinh/drive/6-dang-tai.png)

3. Xem kết quả ngay dưới khung:

![Kết quả đồng bộ](hinh/drive/7-ket-qua.png)

- **Video chưa tải được**: file chưa công khai, hỏng, hoặc không phải `.mp4`. Sửa trên Drive rồi bấm Đồng bộ lại.
- **Không tìm thấy video**: tên trong cột Tên video không khớp file nào trong thư mục, hoặc video chưa được up.
4. Mở từng bài nháp, sửa chỗ báo đỏ (ví dụ Threads quá 500 ký tự, Instagram quá 5 hashtag), rồi **Lưu và đưa vào hàng đợi**.

Đồng bộ lại nhiều lần không sao: video đã tải không tải lại, caption không đổi thì bài nháp giữ nguyên, caption đổi thì bài nháp được cập nhật. Bài đã đưa vào hàng đợi hoặc đã đăng không bị ghi đè.

---

## Câu hỏi thường gặp

**Có cần Google Drive for desktop không?** Không. Nếu đã cài thì vẫn dùng được song song.

**Video tải về chiếm chỗ trên máy?** Có, mỗi video tải một lần vào `Videos\Content Publisher - Drive`. Đăng xong có thể xóa bớt trong thư mục đó; bài đã đăng không bị ảnh hưởng.

**Một video dùng cho 2 dòng caption?** Phần mềm giữ dòng đầu và báo dòng sau bị bỏ qua (mỗi video một bài).

**Thư mục có cả video thô và video edit?** Để video edit trong thư mục con tên **Edit**: khi có thư mục "Edit", phần mềm chỉ lấy video trong đó.

**Lộ khóa API thì sao?** Vào Google Cloud → Credentials, xóa khóa cũ, tạo khóa mới, dán lại vào phần mềm. Khóa chỉ đọc được file công khai.
