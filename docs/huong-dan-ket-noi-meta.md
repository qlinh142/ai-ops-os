# Hướng dẫn: kết nối Facebook, Instagram, Threads (bản 0.0.5)

Làm một lần, khoảng 45 phút. Bạn cần: tài khoản Google có credit (chủ project Google Cloud), Facebook cá nhân của bạn (quản trị Page), Business Portfolio của công ty, trình duyệt máy tính.

Phần mềm **không bao giờ** hỏi mật khẩu. App Secret của Meta chỉ được dán vào **Cloud Shell của Google** (bước B4), không dán vào chat, GitHub hay phần mềm.

## A. Tạo Meta App

1. Vào [developers.facebook.com](https://developers.facebook.com) bằng Facebook cá nhân, chọn **My Apps → Create App**.
2. Đặt tên `Content Publisher`, email liên hệ là Gmail team.
3. Ở bước chọn **use case**, tick:
   - **Manage everything on your Page** (Pages API)
   - **Manage messaging & content on Instagram**, chọn kiểu **API setup with Facebook login**
   - **Access the Threads API**
4. Chọn **Business Portfolio** của công ty, bấm **Create app**.
5. Vào **App settings → Basic**: ghi lại **App ID** (không bí mật). **App Secret** để đó, chỉ dùng ở bước B4.
6. Vào **Facebook Login for Business → Configurations → Create configuration**:
   - Login variation: **General**; Access token: **User access token**
   - Quyền: `pages_show_list`, `pages_read_engagement`, `pages_manage_posts`, `instagram_basic`, `instagram_content_publish`, `business_management`
   - Lưu lại, ghi **Configuration ID**.
7. Vào use case **Threads → Settings**: ghi **Threads App ID**. **Threads App Secret** cũng chỉ dùng ở bước B4.
8. **Tester** (app chưa qua duyệt của Meta chỉ dùng được cho người có vai trò trong app):
   - **App roles → Roles**: thêm Facebook của người sẽ kết nối Page (bạn là admin thì đã có sẵn).
   - Thêm **Threads Tester** cho tài khoản Threads sẽ đăng; vào app Threads → Cài đặt → Tài khoản → Quyền truy cập website → Lời mời, bấm chấp nhận.
9. Instagram phải là **tài khoản chuyên nghiệp** (Business hoặc Creator) và **gắn với Page** (trong Meta Business Suite → Cài đặt → Tài khoản Instagram).

## B. Triển khai hàm đổi mã trên Firebase

1. Vào [console.firebase.google.com](https://console.firebase.google.com) bằng tài khoản có credit, **Add project** → chọn đúng project Google Cloud đang dùng cho YouTube.
2. Đổi sang gói **Blaze** (dùng tài khoản thanh toán có credit). Đặt **Budget alert** khoảng 100.000 đ.
3. Vào **Storage → Get started** (chọn vùng `asia-southeast1`) để có kho tạm cho video Threads.
4. Mở [Cloud Shell](https://shell.cloud.google.com) (biểu tượng `>_` góc trên Google Cloud Console). Tải thư mục `cloud` lên (Claude gửi file `cloud.zip`; trong Cloud Shell bấm ⋮ → **Upload**), rồi chạy:
   ```bash
   unzip -o cloud.zip && bash cloud/trien-khai.sh <PROJECT_ID>
   ```
   Lệnh sẽ hỏi lần lượt: App ID, Threads App ID, rồi **META_APP_SECRET** và **THREADS_APP_SECRET** (dán vào, màn hình không hiện ký tự). Cuối cùng nó in ra địa chỉ hàm, dạng `https://asia-southeast1-<project>.cloudfunctions.net/doima`.

## C. Khai báo địa chỉ hàm trong Meta App

1. **Facebook Login for Business → Settings → Valid OAuth Redirect URIs**: thêm `<địa chỉ hàm>/meta`.
2. **Threads → Settings → Redirect Callback URLs**: thêm `<địa chỉ hàm>/threads`. Hai ô Uninstall/Delete callback điền cùng địa chỉ `<địa chỉ hàm>/threads`.

## D. Thêm 4 secret vào GitHub (không bí mật, nhưng để ngoài repo)

Vào [Actions secrets](https://github.com/qlinh142/ai-ops-os/settings/secrets/actions) → **New repository secret**:

| Tên | Giá trị |
| --- | --- |
| `META_APP_ID` | App ID (A5) |
| `META_LOGIN_CONFIG_ID` | Configuration ID (A6) |
| `THREADS_APP_ID` | Threads App ID (A7) |
| `EXCHANGE_URL` | Địa chỉ hàm (B4), không có dấu `/` ở cuối |

Báo Claude để phát hành lại. Cài bản mới, vào **Tài khoản**: bấm **Kết nối Facebook** (chọn Page; Instagram gắn với Page được kết nối cùng), rồi **Kết nối Threads**.

## Khi có sự cố

- Trang Facebook báo "URL bị chặn": địa chỉ ở bước C1 chưa trùng từng ký tự với `<địa chỉ hàm>/meta`.
- Kết nối xong nhưng không thấy Instagram: Instagram chưa là tài khoản chuyên nghiệp hoặc chưa gắn với Page (A9).
- Threads báo không có quyền: tài khoản Threads chưa chấp nhận lời mời Tester (A8).
- Đổi App Secret trên Meta: chạy lại B4 (chỉ cần bước 3 của script) rồi triển khai lại.
