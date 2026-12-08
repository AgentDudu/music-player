-- Scan metadata: file identity for incremental refresh and compilation flag.
-- Append-only; never edit a merged migration.

ALTER TABLE tracks ADD COLUMN file_size INTEGER;
ALTER TABLE tracks ADD COLUMN mtime INTEGER;
ALTER TABLE tracks ADD COLUMN is_compilation INTEGER NOT NULL DEFAULT 0;