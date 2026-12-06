# style.md — giao diện V1

Nguồn sự thật cho giao diện (playbook nguyên tắc 18). Token nằm trong `src/app/globals.css` (`@theme`); đổi ở đây thì sửa file đó cùng PR.

## Token
| Nhóm | Giá trị |
| --- | --- |
| Font | Be Vietnam Pro, fallback Inter, system-ui. Cỡ chữ: 12 / 14 / 16 / 20 / 24 px; đậm 400, 600, 700 |
| Màu nền | `bg #faf8f4`, `surface #ffffff`, viền `line #e2ddd3` |
| Chữ | `ink #1f1d1a`, phụ `mute #6b665e` |
| Màu chính | `brand #2f7d6d`, nền nhạt `brand-soft #e6f0ee` |
| Trạng thái | ok `#2f8a4e`/`#e3f4e8`, cảnh báo `#a86b06`/`#fdf1d8`, lỗi `#b3403a`/`#fdecec` |
| Bo góc | thẻ 14 px, nút và ô nhập 8 px, huy hiệu tròn |
| Khoảng cách | bội số 4 px; lề trang 16 px; khoảng giữa thẻ 16 px |
| Vùng bấm | tối thiểu 44 px chiều cao |
| Chuyển động | không có animation trang trí; chỉ đổi màu khi hover |

## Quy tắc
- Mỗi màn một nút chính (màu brand), nút phụ viền hoặc chữ.
- Màn hình có đủ 4 trạng thái: đang tải, trống, lỗi, có dữ liệu. Lỗi nói người dùng cần làm gì.
- Trạng thái bài đăng dùng đúng màu ở sơ đồ `so-do/3-vong-doi-trang-thai.png`.
- Dùng chính trên desktop (ADR-V1-15), vẫn dùng được ở bề ngang 375 px.

## Mẫu bị cấm
Gradient tím, emoji làm icon, quả cầu phát sáng, hero có hai nút, ba thẻ xếp một hàng chỉ để trang trí, đổ bóng đậm, chữ trắng trên nền nhạt.

## Reference
Sơ đồ trong `docs/so-do/` (bảng màu và cách trình bày). Reference cụ thể cho màn Soạn bài và Hàng đợi bổ sung ở B2–B3.
