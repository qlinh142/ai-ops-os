> **Lưu trữ cho V2/V3 (06/12/2026).** Đây là thiết kế AI Ops OS bản đầy đủ trước khi thu hẹp scope. Không triển khai ở V1. Phân loại từng phần xem `../V1_SCOPE.md` mục 6.

# AI Ops OS — Database schema

Postgres (Supabase). Quy ước chung:

- Khóa chính `id uuid default gen_random_uuid()`; thời gian `timestamptz`, lưu UTC, hiển thị Asia/Ho_Chi_Minh.
- Mọi bảng thuộc business có `business_id uuid not null references businesses(id)` và index bắt đầu bằng `business_id`.
- Tiền: `bigint` (đồng) + `currency char(3) not null default 'VND'`.
- Soft delete cho bảng quan trọng: `deleted_at`, `deleted_by`; truy vấn đọc đi qua view `*_active` hoặc hàm dùng chung, không tự nhớ lọc.
- Trạng thái là `text` + `check` (dễ migration hơn enum); bước chuyển hợp lệ kiểm ở `src/server/domain/*/state.ts` và có trigger phòng thủ cho chỗ quan trọng.
- RLS bật cho mọi bảng. Chính sách chuẩn: `is_member(business_id, min_role)` (hàm `security definer` đọc `business_members`).

## 1. Tenant, người dùng, cấu hình

```sql
businesses (
  id, slug text unique, name text, brand_name text,
  enabled boolean default true,            -- kill-switch cả business
  timezone text default 'Asia/Ho_Chi_Minh',
  created_at, updated_at
)

business_members (
  business_id, user_id uuid references auth.users,
  role text check (role in ('owner','admin','operator','viewer')),
  created_at,
  primary key (business_id, user_id)
)

business_settings (                        -- 1 dòng / business, mọi CTA lấy từ đây
  business_id primary key,
  website_url text not null,               -- vd https://viral.id.vn
  website_display text not null,           -- vd viral.id.vn (in lên ảnh)
  zalo_contact text not null,              -- vd 0973148084
  primary_offer text, cta_text text, brand_voice text,
  landing_url text not null,               -- đích của tracking link
  allowed_reply_domains text[] not null,   -- allowlist URL AI được nhắc tới
  allowed_reply_phones text[] not null,    -- allowlist SĐT AI được nhắc tới
  min_days_between_group_posts int default 7,
  daily_posting_limit int default 10,
  sales_agent_enabled boolean default false,
  report_channel text, report_target text,
  active_campaign_id uuid, active_kb_version_id uuid,
  updated_at, updated_by
)

integration_settings (
  id, business_id, integration text check (integration in ('zalo_oa','meta_page','notifier')),
  external_account_id text,                -- zalo_oa_id, facebook_page_id
  enabled boolean default false,           -- kill-switch từng tích hợp
  unique (business_id, integration)
)

integration_credentials (                  -- chỉ service role đọc; không có policy cho user
  integration_setting_id primary key,
  encrypted_payload bytea not null, key_version int not null,
  rotated_at, rotated_by
)
```

## 2. Group database (Module B)

```sql
groups (
  id, business_id, platform text check (platform in ('facebook_group','facebook_page','zalo_community','forum','other')),
  name text, url text, category text,
  member_count_estimate int, target_audience text, posting_rules text,
  allow_promo boolean,                      -- null = chưa rõ → không được lên lịch
  priority_score int check (priority_score between 0 and 100),
  status text check (status in ('candidate','approved','active','paused','blacklist')),
  source text check (source in ('manual','import','research_agent')),
  last_checked_at, last_posted_at, notes,
  created_at, created_by, updated_at, deleted_at, deleted_by,
  unique (business_id, url)
)
```

Chỉ số hiệu suất (posts, clicks, conversations, leads, qualified, won, revenue) **không lưu thành cột** để tránh hai nguồn sự thật; tính bằng view `group_performance` từ `events`, `leads`, `revenue_entries`. Nếu chậm thì thêm materialized view làm mới mỗi giờ.

## 3. Campaign và content (Module C)

```sql
campaigns (
  id, business_id, name, objective,
  status text check (status in ('draft','active','paused','ended')),
  active_content_version_id uuid,           -- phải trỏ tới version approved+locked (trigger kiểm)
  start_at, end_at, created_at, created_by, updated_at
)

content_versions (
  id, business_id, campaign_id, version int,
  headline text, body_text text,            -- body có placeholder {{tracking_url}}
  image_template_id uuid, cta_url text,     -- cta_url phải thuộc allowed_reply_domains
  zalo_contact text,                        -- copy từ settings lúc tạo; phải khớp settings
  approval_status text check (approval_status in ('draft','pending_approval','approved','rejected','archived')),
  locked boolean default false,
  created_by uuid, created_by_actor text check (created_by_actor in ('user','agent')),
  approved_by uuid, approved_at, created_at,
  unique (campaign_id, version)
)
-- Trigger content_versions_immutable: khi OLD.locked = true thì chặn mọi UPDATE
-- trừ approval_status: approved → archived. Chặn DELETE.
-- Chỉ role ≥ admin, actor = user mới được approve/lock (kiểm ở backend + RLS).

image_templates (
  id, business_id, name, width int, height int,
  svg_template text,                        -- chứa slot {{website_display}}, {{zalo_contact}}, {{headline}}
  background_path text, version int, created_at
)

creatives (
  id, business_id, content_version_id, image_template_id,
  storage_path text, content_hash text, rendered_at,
  unique (content_version_id, image_template_id, content_hash)
)
```

## 4. Posting queue (Module D)

```sql
posting_queue (
  id, business_id, campaign_id, group_id, content_version_id, creative_id,
  tracking_link_id uuid,
  mode text check (mode in ('api','assisted')) default 'assisted',
  status text check (status in ('pending','ready','inprogress','posted','skipped','failed','cancelled')),
  scheduled_for date, scheduled_at timestamptz,
  posted_at, post_url text, operator_id uuid,
  skip_reason text, notes,
  created_at, updated_at
)
-- Chống trùng: unique (group_id, content_version_id) where status in ('pending','ready','posted')
-- Chuyển hợp lệ: pending→ready→posted (assisted) | ready→inprogress→posted/failed (api, không tự retry) | ready→skipped | ready→failed | pending/ready→cancelled
```

## 5. Tracking, event, audit

```sql
tracking_links (
  id, business_id, code text unique,         -- base62, 6–8 ký tự
  destination_url text not null,             -- tính từ business_settings.landing_url
  channel text, group_id, campaign_id, content_version_id, posting_queue_id,
  utm_source, utm_medium, utm_campaign,
  created_at, disabled_at
)

events (                                     -- append-only; nguồn chính cho analytics
  id bigint generated always as identity,
  business_id, type text, channel text,
  campaign_id, content_version_id, group_id, lead_id, conversation_id,
  tracking_link_id, external_id text,
  actor text check (actor in ('user','system','agent','external')), actor_id uuid,
  metadata jsonb, occurred_at timestamptz default now()
)
-- unique (business_id, type, external_id) where external_id is not null  → chống trùng webhook
-- type ∈ post_scheduled, post_published, post_skipped, link_clicked, conversation_started,
--        message_received, ai_replied, human_handoff, lead_created, lead_qualified,
--        proposal_sent, customer_won, customer_lost, payment_recorded

audit_log (                                  -- append-only, kể cả service role chỉ INSERT qua hàm
  id bigint generated always as identity,
  business_id, actor text, actor_id uuid,
  action text, entity_type text, entity_id uuid,
  before jsonb, after jsonb, reason text, trace_id text,
  created_at timestamptz default now()
)
-- REVOKE UPDATE, DELETE, TRUNCATE ON audit_log, events FROM authenticated, service_role;
-- Ghi qua hàm security definer audit_write(...). Ngoại lệ ẩn danh khi xóa dữ liệu cá nhân:
-- chạy bằng migration/script có người duyệt, ghi lại chính hành động ẩn danh.
```

## 6. Lead, hội thoại, doanh thu (Module E, F, G)

```sql
leads (
  id, business_id, name, phone, email,
  platform text, platform_user_id text,
  source_channel text, source_tracking_link_id uuid,
  source_group_id, source_posting_queue_id, source_campaign_id, source_content_version_id,
  landing_url, utm_source, utm_medium, utm_campaign,
  stage text check (stage in ('new','contacted','qualified','proposal','won','lost')),
  stage_set_by text check (stage_set_by in ('user','agent')),
  qualification jsonb,                       -- vd Phòng chờ: airport, flight_date, pax, services
  estimated_value bigint, currency char(3) default 'VND',
  owner_id uuid, lost_reason text,
  consent_at timestamptz, consent_text_version text,
  created_at, updated_at, deleted_at, deleted_by,
  unique (business_id, platform, platform_user_id)
)
-- AI chỉ được chuyển new→contacted, contacted→qualified (khi đủ câu hỏi bắt buộc);
-- proposal/won/lost chỉ người dùng.

revenue_entries (                            -- doanh thu thực, tách khỏi lead để có lịch sử
  id, business_id, lead_id, amount bigint not null check (amount >= 0), currency,
  recorded_by uuid, recorded_at, note, idempotency_key text unique,
  voided_at, voided_by, void_reason
)
-- leads.won_value = view tổng revenue_entries chưa void (không lưu cột trùng)

conversations (
  id, business_id, lead_id, channel text check (channel in ('zalo_oa','messenger','manual')),
  external_thread_id text,
  status text check (status in ('ai_active','waiting_human','human_active','closed')),
  handoff_reason text, assigned_to uuid,
  started_at, last_message_at, outcome text,
  unique (business_id, channel, external_thread_id)
)

messages (
  id, business_id, conversation_id,
  direction text check (direction in ('in','out')),
  sender text check (sender in ('customer','agent','human')),
  external_message_id text, body text, ai_call_id uuid,
  created_at,
  unique (business_id, conversation_id, external_message_id)
)
```

## 7. Knowledge base, AI, báo cáo, hạ tầng

```sql
kb_versions (id, business_id, version int, status text check (status in ('draft','published','archived')),
             published_by, published_at, unique (business_id, version))
kb_entries  (id, business_id, kb_version_id, topic text, title text, body text,
             embedding vector(1024) null)    -- pgvector, chỉ thêm khi KB đủ lớn
price_rules (id, business_id, kb_version_id, service_code text, description text,
             amount bigint null, currency, conditions jsonb, quote_mode text check
             (quote_mode in ('fixed','range','handoff')))  -- AI chỉ báo giá từ đây

ai_task_routes (task text primary key, provider text, model text, prompt_version text,
                max_tokens int, enabled boolean)
ai_calls (id, business_id, task, provider, model, prompt_version,
          input_tokens int, output_tokens int, cost_micros bigint, latency_ms int,
          status text, error_code text, trace_id, created_at)

reports (id, business_id, kind text, period_start, period_end,
         metrics jsonb not null,             -- đầu ra SQL, nguồn sự thật
         narrative_md text, ai_call_id, delivered_at, delivery_status, created_at,
         unique (business_id, kind, period_start))

jobs (id bigint identity, kind text, payload jsonb, business_id null,
      status text check (status in ('queued','running','done','failed')),
      attempts int default 0, run_after timestamptz, locked_at, last_error, dedupe_key text unique)

idempotency_keys (key text primary key, user_id, route text, response jsonb, created_at)
```

## 8. Hàm báo cáo

`report_weekly_metrics(p_business uuid, p_from timestamptz, p_to timestamptz) returns jsonb`, `security definer`, kiểm quyền người gọi hoặc chạy bằng system actor. Trả về: tổng bài, số group hoạt động, conversation/lead/qualified/won/revenue theo channel, top 5 và bottom group (0 lead trong 4 tuần), top campaign/version, cùng các số của kỳ trước để so sánh. Có test SQL với dữ liệu mẫu và đáp án cố định.

## 9. Test RLS bắt buộc (pgTAP)

Với mỗi bảng: user thuộc business A gọi select/insert/update/delete trên bản ghi của business B → 0 dòng hoặc lỗi. Viewer không ghi được. Không ai UPDATE/DELETE được `audit_log`, `events`, version đã LOCKED.
