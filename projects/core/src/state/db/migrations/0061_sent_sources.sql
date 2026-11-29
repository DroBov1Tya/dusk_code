-- The chat's sources a user message took to the model, as a JSON list of their files;
-- null for a message that took none. A source goes once, with the user's message it came
-- with; a pinned one with each of the user's messages; none on its own.
ALTER TABLE messages ADD COLUMN sources_json TEXT;

-- Whether a waiting message is the user's own, which takes the chat's sources with it.
-- A message from another thread, a job or the goal never does.
ALTER TABLE pending_messages ADD COLUMN from_user INTEGER NOT NULL DEFAULT 0
    CHECK (from_user IN (0, 1));
UPDATE pending_messages SET from_user = 1 WHERE from_thread_id IS NULL AND from_job_id IS NULL;
