-- A task the lead isolates works on a branch of its own, in a worktree beside the
-- repository, and the core merges the branch back once the task passes. `isolated` is the
-- lead's word (NULL takes the team's `worktrees`), fixed to 0 or 1 when the task is given
-- out; `branch` and `worktree` are where its work is; `merge` is where its merge stands,
-- with `merge_note` saying why one waits for the lead.
ALTER TABLE tasks ADD COLUMN isolated INTEGER CHECK (isolated IN (0, 1));
ALTER TABLE tasks ADD COLUMN branch TEXT CHECK (branch IS NULL OR length(branch) <= 200);
ALTER TABLE tasks ADD COLUMN worktree TEXT;
ALTER TABLE tasks ADD COLUMN merge TEXT
    CHECK (merge IN ('waiting', 'conflict', 'held', 'merged'));
ALTER TABLE tasks ADD COLUMN merge_note TEXT NOT NULL DEFAULT ''
    CHECK (length(merge_note) <= 600);
