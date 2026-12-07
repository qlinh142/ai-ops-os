# Hướng dẫn: caption và video từ Google Drive (bản 0.0.7)

Phần mềm đọc caption trong **file kịch bản chung** (Google Sheet), tự tải **video đã edit** từ thư mục Drive về máy, rồi tạo bài nháp ở màn **Soạn bài**. Bạn không cần tải video bằng tay, không cần cài Google Drive for desktop.

![Quy trình video từ quay đến đăng](hinh/drive/1-quy-trinh.png)

Phần A làm **một lần**. Phần B là việc **hằng ngày**.

---

## A. Thiết lập một lần

### A1. Dựng thư mục chung trên Drive

Tạo một thư mục gốc, ví dụ `Nàng thử & thích – Video`, theo cấu trúc dưới đây:

![Cấu trúc thư mục Drive chung](hinh/drive/2-cau-truc-thu-muc.png)

- Mỗi campaign một thư mục, trong đó có 2 thư mục con: **Source** (video thô) và **Edit** (video đã edit).
- Đặt file kịch bản chung (Google Sheet) trong thư mục gốc.
- Thêm editor vào thư mục campaign với quyền **Người chỉnh sửa** (Editor), để họ up video vào **Edit**.
- Quy ước tên video edit: `<Campaign> - <Tên video>.mp4`, ví dụ `Matrix 12-09 - Event.mp4`.

### A2. Chia sẻ công khai thư mục gốc

Chỉ làm ở **thư mục gốc**. Mọi thư mục con và file được up sau này tự công khai theo.

![Chia sẻ thư mục gốc](hinh/drive/3-chia-se-thu-muc.png)

1. Chuột phải vào thư mục gốc, chọn **Chia sẻ → Chia sẻ**.
2. Ở **Quyền truy cập chung**, chọn **Bất kỳ ai có đường liên kết**, vai trò **Người xem**. Không chọn "Người chỉnh sửa".
3. Bấm **Sao chép đường liên kết** và giữ link này.

> **Lưu ý:** ai có link thư mục gốc đều xem được video **chưa đăng**. Chỉ gửi link cho người trong team và đừng dán ở nơi công khai. Campaign nào cần giữ kín tới giờ đăng thì để ngoài thư mục chung.

### A3. File kịch bản: cột cần có

Phần mềm đọc mọi tab của file kịch bản. Tab nào có **dòng tiêu đề** (trong 10 dòng đầu) chứa các cột sau thì được nhập; các tab kịch bản khác được bỏ qua.

| Cột | Bắt buộc | Ghi chú |
| --- | --- | --- |
| **Caption** | Có | Caption dùng chung cho mọi nền tảng |
| **Link Drive video** | Một trong hai | Link tới video edit (chuột phải video trên Drive → Chia sẻ → Sao chép đường liên kết). Ưu tiên cột này |
| **Tên file video** | Một trong hai | Dùng khi chưa có link: phần mềm tìm file cùng tên trong thư mục **Edit** |
| Tiêu đề YouTube, Nền tảng, Giờ đăng | Không | Giống file Excel mẫu. Bỏ trống thì YouTube lấy dòng đầu caption, đăng mọi nền tảng hợp |

Các cột khác (Tên tab, Ghi chú…) được bỏ qua. Tên cột viết có dấu hay không dấu, hoa hay thường đều được.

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
2. Dán link file kịch bản vào **Link file kịch bản (Google Sheet)**.
3. Dán link thư mục gốc vào **Link thư mục video**. Ô này không bắt buộc, chỉ cần khi có dòng không có link video.
4. Bấm **Lưu link**.

![Khung Google Drive đã điền](hinh/drive/5-phan-mem-da-dien.png)

---

## B. Hằng ngày

1. Viết caption vào file kịch bản; khi editor up xong, dán link video edit vào cột **Link Drive video**.
2. Trong phần mềm, bấm **Đồng bộ ngay**. Phần mềm đọc Sheet, tải video còn thiếu về `Videos\Content Publisher - Drive` trên máy, rồi tạo hoặc cập nhật bài nháp.

![Đang tải video](hinh/drive/6-dang-tai.png)

3. Xem kết quả ngay dưới khung:

![Kết quả đồng bộ](hinh/drive/7-ket-qua.png)

- **Video chưa tải được**: link hỏng, file chưa công khai, hoặc không phải `.mp4`. Sửa trên Drive rồi bấm Đồng bộ lại.
- **Không tìm thấy video trong Kho video**: dòng không có link và tên file không khớp file nào trong thư mục **Edit**.
4. Mở từng bài nháp, sửa chỗ báo đỏ (ví dụ Threads quá 500 ký tự, Instagram quá 5 hashtag), rồi **Lưu và đưa vào hàng đợi**.

Đồng bộ lại nhiều lần không sao: video đã tải không tải lại, caption không đổi thì bài nháp giữ nguyên, caption đổi thì bài nháp được cập nhật. Bài đã đưa vào hàng đợi hoặc đã đăng không bị ghi đè.

---

## Câu hỏi thường gặp

**Có cần Google Drive for desktop không?** Không. Nếu đã cài thì vẫn dùng được song song.

**Video tải về chiếm chỗ trên máy?** Có, mỗi video tải một lần vào `Videos\Content Publisher - Drive`. Đăng xong có thể xóa bớt trong thư mục đó; bài đã đăng không bị ảnh hưởng.

**Một video dùng cho 2 dòng caption?** Phần mềm giữ dòng đầu và báo dòng sau bị bỏ qua (mỗi video một bài).

**Lộ khóa API thì sao?** Vào Google Cloud → Credentials, xóa khóa cũ, tạo khóa mới, dán lại vào phần mềm. Khóa chỉ đọc được file công khai.
