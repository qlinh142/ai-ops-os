-- Content Publisher v0.0 · SQLite trên máy người dùng (docs/DATABASE_SCHEMA.md, ADR-B-02).
-- Migration đã phát hành không được sửa; thay đổi thì thêm file mới.
-- Thời gian: TEXT ISO-8601 UTC. Token KHÔNG nằm ở đây, chỉ có credential_key trỏ vào Windows Credential Manager.

CREATE TABLE library_folders (
  id TEXT PRIMARY KEY,
  path TEXT NOT NULL UNIQUE,
  added_at TEXT NOT NULL,
  last_scanned_at TEXT
);

CREATE TABLE videos (
  id TEXT PRIMARY KEY,
  folder_id TEXT NOT NULL REFERENCES library_folders(id) ON DELETE CASCADE,
  source_path TEXT NOT NULL,                 -- đường dẫn đầy đủ trên máy
  file_name TEXT NOT NULL,
  size_bytes INTEGER NOT NULL CHECK (size_bytes > 0),
  source_modified_at TEXT NOT NULL,
  mime_type TEXT NOT NULL DEFAULT 'video/mp4' CHECK (mime_type = 'video/mp4'),
  duration_ms INTEGER CHECK (duration_ms IS NULL OR duration_ms >= 0),
  width INTEGER, height INTEGER,
  status TEXT NOT NULL DEFAULT 'ready' CHECK (status IN ('ready','missing','archived')),
  cloud_key TEXT,                            -- bản trên kho cloud (chỉ khi đăng Threads/Instagram cần link)
  cloud_uploaded_at TEXT,
  cloud_deleted_at TEXT,
  first_seen_at TEXT NOT NULL,
  last_seen_at TEXT NOT NULL
);
-- Một file (đường dẫn + dung lượng + ngày sửa) chỉ một dòng.
CREATE UNIQUE INDEX videos_source_once ON videos (source_path, size_bytes, source_modified_at);
CREATE INDEX videos_by_folder ON videos (folder_id, status);

CREATE TABLE platform_accounts (
  id TEXT PRIMARY KEY,
  platform TEXT NOT NULL CHECK (platform IN ('facebook','instagram','threads','youtube')),
  external_account_id TEXT NOT NULL,
  display_name TEXT NOT NULL,
  enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0,1)),
  scopes TEXT NOT NULL DEFAULT '[]',         -- JSON array
  credential_key TEXT NOT NULL,              -- tên mục trong Windows Credential Manager
  token_expires_at TEXT,
  connected_at TEXT NOT NULL,
  UNIQUE (platform, external_account_id)
);

CREATE TABLE posts (
  id TEXT PRIMARY KEY,
  video_id TEXT NOT NULL REFERENCES videos(id),
  brief TEXT,
  base_caption TEXT,
  base_hashtags TEXT NOT NULL DEFAULT '[]',
  cta_text TEXT, cta_url TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE TABLE post_targets (
  id TEXT PRIMARY KEY,
  post_id TEXT NOT NULL REFERENCES posts(id),
  platform_account_id TEXT NOT NULL REFERENCES platform_accounts(id),
  platform TEXT NOT NULL,
  format TEXT NOT NULL CHECK (format IN ('reel','video','short')),
  title TEXT, caption TEXT,
  hashtags TEXT NOT NULL DEFAULT '[]',
  topic_tag TEXT, link TEXT,
  privacy_status TEXT CHECK (privacy_status IN ('public','unlisted','private')),
  status TEXT NOT NULL DEFAULT 'draft'
    CHECK (status IN ('draft','scheduled','publishing','published','failed','needs_review')),
  scheduled_at TEXT,
  step TEXT CHECK (step IS NULL OR step IN ('started','uploaded','ready','published')),
  external_upload_id TEXT, external_container_id TEXT,
  publish_requested_at TEXT,                 -- ghi TRƯỚC lời gọi đăng; khác NULL = cấm retry tự động
  external_post_id TEXT, external_url TEXT,
  published_at TEXT,
  last_error_code TEXT, last_error_message TEXT,
  locked_at TEXT,
  review_note TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  UNIQUE (post_id, platform_account_id),
  CHECK (status <> 'scheduled' OR scheduled_at IS NOT NULL),
  CHECK (platform <> 'youtube' OR status = 'draft' OR privacy_status IS NOT NULL),
  CHECK (status <> 'published' OR external_post_id IS NOT NULL)
);
CREATE INDEX post_targets_due ON post_targets (scheduled_at) WHERE status = 'scheduled';
CREATE INDEX post_targets_attention ON post_targets (status) WHERE status IN ('failed','needs_review','publishing');

CREATE TRIGGER post_targets_platform_matches_insert
BEFORE INSERT ON post_targets
WHEN NEW.platform IS NOT (SELECT platform FROM platform_accounts WHERE id = NEW.platform_account_id)
BEGIN SELECT RAISE(ABORT, 'platform_mismatch'); END;

CREATE TRIGGER post_targets_platform_matches_update
BEFORE UPDATE OF platform, platform_account_id ON post_targets
WHEN NEW.platform IS NOT (SELECT platform FROM platform_accounts WHERE id = NEW.platform_account_id)
BEGIN SELECT RAISE(ABORT, 'platform_mismatch'); END;

CREATE TABLE publish_attempts (
  id TEXT PRIMARY KEY,
  target_id TEXT NOT NULL REFERENCES post_targets(id),
  started_at TEXT NOT NULL,
  finished_at TEXT,
  steps TEXT NOT NULL DEFAULT '[]',          -- JSON, đã che token và link ký
  outcome TEXT CHECK (outcome IN ('published','failed','needs_review','resumed_later'))
);

CREATE TABLE ai_calls (
  id TEXT PRIMARY KEY,
  post_id TEXT REFERENCES posts(id),
  model TEXT NOT NULL, prompt_version TEXT NOT NULL,
  input_tokens INTEGER, output_tokens INTEGER, cost_micros INTEGER, latency_ms INTEGER,
  status TEXT NOT NULL CHECK (status IN ('ok','invalid_output','error','timeout')),
  created_at TEXT NOT NULL
);

CREATE TABLE settings (                      -- đúng một dòng
  id INTEGER PRIMARY KEY CHECK (id = 1),
  default_cta_text TEXT, default_cta_url TEXT,
  default_hashtags TEXT NOT NULL DEFAULT '[]',
  timezone TEXT NOT NULL DEFAULT 'Asia/Ho_Chi_Minh',
  publishing_paused INTEGER NOT NULL DEFAULT 0 CHECK (publishing_paused IN (0,1)),
  ai_daily_call_limit INTEGER NOT NULL DEFAULT 100 CHECK (ai_daily_call_limit >= 0),
  cloud_retention_days INTEGER NOT NULL DEFAULT 7 CHECK (cloud_retention_days BETWEEN 1 AND 90),
  machine_on_from TEXT NOT NULL DEFAULT '07:00',   -- khung giờ máy thường bật, để cảnh báo khi đặt lịch
  machine_on_to TEXT NOT NULL DEFAULT '23:00',
  updated_at TEXT
);
INSERT INTO settings (id) VALUES (1);

CREATE TABLE audit_log (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  actor TEXT NOT NULL CHECK (actor IN ('user','system')),
  action TEXT NOT NULL,
  entity_type TEXT NOT NULL,
  entity_id TEXT,
  before TEXT, after TEXT,                   -- JSON
  reason TEXT,
  created_at TEXT NOT NULL
);
CREATE TRIGGER audit_log_no_update BEFORE UPDATE ON audit_log
BEGIN SELECT RAISE(ABORT, 'audit_log_append_only'); END;
CREATE TRIGGER audit_log_no_delete BEFORE DELETE ON audit_log
BEGIN SELECT RAISE(ABORT, 'audit_log_append_only'); END;
