> **Lưu trữ cho V2/V3 (06/12/2026).** Đây là thiết kế AI Ops OS bản đầy đủ trước khi thu hẹp scope. Không triển khai ở V1. Phân loại từng phần xem `../V1_SCOPE.md` mục 6.

# AI Ops OS — Kiến trúc

Phiên bản 0.1 · 05/12/2026 · Nguồn yêu cầu: `SPEC.md` (Claude Handoff AI Ops OS) · Cơ sở kỹ thuật: AI App Engineering Playbook 1.4

## 1. Vấn đề và phạm vi

Một người (hoặc team nhỏ) vận hành nhiều business từ một nơi: tìm kênh phân phối, đăng nội dung đã duyệt, tư vấn khách, theo dõi lead đến doanh thu, và nhận báo cáo tuần bằng số thật. Business đầu tiên là **Viral ID VN** (booking KOL/KOC), thứ hai là **Phòng chờ sân bay** (lounge, fast track, meet & assist).

Không làm: bot giả người dùng để đăng Facebook Group, né anti-spam, vượt captcha/checkpoint, auto-DM bằng tài khoản cá nhân. Facebook Group mặc định là **assisted posting** (người đăng, hệ thống điều phối và ghi nhận).

## 2. Sơ đồ thành phần

```text
                 ┌──────────────────────────────────────────────┐
  Admin/Operator │  Next.js (App Router) — Control Center UI    │  không giữ secret,
  (trình duyệt)  │  chỉ gọi API của chính app                   │  không tự quyết quyền
                 └───────────────┬──────────────────────────────┘
                                 │ HTTPS, session Supabase Auth
┌────────────────────────────────▼─────────────────────────────────────────────┐
│ BACKEND (Next.js route handlers + src/server/*) — nơi DUY NHẤT quyết định    │
│ quyền, trạng thái, số liệu, CTA, URL, số điện thoại                          │
│                                                                              │
│  domain services            integration adapters        AI gateway           │
│  ├ business / config        ├ zalo-oa                   ├ provider: anthropic│
│  ├ groups                   ├ meta-messenger            ├ provider: openai   │
│  ├ campaigns / versions     ├ notifier (email/telegram) ├ prompt registry    │
│  ├ posting-queue            ├ storage (Supabase)        ├ output validator   │
│  ├ tracking / events        └ (meta-publish: chỉ khi    └ cost + trace log   │
│  ├ leads / conversations       có quyền chính thức)                          │
│  ├ sales-agent (orchestrator)                                                │
│  ├ reports (SQL metrics → AI viết diễn giải)                                 │
│  └ audit (append-only)                                                       │
│                                                                              │
│  public endpoints: /r/{code} (tracking redirect) · /api/webhooks/{zalo,meta} │
│                    · /api/jobs/* (chỉ nhận lời gọi có HMAC từ scheduler)      │
└───────┬──────────────────────────┬─────────────────────────┬─────────────────┘
        │                          │                         │
┌───────▼────────┐        ┌────────▼────────┐       ┌────────▼─────────┐
│ Supabase       │        │ n8n             │       │ Dịch vụ ngoài    │
│ Postgres + RLS │        │ CHỈ cron + nhịp │       │ Zalo OA API      │
│ Auth, Storage  │        │ gọi /api/jobs/* │       │ Meta Graph API   │
│ (nguồn sự thật)│        │ không có logic  │       │ Anthropic/OpenAI │
└────────────────┘        │ nghiệp vụ       │       └──────────────────┘
                          └─────────────────┘
```

**Quy tắc ranh giới:**

- Frontend không bao giờ đọc/ghi Supabase trực tiếp cho dữ liệu nghiệp vụ; mọi thao tác qua backend. RLS vẫn bật cho mọi bảng làm lớp phòng thủ thứ hai (playbook mục 3, "Database").
- Backend dùng client Supabase **theo user** (JWT người gọi, chịu RLS) cho request của người dùng. Service role chỉ dùng trong job và webhook, qua một hàm `withSystemActor(businessId, reason)` luôn ghi audit.
- n8n chỉ là đồng hồ và đường ống: gọi `POST /api/jobs/<tên>` kèm chữ ký HMAC. Toàn bộ logic (chọn group, tính metric, gọi AI) nằm trong backend để test được và không phụ thuộc n8n (spec mục 3, "Workflow").
- Mọi tích hợp ngoài nằm sau một interface trong `src/server/integrations/<tên>/`, có bản giả (fake) cho test và môi trường dev.

## 3. Multi-business (multi-tenant)

- Mọi bảng dữ liệu thuộc một business có cột `business_id NOT NULL`.
- Quyền: bảng `business_members(user_id, business_id, role)`; vai trò `owner`, `admin`, `operator`, `viewer`. Một người có thể ở nhiều business với vai trò khác nhau.
- **Business Selector** trên UI chỉ chọn context hiển thị; backend luôn kiểm lại `business_id` của từng bản ghi với membership của người gọi (playbook: lỗi "sở hữu" phổ biến hơn lỗi vai trò). Truy cập chéo business trả 404.
- Config riêng mỗi business nằm trong DB (`businesses`, `business_settings`, KB, campaign, group DB, sales rules). Code core không chứa chữ "Viral ID" hay số Zalo nào; seed data mới chứa.

| Thao tác | owner | admin | operator | viewer |
| --- | --- | --- | --- | --- |
| Xem dashboard, báo cáo | ✓ | ✓ | ✓ | ✓ |
| Đánh dấu đã đăng, cập nhật lead, nhận handoff | ✓ | ✓ | ✓ | |
| Duyệt group, tạo/duyệt/khóa content version, sửa KB | ✓ | ✓ | | |
| Sửa config business, credentials, kill-switch, thành viên | ✓ | | | |

## 4. Luồng chính và nơi kiểm quyền

### 4.1 Assisted posting (MVP Phase 2)

```text
cron 07:00 (n8n) → POST /api/jobs/plan-postings (HMAC)
  → backend: với mỗi business đang bật + campaign active có version LOCKED
     → chọn group status=active, đủ khoảng cách tối thiểu kể từ lần đăng trước,
       allow_promo=true, chưa có task cùng (group, version) đang mở
     → tạo posting_queue(status=ready, mode=assisted) + tracking_link riêng
Operator mở trang Posting Queue
  → Copy content (body đã chèn tracking URL) → Open group (URL lưu sẵn)
  → tự đăng → Mark as posted (+ post URL)  ── kiểm: role ≥ operator, cùng business,
                                              trạng thái ready→posted hợp lệ,
                                              idempotency key
  → event post_published + audit log
```

### 4.2 Tracking → Lead

```text
Người xem bấm link https://<app>/r/AbC12x
  → backend tra tracking_links → ghi event link_clicked (ẩn IP thành hash, lọc bot)
  → redirect 302 tới landing_url của business kèm utm_* và ?t=AbC12x
Khách để lại thông tin / nhắn Zalo OA kèm mã t
  → lead.source_* lấy từ tracking_link (không lấy từ text tự khai)
```

### 4.3 Sales agent (Zalo OA / Messenger, Phase 4–5)

```text
webhook → xác minh chữ ký → chống trùng theo external message id → 200 ngay
  → job xử lý: tìm/tạo conversation + lead
  → kiểm kill-switch (business, integration, sales_agent)
  → AI gateway: phân loại intent + soạn trả lời (structured output, KB đã lọc)
  → output validator: schema, mọi URL/số điện thoại/giá phải khớp config hoặc
     bảng giá; ngoài KB / confidence thấp / khiếu nại / pháp lý / deal đặc biệt
     → human_handoff, không gửi câu trả lời AI
  → adapter gửi tin → event ai_replied, cập nhật qualification
```

### 4.4 Weekly report (Phase 6)

```text
cron Thứ Bảy 20:00 Asia/Ho_Chi_Minh → /api/jobs/weekly-report
  → SQL function report_weekly_metrics(business_id, from, to) trả JSON số liệu
  → AI gateway (Claude) chỉ nhận JSON đó, viết phân tích + đề xuất
  → validator: mọi con số trong bài phải xuất hiện trong JSON đầu vào
  → lưu reports + gửi qua notifier đã cấu hình
```

## 5. Hệ thống AI

Áp bảng 4 mức kiểm soát của playbook (mục 6):

| Việc AI làm | Mức | Kiểm soát |
| --- | --- | --- |
| Research candidate group, tóm tắt nội quy | 2 Đề xuất | Chỉ tạo `status=candidate`; admin duyệt mới thành `approved` |
| Phân loại intent, tóm tắt hội thoại, gợi ý stage lead | 2 Đề xuất | Lưu kèm confidence; không ghi đè stage do người đặt |
| Soạn draft content version mới | 3 Chuẩn bị | Chỉ tạo `draft`; không chạm version LOCKED |
| Trả lời khách trên Zalo OA / Messenger | 4 Thực hiện (gửi ra ngoài) | Validator cứng, allowlist URL/SĐT, bảng giá, handoff rules, rate limit mỗi hội thoại, kill-switch, audit `actor=agent` |
| Viết báo cáo tuần | 2 | Số liệu từ SQL; kiểm số trong bài khớp JSON |
| Không được làm | — | Sửa version LOCKED, đổi config/CTA/website/SĐT, tạo khuyến mãi, đổi quyền, ghi audit, post vào group |

**AI gateway** (`src/server/ai/`): một interface `generate({task, promptVersion, input, schema})`; provider chọn theo task trong `ai_task_routes` (DB) để đổi model không cần deploy. Mỗi lần gọi: timeout, retry có giới hạn, ghi `ai_calls` (task, model, prompt version, token, chi phí, độ trễ, trace id; không lưu secret). Prompt lưu trong repo `src/server/ai/prompts/<task>/v<N>.md` và có eval dataset.

**Chống prompt injection:** tin nhắn khách, nội dung web, nội quy group là dữ liệu, đặt trong khối có đánh dấu; model không có tool nào ghi DB trực tiếp. Hành động duy nhất của sales agent là trả về JSON; backend quyết định gửi gì.

## 6. Creative rendering

- Ảnh = nền (template hoặc ảnh AI tạo, không chứa chữ quan trọng) + lớp chữ render bằng code: SVG dựng từ template, chữ lấy từ `business_settings` (website, Zalo) và content version, rồi rasterize bằng `sharp` (resvg). Font nhúng sẵn (Be Vietnam Pro, hỗ trợ dấu tiếng Việt).
- Creative có hash nội dung; render lại cùng input cho cùng file. Lưu ở Supabase Storage bucket private, phục vụ qua signed URL.
- Test: SVG đầu ra chứa đúng chuỗi `viral.id.vn` và `Zalo: 0973148084` lấy từ config; snapshot ảnh để bắt thay đổi layout.

## 7. Độ tin cậy

- Timeout cho mọi lời gọi ra ngoài (AI 60 s, API nhắn tin 10 s).
- Webhook: xác minh chữ ký, trả 200 nhanh, xử lý qua bảng `jobs` (Postgres, `FOR UPDATE SKIP LOCKED`), chống trùng bằng unique `(integration, external_event_id)`.
- State machine cho `content_versions`, `posting_queue`, `leads`, `conversations`; backend từ chối bước chuyển sai (409).
- Idempotency key cho các thao tác ghi quan trọng từ UI (mark posted, đổi stage, ghi doanh thu, lock version).
- Môi trường: dev, staging, production tách project Supabase và bộ key riêng; dev dùng adapter fake cho Zalo/Meta.
- Backup: Supabase backup hằng ngày (PITR nếu gói cho phép) cộng bản `pg_dump` hằng tuần ra nơi khác; thử khôi phục vào staging mỗi tháng và ghi ngày thử gần nhất.
- Theo dõi: log có cấu trúc kèm trace id, Sentry, cảnh báo ngân sách AI theo ngày (`AI_DAILY_BUDGET_USD`).
- Kill-switch trong DB: `businesses.enabled`, `integration_settings.enabled`, `business_settings.sales_agent_enabled`; đổi có hiệu lực ngay, không cần deploy.

## 8. Bảo mật và quyền riêng tư

- Secrets: chỉ ở biến môi trường server (Vercel/Cloud Run secret). Token Zalo/Meta theo từng business lưu mã hóa trong `integration_credentials` (pgsodium/Vault của Supabase hoặc mã hóa AES-GCM bằng key môi trường), không bao giờ trả về frontend.
- Rate limit cho `/r/*`, webhook, và đăng nhập.
- Audit log append-only cho: đổi version/campaign, đổi config, mark posted, đổi lead stage, handoff, đổi credentials, bật/tắt kill-switch.
- Dữ liệu lead (tên, SĐT, email) là dữ liệu cá nhân theo Luật Bảo vệ dữ liệu cá nhân 91/2025/QH15: chỉ thu cái cần cho tư vấn, có thông báo mục đích ở landing page / tin nhắn đầu, có thời hạn lưu và chức năng xóa/ẩn danh theo yêu cầu. Cần tra văn bản gốc trước khi chạy thật (playbook mục 9).
- Log không chứa token, không chứa nội dung tin nhắn đầy đủ ở mức info.

## 9. Cấu trúc thư mục dự kiến

```text
ai-ops-os/
├ CLAUDE.md  ARCHITECTURE.md  DATABASE_SCHEMA.md  DECISIONS.md
├ IMPLEMENTATION_PLAN.md  FEATURES.md  TEST-PLAN.md  style.md (Phase 1)
├ .env.example
├ supabase/
│  ├ migrations/0001_core.sql …        (đánh số, chạy theo thứ tự)
│  ├ seed/viral-id.sql, phong-cho.sql   (config business, không nằm trong code)
│  └ tests/rls/*.sql                    (pgTAP: test chéo business)
├ src/
│  ├ app/(dashboard)/[businessSlug]/{overview,groups,campaigns,queue,
│  │                                 conversations,leads,reports,settings}
│  ├ app/r/[code]/route.ts               (tracking redirect)
│  ├ app/api/webhooks/{zalo,meta}/route.ts
│  ├ app/api/jobs/[job]/route.ts
│  ├ server/
│  │  ├ auth/        (session, requireRole, withSystemActor)
│  │  ├ domain/      (business, groups, campaigns, posting, tracking, leads,
│  │  │               conversations, sales-agent, reports, audit) — mỗi thư mục
│  │  │               có service.ts, state.ts (state machine), schema.ts (zod)
│  │  ├ integrations/{zalo-oa,meta,notifier,storage}/  (interface + real + fake)
│  │  ├ ai/          (gateway, providers/, prompts/, validators/, evals/)
│  │  ├ creative/    (svg templates, render.ts)
│  │  └ db/          (client theo user, client hệ thống, generated types)
│  └ components/     (shadcn/ui đã chỉnh theo style.md)
├ tests/{unit,integration,e2e}/
└ n8n/workflows/*.json                   (chỉ cron gọi /api/jobs)
```

## 10. Dependency dự kiến

| Mục đích | Gói | Ghi chú |
| --- | --- | --- |
| Web + API | `next`, `react`, `typescript` (strict) | App Router, route handlers |
| UI | `tailwindcss`, shadcn/ui, `recharts` | Component có sẵn, chỉnh theo `style.md` |
| DB/Auth | `@supabase/supabase-js`, `@supabase/ssr`, Supabase CLI | Migration SQL, generated types |
| Validation | `zod` | Mọi ranh giới: request, webhook, đầu ra AI |
| AI | `@anthropic-ai/sdk`, `openai` | Chỉ dùng trong `src/server/ai/providers` |
| Creative | `sharp` | Rasterize SVG; font nhúng |
| Test | `vitest`, `@playwright/test`, pgTAP (Supabase) | Unit/integration/E2E/RLS |
| Lint | `eslint`, `prettier`, `gitleaks` (CI) | Quét secret mỗi push |

Phiên bản cụ thể chốt ở Phase 1 theo bản ổn định mới nhất lúc cài.
