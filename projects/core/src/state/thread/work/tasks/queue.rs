//! The team's merge queue as the store keeps it: a task that passed on a branch of its
//! own waits in review (`WaitsOn::Merge`) from `queued_at`, the oldest first. The head's
//! step is written as the queue works on it, so a client shows it and a restart reads
//! where it was; a task the queue sends back to its member enters the queue again at the
//! back when it hands in.

use super::{
    State,
    claims::{finish, refusal},
    graph::{locate, root_of, settle_blocks},
    plan::{LEASE_MS, MAX_NOTE, PlanStatus, PlanTask, capped},
    timestamp_ms,
};
use crate::state::PlanError;

/// Times the queue sends a task back for the same reason before the lead decides.
pub const QUEUE_TRIES: u32 = 2;

/// What the queue does with a task, as stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueStep {
    Syncing,
    Gating,
    Merging,
    /// Back with its member, to resolve a conflict or fix its gate.
    Resolving,
}

impl QueueStep {
    pub fn name(self) -> &'static str {
        match self {
            Self::Syncing => "syncing",
            Self::Gating => "gating",
            Self::Merging => "merging",
            Self::Resolving => "resolving",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        [Self::Syncing, Self::Gating, Self::Merging, Self::Resolving]
            .into_iter()
            .find(|step| step.name() == text)
    }
}

/// Why the queue sends a task back to its member.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SentBack {
    /// The team branch conflicts with it; the conflict waits in its worktree.
    Conflict,
    /// Its gate failed on what the team branch brought in.
    Gate,
    /// Its branch has no commit of its own although the task owns files. Counted with
    /// the gate's tries: both say the work on the branch is not what was handed in.
    Empty,
}

impl State {
    /// The tasks waiting in the chat's merge queue, the head first.
    pub async fn merge_queue(&self, thread: &str) -> Result<Vec<PlanTask>, PlanError> {
        let plan = self.plan(thread).await?;
        Ok(queued(plan))
    }

    /// Writes what the queue does with the head now; only a task that still waits in the
    /// queue is changed.
    pub async fn set_queue_step(
        &self,
        thread: &str,
        task: &str,
        step: QueueStep,
        gate_due: bool,
    ) -> Result<PlanTask, PlanError> {
        let now = timestamp_ms()?;
        let mut transaction = self.pool.begin().await?;
        let root = root_of(&mut transaction, thread).await?;
        let task_id = locate(&mut transaction, &root, task).await?;
        let written = sqlx::query(
            "UPDATE tasks SET queue_step = ?, queue_gate = ?, updated_at = ?
             WHERE task_id = ? AND thread_id = ? AND status = 'review' AND waits_on = 'merge'",
        )
        .bind(step.name())
        .bind(gate_due)
        .bind(now)
        .bind(&task_id)
        .bind(&root)
        .execute(&mut *transaction)
        .await?
        .rows_affected();
        if written == 0 {
            return Err(refusal(&mut transaction, &root, &task_id, None, PlanStatus::Review).await);
        }
        finish(transaction, &root, &task_id).await
    }

    /// Nothing works on the task in the queue now, as when its team ended while the queue
    /// had it: it waits there with no step. Only a task that still waits in the queue is
    /// changed.
    pub async fn idle_in_queue(&self, thread: &str, task: &str) -> Result<PlanTask, PlanError> {
        let now = timestamp_ms()?;
        let mut transaction = self.pool.begin().await?;
        let root = root_of(&mut transaction, thread).await?;
        let task_id = locate(&mut transaction, &root, task).await?;
        let written = sqlx::query(
            "UPDATE tasks SET queue_step = NULL, updated_at = ?
             WHERE task_id = ? AND thread_id = ? AND status = 'review' AND waits_on = 'merge'",
        )
        .bind(now)
        .bind(&task_id)
        .bind(&root)
        .execute(&mut *transaction)
        .await?
        .rows_affected();
        if written == 0 {
            return Err(refusal(&mut transaction, &root, &task_id, None, PlanStatus::Review).await);
        }
        finish(transaction, &root, &task_id).await
    }

    /// The head goes back to its member, the same thread, with `note` as what to do: from
    /// the queue to running, its lease started again. Its gate runs again when it comes
    /// back. Counted apart from a review's reworks, which it does not use up; a branch
    /// with nothing on it counts with the gate's tries.
    pub async fn queue_back(
        &self,
        thread: &str,
        task: &str,
        why: SentBack,
        note: &str,
        now: i64,
    ) -> Result<PlanTask, PlanError> {
        capped("the note", note, MAX_NOTE)?;
        let mut transaction = self.pool.begin().await?;
        let root = root_of(&mut transaction, thread).await?;
        let task_id = locate(&mut transaction, &root, task).await?;
        let conflict = why == SentBack::Conflict;
        let moved = sqlx::query(
            "UPDATE tasks SET status = 'running', lease_until = ?1, waits_on = NULL, note = ?2,
                 merge = CASE WHEN ?3 THEN 'conflict' ELSE 'waiting' END, merge_note = ?2,
                 queue_step = 'resolving', queue_gate = 1,
                 sync_attempts = sync_attempts + ?3, gate_attempts = gate_attempts + (1 - ?3),
                 updated_at = ?4
             WHERE task_id = ?5 AND thread_id = ?6 AND status = 'review' AND waits_on = 'merge'",
        )
        .bind(now.saturating_add(LEASE_MS))
        .bind(note)
        .bind(conflict)
        .bind(now)
        .bind(&task_id)
        .bind(&root)
        .execute(&mut *transaction)
        .await?
        .rows_affected();
        if moved == 0 {
            return Err(
                refusal(&mut transaction, &root, &task_id, None, PlanStatus::Running).await,
            );
        }
        settle_blocks(&mut transaction, &root, now).await?;
        finish(transaction, &root, &task_id).await
    }

    /// A task its member handed in after the queue sent it back enters the queue again at
    /// the back. Answers `Illegal` for any other task in review.
    pub async fn requeue(&self, thread: &str, task: &str) -> Result<PlanTask, PlanError> {
        let now = timestamp_ms()?;
        let mut transaction = self.pool.begin().await?;
        let root = root_of(&mut transaction, thread).await?;
        let task_id = locate(&mut transaction, &root, task).await?;
        let moved = sqlx::query(
            "UPDATE tasks SET waits_on = 'merge', merge = 'waiting', merge_note = '',
                 queue_step = NULL, queued_at = ?1, updated_at = ?1
             WHERE task_id = ?2 AND thread_id = ?3 AND status = 'review' AND waits_on IS NULL
               AND queue_step = 'resolving'",
        )
        .bind(now)
        .bind(&task_id)
        .bind(&root)
        .execute(&mut *transaction)
        .await?
        .rows_affected();
        if moved == 0 {
            return Err(refusal(&mut transaction, &root, &task_id, None, PlanStatus::Review).await);
        }
        finish(transaction, &root, &task_id).await
    }
}

/// The tasks of `plan` that wait in its merge queue, the head first: the oldest to enter
/// it, then by id.
pub fn queued(plan: Vec<PlanTask>) -> Vec<PlanTask> {
    let mut waiting: Vec<PlanTask> = plan
        .into_iter()
        .filter(|task| {
            task.status == PlanStatus::Review && task.waits_on == Some(super::WaitsOn::Merge)
        })
        .collect();
    waiting.sort_by(|a, b| {
        (a.queued_at.unwrap_or(0), &a.task_id).cmp(&(b.queued_at.unwrap_or(0), &b.task_id))
    });
    waiting
}
