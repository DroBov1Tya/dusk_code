-- A plan's texts take what `limits.plan_text_chars` allows, up to its top of 50000. The
-- description has no CHECK; the acceptance and the brief lose those of 0036 (600 and
-- 1200). SQLite cannot change a CHECK, so each column is made again under its own name.
ALTER TABLE tasks ADD COLUMN acceptance_wide TEXT NOT NULL DEFAULT ''
    CHECK (length(acceptance_wide) <= 50000);
UPDATE tasks SET acceptance_wide = acceptance;
ALTER TABLE tasks DROP COLUMN acceptance;
ALTER TABLE tasks RENAME COLUMN acceptance_wide TO acceptance;

ALTER TABLE tasks ADD COLUMN brief_wide TEXT NOT NULL DEFAULT ''
    CHECK (length(brief_wide) <= 50000);
UPDATE tasks SET brief_wide = brief;
ALTER TABLE tasks DROP COLUMN brief;
ALTER TABLE tasks RENAME COLUMN brief_wide TO brief;
