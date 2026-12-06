-- P-064: mã PIN của phần mềm và mã khôi phục cấp 2. Chỉ lưu bản băm Argon2id, không lưu mã gốc.
-- Không sửa 0001, 0002 đã phát hành.
ALTER TABLE settings ADD COLUMN pin_hash TEXT;
ALTER TABLE settings ADD COLUMN recovery_hash TEXT;
ALTER TABLE settings ADD COLUMN unlock_failures INTEGER NOT NULL DEFAULT 0 CHECK (unlock_failures >= 0);
ALTER TABLE settings ADD COLUMN unlock_blocked_until TEXT;
