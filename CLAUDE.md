# CLAUDE.md — Content Publisher (V1 của AI Ops OS)

Đọc trước mọi việc (trong `docs/`): `PRODUCT_SPEC.md` (tính năng nào đã chốt), `V1_SCOPE.md`, `ARCHITECTURE.md`, `DATABASE_SCHEMA.md`, `DECISIONS.md`, `FEATURES.md`, `TEST-PLAN.md`, `style.md` (khi làm UI). Cơ sở kỹ thuật: AI App Engineering Playbook bản mới nhất. Thư mục `docs/future/` là thiết kế V2/V3: **không triển khai** trừ khi được yêu cầu rõ.

## Luật bắt buộc
1. Chỉ làm phạm vi V1: kho video, soạn metadata, đăng Facebook/Instagram/Threads/YouTube, lịch, trạng thái. Không thêm CRM, campaign, analytics, multi-business.
2. Mọi lời gọi nền tảng qua `src/server/platforms/<tên>`; AI chỉ qua `src/server/ai/`.
3. Không retry tự động khi `publish_requested_at` đã có giá trị. Lỗi không rõ sau mốc này → `needs_review`.
4. Bước chuyển trạng thái chỉ qua `src/server/domain/targets/state.ts`.
5. Token: chỉ giải mã trong adapter, không trả về client, không log. Key app chỉ trong biến môi trường server.
6. Luật metadata nằm trong validator có link nguồn; AI không được thêm URL ngoài `cta_url`.
7. Không đăng lên tài khoản thật trong test; test dùng adapter `fake`.
8. Không xóa hoặc đổi hành vi ngoài phạm vi yêu cầu; PR có mục "Hành vi bị thay đổi hoặc bỏ đi".
9. Dừng và hỏi nếu định: xóa bảng, sửa migration đã chạy, nới RLS, đụng `audit_log`, đổi logic chống trùng.

## Vùng cần người duyệt
`supabase/migrations/**`, `src/server/auth/**`, `src/server/publish/**`, `src/server/platforms/**`, `src/server/domain/targets/state.ts`, mã hóa token.

## Lệnh
```bash
pnpm install
pnpm dev                       # http://localhost:3000 (cần .env.local, xem .env.example)
pnpm lint && pnpm typecheck
TEST_DATABASE_URL=postgres://… pnpm test   # unit + integration; DB test bị xóa sạch mỗi lần chạy
DATABASE_URL=postgres://… pnpm db:migrate  # chạy supabase/migrations/*.sql chưa chạy
pnpm build
```
Không có `TEST_DATABASE_URL` thì test integration tự bỏ qua; CI luôn chạy với Postgres 16.

## Cấu trúc
- `src/server/` chỉ chạy phía server (`import "server-only"` ở file đụng env, DB, cookie).
- Dữ liệu đi qua `pg` trực tiếp (`src/server/db/pool.ts`); Supabase chỉ dùng cho Auth (ADR-V1-14).
- Giới hạn nền tảng chỉ nằm ở `src/server/platforms/limits.ts`, mỗi giá trị trỏ về bảng ADR-V1-08.

## Checklist mỗi PR (playbook mục V)
- [ ] Đúng tiêu chí nghiệm thu, không thêm ngoài phạm vi V1
- [ ] Không phá ranh giới module, không thêm phụ thuộc thừa
- [ ] Đầu vào được kiểm (zod), xử lý trùng và lỗi ghi
- [ ] Kiểm phiên đăng nhập; không lộ token hay secret
- [ ] State machine và validator có test
- [ ] Timeout, retry trước mốc đăng, không retry sau mốc
- [ ] Test kèm kết quả chạy thật
- [ ] UI đủ 4 trạng thái, dùng được trên điện thoại, khớp `style.md`
- [ ] Log phù hợp, không log dữ liệu nhạy cảm, có cách rollback
- [ ] Cập nhật tài liệu bị ảnh hưởng, ghi hạn chế còn lại
