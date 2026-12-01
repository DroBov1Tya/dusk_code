//! The team's integration branch as the store keeps it, on the chat's team row: its name,
//! the user's branch it came from, the worktree only its merge queue uses, and the one
//! question at the end. It stays across runs of the team until it was delivered or kept;
//! the next run after that makes a new one (`start_team`).

use dusk_protocol::thread::{DeliveryState, QueueEntry, QueueStep as Shown, TeamBranch};
use sqlx::{Row, sqlite::SqliteRow};

use super::{State, TeamError, Tx, root_of, stored, stored_count};
use dusk_protocol::thread::TaskMerge;

use crate::state::{PlanStatus, PlanTask, QueueStep, WaitsOn, queued};

/// The team branch of a chat's team, as stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamBranchRow {
    pub name: String,
    /// The user's branch it was made from and is delivered into.
    pub into: String,
    /// The worktree its merge queue works in; `None` once it was removed.
    pub dir: Option<String>,
    pub delivery: Option<DeliveryState>,
    pub commits: u32,
    pub files: u32,
    /// The tasks that landed on it, by id.
    pub tasks: Vec<String>,
    pub note: String,
}

impl State {
    /// Records the chat's new team branch and its worktree.
    pub async fn set_team_branch(
        &self,
        thread: &str,
        name: &str,
        into: &str,
        dir: &str,
    ) -> Result<(), TeamError> {
        self.write(
            thread,
            "UPDATE teams SET team_branch = ?, team_into = ?, team_dir = ?, delivery = NULL,
                 delivery_note = '' WHERE thread_id = ?",
            &[name, into, dir],
        )
        .await
    }

    /// The team branch's worktree was removed.
    pub async fn forget_team_dir(&self, thread: &str) -> Result<(), TeamError> {
        self.write(
            thread,
            "UPDATE teams SET team_dir = NULL WHERE thread_id = ?",
            &[],
        )
        .await
    }

    /// The branch had nothing to deliver and is gone: the next run makes a new one.
    pub async fn forget_team_branch(&self, thread: &str) -> Result<(), TeamError> {
        self.write(
            thread,
            "UPDATE teams SET team_branch = NULL, team_into = NULL, team_dir = NULL,
                 delivery = NULL, delivery_note = '' WHERE thread_id = ?",
            &[],
        )
        .await
    }

    /// Asks the user to take the team branch into theirs: `commits` and `files` it adds,
    /// and the `tasks` that landed on it.
    pub async fn offer_delivery(
        &self,
        thread: &str,
        commits: u32,
        files: u32,
        tasks: &[String],
    ) -> Result<(), TeamError> {
        let mut transaction = self.pool.begin().await?;
        let root = root_of(&mut transaction, thread).await?;
        sqlx::query(
            "UPDATE teams SET delivery = 'pending_approval', delivery_commits = ?,
                 delivery_files = ?, delivery_tasks = ?, delivery_note = ''
             WHERE thread_id = ? AND team_branch IS NOT NULL",
        )
        .bind(i64::from(commits))
        .bind(i64::from(files))
        .bind(serde_json::to_string(tasks).map_err(anyhow::Error::from)?)
        .bind(&root)
        .execute(&mut *transaction)
        .await?;
        transaction.commit().await?;
        Ok(())
    }

    /// Where the delivery stands now, with `note` saying what was done or why not. Only
    /// a question still asked is answered: false when none was.
    pub async fn answer_delivery(
        &self,
        thread: &str,
        state: DeliveryState,
        note: &str,
    ) -> Result<bool, TeamError> {
        let note: String = note.chars().take(600).collect();
        let mut transaction = self.pool.begin().await?;
        let root = root_of(&mut transaction, thread).await?;
        let answered = sqlx::query(
            "UPDATE teams SET delivery = ?, delivery_note = ?
             WHERE thread_id = ? AND delivery = 'pending_approval'",
        )
        .bind(delivery_name(state))
        .bind(&note)
        .bind(&root)
        .execute(&mut *transaction)
        .await?
        .rows_affected();
        transaction.commit().await?;
        Ok(answered == 1)
    }

    /// One update of the chat's team row with `values` bound before its thread id.
    async fn write(
        &self,
        thread: &str,
        update: &'static str,
        values: &[&str],
    ) -> Result<(), TeamError> {
        let mut transaction = self.pool.begin().await?;
        let root = root_of(&mut transaction, thread).await?;
        let mut query = sqlx::query(update);
        for value in values {
            query = query.bind(*value);
        }
        query.bind(&root).execute(&mut *transaction).await?;
        transaction.commit().await?;
        Ok(())
    }
}

pub(super) fn delivery_name(state: DeliveryState) -> &'static str {
    match state {
        DeliveryState::PendingApproval => "pending_approval",
        DeliveryState::Delivered => "delivered",
        DeliveryState::Kept => "kept",
    }
}

fn parse_delivery(text: &str) -> Option<DeliveryState> {
    [
        DeliveryState::PendingApproval,
        DeliveryState::Delivered,
        DeliveryState::Kept,
    ]
    .into_iter()
    .find(|state| delivery_name(*state) == text)
}

/// The team branch columns of a team row; `None` without one.
pub(super) fn decode(row: &SqliteRow) -> Result<Option<TeamBranchRow>, TeamError> {
    let name: Option<String> = row.try_get("team_branch")?;
    let Some(name) = name else {
        return Ok(None);
    };
    let delivery: Option<String> = row.try_get("delivery")?;
    let delivery = match delivery {
        Some(text) => {
            Some(parse_delivery(&text).ok_or_else(|| stored(format!("unknown delivery {text}")))?)
        }
        None => None,
    };
    let tasks: String = row.try_get("delivery_tasks")?;
    Ok(Some(TeamBranchRow {
        name,
        into: row
            .try_get::<Option<String>, _>("team_into")?
            .unwrap_or_default(),
        dir: row.try_get("team_dir")?,
        delivery,
        commits: stored_count(row, "delivery_commits")?,
        files: stored_count(row, "delivery_files")?,
        tasks: serde_json::from_str(&tasks).map_err(|error| stored(error.to_string()))?,
        note: row.try_get("delivery_note")?,
    }))
}

/// The team branch as clients see it, with its queue read from the plan of `root`.
pub(super) async fn shown(
    transaction: &mut Tx<'_>,
    root: &str,
    row: TeamBranchRow,
) -> Result<TeamBranch, TeamError> {
    let plan = super::super::tasks::plan_of(transaction, root)
        .await
        .map_err(TeamError::Plan)?;
    Ok(TeamBranch {
        name: row.name,
        into: row.into,
        queue: queue(plan),
        delivery: row
            .delivery
            .map(|state| dusk_protocol::thread::TeamDelivery {
                state,
                commits: row.commits,
                files: row.files,
                tasks: row.tasks,
                note: row.note,
            }),
    })
}

/// The queue in order: the tasks waiting to land, the head first with what it does;
/// then those back with their member; then those held for the lead.
fn queue(plan: Vec<PlanTask>) -> Vec<QueueEntry> {
    let entry = |task: &PlanTask, step| QueueEntry {
        task_id: task.task_id.clone(),
        step,
    };
    let resolving: Vec<QueueEntry> = plan
        .iter()
        .filter(|task| {
            task.queue_step == Some(QueueStep::Resolving)
                && matches!(
                    task.status,
                    PlanStatus::Claimed | PlanStatus::Running | PlanStatus::Review
                )
                && task.waits_on != Some(WaitsOn::Merge)
        })
        .map(|task| entry(task, Shown::Resolving))
        .collect();
    let held: Vec<QueueEntry> = plan
        .iter()
        .filter(|task| {
            task.status == PlanStatus::Review
                && task.waits_on == Some(WaitsOn::Lead)
                && matches!(task.merge, Some(TaskMerge::Held | TaskMerge::Conflict))
        })
        .map(|task| entry(task, Shown::Held))
        .collect();
    let mut entries: Vec<QueueEntry> = queued(plan)
        .iter()
        .map(|task| {
            let step = match task.queue_step {
                Some(QueueStep::Syncing) => Shown::Syncing,
                Some(QueueStep::Gating) => Shown::Gating,
                Some(QueueStep::Merging) => Shown::Merging,
                _ => Shown::Waiting,
            };
            entry(task, step)
        })
        .collect();
    entries.extend(resolving);
    entries.extend(held);
    entries
}
