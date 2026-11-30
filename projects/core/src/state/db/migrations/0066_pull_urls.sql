-- The page of a chat's pull request, kept when it is linked, so one not read yet can be
-- shown and opened before a forge answers; NULL for a row kept before.
ALTER TABLE thread_pulls ADD COLUMN url TEXT;

-- Tool results and the threads of a chat's agents now link pull requests too: the newest
-- chats and their agents are looked through once more, from their first message. The
-- search is local and kept pull requests are not kept twice.
UPDATE threads SET pulls_scanned = 0
WHERE id IN (SELECT id FROM threads ORDER BY created_at DESC LIMIT 2000);
