> **Lưu trữ cho V2/V3 (06/12/2026).** ADR của thiết kế AI Ops OS đầy đủ (05/12/2026). Phân loại áp dụng xem `../DECISIONS.md`.

# AI Ops OS — Quyết định kỹ thuật (ADR)

## ADR-001 · Postgres (Supabase) làm nguồn sự thật
- Bối cảnh: dữ liệu nhiều quan hệ (group → post → click → lead → doanh thu), báo cáo chéo, tiền.
- Lựa chọn: Supabase Postgres + Auth + Storage, RLS bật mọi bảng.
- Đánh đổi: phụ thuộc Supabase; giảm bằng SQL chuẩn và migration trong Git.

## ADR-002 · Backend là nơi quyết định, frontend không gọi DB trực tiếp
- Mọi thao tác nghiệp vụ qua route handler trong `src/server`. RLS là lớp thứ hai.

## ADR-003 · n8n chỉ là scheduler
- n8n gọi `POST /api/jobs/*` có HMAC; không chứa logic. Có thể thay bằng Vercel Cron/Cloud Scheduler.

## ADR-004 · Hàng đợi job trong Postgres
- Bảng `jobs` + `FOR UPDATE SKIP LOCKED`; không thêm Redis/queue ở quy mô này.

## ADR-005 · Content version bất biến sau khi LOCKED
- Trigger Postgres chặn UPDATE nội dung khi `locked=true`; đổi nội dung = version mới.

## ADR-006 · Chữ quan trọng trên ảnh render bằng code
- SVG template + `sharp`; chữ (website, Zalo) lấy từ config business.

## ADR-007 · AI gateway và định tuyến model theo task trong DB
- `ai_task_routes(task, provider, model, prompt_version)`; Claude Sonnet 5.5 cho sales reply/phân loại, Opus 5.5 cho báo cáo/research, Haiku 5.5 cho phân loại rẻ; OpenAI dự phòng.

## ADR-008 · Tiền lưu số nguyên VND
- `bigint` đơn vị đồng + `currency char(3) default 'VND'`.

## ADR-009 · Tracking bằng short link nội bộ
- `/r/{code}` base62, mỗi posting task một link; redirect kèm UTM.

## Câu hỏi chờ chốt của bản đầy đủ (chưa cần cho V1)
1. Nơi chạy: Vercel + Supabase hay Cloud Run + Supabase.
2. Đã có n8n chưa.
3. Khung tuần của báo cáo (đề xuất Thứ Bảy 20:00 → Thứ Bảy 20:00, Asia/Ho_Chi_Minh).
4. Kênh nhận báo cáo: email, Telegram hay Zalo OA.
5. Khoảng cách tối thiểu giữa hai lần đăng cùng group (đề xuất 7 ngày).
6. Doanh thu nhập tay hay lấy từ hệ thống booking.
7. Research Agent không crawl Facebook; admin dán danh sách, AI tóm tắt và chấm điểm.
