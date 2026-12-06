> **Lưu trữ cho V2/V3 (06/12/2026).** Đây là thiết kế AI Ops OS bản đầy đủ trước khi thu hẹp scope. Không triển khai ở V1. Phân loại từng phần xem `../V1_SCOPE.md` mục 6.

# AI Ops OS — Danh sách tính năng

Nguồn sự thật cho tính năng (playbook nguyên tắc 17). Sửa tính năng nào thì cập nhật dòng đó trong cùng PR.

| Mã | Phase | Hành vi | Tiêu chí đúng | Test | Trạng thái |
| --- | --- | --- | --- | --- | --- |
| F-001 | 1 | Đăng nhập dashboard | Chưa đăng nhập không vào được trang nào | e2e/auth.spec | Kế hoạch |
| F-002 | 1 | Business Selector đổi context | Dữ liệu, CTA, KB đổi theo business; URL chứa slug | e2e/business-switch.spec | Kế hoạch |
| F-003 | 1 | Tách dữ liệu giữa business | User A không đọc/ghi được bản ghi B (API 404, RLS 0 dòng) | rls/*.sql, integration/tenancy.test | Kế hoạch |
| F-004 | 1 | Settings + kill-switch | Tắt business/tích hợp/agent có hiệu lực ngay; ghi audit | integration/settings.test | Kế hoạch |
| F-010 | 2 | Group DB: tạo, import CSV, duyệt, pause, blacklist | Chỉ admin duyệt; candidate không được lên lịch | integration/groups.test | Kế hoạch |
| F-011 | 2 | Campaign + content version, LOCK | Version LOCKED không sửa được kể cả bằng SQL | rls/content_lock.sql | Kế hoạch |
| F-012 | 2 | Render creative | Ảnh chứa đúng website và Zalo từ settings | unit/creative.test | Kế hoạch |
| F-013 | 2 | Lên lịch assisted posting | Tôn trọng khoảng cách tối thiểu, giới hạn ngày, chống trùng | unit/planner.test | Kế hoạch |
| F-014 | 2 | Copy content, Open group, Mark as posted | Mark 2 lần chỉ 1 event; lưu URL, giờ, group, campaign | e2e/assisted-posting.spec | Kế hoạch |
| F-015 | 2 | Tracking link riêng mỗi bài | `/r/{code}` ghi click và redirect kèm UTM | integration/tracking.test | Kế hoạch |
| F-020 | 3 | Lead + gắn nguồn | Lead từ `?t=` gắn đúng group/campaign/version | integration/attribution.test | Kế hoạch |
| F-021 | 3 | Kanban stage + doanh thu | Đổi stage ghi audit; doanh thu idempotent | integration/leads.test | Kế hoạch |
| F-022 | 3 | Funnel theo channel/group/campaign | Số khớp truy vấn SQL đối chứng | integration/funnel.test | Kế hoạch |
| F-030 | 4 | Zalo OA sales agent | Không gửi URL/SĐT/giá ngoài allowlist; handoff đúng luật | eval/sales, integration/zalo.test | Kế hoạch |
| F-031 | 4 | Hàng đợi handoff | Hội thoại handoff không nhận trả lời AI nữa | integration/handoff.test | Kế hoạch |
| F-040 | 5 | Messenger sales agent | Như F-030 cho Messenger | eval/sales, integration/meta.test | Kế hoạch |
| F-050 | 6 | Báo cáo tuần Thứ Bảy 20:00 | Số trong bài khớp JSON SQL; không gửi trùng | integration/report.test | Kế hoạch |
| F-060 | 7 | Research candidate group | Chỉ tạo candidate; không crawl Facebook | integration/research.test | Kế hoạch |
