# Kế hoạch triển khai v0.0 — phần mềm PC

Phiên bản 2.0 · 06/12/2026 · Mô hình B. Kế hoạch server cũ: `future/v1-server/`. Kế hoạch V2/V3: `future/IMPLEMENTATION_PLAN-v2-v3.md`.

Mỗi bước là một hoặc vài PR nhỏ theo vòng lặp Git của playbook. Sau mỗi bước: `cargo test`, lint, typecheck, cập nhật `FEATURES.md` và tài liệu bị ảnh hưởng.

**Giả định:** Windows 10/11; khóa bí mật Meta ở hàm đổi mã (ADR-B-08). Chủ dự án đổi lựa chọn thì sửa kế hoạch trước khi làm bước bị ảnh hưởng (D4 trở đi).

P0 của v0.0 (sai là đăng trùng, mất bài hoặc lộ token): chống trùng và làm tiếp sau khi tắt đột ngột, token chỉ ở Credential Manager, validator metadata, khóa bí mật Meta không nằm trong bộ cài, cập nhật ký số.

## D0 · Khung phần mềm (xong phần code 06/12, chờ CI Windows)
- Workspace Cargo (`core`, `src-tauri`), Vite + React + TS strict + Tailwind, ESLint, Vitest, `shared/platform-limits.json`.
- CI: Linux chạy lint, typecheck, `cargo test`, `cargo clippy`, gitleaks; Windows build bộ cài.
- **Xong khi:** CI xanh; bộ cài Windows mở được cửa sổ trống.

## D1 · Lõi dữ liệu + kho video trong thư mục (xong phần code 06/12)
- Migration SQLite, state machine `post_targets` bằng Rust (chuyển từ bản TypeScript), giới hạn và tương thích từng nền tảng.
- Chọn thư mục, quét MP4 (độ sâu 5, tối đa 3.000 file), đọc thời lượng và khung hình, huy hiệu tương thích, tìm theo tên, tự thấy video mới.
- **Xong khi:** P-010, P-011, D-101 có test chạy thật.

## D2 · Vỏ phần mềm: khay, tự chạy, một phiên, sao lưu, Windows Hello (xong phần code 06/12)
- **Xong khi:** D-102 đến D-104, P-001. Chặn ngủ (D-105) dời sang D4 vì cần biết lịch bài.

## D3 · Soạn bài + validator + AI gợi ý (2 ngày)
- **Xong khi:** P-020, P-021, P-022.

## D4 · Engine đăng với adapter giả (2 ngày)
- Scheduler, mốc `publish_requested_at`, làm tiếp sau khi tắt đột ngột, `needs_review`, tạm dừng, bài quá hạn hỏi người dùng. Màn Hàng đợi, Chi tiết bài.
- **Xong khi:** P-030 đến P-034, P-050, D-106 xanh bằng adapter giả, gồm bài "hai vòng lặp cùng lúc chỉ một bài" và "tắt sau mốc thì không đăng lại".

## D5 · YouTube (1,5 ngày)
- OAuth ứng dụng cài trên máy (PKCE, loopback), resumable upload từ file, 3 chế độ riêng tư.

## D6 · Hàm đổi mã Meta + Facebook + Instagram (3 ngày)
- Hàm đổi mã (Cloudflare Worker hoặc Cloud Run function), mã hóa token bằng khóa tạm, không lưu gì. Facebook Reels/video Page tải thẳng từ file; Instagram Reels.

## D7 · Threads + kho cloud (1,5 ngày)
- Kho S3-compatible, link ký 1 giờ, tự xóa sau N ngày (P-013); Threads container video.

## D8 · Cập nhật tự động + phát hành nội bộ (1 ngày)
- Khóa ký minisign, `latest.json`, nút "Kiểm tra cập nhật", nơi phát hành công khai (ADR-B-06).

## D9 · Nghiệm thu v0.0 (1 ngày)
- E2E bằng adapter giả, kiểm tay trên 4 tài khoản thật, bài kiểm chứng playbook mục VII, review độc lập.
- **Xong khi:** mọi dòng v0.0 trong `FEATURES.md` ở trạng thái Xong kèm kết quả chạy thật.

Tổng ước lượng: khoảng 15 ngày làm việc, chưa tính thời gian chờ Meta/Google.

## Việc chủ dự án cần chuẩn bị
- Repo private `ai-ops-os` trên GitHub và cấp quyền cho Claude.
- Meta App và Google Cloud Project dưới tài khoản chủ dự án; thêm nhân viên làm tester.
- Tài khoản cloud cho hàm đổi mã (đề xuất Cloudflare, gói miễn phí) và kho video cho Threads.
- Bộ tài khoản test cho 4 nền tảng.
