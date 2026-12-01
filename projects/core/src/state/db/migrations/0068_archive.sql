-- The archive: a chat or a project the user put away is hidden from every list from
-- `archived_at`, in Unix milliseconds, until it is restored. A project's chats are not
-- marked: they are hidden with it and come back with it.
ALTER TABLE threads ADD COLUMN archived_at INTEGER;
ALTER TABLE projects ADD COLUMN archived_at INTEGER;
