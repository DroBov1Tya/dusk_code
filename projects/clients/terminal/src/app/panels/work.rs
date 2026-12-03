//! The team's panels, opened from /overview or by their commands: the plan's tasks with a
//! card for each, the activity log read a page at a time, and the chat's pull requests
//! with their checks. One `Panel::Work` holds whichever is open.

use dusk_protocol::{
    project::{PullStatus, ThreadPull},
    thread::{GoalCheck, LogEntry, Task, TaskDuty, TaskMerge, TaskStatus},
};

/// Log entries one page holds: the protocol's page, as the desktop reads it.
pub const LOG_PAGE: u32 = dusk_protocol::thread::EVENTS_PAGE;

pub enum WorkPanel {
    Tasks(TaskList),
    Log(EventLog),
    Pulls(PullList),
}

/// What the session does for these panels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkAction {
    /// Passes a task that waits at the user's confirmation.
    Confirm(String),
    /// Reads the activity log: the first page, or the one older than `before`.
    Log { before: Option<i64> },
    /// Reads the chat's pull requests again, with their checks, from the forge.
    Pulls,
    /// Answers the ended team's question: merge its team branch (true) or keep it.
    Deliver(bool),
}

/// The plan's tasks of work, one chosen; enter shows its card.
#[derive(Default)]
pub struct TaskList {
    pub selected: usize,
    /// The chosen task's card is open in place of the list.
    pub card: bool,
    /// A key asked for `y`: confirm or retry this task.
    pub asking: Option<TaskAsk>,
    /// The line kept in view while a card scrolls.
    pub row: usize,
    /// Rows of the list on the last frame, as (screen row, index); a click chooses.
    pub hits: Vec<(u16, usize)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskAsk {
    Confirm(String),
    Retry(String),
    /// Merge the team branch into the user's branch: `y` merges, `n` keeps it.
    Deliver,
    /// Stop the chat's running team.
    StopTeam,
}

/// Whether the chat's team runs, so it can be stopped.
pub fn team_runs(team: Option<&dusk_protocol::thread::Team>) -> bool {
    team.is_some_and(|team| team.status == dusk_protocol::thread::TeamStatus::Running)
}

/// The ended team's question about its branch, while it is asked.
pub fn delivery_asked(team: Option<&dusk_protocol::thread::Team>) -> bool {
    team.and_then(|team| team.branch.as_ref())
        .and_then(|branch| branch.delivery.as_ref())
        .is_some_and(|delivery| {
            delivery.state == dusk_protocol::thread::DeliveryState::PendingApproval
        })
}

/// The thread's activity log, newest first, read a page at a time.
#[derive(Default)]
pub struct EventLog {
    pub entries: Vec<LogEntry>,
    /// The line kept in view while scrolling.
    pub row: usize,
    /// The last page was full, so an older one may follow.
    pub more: bool,
    /// A page is being read.
    pub reading: bool,
}

impl EventLog {
    /// Where the next page starts: older than the oldest entry shown.
    pub fn before(&self) -> Option<i64> {
        self.entries.last().map(|entry| entry.at)
    }

    /// Adds a page as the core gave it; a first page replaces what was shown.
    pub fn add(&mut self, page: Vec<LogEntry>, first: bool) {
        self.more = page.len() as u32 >= LOG_PAGE;
        if first {
            self.entries = page;
            self.row = 0;
        } else {
            self.entries.extend(page);
        }
        self.reading = false;
    }
}

/// The chat's pull requests, newest first, one chosen and unfolded to its checks.
#[derive(Default)]
pub struct PullList {
    pub selected: usize,
    /// Read from the forge since the panel opened, by number; fresher than the chat's.
    pub read: Vec<PullStatus>,
    /// Why the forge could not be asked, said under the list.
    pub note: Option<String>,
    pub reading: bool,
    /// Rows of the list on the last frame, as (screen row, index); a click chooses.
    pub hits: Vec<(u16, usize)>,
}

impl PullList {
    /// The pull request as best known: as read here, else as the chat keeps it.
    pub fn status<'a>(&'a self, kept: &'a ThreadPull) -> Option<&'a PullStatus> {
        self.read
            .iter()
            .find(|pull| pull.number == kept.number && same_page(&pull.url, &kept.url))
            .or(kept.pull.as_ref())
    }
}

/// The chat's pull requests as the panel lists them, newest first.
pub fn listed(pulls: &[ThreadPull]) -> Vec<&ThreadPull> {
    pulls.iter().rev().collect()
}

/// Two pages of one pull request; an empty one is not known and matches any.
pub fn same_page(read: &str, kept: &str) -> bool {
    kept.is_empty()
        || read
            .trim_end_matches('/')
            .eq_ignore_ascii_case(kept.trim_end_matches('/'))
}

/// The page a pull request opens at: as read, else as kept; https only.
pub fn page(pull: Option<&PullStatus>, kept: &ThreadPull) -> Option<String> {
    let url = pull.map_or(kept.url.as_str(), |pull| pull.url.as_str());
    let url = if url.is_empty() { &kept.url } else { url };
    url.starts_with("https://").then(|| url.to_owned())
}

/// The tasks of the lead's plan the list shows, with their numbers in the plan; a review
/// rides on its task and the critic is the core's.
pub fn work_tasks(tasks: &[Task]) -> Vec<(usize, &Task)> {
    tasks
        .iter()
        .enumerate()
        .filter(|(_, task)| task.duty == TaskDuty::Work)
        .map(|(index, task)| (index + 1, task))
        .collect()
}

/// A task handed in whose gate is the user's confirmation.
pub fn waits_for_user(task: &Task) -> bool {
    task.status == TaskStatus::Review && task.gate == Some(GoalCheck::UserConfirmation)
}

/// A failed task of work, which the user may retry.
pub fn retryable(task: &Task) -> bool {
    task.status == TaskStatus::Failed && task.duty == TaskDuty::Work
}

/// An isolated task whose merge still asks something of someone: it stays on the rail
/// once done until it is merged.
pub fn merge_pending(task: &Task) -> bool {
    task.branch.as_ref().is_some_and(|branch| {
        matches!(
            branch.merge,
            Some(TaskMerge::Waiting | TaskMerge::Conflict | TaskMerge::Held)
        )
    })
}

/// What Retry does, as the other clients say it.
pub const RETRY_NOTE: &str =
    "runs it again as it is now, its later tasks with it; a team that ended starts again";

#[cfg(test)]
mod tests {
    use super::*;
    use dusk_protocol::thread::{LogKind, TaskBranch};

    fn entry(at: i64) -> LogEntry {
        LogEntry {
            at,
            kind: LogKind::Done,
            text: dusk_protocol::thread::Line::new("x").expect("line"),
        }
    }

    /// A full page offers an older one, which starts before the oldest shown.
    #[test]
    fn the_log_pages_back_from_its_oldest_entry() {
        let mut log = EventLog::default();
        log.add((0..LOG_PAGE as i64).rev().map(entry).collect(), true);
        assert!(log.more);
        assert_eq!(log.before(), Some(0));
        log.add(vec![entry(-1)], false);
        assert!(!log.more);
        assert_eq!(log.entries.len(), LOG_PAGE as usize + 1);
        assert_eq!(log.before(), Some(-1));
    }

    /// Only a merge that waits, conflicts or is held keeps a done task on the rail.
    #[test]
    fn a_pending_merge_is_one_not_merged_yet() {
        let mut task = Task::default();
        assert!(!merge_pending(&task));
        for (merge, pending) in [
            (None, false),
            (Some(TaskMerge::Waiting), true),
            (Some(TaskMerge::Conflict), true),
            (Some(TaskMerge::Held), true),
            (Some(TaskMerge::Merged), false),
            (Some(TaskMerge::NoChanges), false),
        ] {
            task.branch = Some(Box::new(TaskBranch {
                name: "agent/team-1".into(),
                merge,
                note: String::new(),
                queue: None,
                sync_attempts: 0,
                gate_attempts: 0,
            }));
            assert_eq!(merge_pending(&task), pending, "{merge:?}");
        }
    }

    /// A page from the forge is opened only over https, and a read of another
    /// repository's number does not stand for the chat's.
    #[test]
    fn pull_pages_are_https_and_of_the_same_pull() {
        let kept = ThreadPull {
            repository: "o/r".into(),
            number: 7,
            pull: None,
            url: "https://github.com/o/r/pull/7".into(),
        };
        assert_eq!(page(None, &kept).as_deref(), Some(kept.url.as_str()));
        let plain = ThreadPull {
            url: "http://example.com/7".into(),
            ..kept.clone()
        };
        assert_eq!(page(None, &plain), None);
        assert!(same_page("https://GitHub.com/o/r/pull/7/", &kept.url));
        assert!(!same_page("https://github.com/x/r/pull/7", &kept.url));
    }
}
