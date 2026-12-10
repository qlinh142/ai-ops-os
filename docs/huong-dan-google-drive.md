# Hướng dẫn: caption và video từ Google Drive (bản 0.0.7)

Bạn chỉ cần **một link**: link tới **file caption Excel** trên Google Drive. Trong file, mỗi video một dòng, có caption và **link public của video**. Phần mềm đọc file, tải từng video theo link về máy và tạo bài nháp ở màn **Nội dung**. Không cần tải video bằng tay, không cần Google Drive for desktop.

![Quy trình video từ quay đến đăng](hinh/drive/1-quy-trinh.png)

Phần A làm **một lần**. Phần B là việc **hằng ngày**.

---

## A. Thiết lập một lần

### A1. Thư mục chung trên Drive và chia sẻ công khai

File caption và mọi video đều phải để chế độ **"Bất kỳ ai có đường liên kết · Người xem"**, vì phần mềm đọc chúng mà không đăng nhập. Cách đỡ việc nhất là tạo **một thư mục chung**, ví dụ `Nàng thử & thích – Video đăng`, chia sẻ công khai **một lần**, rồi để file caption và video vào đó. Mọi file up vào sau tự công khai theo, không phải chỉnh quyền từng file.

![Chia sẻ thư mục chung](hinh/drive/3-chia-se-thu-muc.png)

1. Chuột phải vào thư mục, chọn **Chia sẻ**.
2. Ở **Quyền truy cập chung**, chọn **Bất kỳ ai có đường liên kết**, vai trò **Người xem**. Không chọn "Người chỉnh sửa".
3. Bấm **Xong**.

Thêm editor vào thư mục với quyền **Người chỉnh sửa** để họ up video.

> **Lưu ý:** ai có link đều xem được video **chưa đăng**. Chỉ gửi link trong team và đừng dán ở nơi công khai. Video cần giữ kín tới giờ đăng thì để ngoài thư mục chung.

### A2. File caption

Tạo file Excel (`.xlsx`) trong thư mục chung (Google Sheet cũng được). Dòng tiêu đề nằm trong 10 dòng đầu:

![File caption](hinh/drive/2-file-caption.png)

| Cột | Bắt buộc | Ghi chú |
| --- | --- | --- |
| **Caption** | Có | Caption dùng chung mọi nền tảng |
| **Link video** | Có (nên) | Link public của video: chuột phải video trên Drive → **Chia sẻ → Sao chép đường liên kết**. Phần mềm tải video theo link này |
| **Tên video** | Nên có | Tên file video. Dùng để báo cáo dễ đọc, và để tìm video khi dòng thiếu link (xem mục C) |
| **Hashtag** | Không | `#a #b`, `a, b` hay `a b` đều được; phần mềm thêm `#` nếu thiếu và nối vào cuối caption |
| **Title** | Không | Tiêu đề YouTube. Bỏ trống thì lấy dòng đầu caption |
| Nền tảng, Giờ đăng | Không | Giống file Excel mẫu. Bỏ trống thì đăng mọi nền tảng hợp, chưa đặt giờ |

Tên cột có dấu hay không dấu, hoa hay thường đều được; cột khác (Ghi chú…) được bỏ qua. Cột "Link Drive video" cũng được hiểu là cột Link video.

### A3. Tạo khóa API Google

Khóa này cho phép phần mềm đọc file **đã để công khai**. Nó không mở được file riêng tư và việc đọc file công khai không tốn tiền.

1. Vào [Google Cloud Console](https://console.cloud.google.com/), chọn dự án **content-publisher**.
2. **APIs & Services → Library**: bật **Google Drive API** và **Google Sheets API**.
3. **APIs & Services → Credentials → Create credentials → API key**.
4. Bấm vào khóa vừa tạo. Ở **API restrictions** chọn **Restrict key**, tích đúng **Google Drive API** và **Google Sheets API**, rồi bấm **Save**.
5. Chép khóa (bắt đầu bằng `AIza`). **Không gửi khóa qua chat hay email.**

### A4. Nhập vào phần mềm

Mở phần mềm, vào **Nội dung** (tab Bài nháp), tìm khung **Nguồn nội dung** (từ 0.0.32 gộp hai khung Excel và Google Drive cũ làm một). Lần đầu khung tự mở phần **Cài đặt** gồm 4 bước; đã cài rồi thì bấm **Cài đặt** để mở.

![Khung Google Drive lúc chưa thiết lập](hinh/drive/4-phan-mem-chua-cai.png)

1. Bước 1: dán khóa API vào ô **Khóa API Google**, bấm **Lưu khóa**. Khóa được cất trong Windows Credential Manager và không hiện lại.
2. Bước 2: mở file caption trên Drive, chép địa chỉ trên thanh trình duyệt, dán vào ô **link Google Sheet**. Sang file caption mới (ví dụ tháng sau) thì dán link mới vào ô này.
3. Bấm **Lưu link**, rồi **Đồng bộ ngay**. Lần đầu phần mềm hỏi lưu video ở đâu (bước 3).

![Khung Google Drive đã điền](hinh/drive/5-phan-mem-da-dien.png)

---

## B. Hằng ngày

1. Editor up video vào thư mục chung. Bạn thêm dòng vào file caption: caption, hashtag, title và **link video**.
2. Trong phần mềm, bấm **Đồng bộ ngay**. Phần mềm đọc file caption, tải video còn thiếu về `Videos\Content Publisher - Drive` trên máy, rồi tạo hoặc cập nhật bài nháp.

![Đang tải video](hinh/drive/6-dang-tai.png)

3. Xem kết quả ngay dưới khung:

![Kết quả đồng bộ](hinh/drive/7-ket-qua.png)

- **Video chưa tải được**: link hỏng, video chưa công khai, hoặc không phải `.mp4`. Sửa trên Drive rồi bấm Đồng bộ lại.
- **Không tìm thấy video**: dòng không có link video và không tìm được theo tên.
4. Mở từng bài nháp, sửa chỗ báo đỏ (ví dụ Threads quá 500 ký tự, Instagram quá 5 hashtag), rồi **Lưu và lên lịch**.

Đồng bộ lại nhiều lần không sao: video đã tải không tải lại, caption không đổi thì bài nháp giữ nguyên, caption đổi thì bài nháp được cập nhật. Bài đã đưa vào hàng đợi hoặc đã đăng không bị ghi đè.

---

## B2. File Excel để trên máy (không đưa lên Drive)

Nếu file caption nằm trên máy bạn, chỉ video ở Drive (đã để "Bất kỳ ai có đường liên kết"):

1. Làm A3 (khóa API) và dán khóa ở bước 1 như A4.
2. Ở bước 2 của **Nguồn nội dung**, bấm **Chọn file Excel trên máy…** (hoặc **Đổi file Excel…**). Phần mềm đọc file, tải luôn video theo cột **Link video** rồi tạo bài nháp. Đang dùng link Google Sheet thì chọn file trên máy sẽ bỏ link Sheet.

Sửa file Excel (thêm dòng mới) thì bấm **Đồng bộ ngay** lại để tải video mới.

---

## C. Tùy chọn: dòng không có link video

Nếu có dòng chỉ ghi **Tên video** mà không có link, mở **Nâng cao: link thư mục video trên Drive** ở bước 2, dán link thư mục chung (một lần) rồi bấm **Lưu link**. Phần mềm sẽ tìm video cùng tên trong thư mục đó và các thư mục con; nếu có thư mục con tên **Edit**, phần mềm chỉ lấy video trong "Edit".

Không có link Sheet và file Excel mà có link thư mục thì phần mềm tự dùng file caption sửa gần nhất trong thư mục.

---

## Câu hỏi thường gặp

**Có cần Google Drive for desktop không?** Không. Nếu đã cài thì vẫn dùng được song song.

**Video tải về chiếm chỗ trên máy?** Có, mỗi video tải một lần vào `Videos\Content Publisher - Drive`. Đăng xong có thể xóa bớt trong thư mục đó; bài đã đăng không bị ảnh hưởng.

**Một video dùng cho 2 dòng caption?** Phần mềm giữ dòng đầu và báo dòng sau bị bỏ qua (mỗi video một bài).

**Lộ khóa API thì sao?** Vào Google Cloud → Credentials, xóa khóa cũ, tạo khóa mới, dán lại vào phần mềm. Khóa chỉ đọc được file công khai.
