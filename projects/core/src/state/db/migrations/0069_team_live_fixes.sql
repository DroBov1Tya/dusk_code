-- An isolated task that owns no file (research, a check) is done without a merge when
-- it left no commit on its branch. `merge` stays 'merged' for it, which every build
-- reads; `no_changes` says nothing landed, so it is shown and counted as such.
ALTER TABLE tasks ADD COLUMN no_changes INTEGER NOT NULL DEFAULT 0 CHECK (no_changes IN (0, 1));
-- Who stopped a team that ended as stopped: the user (the Team page, or a stop of the
-- chat or of a member's turn) or the lead's own `stop`. NULL when nobody did, and for
-- teams stopped before it was kept. Its end line and the chat's log say it.
ALTER TABLE teams ADD COLUMN stopped_by TEXT CHECK (stopped_by IN ('user', 'lead'));
