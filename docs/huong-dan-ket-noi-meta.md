# Hướng dẫn thiết lập kết nối mạng xã hội — cho chủ phần mềm (bản 0.0.31)

Làm **một lần** cho cả công ty, khoảng 1 giờ. Sau đó mỗi người dùng chỉ cần được thêm quyền và tự bấm Kết nối trong phần mềm (`huong-dan-nguoi-dung-ket-noi.md`). Sự cố đã gặp và cách xử lý: `SU_CO_KET_NOI_MXH.md`.

Phần mềm **không bao giờ** hỏi mật khẩu. App Secret chỉ được dán vào **Cloud Shell của Google** (bước E), không dán vào chat, GitHub hay phần mềm.

## Cấu hình hiện tại (10/12/2026)

| Thành phần | Giá trị |
| --- | --- |
| Meta App | ID `1741274727441161`, chế độ phát triển (development), thuộc Business Portfolio "Content Publisher" |
| Threads App ID | `1171155752089533` |
| Instagram (Unified login) | Configuration ID `1469508461379558` (system-user token, không hết hạn, tài sản Instagram accounts) |
| Facebook Login for Business | Configuration "Post Fanpage", ID `990547207148320` (user token) |
| Dự án Google Cloud / Firebase | `content-publisher-4a54f`, vùng `asia-southeast1` |
| Hàm đổi mã | `https://asia-southeast1-content-publisher-4a54f.cloudfunctions.net/doima` |

Các mã trên không phải bí mật. App Secret, khóa ký cập nhật thì có, và chỉ nằm ở Firebase Secret Manager / GitHub secrets.

## Mỗi bước dùng tài khoản nào

| Việc | Tài khoản |
| --- | --- |
| Business Portfolio, vai trò app (B, D) | Tài khoản Facebook có **toàn quyền** portfolio (tài khoản B) |
| Meta App: use case, configuration, quyền (C) | Tài khoản sở hữu app (tài khoản B) |
| Google Cloud, Firebase, Cloud Shell (E, F) | Tài khoản Google đã tạo dự án `content-publisher-4a54f` |
| GitHub secrets (G) | Tài khoản sở hữu repo `qlinh142/ai-ops-os` |
| Kết nối trong phần mềm | Tài khoản thật sẽ đăng bài (xem hướng dẫn người dùng) |

Trước mỗi bước, **đăng xuất tài khoản khác trên trình duyệt** hoặc dùng cửa sổ ẩn danh. Phần lớn lỗi Meta là do đăng nhập nhầm tài khoản.

## A. Chuẩn bị tài khoản mạng xã hội

1. **Instagram** là tài khoản chuyên nghiệp (Business hoặc Creator): app Instagram → Cài đặt → Loại tài khoản và công cụ → Chuyển sang tài khoản chuyên nghiệp.
2. **Facebook Page**: người đăng chỉ cần quyền **Nội dung** trên Page, không cần toàn quyền.
3. **Threads**: tài khoản Threads gắn với Instagram sẽ đăng.
4. **YouTube**: kênh thuộc tài khoản Google sẽ đăng.

## B. Business Portfolio (một lần)

1. Vào [business.facebook.com](https://business.facebook.com/overview) bằng tài khoản B, tạo portfolio "Content Publisher". Không cần xác minh doanh nghiệp, không cần tài khoản quảng cáo. Không nhập thông tin giả.
2. **Cài đặt → Tài khoản → Tài khoản Instagram → Thêm**: thêm Instagram sẽ đăng.
3. **Cài đặt → Người**: mời các tài khoản Facebook khác (ví dụ người có quyền Nội dung trên Page) làm quản trị viên hoặc nhân viên.

## C. Meta App

1. [developers.facebook.com](https://developers.facebook.com) → **My Apps → Create App**, tên `Content Publisher`. Use case: **Manage messaging & content on Instagram**, **Access the Threads API**, **Manage everything on your Page**. Gắn với portfolio ở B.
2. **Instagram (Unified login)**: Use cases → Instagram → Customize → **API setup with Unified login** → gắn portfolio. Tạo configuration:
   - Access token **System-user access token**, hết hạn **Never**.
   - Tài sản **chỉ Instagram accounts** (không tick tài khoản quảng cáo).
   - Quyền `instagram_basic`, `instagram_content_publish`.
   - Ghi **Configuration ID** → secret `INSTAGRAM_CONFIG_ID`.
3. **Facebook**: Facebook Login for Business → Configurations → Create:
   - Login variation **General**, Access token **User access token**.
   - Quyền `business_management`, `pages_show_list`, `pages_read_engagement`, `pages_manage_posts`.
   - Ghi **Configuration ID** → secret `META_LOGIN_CONFIG_ID`.
4. **Threads**: Use cases → Access the Threads API → Customize → Permissions: `threads_basic`, `threads_content_publish`, **`threads_manage_replies`** (để đăng phần caption dư thành bình luận, 0.0.27). Settings: ghi **Threads App ID** → secret `THREADS_APP_ID`.
5. **App settings → Basic**: ghi **App ID** → secret `META_APP_ID`. App Secret và Threads App Secret để nguyên trên trang, đến bước E mới mở ra chép.
6. Giữ app ở chế độ **development**: chỉ tài khoản có vai trò trong app đăng được, không cần App Review (bản cho người ngoài v1.0 mới cần).

## D. Thêm vai trò cho người dùng

App thuộc portfolio nên vai trò app gán trong **Business Suite**, không gán ở trang app:

1. Người được thêm phải **đăng ký tài khoản nhà phát triển** trước: vào developers.facebook.com bằng Facebook của họ, bấm Get started.
2. **Business Suite → Cài đặt → Ứng dụng → Content Publisher → Thử nghiệm ứng dụng (Tester) → Thêm người**.
3. Người đó chấp nhận ở [developers.facebook.com/requests](https://developers.facebook.com/requests).
4. **Threads**: App roles → Roles → Add People → **Threads Tester** (tên Threads). Người đó chấp nhận trong app Threads: Cài đặt → Tài khoản → Quyền truy cập website → Lời mời.

## E. Hàm đổi mã trên Firebase

Hàm giữ App Secret trên máy chủ Google (Secret Manager), đổi mã đăng nhập lấy token và mã hóa token về thẳng phần mềm; nó cũng cấp link ký tạm cho kho video tạm (Instagram, Threads).

1. [console.firebase.google.com](https://console.firebase.google.com) → Add project → chọn dự án Google Cloud `content-publisher-4a54f`. Gói **Blaze**, đặt Budget alert.
2. **Storage → Get started** (kho tạm, tự xóa sau 1 ngày).
3. [Cloud Shell](https://shell.cloud.google.com): `rm -rf cloud cloud.zip`, rồi **⋮ → Upload** file `cloud.zip` mới nhất (trong `/mnt/project-files/ai-ops-os/` hoặc Claude gửi), rồi:
   ```bash
   unzip -o cloud.zip && bash cloud/trien-khai.sh content-publisher-4a54f
   ```
   Trả lời: INSTAGRAM_APP_ID **Enter** (bỏ trống, app mới dùng Unified login), THREADS_APP_ID `1171155752089533`, META_APP_ID `1741274727441161`. Các App Secret: lần đầu dán từ trang Meta (màn hình không hiện ký tự); những lần sau bấm **Enter** để giữ khóa đã lưu.
4. Chờ 3–5 phút đến khi in ra địa chỉ hàm.

## F. Địa chỉ chuyển về trong Meta App

Khớp **từng ký tự**, không có `/` cuối:
- Facebook Login for Business → Settings → Valid OAuth Redirect URIs: `<địa chỉ hàm>/meta` (dùng chung cho Facebook và Instagram Unified login).
- Threads → Settings → Redirect Callback URLs (và hai ô Uninstall, Delete): `<địa chỉ hàm>/threads`.

## G. YouTube (Google Cloud)

1. Google Cloud Console → APIs & Services → bật **YouTube Data API v3** (và **Google Drive API** nếu dùng nguồn Drive).
2. **OAuth consent screen**: loại External, trạng thái **Testing**; thêm Gmail của từng người dùng vào **Test users** (tối đa 100).
3. **Credentials → Create OAuth client ID → Desktop app**. Client ID và Client secret → secret `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET`.
4. (Tùy chọn, nguồn Drive) **Credentials → API key**, giới hạn cho Drive API; người dùng dán khóa này trong phần mềm (cất ở Credential Manager).

## H. GitHub secrets và phát hành

[Actions secrets](https://github.com/qlinh142/ai-ops-os/settings/secrets/actions) cần có: `EXCHANGE_URL`, `META_APP_ID`, `META_LOGIN_CONFIG_ID`, `INSTAGRAM_CONFIG_ID`, `THREADS_APP_ID`, `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET`, `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, `TAURI_UPDATER_PUBKEY`, `SECRETS_TOKEN`. Thêm hoặc đổi secret xong phải **phát hành bản mới** thì bộ cài mới có mã. Merge vào `main` tự chạy workflow **Phát hành** (khoảng 15 phút).

## I. Kiểm tra sau thiết lập

1. Cài bản mới, kết nối đủ 4 nền tảng (hướng dẫn người dùng).
2. Đăng ngay một bài thử có caption dài hơn 500 ký tự lên cả 4 nền tảng.
3. Kiểm: Facebook có Reels; Instagram có Reels, tối đa 5 hashtag; Threads có bài chính kèm hashtag và bình luận phần tiếp; YouTube đúng chế độ hiển thị. Bấm "Xem bài" mở đúng link.
