# Content Publisher V1 — Kiến trúc

Phiên bản 1.0 · 06/12/2026 · Phạm vi: `V1_SCOPE.md` · Kiến trúc đầy đủ AI Ops OS cho V2/V3: `future/ARCHITECTURE-v2-v3.md`

## 1. Vấn đề

Một người có kho video, muốn đăng một video lên Facebook, Instagram, Threads, YouTube với metadata hợp từng nền tảng, đăng ngay hoặc theo lịch, và biết chắc từng nền tảng đã lên hay chưa. Ưu tiên: **không đăng trùng, không mất bài, không lộ token.**

## 2. Sơ đồ thành phần

```text
 Trình duyệt ──HTTPS──▶ Next.js (UI + API route handlers)
     │                    │
     │ upload thẳng       ├─ src/server/domain/   videos · posts · targets (state machine) · settings · audit
     │ bằng signed URL    ├─ src/server/publish/  worker: lấy target đến giờ, chạy adapter theo bước
     ▼                    ├─ src/server/platforms/{facebook,instagram,threads,youtube,fake}
 Object storage ◀─────────├─ src/server/ai/       gateway (Claude) · prompts/ · validators/
 (bucket private,         └─ src/server/auth/     phiên đăng nhập, allowlist email
  signed URL ngắn hạn)          │
     ▲                          ▼
     │ nền tảng tải video   Postgres (Supabase): nguồn sự thật, token mã hóa
     │ qua signed URL           ▲
 Meta Graph / Threads API       │ mỗi phút
 YouTube Data API          Cron của nơi deploy → POST /api/jobs/tick (HMAC)
```

**Ranh giới:**

- Frontend chỉ gọi API của app. Không giữ token, không tự quyết trạng thái.
- Chỉ backend đọc token (giải mã khi gọi adapter, không bao giờ trả về client, không ghi log).
- Mọi lời gọi nền tảng qua `src/server/platforms/<tên>`; adapter `fake` dùng cho dev, test và E2E.
- Cron chỉ là đồng hồ gọi `/api/jobs/tick`; toàn bộ logic nằm trong repo.

## 3. Luồng đăng và chống trùng

```text
tick (mỗi phút, có HMAC)
  └─ nếu settings.publishing_paused → dừng
  └─ SELECT post_targets WHERE status='scheduled' AND scheduled_at <= now()
        AND account.enabled ORDER BY scheduled_at LIMIT N FOR UPDATE SKIP LOCKED
  └─ với mỗi target:
       status → publishing, ghi publish_attempts
       adapter.validate()                      lỗi → failed (chưa gọi nền tảng)
       adapter.start/upload/waitReady()        lưu step + id trung gian sau mỗi bước
                                               lỗi → failed (chưa có bài)
       ghi publish_requested_at = now()        ◀── mốc chống trùng, commit trước khi gọi
       adapter.publish()
            ok        → lưu external_post_id → fetchResult() lấy URL → published
            nền tảng từ chối rõ ràng (4xx có mã lỗi) → failed
            timeout / mất mạng / 5xx           → needs_review
       worker sập giữa chừng:
            tick sau thấy target 'publishing' có locked_at quá 15 phút
              publish_requested_at IS NULL     → làm tiếp từ step đã lưu
              publish_requested_at NOT NULL    → adapter.lookup(); thấy bài → published,
                                                 không chắc → needs_review
```

- Không retry tự động sau mốc `publish_requested_at`. Trước mốc đó được retry có giới hạn (3 lần, giãn cách tăng dần) cho upload và poll.
- Kiểm giới hạn 24 giờ của từng nền tảng ở backend trước khi xác nhận và trước khi đăng.
- App tự giữ lịch cho cả 4 nền tảng (DECISIONS ADR-V1-04).

## 4. AI gợi ý metadata

Mức 2 theo playbook (phân tích và đề xuất): AI chỉ đề xuất, người dùng sửa và xác nhận.

- Đầu vào: brief, tên file, thời lượng, tỉ lệ khung, CTA/link và hashtag mặc định. Brief là dữ liệu, đặt trong khối đánh dấu (chống prompt injection).
- Đầu ra: JSON theo schema zod: `{youtube:{title,description,tags[]}, facebook:{caption}, instagram:{caption,hashtags[]}, threads:{text,topic_tag}}`.
- Sau AI là validator từng nền tảng (cùng validator dùng khi xác nhận đăng). AI không được tự thêm link: mọi URL trong đầu ra phải là `cta_url` đã cấu hình, nếu không thì bị gỡ và báo.
- Mỗi lần gọi ghi `ai_calls` (model, prompt version, token, chi phí, độ trễ). Timeout 60 giây. Có giới hạn số lần gọi mỗi ngày.

## 5. Bảo mật

- Đăng nhập Supabase Auth; chỉ email trong `ALLOWED_EMAILS` vào được. Mọi route API kiểm phiên.
- Key app (Meta app secret, Google client secret, Anthropic key) trong biến môi trường server. Token từng tài khoản mã hóa AES-256-GCM trong `platform_accounts.encrypted_token`.
- OAuth có tham số `state` chống CSRF; redirect URI cố định.
- Bucket video private; signed URL cho nền tảng tải về hết hạn sau 1 giờ.
- `/api/jobs/tick` chỉ nhận lời gọi có HMAC; rate limit đăng nhập.
- Log không chứa token, không chứa signed URL đầy đủ.
- V1 không thu dữ liệu cá nhân của người khác (không có lead/CRM).

## 6. Vận hành

- Môi trường: dev trên Mac (Supabase local, bucket dev, adapter fake) và production trên cloud (ADR-V1-13); mỗi nơi một project Supabase, một bucket, một bộ key. Meta App và Google Cloud Project thuộc chủ dự án (ADR-V1-11).
- Backup Supabase hằng ngày; thử khôi phục một lần trước khi dùng thật.
- Sentry cho lỗi; target `needs_review`/`failed` và token sắp hết hạn hiện nổi bật trên UI (V1 chưa gửi thông báo ra ngoài).

## 7. Cấu trúc thư mục

```text
content-publisher/
├ CLAUDE.md  ARCHITECTURE.md  DATABASE_SCHEMA.md  DECISIONS.md  FEATURES.md
├ IMPLEMENTATION_PLAN.md  TEST-PLAN.md  V1_SCOPE.md  style.md  .env.example
├ future/                                 thiết kế V2/V3, không triển khai
├ supabase/migrations/0001_v1.sql …
├ src/app/(app)/{library,compose,queue,posts/[id],accounts,settings}
├ src/app/api/{videos,posts,targets,accounts,ai,oauth/[platform],jobs/tick}
├ src/server/{auth,domain,publish,platforms,ai,storage,db}
└ tests/{unit,integration,e2e}
```

## 8. Dependency

`next`, `react`, `typescript` (strict), `tailwindcss`, `@supabase/supabase-js` + `@supabase/ssr`, `zod`, `@anthropic-ai/sdk`, `@aws-sdk/client-s3` + `@aws-sdk/s3-request-presigner` (storage S3-compatible: R2, GCS, Supabase), `googleapis` (YouTube resumable upload), `vitest`, `@playwright/test`, `eslint`, `gitleaks` trong CI. Facebook, Instagram, Threads gọi bằng `fetch` qua adapter, không thêm SDK.
