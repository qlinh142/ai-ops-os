# Kế hoạch triển khai V1 — Content Publisher

Kế hoạch cho V2/V3: `future/IMPLEMENTATION_PLAN-v2-v3.md`. Mỗi bước là một hoặc vài PR nhỏ theo vòng lặp Git của playbook. Sau mỗi bước: test, lint, typecheck, cập nhật `FEATURES.md` và tài liệu bị ảnh hưởng.

Quyết định đã chốt ngày 06/12/2026 (`V1_SCOPE.md` mục 7, `DECISIONS.md` ADR-V1-10 đến 13). **Phase 1 = B0 + B1.**

P0 của V1 (sai là đăng trùng, mất bài hoặc lộ token): chống trùng và resume của worker, mã hóa token, validator metadata, đăng nhập allowlist.

## B0 · Nền móng (0,5 ngày)
- Next.js + TS strict, ESLint, Vitest, Playwright, Supabase CLI, gitleaks; CI chặn merge khi trượt.
- `CLAUDE.md`, mẫu PR có checklist playbook mục V, `style.md` (tokens, mẫu bị cấm, reference).
- **Xong khi:** CI xanh trên PR rỗng.

## B1 · Dữ liệu + đăng nhập + kho video (1,5 ngày)
- Migration `0001_v1.sql` (8 bảng ở `DATABASE_SCHEMA.md`), allowlist email, mã hóa token (chưa có tài khoản thật).
- Upload video bằng signed URL, đọc thời lượng/kích thước ở trình duyệt, kiểm lại ở backend, thumbnail, huy hiệu tương thích.
- **Xong khi:** P-001, P-010, P-011 có test chạy thật.

## B2 · Soạn bài + validator + AI gợi ý (2 ngày)
- Validator 4 nền tảng có nguồn; màn Soạn bài với tab nền tảng, bộ đếm, lưu nháp.
- AI gateway (Claude), prompt `metadata/v1`, schema, gỡ URL lạ, log `ai_calls`, eval 20 brief mẫu.
- **Xong khi:** P-020, P-021, P-022.

## B3 · Engine đăng với adapter giả (2 ngày)
- State machine `post_targets`, tick + khóa dòng, mốc `publish_requested_at`, resume, `needs_review`, tạm dừng.
- Adapter `fake` mô phỏng: thành công, lỗi trước đăng, timeout sau đăng, sập giữa chừng.
- Màn Hàng đợi và Chi tiết bài.
- **Xong khi:** P-030 đến P-034, P-050 xanh bằng adapter giả, gồm bài kiểm chứng "hai worker cùng lúc chỉ một bài" và "sập sau mốc thì không đăng lại".

## B4 · YouTube (1,5 ngày)
- OAuth Google (project thuộc chủ dự án, consent screen ở Production), resumable upload, chọn public/unlisted/private, đọc lại `privacyStatus` sau upload. Không làm audit ở V1.
- **Xong khi:** đăng được lên kênh test ở cả 3 chế độ riêng tư. P-040 (phần YouTube), P-044.

## B5 · Facebook + Instagram (2,5 ngày)
- Meta app, OAuth, chọn Page và IG gắn với Page, làm mới token.
- Facebook Reels + video Page; Instagram Reels (container → poll → publish). Dịch mã lỗi Graph sang tiếng Việt.
- **Xong khi:** P-041, P-042 đăng thử thành công lên tài khoản test.

## B6 · Threads (1 ngày)
- OAuth Threads, long-lived token, container video → publish → lấy permalink.
- **Xong khi:** P-043.

## B7 · Nghiệm thu V1 (1 ngày)
- E2E luồng chính bằng adapter giả; kiểm tay trên 4 tài khoản thật bằng một video dọc ngắn và một video ngang dài.
- Bài kiểm chứng playbook mục VII áp cho V1: quét secret, khôi phục backup, worker sập, gửi xác nhận đăng 10 lần.
- Review độc lập (một phiên AI khác + anh duyệt phần token và worker).
- **Xong khi:** tất cả dòng V1 trong `FEATURES.md` ở trạng thái Xong, kèm kết quả chạy thật.

Tổng ước lượng: khoảng 12 ngày làm việc, chưa tính thời gian chờ Meta/Google duyệt.

## Việc anh cần chuẩn bị
- Tạo repo private `ai-ops-os` trên GitHub và cho Claude quyền truy cập (session hiện tại không tự tạo repo được).
- Meta Business Portfolio và Google Cloud Project dưới tài khoản chủ dự án (ADR-V1-11).
- Bucket cloud (đề xuất Cloudflare R2), project Supabase, tài khoản Vercel hoặc GCP.
- Quyền admin Facebook Page, tài khoản Instagram chuyên nghiệp gắn Page, tài khoản Threads, kênh YouTube (nên có thêm bộ tài khoản test).
- Tài khoản Meta for Developers và Google Cloud (hoặc cho phép tôi hướng dẫn tạo).
