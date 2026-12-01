Changed
A team with isolated tasks now works on a team branch of its own: each isolated task branches from its tip, and a merge queue lands finished tasks on it one at a time, sends a conflict back to the task's member with what the other side was for, runs the gate again on what came in, and holds a task for the lead after two failed tries. Your branch is no longer merged into task by task.
