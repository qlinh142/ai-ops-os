# AI Ops OS

V1 là **Content Publisher**: chọn một video MP4 trong kho cloud, chuẩn bị metadata (AI gợi ý, code kiểm giới hạn) và đăng lên Facebook, Instagram, Threads, YouTube, ngay hoặc theo lịch, theo dõi trạng thái từng nền tảng. V2 (Marketing Automation) và V3 (AI Business Operations) nằm trong `docs/future/`.

- Phạm vi và user flow: `docs/V1_SCOPE.md`
- Kiến trúc: `docs/ARCHITECTURE.md` · Schema: `docs/DATABASE_SCHEMA.md` · Quyết định: `docs/DECISIONS.md`
- Tính năng và trạng thái: `docs/FEATURES.md` · Kế hoạch: `docs/IMPLEMENTATION_PLAN.md`
- Quy tắc cho AI agent: `CLAUDE.md`

## Chạy trên máy (dev)

```bash
pnpm install
cp .env.example .env.local        # điền Supabase, bucket, key
DATABASE_URL=… pnpm db:migrate
pnpm dev                          # http://localhost:3000
```

Kiểm tra: `pnpm lint && pnpm typecheck && TEST_DATABASE_URL=… pnpm test && pnpm build`.

Bucket cần CORS cho phép `PUT` từ domain của app (header `Content-Type`), vì trình duyệt upload thẳng lên kho.
