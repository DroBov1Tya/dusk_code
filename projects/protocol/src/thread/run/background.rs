//! Everything a chat runs in the background, as one list every client shows the same
//! way: its background commands and its subagents (team members among them), those at
//! work first, then the finished ones newest first with how each ended.

use super::job::JobInfo;
use crate::thread::transcript::{AgentState, Subagent};

/// What a background task is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskKind {
    /// A command started in the background.
    Command,
    /// A subagent the chat asked.
    Agent,
    /// A member of the team that runs the chat's plan.
    Member,
}

/// Where a background task stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskEnd {
    Running,
    Done,
    Failed,
    /// Stopped before it ended on its own.
    Stopped,
}

impl TaskEnd {
    /// How it ended, in a word; empty while it runs.
    pub fn word(self) -> &'static str {
        match self {
            TaskEnd::Running => "",
            TaskEnd::Done => "done",
            TaskEnd::Failed => "failed",
            TaskEnd::Stopped => "stopped",
        }
    }
}

/// One background task of a chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackgroundTask {
    pub kind: TaskKind,
    /// The job's ID for a command, the agent's thread ID otherwise.
    pub id: String,
    /// The job's name, or the agent's.
    pub name: String,
    pub end: TaskEnd,
    /// Whether this client can stop it now: a running agent, or a running command this
    /// runtime owns.
    pub stoppable: bool,
    /// Unix milliseconds.
    pub started_at: i64,
    pub ended_at: Option<i64>,
}

impl BackgroundTask {
    pub fn running(&self) -> bool {
        self.end == TaskEnd::Running
    }

    /// How long it ran, until `now` while it runs.
    pub fn run_ms(&self, now: i64) -> i64 {
        self.ended_at
            .unwrap_or(now)
            .saturating_sub(self.started_at)
            .max(0)
    }
}

/// A chat's background tasks: `running` oldest first, `finished` newest first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Background {
    pub running: Vec<BackgroundTask>,
    pub finished: Vec<BackgroundTask>,
}

impl Background {
    /// The chat's jobs and subagents as background tasks.
    pub fn gather<'a>(jobs: &[JobInfo], agents: impl IntoIterator<Item = &'a Subagent>) -> Self {
        let tasks = jobs
            .iter()
            .map(from_job)
            .chain(agents.into_iter().map(from_agent));
        let (mut running, mut finished): (Vec<_>, Vec<_>) =
            tasks.partition(BackgroundTask::running);
        running.sort_by_key(|task| task.started_at);
        finished.sort_by_key(|task| std::cmp::Reverse(task.ended_at.unwrap_or(task.started_at)));
        Background { running, finished }
    }

    /// How many of the finished ones failed.
    pub fn failed(&self) -> usize {
        self.finished
            .iter()
            .filter(|task| task.end == TaskEnd::Failed)
            .count()
    }

    pub fn is_empty(&self) -> bool {
        self.running.is_empty() && self.finished.is_empty()
    }

    /// "3 finished · 1 failed", or "3 finished" when none failed; `None` before any ended.
    pub fn finished_line(&self) -> Option<String> {
        match (self.finished.len(), self.failed()) {
            (0, _) => None,
            (done, 0) => Some(format!("{done} finished")),
            (done, failed) => Some(format!("{done} finished \u{00B7} {failed} failed")),
        }
    }
}

fn from_job(job: &JobInfo) -> BackgroundTask {
    let end = match job.status.as_str() {
        _ if job.running => TaskEnd::Running,
        "completed" => TaskEnd::Done,
        "cancelled" => TaskEnd::Stopped,
        // Failed, timed out, cut by a restart, or lost with another runtime.
        _ => TaskEnd::Failed,
    };
    BackgroundTask {
        kind: TaskKind::Command,
        id: job.job_id.clone(),
        name: job.name.clone(),
        end,
        stoppable: job.running && job.stoppable,
        started_at: job.started_at,
        ended_at: job.finished_at,
    }
}

fn from_agent(agent: &Subagent) -> BackgroundTask {
    let end = match agent.state {
        AgentState::Done => TaskEnd::Done,
        AgentState::Failed => TaskEnd::Failed,
        _ => TaskEnd::Running,
    };
    BackgroundTask {
        kind: match agent.task_id {
            Some(_) => TaskKind::Member,
            None => TaskKind::Agent,
        },
        id: agent.thread_id.clone(),
        name: agent.name.clone(),
        end,
        stoppable: end == TaskEnd::Running,
        started_at: agent.started_at,
        ended_at: agent.ended_at,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(id: &str, status: &str, started_at: i64, finished_at: Option<i64>) -> JobInfo {
        JobInfo {
            job_id: id.into(),
            name: format!("job {id}"),
            command: "cargo test".into(),
            status: status.into(),
            running: status == "running",
            stoppable: true,
            started_at,
            finished_at,
        }
    }

    fn agent(id: &str, state: AgentState, team: bool, started_at: i64) -> Subagent {
        Subagent {
            thread_id: id.into(),
            name: format!("Agent {id}"),
            role: "general".into(),
            model: None,
            effort: None,
            call_id: "call".into(),
            task: "look".into(),
            task_id: team.then(|| "t1".into()),
            ended_at: (!state.working()).then_some(started_at + 5),
            state,
            running: Vec::new(),
            started_at,
        }
    }

    #[test]
    fn running_tasks_come_oldest_first_and_finished_ones_newest_first() {
        let jobs = [
            job("a", "running", 30, None),
            job("b", "completed", 10, Some(20)),
            job("c", "timed_out", 5, Some(40)),
            job("d", "cancelled", 1, Some(2)),
        ];
        let agents = [
            agent("x", AgentState::Thinking, false, 20),
            agent("y", AgentState::Failed, true, 50),
        ];
        let all = Background::gather(&jobs, &agents);
        let ids = |tasks: &[BackgroundTask]| tasks.iter().map(|t| t.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&all.running), ["x", "a"]);
        assert_eq!(ids(&all.finished), ["y", "c", "b", "d"]);
        assert_eq!(all.running[0].kind, TaskKind::Agent);
        assert_eq!(all.finished[0].kind, TaskKind::Member);
        assert_eq!(all.finished[3].end, TaskEnd::Stopped);
        assert_eq!(all.failed(), 2);
        assert_eq!(all.finished_line().unwrap(), "4 finished \u{00B7} 2 failed");
    }

    #[test]
    fn only_what_this_runtime_owns_and_runs_can_be_stopped() {
        let mut foreign = job("f", "running", 1, None);
        foreign.stoppable = false;
        let all = Background::gather(&[foreign, job("g", "failed", 1, Some(3))], []);
        assert!(!all.running[0].stoppable);
        assert!(!all.finished[0].stoppable);
        assert_eq!(all.finished_line().unwrap(), "1 finished \u{00B7} 1 failed");
        assert_eq!(Background::default().finished_line(), None);
    }
}
