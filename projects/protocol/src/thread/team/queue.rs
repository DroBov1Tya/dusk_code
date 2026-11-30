//! The team's integration branch: isolated tasks branch from it, its merge queue lands
//! them on it one at a time, and the user takes it into their own branch with one yes
//! once the team is over.

use serde::{Deserialize, Serialize};

use crate::thread::plural;

/// The integration branch of a team that has isolated tasks.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeamBranch {
    /// Such as `dusk/team/77aa01bc`.
    pub name: String,
    /// The user's branch it was made from and is delivered into.
    pub into: String,
    /// The tasks that passed and wait to land, in order; the first is the head, which
    /// says what the queue does with it. Tasks back with their member or held for the
    /// lead follow, so a client can mark them.
    pub queue: Vec<QueueEntry>,
    /// Where taking the branch into the user's branch stands; `None` while the team
    /// works.
    pub delivery: Option<TeamDelivery>,
}

/// A task in the merge queue.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueueEntry {
    pub task_id: String,
    pub step: QueueStep,
}

/// What the merge queue does with a task.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QueueStep {
    /// In line behind the head.
    Waiting,
    /// The team branch comes into the task's branch, in its worktree.
    Syncing,
    /// The task's gate runs again on what the sync brought in.
    Gating,
    /// The task's branch goes into the team branch as a merge commit.
    Merging,
    /// Back with its member: a conflict to resolve or a gate to fix. It enters the queue
    /// again when it hands in.
    Resolving,
    /// It failed to land twice; the lead decides.
    Held,
}

impl QueueStep {
    pub fn word(self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::Syncing => "syncing",
            Self::Gating => "gating",
            Self::Merging => "merging",
            Self::Resolving => "resolving",
            Self::Held => "held",
        }
    }

    /// Whether it is the head's work: the queue does it now.
    pub fn is_head(self) -> bool {
        matches!(self, Self::Syncing | Self::Gating | Self::Merging)
    }
}

/// The one question at the end of a team: take its branch into the user's.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeamDelivery {
    pub state: DeliveryState,
    /// Commits on the team branch that the user's branch lacks.
    pub commits: u32,
    /// Files those commits change.
    pub files: u32,
    /// The tasks that landed on the team branch, by id.
    pub tasks: Vec<String>,
    /// Why it was not delivered, or what was done: program text.
    #[serde(default)]
    pub note: String,
}

/// Where a team branch's delivery stands.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeliveryState {
    /// The user is asked: merge it, or keep it as a branch.
    PendingApproval,
    /// Merged into the user's branch; the team's worktree and merged branches are gone.
    Delivered,
    /// Left as a branch for the user, by their word or because the merge could not run.
    Kept,
}

impl TeamDelivery {
    /// `Merge team branch into main`.
    pub fn question(branch: &TeamBranch) -> String {
        format!("Merge team branch into {}", branch.into)
    }

    /// `4 commits · 3 files · 2 tasks`.
    pub fn summary(&self) -> String {
        format!(
            "{} \u{00B7} {} \u{00B7} {}",
            plural(self.commits, "commit"),
            plural(self.files, "file"),
            plural(self.tasks.len(), "task")
        )
    }
}

impl TeamBranch {
    /// The task's place in the queue from 1, while it waits to land.
    pub fn position(&self, task_id: &str) -> Option<usize> {
        self.queue
            .iter()
            .filter(|entry| !matches!(entry.step, QueueStep::Resolving | QueueStep::Held))
            .position(|entry| entry.task_id == task_id)
            .map(|index| index + 1)
    }

    /// The task the queue works on now, with what it does.
    pub fn head(&self) -> Option<&QueueEntry> {
        self.queue.first().filter(|entry| entry.step.is_head())
    }
}

impl crate::thread::TaskBranch {
    /// `queue 2 · 1 sync retry · 1 gate retry`: where it stands in the merge queue and
    /// how often the queue sent it back; empty when none of it applies.
    pub fn queue_words(&self) -> String {
        let mut parts = Vec::new();
        if let Some(position) = self.queue {
            parts.push(format!("queue {position}"));
        }
        if self.sync_attempts > 0 {
            parts.push(plural(self.sync_attempts, "sync retry").replace("retrys", "retries"));
        }
        if self.gate_attempts > 0 {
            parts.push(plural(self.gate_attempts, "gate retry").replace("retrys", "retries"));
        }
        parts.join(" \u{00B7} ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, step: QueueStep) -> QueueEntry {
        QueueEntry {
            task_id: id.into(),
            step,
        }
    }

    #[test]
    fn a_branch_survives_a_round_trip_and_reads_its_queue() {
        let branch = TeamBranch {
            name: "dusk/team/77aa01bc".into(),
            into: "main".into(),
            queue: vec![
                entry("a", QueueStep::Gating),
                entry("b", QueueStep::Waiting),
                entry("c", QueueStep::Resolving),
                entry("d", QueueStep::Held),
            ],
            delivery: Some(TeamDelivery {
                state: DeliveryState::PendingApproval,
                commits: 4,
                files: 1,
                tasks: vec!["a".into(), "b".into()],
                note: String::new(),
            }),
        };
        let text = serde_json::to_string(&branch).unwrap();
        assert_eq!(serde_json::from_str::<TeamBranch>(&text).unwrap(), branch);
        assert_eq!(branch.position("b"), Some(2));
        assert_eq!(branch.position("c"), None);
        assert_eq!(branch.head().map(|e| e.task_id.as_str()), Some("a"));
        assert_eq!(
            branch.delivery.as_ref().unwrap().summary(),
            "4 commits \u{00B7} 1 file \u{00B7} 2 tasks"
        );
        assert_eq!(
            TeamDelivery::question(&branch),
            "Merge team branch into main"
        );
        let task = crate::thread::TaskBranch {
            name: "agent/team-a".into(),
            merge: None,
            note: String::new(),
            queue: Some(2),
            sync_attempts: 1,
            gate_attempts: 2,
        };
        assert_eq!(
            task.queue_words(),
            "queue 2 \u{00B7} 1 sync retry \u{00B7} 2 gate retries"
        );
    }
}
