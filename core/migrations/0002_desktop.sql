-- D2: cờ cho vỏ phần mềm PC. Không sửa 0001 đã phát hành.
ALTER TABLE settings ADD COLUMN autostart_initialized INTEGER NOT NULL DEFAULT 0 CHECK (autostart_initialized IN (0,1));
