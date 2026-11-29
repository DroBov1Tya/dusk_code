Fixed
`project_graph` now works for a thread on its own branch (`branch`, or `ask_agent` with `isolated`). The worktree reads its project's graph, and a file changed on the branch shows as stale there only. Facts can be written only about the worktree's files, and they reach the project's graph when the branch merges; an abandoned branch drops them.
