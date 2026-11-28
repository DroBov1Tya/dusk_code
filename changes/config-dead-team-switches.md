Removed
The config switches `limits.task_packets`, `member_worktrees`, `peer_messages` and `procedures`, which nothing read. A `config.yml` that still has them loads, and they are dropped on the next save.
