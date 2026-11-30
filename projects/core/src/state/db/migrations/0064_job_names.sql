-- What a background job does, in a few words, so a list shows names instead of commands.
-- Empty for a job stored before names: the core names it from its command.
ALTER TABLE background_jobs ADD COLUMN name TEXT NOT NULL DEFAULT ''
    CHECK (length(name) <= 60);
