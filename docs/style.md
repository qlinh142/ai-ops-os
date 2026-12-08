# style.md — giao diện V1

Nguồn sự thật cho giao diện (playbook nguyên tắc 18). Token nằm trong `src/styles.css` (`@theme`); đổi ở đây thì sửa file đó cùng PR.

## Token
| Nhóm | Giá trị |
| --- | --- |
| Font | Be Vietnam Pro, fallback Inter, system-ui. Cỡ chữ: 12 / 14 / 16 / 20 / 24 px; đậm 400, 600, 700 |
| Màu nền | `bg #faf8f4`, `surface #ffffff`, viền `line #e2ddd3` |
| Chữ | `ink #1f1d1a`, phụ `mute #6b665e` |
| Màu chính | `brand #2f7d6d`, nền nhạt `brand-soft #e6f0ee` |
| Trạng thái | ok `#2f8a4e`/`#e3f4e8`, cảnh báo `#a86b06`/`#fdf1d8`, lỗi `#b3403a`/`#fdecec`, chờ `info #3c5a78`/`#e8eef4` |
| Bo góc | thẻ 14 px, nút và ô nhập 8 px, huy hiệu tròn |
| Khoảng cách | bội số 4 px; lề trang 16 px; khoảng giữa thẻ 16 px |
| Vùng bấm | tối thiểu 44 px chiều cao |
| Chuyển động | không có animation trang trí; chỉ đổi màu khi hover |

## Quy tắc
- Mỗi màn một nút chính (màu brand), nút phụ viền hoặc chữ.
- Màn hình có đủ 4 trạng thái: đang tải, trống, lỗi, có dữ liệu. Lỗi nói người dùng cần làm gì.
- Màu theo nghĩa (P-068, 08/12): **brand** chỉ cho nút chính và điều hướng đang chọn; **ok** (xanh lá) = đã đăng / thành công; **info** (xanh xám) = chờ đăng, đang đăng; **warn** (vàng) = cần kiểm tra, lỡ giờ, cần chọn phiên bản; **bad** (đỏ) = lỗi; **line/mute** = nháp. Nhãn trạng thái lấy từ `src/lib/status.ts`, không tự đặt màu ở từng màn.
- Đầu màn Lịch theo thứ tự: sự cố hệ thống (tạm dừng, tài khoản) > Cần xử lý > Hôm nay > lịch. Mỗi lỗi luôn đi kèm nút xử lý.
- Phần mềm PC (ADR-B-01): cửa sổ tối thiểu 900×600, thiết kế cho 1200×800.

## Mẫu bị cấm
Gradient tím, emoji làm icon, quả cầu phát sáng, hero có hai nút, ba thẻ xếp một hàng chỉ để trang trí, đổ bóng đậm, chữ trắng trên nền nhạt.

## Reference
Sơ đồ trong `docs/so-do/` (bảng màu và cách trình bày). Reference cụ thể cho màn Soạn bài và Hàng đợi bổ sung ở B2–B3.
