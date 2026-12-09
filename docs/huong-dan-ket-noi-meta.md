# Hướng dẫn: kết nối Instagram, Threads và Facebook (bản 0.0.23)

Bạn làm việc này một lần, mất khoảng 45 phút. Cả ba mạng dùng chung **một Meta App**. Instagram và Threads **không cần fanpage**, và mỗi mạng có thể dùng một tài khoản (email) khác nhau.

Phần mềm **không bao giờ** hỏi mật khẩu. Các App Secret chỉ được dán vào **Cloud Shell của Google** (bước D), không dán vào chat, GitHub hay phần mềm.

## Mỗi bước dùng tài khoản nào

| Việc | Tài khoản |
| --- | --- |
| Tạo Meta App (B, C, E) | Facebook cá nhân. Nên là Facebook có quyền trên Page (quyền **Nội dung** là đủ). |
| Firebase, Cloud Shell (D) | Tài khoản Google đã tạo dự án Google Cloud cho YouTube |
| GitHub (F) | Tài khoản sở hữu repo `qlinh142/ai-ops-os` |
| Kết nối trong phần mềm (G) | Instagram, Threads, Facebook dùng tài khoản thật sẽ đăng bài |

Bạn có thể làm Instagram và Threads trước, rồi thêm Facebook sau: ở bước D, khi được hỏi mã của Facebook thì bấm Enter để bỏ trống.

## A. Chuẩn bị

1. **Instagram** phải là **tài khoản chuyên nghiệp** (Business hoặc Creator). Trên app Instagram: **Cài đặt → Loại tài khoản và công cụ → Chuyển sang tài khoản chuyên nghiệp**. Không cần gắn với Page.
2. **Threads**: tài khoản Threads sẽ đăng bài.
3. **Facebook** (làm sau cũng được): Facebook cá nhân có quyền **Nội dung** trên Page.

## B. Tạo Meta App

1. Vào [developers.facebook.com](https://developers.facebook.com) bằng Facebook cá nhân, chọn **My Apps → Create App**.
2. Đặt tên `Content Publisher`, email liên hệ là Gmail team.
3. Ở bước chọn **use case**, tick:
   - **Manage messaging & content on Instagram**
   - **Access the Threads API**
   - **Manage everything on your Page** (cho Facebook)
4. Bước Business Portfolio: chọn Portfolio của công ty nếu bạn có quyền. Không có quyền thì bỏ qua, app vẫn dùng được ở chế độ thử.
5. Bấm **Create app**.

## C. Lấy mã và mời tài khoản thử

Ghi các mã vào một ghi chú trên máy. **App Secret thì không ghi lại**: để nguyên trên trang, đến bước D mới mở ra chép.

**Instagram, app Meta tạo từ cuối 10/2026 (Unified login)**

App mới không còn mục "API setup with Instagram login". Instagram dùng **API setup with Unified login**: cần Business Portfolio, **không** cần gắn Instagram với Page.
- U1. Tạo Business Portfolio ở [business.facebook.com](https://business.facebook.com/overview) (điện thoại được: bật "Trang web cho máy tính"). Không cần xác minh doanh nghiệp.
- U2. Trong app: **Trường hợp sử dụng → Quản lý nhắn tin và nội dung trên Instagram → Tùy chỉnh → API setup with Unified login**, bấm **+ Trang quản lý tài sản doanh nghiệp**, chọn portfolio ở U1.
- U3. Tạo configuration cho Instagram: Access token **System-user access token**, hết hạn **Never**; tài sản **Instagram accounts**; quyền `instagram_basic`, `instagram_content_publish`. Ghi lại **Configuration ID** (dùng ở bước F, tên `INSTAGRAM_CONFIG_ID`).
- U4. Ghi **App ID** ở **App settings → Basic** (cũng là `META_APP_ID`); App Secret dùng ở bước D (ô `META_APP_SECRET`). Ở bước D bấm Enter bỏ trống INSTAGRAM_APP_ID.
- U5. Đường chuyển về dùng chung với Facebook: `<địa chỉ hàm>/meta` (bước E.3).

Bỏ qua mục 1 đến 3 dưới đây nếu làm theo Unified login.

**Instagram, app Meta cũ (Instagram login)**
1. Menu trái: **Instagram → API setup with Instagram login**.
2. Mục **1. Generate access tokens → Add account**: đăng nhập tài khoản Instagram sẽ đăng bài. Bước này mời tài khoản đó làm **Instagram Tester**. Mở Instagram trên web: **Cài đặt → Ứng dụng và trang web → Lời mời tester**, rồi bấm **Chấp nhận**.
3. Mục **3. Set up Instagram business login → Business login settings**: ghi lại **Instagram App ID**. Ô **Instagram app secret** dùng ở bước D.

**Threads**
4. Menu trái: **Threads → Settings**. Ghi lại **Threads App ID**. Ô **Threads App Secret** dùng ở bước D.
5. **App roles → Roles → Add People → Threads Tester**: nhập tên tài khoản Threads. Trên app Threads: **Cài đặt → Tài khoản → Quyền truy cập website → Lời mời**, bấm **Chấp nhận**.

**Facebook** (bỏ qua nếu làm sau)
6. **App settings → Basic**: ghi lại **App ID**. Ô **App Secret** dùng ở bước D.
7. **Facebook Login for Business → Configurations → Create configuration**:
   - Login variation **General**, Access token **User access token**.
   - Quyền: `pages_show_list`, `pages_read_engagement`, `pages_manage_posts`, `business_management`.
   - Lưu lại, rồi ghi **Configuration ID**.
8. Nếu Facebook dùng để kết nối Page **khác** Facebook đã tạo app: **App roles → Roles → Add People**, thêm Facebook đó làm **Tester**. Người đó vào [developers.facebook.com/requests](https://developers.facebook.com/requests) để chấp nhận.

## D. Triển khai hàm đổi mã trên Firebase

Hàm này giữ các App Secret trên máy chủ Google, để App Secret không bao giờ nằm trong bộ cài.

1. Vào [console.firebase.google.com](https://console.firebase.google.com), chọn **Add project**, rồi chọn đúng dự án Google Cloud đang dùng cho YouTube.
2. Chuyển sang gói **Blaze** (dùng tài khoản thanh toán có credit). Đặt **Budget alert** khoảng 100.000 đ.
3. **Storage → Get started**, chọn vùng `asia-southeast1`. Đây là kho tạm cho video Instagram và Threads, tự xóa sau 1 ngày.
4. Mở [Cloud Shell](https://shell.cloud.google.com). Bấm **⋮ → Upload** và tải lên file `cloud.zip` **mới** (Claude gửi kèm hướng dẫn này). Sau đó chạy:
   ```bash
   unzip -o cloud.zip && bash cloud/trien-khai.sh <PROJECT_ID>
   ```
   Lệnh sẽ hỏi lần lượt:
   - **INSTAGRAM_APP_ID**, **THREADS_APP_ID**, **META_APP_ID**. Facebook làm sau thì bấm Enter ở META_APP_ID.
   - App Secret của từng mạng đã điền mã: **INSTAGRAM_APP_SECRET**, **THREADS_APP_SECRET**, **META_APP_SECRET**. Mở ô secret trên trang Meta (bước C), chép và dán vào đây. Màn hình không hiện ký tự, đó là bình thường.

   Cuối cùng lệnh in ra **địa chỉ hàm**, dạng `https://asia-southeast1-<project>.cloudfunctions.net/doima`, kèm các địa chỉ cần khai báo ở bước E.

## E. Khai báo địa chỉ hàm trong Meta App

Mỗi địa chỉ phải khớp **từng ký tự** với địa chỉ lệnh in ra. Không có dấu `/` ở cuối. Meta đôi khi tự thêm dấu `/`, nên lưu xong hãy kiểm lại.

1. **Instagram → API setup with Instagram login → Business login settings → OAuth redirect URIs**: điền `<địa chỉ hàm>/instagram`.
2. **Threads → Settings → Redirect Callback URLs**: điền `<địa chỉ hàm>/threads`. Hai ô Uninstall và Delete callback điền cùng địa chỉ đó.
3. Facebook: **Facebook Login for Business → Settings → Valid OAuth Redirect URIs**: điền `<địa chỉ hàm>/meta`.

## F. Thêm mã vào GitHub

Vào [Actions secrets](https://github.com/qlinh142/ai-ops-os/settings/secrets/actions), bấm **New repository secret**, rồi thêm lần lượt:

| Tên | Giá trị | Khi nào |
| --- | --- | --- |
| `EXCHANGE_URL` | Địa chỉ hàm (D.4), không có `/` ở cuối | Bắt buộc |
| `INSTAGRAM_APP_ID` | Instagram App ID (C.3) | Instagram, app cũ |
| `INSTAGRAM_CONFIG_ID` | Configuration ID của Unified login (C.U3), cần cả `META_APP_ID` | Instagram, app mới |
| `THREADS_APP_ID` | Threads App ID (C.4) | Threads |
| `META_APP_ID` | App ID (C.6) | Facebook |
| `META_LOGIN_CONFIG_ID` | Configuration ID (C.7) | Facebook |

Các giá trị này không phải bí mật. App Secret thì có, nhưng nó đã nằm trên Firebase. Thêm xong, **báo Claude** để phát hành bản mới có các mã này.

## G. Kết nối trong phần mềm

1. Cập nhật lên bản mới: tải file `_cap-nhat.zip` vào thư mục Tải về, rồi vào **Cài đặt → Cập nhật**.
2. **Tài khoản → Kết nối Instagram**: đăng nhập Instagram chuyên nghiệp, bấm **Cho phép**. Với Unified login, trang đăng nhập là của Facebook/Meta: chọn portfolio, tích tài khoản Instagram, rồi bấm **Lưu/Tiếp tục**.
3. **Tài khoản → Kết nối Threads**: đăng nhập Threads, bấm **Cho phép**.
4. **Tài khoản → Kết nối Facebook**: đăng nhập Facebook, rồi chọn Page.
5. Đăng thử mỗi mạng một bài.

Nếu trình duyệt đang đăng nhập sẵn một tài khoản khác, hãy đăng xuất trên trình duyệt trước rồi bấm Kết nối.

## Sự cố thường gặp

- **"Invalid redirect_uri" / "URL bị chặn"**: địa chỉ ở bước E chưa khớp từng ký tự (thường do thừa dấu `/` ở cuối).
- **Instagram báo không có quyền, hoặc không thấy tài khoản**: chưa chấp nhận lời mời Instagram Tester (C.2), hoặc Instagram chưa là tài khoản chuyên nghiệp (A.1).
- **Threads báo không có quyền**: chưa chấp nhận lời mời Threads Tester (C.5).
- **"Hàm chưa thiết lập Instagram/Threads/Facebook"**: ở bước D bạn đã bỏ trống mã của mạng đó. Chạy lại lệnh ở D.4 và điền đủ.
- **Facebook: danh sách Page trống**: Facebook đang đăng nhập không có quyền trên Page, hoặc chưa tick Page ở màn cho phép quyền.
