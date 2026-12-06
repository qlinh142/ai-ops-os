# Content Publisher V1 — Database schema

Postgres (Supabase). Schema đầy đủ cho V2/V3: `future/DATABASE_SCHEMA-v2-v3.md`.

Quy ước: `id uuid default gen_random_uuid()`, thời gian `timestamptz` (UTC, hiển thị Asia/Ho_Chi_Minh), trạng thái `text` + `check`. V1 một workspace, không có cột tenant. RLS bật cho mọi bảng và không có policy nào cho `anon`/`authenticated`: chỉ backend đọc ghi. Khi lên V3 multi-business thì thêm `business_id` bằng migration.

```sql
create table videos (
  id uuid primary key default gen_random_uuid(),
  file_name text not null,
  storage_path text not null unique,
  thumbnail_path text,
  duration_ms int, width int, height int,
  size_bytes bigint not null check (size_bytes > 0),
  mime_type text not null default 'video/mp4' check (mime_type = 'video/mp4'),   -- V1 chỉ MP4 (ADR-V1-06)
  sha256 text,                                  -- phát hiện upload trùng file
  status text not null default 'uploading' check (status in ('uploading','ready','archived')),
  note text,
  created_at timestamptz not null default now(),
  created_by uuid not null
);

create table platform_accounts (
  id uuid primary key default gen_random_uuid(),
  platform text not null check (platform in ('facebook','instagram','threads','youtube')),
  external_account_id text not null,            -- page id, ig user id, threads user id, channel id
  display_name text not null,
  enabled boolean not null default true,
  scopes text[] not null default '{}',
  encrypted_token bytea not null,               -- AES-256-GCM, không bao giờ trả ra client
  token_key_version int not null default 1,
  token_expires_at timestamptz,
  connected_at timestamptz not null default now(),
  unique (platform, external_account_id)
);

create table posts (
  id uuid primary key default gen_random_uuid(),
  video_id uuid not null references videos(id),
  brief text,
  base_caption text, base_hashtags text[] not null default '{}',
  cta_text text, cta_url text,
  created_at timestamptz not null default now(),
  created_by uuid not null,
  updated_at timestamptz not null default now()
);

create table post_targets (
  id uuid primary key default gen_random_uuid(),
  post_id uuid not null references posts(id),
  platform_account_id uuid not null references platform_accounts(id),
  platform text not null,                       -- copy để truy vấn nhanh, khớp account
  format text not null check (format in ('reel','video','short')),
  title text, caption text, hashtags text[] not null default '{}',
  topic_tag text, link text,
  privacy_status text check (privacy_status in ('public','unlisted','private')),  -- chỉ YouTube (ADR-V1-12)
  status text not null default 'draft'
    check (status in ('draft','scheduled','publishing','published','failed','needs_review')),
  scheduled_at timestamptz,
  step text,                                    -- bước adapter đã xong: started|uploaded|ready|published
  external_upload_id text, external_container_id text,
  publish_requested_at timestamptz,             -- ghi TRƯỚC lời gọi đăng; khác null = cấm retry tự động
  external_post_id text, external_url text,
  published_at timestamptz,
  last_error_code text, last_error_message text,
  locked_at timestamptz,
  reviewed_by uuid, review_note text,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  unique (post_id, platform_account_id),
  check (status <> 'scheduled' or scheduled_at is not null),
  check (platform <> 'youtube' or status = 'draft' or privacy_status is not null)
);
create index post_targets_due on post_targets (scheduled_at) where status = 'scheduled';
create index post_targets_attention on post_targets (status) where status in ('failed','needs_review','publishing');

create table publish_attempts (
  id uuid primary key default gen_random_uuid(),
  target_id uuid not null references post_targets(id),
  started_at timestamptz not null default now(),
  finished_at timestamptz,
  steps jsonb not null default '[]',            -- [{step, at, ok, http_status, error_code}], đã che token và URL ký
  outcome text check (outcome in ('published','failed','needs_review','resumed_later'))
);

create table ai_calls (
  id uuid primary key default gen_random_uuid(),
  post_id uuid references posts(id),
  model text not null, prompt_version text not null,
  input_tokens int, output_tokens int, cost_micros bigint, latency_ms int,
  status text not null check (status in ('ok','invalid_output','error','timeout')),
  created_at timestamptz not null default now()
);

create table settings (                         -- đúng một dòng
  id boolean primary key default true check (id),
  default_cta_text text, default_cta_url text,
  default_hashtags text[] not null default '{}',
  timezone text not null default 'Asia/Ho_Chi_Minh',
  publishing_paused boolean not null default false,   -- kill-switch
  ai_daily_call_limit int not null default 100,
  updated_at timestamptz, updated_by uuid
);

create table audit_log (
  id bigint generated always as identity primary key,
  actor text not null check (actor in ('user','system')), actor_id uuid,
  action text not null, entity_type text not null, entity_id uuid,
  before jsonb, after jsonb, reason text,
  created_at timestamptz not null default now()
);
revoke update, delete, truncate on audit_log from authenticated, service_role;
```

(`settings` là bảng thứ 8 nhưng chỉ có một dòng cấu hình; 7 bảng dữ liệu như `V1_SCOPE.md` mục 3.)

## Bước chuyển hợp lệ của `post_targets.status`

| Từ | Sang | Ai | Điều kiện |
| --- | --- | --- | --- |
| draft | scheduled | user | Metadata qua validator, tài khoản enabled, `scheduled_at` không ở quá khứ |
| scheduled | draft | user | Hủy |
| scheduled | publishing | system | Đến giờ, không tạm dừng, khóa dòng thành công |
| publishing | published | system | Có `external_post_id` |
| publishing | failed | system | Lỗi khi `publish_requested_at` còn null, hoặc nền tảng từ chối rõ ràng |
| publishing | needs_review | system | Lỗi không rõ sau `publish_requested_at` |
| failed | scheduled | user | Thử lại; xóa id trung gian và lỗi cũ |
| needs_review | published | user | Dán URL/ID đã kiểm trên nền tảng |
| needs_review | scheduled | user | Xác nhận chưa có bài; ghi audit |

Kiểm ở `src/server/domain/targets/state.ts` bằng `UPDATE … WHERE id = $1 AND status = $from` (đổi 0 dòng thì trả 409).
