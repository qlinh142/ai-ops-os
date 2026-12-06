> **Lưu trữ cho V2/V3 (06/12/2026).** Đây là thiết kế AI Ops OS bản đầy đủ trước khi thu hẹp scope. Không triển khai ở V1. Phân loại từng phần xem `../V1_SCOPE.md` mục 6.

# AI Ops OS — Kế hoạch triển khai

Mỗi phase là một hoặc vài pull request nhỏ, theo vòng lặp Git của playbook (branch → việc nhỏ có tiêu chí xong → test thật → PR → CI xanh + review độc lập → merge). Sau mỗi phase: chạy test, lint, typecheck, cập nhật tài liệu, ghi phần đã xong và còn thiếu vào `FEATURES.md`.

Ưu tiên P0 (sai là mất tiền, mất dữ liệu, lộ dữ liệu, hoặc gửi sai thông tin ra ngoài): tách business (RLS + kiểm sở hữu), version LOCKED bất biến, audit append-only, secrets server-side, validator đầu ra sales agent, số liệu báo cáo tính bằng SQL.

## Phase 0 · Nền móng repo (0,5 ngày)
- Next.js + TS strict, ESLint, Prettier, Vitest, Playwright, Supabase CLI, gitleaks.
- CI: lint, typecheck, unit, RLS test (Supabase local), build; chặn merge khi trượt.
- `CLAUDE.md`, mẫu PR có checklist playbook mục V và mục "Hành vi bị thay đổi hoặc bỏ đi".
- **Xong khi:** CI xanh trên PR rỗng; gitleaks chạy.

## Phase 1 · Core Control Center (2–3 ngày)
- Migration `0001_core`: businesses, business_members, business_settings, integration_settings, integration_credentials, audit_log, events, idempotency_keys, jobs; hàm `is_member`, `audit_write`.
- Auth (Supabase Auth, email magic link hoặc Google), middleware bảo vệ dashboard.
- `requireRole(businessId, role)`, `withSystemActor`, client DB theo user.
- Shell dashboard, Business Selector, trang Settings (config business, kill-switch, thành viên), `style.md`.
- Seed hai business: Viral ID VN, Phòng chờ sân bay.
- **Xong khi:** tạo 2 business, chuyển context độc lập; test A không đọc/ghi được dữ liệu B (API + RLS); đổi settings ghi audit.

## Phase 2 · Group DB + Campaign + Assisted Posting (MVP dùng được đầu tiên, 4–5 ngày)
- Groups: CRUD, import CSV, duyệt/pause/blacklist, mở group.
- Campaign + content version: draft → pending → approved → locked; trigger bất biến; rollback = chọn version cũ đã locked làm active.
- Creative: template SVG + `sharp`, chữ từ settings; preview; lưu Storage private.
- Posting queue: job `plan-postings` (luật khoảng cách, giới hạn ngày, chống trùng, allow_promo), trang Today/Upcoming/Posted/Skipped, Copy content, Open group, Mark as posted (+ URL), Skip có lý do.
- Tracking link tạo cùng task (cần cho nội dung copy), redirect `/r/{code}` ghi click.
- **Xong khi:** DoD spec mục 13 bước 1–12 chạy được end-to-end trên staging; test: không sửa được version LOCKED (kể cả gọi SQL trực tiếp), ảnh chứa đúng website/Zalo, mark posted 2 lần chỉ một event.

## Phase 2b · Đăng qua API cho kênh sở hữu (tùy chọn, 3–4 ngày, cần token Page/IG/TikTok/YouTube)
- Adapter đăng cho Facebook Page, Instagram, TikTok, YouTube theo ADR-010; `posting_queue.mode=api` chỉ cho kênh sở hữu, Facebook Group vẫn assisted.
- Trạng thái thêm `inprogress`; lỗi giữa chừng không tự retry, chờ operator kiểm.
- **Xong khi:** đăng thử thành công lên tài khoản test từng nền tảng; gọi lại cùng task không tạo bài thứ hai.

## Phase 3 · CRM + Attribution (3 ngày)
- Leads (tạo tay + form landing đơn giản nhận `?t=`), Kanban stage, revenue_entries, lý do mất.
- View funnel theo channel/group/campaign/version; trang Overview với số thật.
- **Xong khi:** DoD bước 13–14; test: lead gắn đúng nguồn từ tracking code; đổi stage ghi audit; tổng doanh thu khớp SQL.

## Phase 4 · Zalo OA Sales Agent (4–5 ngày, cần credentials Zalo OA)
- Adapter Zalo OA (thật + fake), webhook có xác minh chữ ký và chống trùng, jobs xử lý.
- KB versioned + price_rules; AI gateway, prompt `sales_reply/v1`, schema đầu ra, validator (allowlist URL/SĐT, giá chỉ từ price_rules, luật handoff).
- Trang Conversations + hàng đợi handoff; nhân viên trả lời tay qua adapter.
- Eval dataset ≥ 50 hội thoại mẫu mỗi business (gồm câu hỏi giá, ngoài KB, khiếu nại, prompt injection); chạy trước mỗi lần đổi prompt/model.
- **Xong khi:** eval đạt ngưỡng đã chốt; 0 câu trả lời chứa URL/SĐT/giá ngoài allowlist trong eval; kill-switch tắt agent trong ≤ 1 phút không deploy.
- **Cần kiểm tra trước khi làm:** API Zalo OA hiện hành (cách ký webhook, giới hạn gửi tin, gói OA cần thiết), tra tài liệu chính thức lúc bắt đầu phase.

## Phase 5 · Facebook Messenger Sales Agent (2–3 ngày, cần Page + app Meta đã duyệt quyền)
- Adapter Meta (X-Hub-Signature-256), dùng lại orchestrator Phase 4.
- **Xong khi:** như Phase 4 cho kênh Messenger; tuân chính sách nhắn tin của Meta (cửa sổ phản hồi) theo tài liệu hiện hành.

## Phase 6 · Weekly Report (2 ngày)
- `report_weekly_metrics` + test SQL; job Thứ Bảy 20:00 Asia/Ho_Chi_Minh; prompt `weekly_report/v1`; validator số liệu; notifier; trang Reports (lưu trữ, so sánh kênh, xếp hạng group/campaign).
- **Xong khi:** DoD bước 15; mọi con số trong bài viết xuất hiện trong JSON metrics; chạy lại cùng kỳ không gửi trùng.

## Phase 7 · Research Agent (2–3 ngày)
- Bộ keyword theo business; admin dán danh sách/kết quả tìm kiếm; AI tóm tắt audience, nội quy, chấm điểm; tạo `candidate`; admin duyệt.
- Không crawl Facebook, không đăng nhập tài khoản để quét.

## Phase 8 · Optimization Agent (sau ≥ 4 tuần dữ liệu thật)
- Đề xuất tăng/giảm ưu tiên group, giữ/đổi version, kênh/khung giờ hiệu quả; chỉ là đề xuất có lý do và số liệu, admin bấm áp dụng.

## Việc người duyệt cần cung cấp
- Trả lời mục "Chờ chốt" trong `DECISIONS.md`.
- Tài khoản Supabase và nơi deploy (Vercel hoặc GCP).
- Trước Phase 4–5: quyền admin Zalo OA, Facebook Page, app Meta; nội dung KB và bảng giá cho từng business.
- Content V1 đã duyệt của Viral ID và ảnh nền/brand asset.
