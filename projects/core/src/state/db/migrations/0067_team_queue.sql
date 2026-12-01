-- A team with isolated tasks works on an integration branch of its own, in a worktree
-- only its merge queue uses: `team_branch` from the user's `team_into` at its start, in
-- `team_dir`. Once the team is over the user is asked once to take it into `team_into`
-- (`delivery`), with the counts the question shows and the tasks it holds; the columns
-- stay across runs of the chat's team until it was delivered or kept.
ALTER TABLE teams ADD COLUMN team_branch TEXT CHECK (length(team_branch) <= 200);
ALTER TABLE teams ADD COLUMN team_into TEXT CHECK (length(team_into) <= 200);
ALTER TABLE teams ADD COLUMN team_dir TEXT;
ALTER TABLE teams ADD COLUMN delivery TEXT
    CHECK (delivery IN ('pending_approval', 'delivered', 'kept'));
ALTER TABLE teams ADD COLUMN delivery_commits INTEGER NOT NULL DEFAULT 0;
ALTER TABLE teams ADD COLUMN delivery_files INTEGER NOT NULL DEFAULT 0;
ALTER TABLE teams ADD COLUMN delivery_tasks TEXT NOT NULL DEFAULT '[]';
ALTER TABLE teams ADD COLUMN delivery_note TEXT NOT NULL DEFAULT ''
    CHECK (length(delivery_note) <= 600);

-- A task that passed waits in the merge queue from `queued_at`, oldest first; the head's
-- `queue_step` says what the queue does with it, and `resolving` that it went back to
-- its member. `sync_attempts` and `gate_attempts` count those trips; `queue_gate` is set
-- while its gate must run again on what the queue brought into its branch.
ALTER TABLE tasks ADD COLUMN queued_at INTEGER;
ALTER TABLE tasks ADD COLUMN queue_step TEXT
    CHECK (queue_step IN ('syncing', 'gating', 'merging', 'resolving'));
ALTER TABLE tasks ADD COLUMN sync_attempts INTEGER NOT NULL DEFAULT 0;
ALTER TABLE tasks ADD COLUMN gate_attempts INTEGER NOT NULL DEFAULT 0;
ALTER TABLE tasks ADD COLUMN queue_gate INTEGER NOT NULL DEFAULT 0 CHECK (queue_gate IN (0, 1));
