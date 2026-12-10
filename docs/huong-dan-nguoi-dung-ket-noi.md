# Hướng dẫn kết nối mạng xã hội — cho người dùng phần mềm (bản 0.0.31)

Dành cho từng người cài Content Publisher trên máy mình và đăng bằng tài khoản của mình. Mỗi máy giữ dữ liệu và token riêng; không ai khác thấy token của bạn. Phần thiết lập một lần cho cả công ty do chủ phần mềm làm (`huong-dan-ket-noi-meta.md`).

Phần mềm **không bao giờ** hỏi mật khẩu của bạn. Bạn chỉ đăng nhập trên trang của Facebook, Instagram, Threads, Google mở trong trình duyệt.

## 1. Gửi cho chủ phần mềm trước khi kết nối

App đang ở chế độ thử nghiệm, nên chủ phần mềm phải thêm bạn vào danh sách trước:

| Nền tảng | Bạn gửi | Chủ phần mềm làm | Bạn làm sau đó |
| --- | --- | --- | --- |
| Facebook Page | Tên Facebook của bạn | Thêm làm **Tester** của app (Business Suite → Ứng dụng → Thử nghiệm ứng dụng). Bạn cần ít nhất quyền **Nội dung** trên Page | Đăng ký nhà phát triển ở developers.facebook.com (một lần), rồi chấp nhận lời mời ở developers.facebook.com/requests |
| Instagram | Tên Instagram (tài khoản chuyên nghiệp) | Thêm Instagram vào Business Portfolio "Content Publisher" | Chấp nhận lời mời trong Instagram nếu có |
| Threads | Tên Threads | Thêm làm **Threads Tester** | App Threads → Cài đặt → Tài khoản → Quyền truy cập website → Lời mời → Chấp nhận |
| YouTube | Gmail sở hữu kênh | Thêm Gmail vào **Test users** của Google Cloud | Không cần |

Instagram cá nhân phải chuyển sang **tài khoản chuyên nghiệp** trước: app Instagram → Cài đặt → Loại tài khoản và công cụ → Chuyển sang tài khoản chuyên nghiệp.

## 2. Kết nối trong phần mềm

Mở **Tài khoản** ở thanh bên. Trước khi bấm, **đăng xuất tài khoản khác** trên trình duyệt mặc định (hoặc đăng nhập sẵn đúng tài khoản sẽ đăng).

**Facebook Page**
1. Bấm **Kết nối Facebook**. Trình duyệt mở trang Facebook.
2. Đăng nhập Facebook có quyền trên Page, chọn đúng **Business Portfolio** và **Page**, bấm Tiếp tục / Lưu.
3. Quay lại phần mềm, chọn Page trong danh sách.

**Instagram**
1. Bấm **Kết nối Instagram**. Trang đăng nhập là của Facebook/Meta (Unified login).
2. Chọn portfolio "Content Publisher", tích tài khoản Instagram, bấm Lưu / Tiếp tục. Không cần chọn tài khoản quảng cáo.
3. Phần mềm hiện tên Instagram đã kết nối. Kết nối này không hết hạn.

**Threads**
1. Bấm **Kết nối Threads**, đăng nhập Threads, bấm **Cho phép** (gồm quyền bình luận để đăng phần caption dài).
2. Token 60 ngày, phần mềm tự gia hạn; nếu báo hết hạn thì bấm kết nối lại.

**YouTube**
1. Bấm **Kết nối YouTube**, chọn đúng Gmail sở hữu kênh.
2. Google báo **"Google chưa xác minh ứng dụng này"**: bấm **Nâng cao → Đi tới Content Publisher**, rồi cho phép tải video lên. Thông báo này là bình thường với app đang thử nghiệm.

Đổi sang tài khoản khác: bấm **Đổi tài khoản** ở nền tảng đó. Bài đang chờ đăng chưa gửi sẽ chuyển sang tài khoản mới.

## 3. Đăng thử

1. Nội dung → chọn một video → Bài mới (hoặc bấm vào thẻ video), viết caption, tick 4 nền tảng.
2. Chọn **Đăng ngay**. Theo dõi ở **Hàng đợi**; xong thì bấm **Xem bài** ở Lịch sử để mở bài trên trình duyệt.
3. Bài lỗi hiện lý do tiếng Việt ở Cần xử lý. "Cần kiểm tra" nghĩa là phần mềm không chắc bài đã lên: mở nền tảng xem, rồi bấm "Bài đã lên" hoặc "Chưa lên, đăng lại". Phần mềm không tự đăng lại để tránh trùng.

## 4. Lỗi thường gặp

| Bạn thấy | Làm gì |
| --- | --- |
| "Feature Unavailable" khi kết nối Instagram/Facebook | Trình duyệt đang đăng nhập nhầm Facebook. Đăng xuất, đăng nhập đúng tài khoản đã được thêm làm Tester, bấm lại |
| Danh sách Page trống | Facebook này chưa có quyền trên Page, hoặc chưa tick Page ở màn cho phép quyền. Kết nối lại và tick Page |
| Không thấy Instagram để chọn | Instagram chưa là tài khoản chuyên nghiệp hoặc chưa nằm trong portfolio. Báo chủ phần mềm |
| "Invalid redirect_uri" / "URL bị chặn" | Báo chủ phần mềm (địa chỉ chuyển về trong Meta App chưa khớp) |
| Threads báo không có quyền | Chưa chấp nhận lời mời Threads Tester |
| Bình luận phần tiếp Threads chưa lên (ghi chú vàng) | Bài chính đã lên. Kết nối lại Threads để cấp quyền bình luận, rồi tự bình luận phần còn lại cho bài này |
| Google báo "Truy cập bị chặn" | Gmail chưa có trong Test users. Báo chủ phần mềm |
| "Hàm cloud chưa nhận kiểu tải này" | Báo chủ phần mềm cập nhật hàm cloud |

Danh sách đầy đủ, kèm nguyên nhân: `SU_CO_KET_NOI_MXH.md`.
