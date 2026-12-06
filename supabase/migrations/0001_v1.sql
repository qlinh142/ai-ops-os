-- AI Ops OS · V1 Content Publisher · migration 0001
-- Xem docs/DATABASE_SCHEMA.md. Một workspace, không cột tenant (ADR-V1-02).
-- Backend kết nối trực tiếp Postgres; client không đọc ghi bảng nào (RLS bật, không có policy).

create table videos (
  id uuid primary key default gen_random_uuid(),
  file_name text not null check (length(file_name) between 1 and 255),
  storage_path text not null unique,
  thumbnail_path text,
  duration_ms int check (duration_ms is null or duration_ms > 0),
  width int check (width is null or width > 0),
  height int check (height is null or height > 0),
  size_bytes bigint not null check (size_bytes > 0),
  mime_type text not null default 'video/mp4' check (mime_type = 'video/mp4'),
  sha256 text,
  -- Kho chính nằm trên máy người dùng (ADR-V1-16); đây là bản sao lên cloud khi chọn để đăng.
  source_path text check (source_path is null or length(source_path) <= 1024),  -- đường dẫn tương đối trong thư mục kho
  source_modified_at timestamptz,
  status text not null default 'uploading' check (status in ('uploading','ready','archived','purged')),
  storage_deleted_at timestamptz,                                    -- bản cloud đã xóa theo hạn lưu
  note text,
  created_at timestamptz not null default now(),
  created_by uuid not null,
  updated_at timestamptz not null default now()
);
create index videos_status_created on videos (status, created_at desc);
-- Một file trên máy chỉ có một bản cloud đang dùng (chống đẩy trùng).
create unique index videos_source_once on videos (source_path, size_bytes, source_modified_at)
  where status in ('uploading','ready') and source_path is not null;

create table platform_accounts (
  id uuid primary key default gen_random_uuid(),
  platform text not null check (platform in ('facebook','instagram','threads','youtube')),
  external_account_id text not null,
  display_name text not null,
  enabled boolean not null default true,
  scopes text[] not null default '{}',
  encrypted_token bytea not null,
  token_key_version int not null default 1,
  token_expires_at timestamptz,
  connected_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  unique (platform, external_account_id)
);

create table posts (
  id uuid primary key default gen_random_uuid(),
  video_id uuid not null references videos(id),
  brief text,
  base_caption text,
  base_hashtags text[] not null default '{}',
  cta_text text,
  cta_url text,
  created_at timestamptz not null default now(),
  created_by uuid not null,
  updated_at timestamptz not null default now()
);

create table post_targets (
  id uuid primary key default gen_random_uuid(),
  post_id uuid not null references posts(id),
  platform_account_id uuid not null references platform_accounts(id),
  platform text not null check (platform in ('facebook','instagram','threads','youtube')),
  format text not null check (format in ('reel','video','short')),
  title text,
  caption text,
  hashtags text[] not null default '{}',
  topic_tag text,
  link text,
  privacy_status text check (privacy_status in ('public','unlisted','private')),
  status text not null default 'draft'
    check (status in ('draft','scheduled','publishing','published','failed','needs_review')),
  scheduled_at timestamptz,
  step text check (step in ('started','uploaded','ready','published')),
  external_upload_id text,
  external_container_id text,
  publish_requested_at timestamptz,
  external_post_id text,
  external_url text,
  published_at timestamptz,
  last_error_code text,
  last_error_message text,
  locked_at timestamptz,
  reviewed_by uuid,
  review_note text,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  unique (post_id, platform_account_id),
  constraint scheduled_needs_time check (status <> 'scheduled' or scheduled_at is not null),
  constraint youtube_needs_privacy check (platform <> 'youtube' or status = 'draft' or privacy_status is not null),
  constraint published_needs_id check (status <> 'published' or external_post_id is not null or external_url is not null)
);
create index post_targets_due on post_targets (scheduled_at) where status = 'scheduled';
create index post_targets_attention on post_targets (status) where status in ('failed','needs_review','publishing');

-- platform của target phải khớp platform của tài khoản
create function post_targets_platform_matches() returns trigger language plpgsql as $$
begin
  if new.platform <> (select platform from platform_accounts where id = new.platform_account_id) then
    raise exception 'post_targets.platform (%) không khớp tài khoản', new.platform using errcode = '23514';
  end if;
  return new;
end $$;
create trigger post_targets_platform_matches before insert or update of platform, platform_account_id
  on post_targets for each row execute function post_targets_platform_matches();

create table publish_attempts (
  id uuid primary key default gen_random_uuid(),
  target_id uuid not null references post_targets(id),
  started_at timestamptz not null default now(),
  finished_at timestamptz,
  steps jsonb not null default '[]',
  outcome text check (outcome in ('published','failed','needs_review','resumed_later'))
);
create index publish_attempts_target on publish_attempts (target_id, started_at desc);

create table ai_calls (
  id uuid primary key default gen_random_uuid(),
  post_id uuid references posts(id),
  model text not null,
  prompt_version text not null,
  input_tokens int,
  output_tokens int,
  cost_micros bigint,
  latency_ms int,
  status text not null check (status in ('ok','invalid_output','error','timeout')),
  created_at timestamptz not null default now()
);
create index ai_calls_created on ai_calls (created_at desc);

create table settings (
  id boolean primary key default true check (id),
  default_cta_text text,
  default_cta_url text,
  default_hashtags text[] not null default '{}',
  timezone text not null default 'Asia/Ho_Chi_Minh',
  publishing_paused boolean not null default false,
  ai_daily_call_limit int not null default 100 check (ai_daily_call_limit >= 0),
  cloud_retention_days int not null default 7 check (cloud_retention_days between 1 and 90),  -- giữ bản cloud bao lâu sau khi đăng xong
  updated_at timestamptz,
  updated_by uuid
);
insert into settings (id) values (true);

create table audit_log (
  id bigint generated always as identity primary key,
  actor text not null check (actor in ('user','system')),
  actor_id uuid,
  action text not null,
  entity_type text not null,
  entity_id uuid,
  before jsonb,
  after jsonb,
  reason text,
  created_at timestamptz not null default now()
);
create index audit_log_entity on audit_log (entity_type, entity_id, created_at desc);

-- audit_log chỉ ghi thêm: chặn UPDATE/DELETE/TRUNCATE với mọi role, kể cả owner.
create function audit_log_append_only() returns trigger language plpgsql as $$
begin
  raise exception 'audit_log chỉ được ghi thêm' using errcode = '42501';
end $$;
create trigger audit_log_no_update_delete before update or delete on audit_log
  for each row execute function audit_log_append_only();
create trigger audit_log_no_truncate before truncate on audit_log
  for each statement execute function audit_log_append_only();

-- updated_at tự cập nhật
create function touch_updated_at() returns trigger language plpgsql as $$
begin new.updated_at := now(); return new; end $$;
create trigger videos_touch before update on videos for each row execute function touch_updated_at();
create trigger platform_accounts_touch before update on platform_accounts for each row execute function touch_updated_at();
create trigger posts_touch before update on posts for each row execute function touch_updated_at();
create trigger post_targets_touch before update on post_targets for each row execute function touch_updated_at();

-- RLS bật, không có policy: Supabase client (anon/authenticated) không đọc ghi được gì.
alter table videos enable row level security;
alter table platform_accounts enable row level security;
alter table posts enable row level security;
alter table post_targets enable row level security;
alter table publish_attempts enable row level security;
alter table ai_calls enable row level security;
alter table settings enable row level security;
alter table audit_log enable row level security;
