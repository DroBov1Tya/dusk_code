//! The words of a plan: a task's status, its row as the store keeps it, what a lead
//! writes into one, and the caps.

use super::queue::QueueStep;
use dusk_protocol::{
    config::ModelTier,
    model::Effort,
    thread::{GoalCheck, TaskDuty, TaskMerge},
};
use sqlx::{Row, sqlite::SqliteRow};

use super::{error::PlanError, files::TaskFiles};

/// Tasks not done in one plan.
pub const MAX_OPEN_TASKS: usize = 64;
/// Tasks one `add` makes.
pub const MAX_TASKS_AN_ADD: usize = 32;
/// Times a task is given out before a release fails it.
pub const MAX_ATTEMPTS: u32 = 3;
/// Times a task comes back from review before the next rejection fails it.
pub const MAX_REWORKS: u32 = 2;
/// Entries in a task's `files`.
pub const MAX_FILES: usize = 16;
/// How long a claim holds without a renewal.
pub const LEASE_MS: i64 = 120_000;
/// Tasks one task depends on. Not in the design: a bound for the walk of the graph.
pub const MAX_DEPENDENCIES: usize = 32;

/// A task's text, its acceptance and its brief, in characters: the top of the setting
/// `limits.plan_text_chars`, as the CHECKs of migration 0072 count it. The lead's tool
/// holds them to the setting itself. The description has no CHECK (the column is older).
pub const MAX_PLAN_TEXT: usize = dusk_protocol::config::bounds::MAX_PLAN_TEXT_CHARS as usize;
// In characters, as the CHECKs of migration 0036 count them.
pub const MAX_ROLE: usize = 128;
pub const MAX_PHASE: usize = 32;
pub const MAX_NOTE: usize = 600;
pub const MAX_KEY: usize = 64;
pub const MAX_MODEL: usize = 200;
/// A member's report or a reviewer's verdict, as migration 0047 caps it.
pub const MAX_RESULT: usize = 4000;
/// The goal a lead runs its team toward.
pub const MAX_GOAL: usize = 600;

/// The one status of a task; the names are the CHECK list of migration 0036.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlanStatus {
    Open,
    Claimed,
    Running,
    Blocked,
    Review,
    Done,
    Failed,
}

impl PlanStatus {
    pub const ALL: [Self; 7] = [
        Self::Open,
        Self::Claimed,
        Self::Running,
        Self::Blocked,
        Self::Review,
        Self::Done,
        Self::Failed,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Claimed => "claimed",
            Self::Running => "running",
            Self::Blocked => "blocked",
            Self::Review => "review",
            Self::Done => "done",
            Self::Failed => "failed",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|status| status.as_str() == text)
    }
}

/// What a member that cannot go on waits for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockedOn {
    /// A task of the same plan.
    Task(String),
    /// A row of `team_messages`.
    Message(i64),
}

/// `tasks.waits_on` as read back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WaitsOn {
    Task(String),
    Message(i64),
    /// A task in review that the core held for the lead whatever its gate says.
    Lead,
    /// A task in review that a reviewer row, by its id, checks.
    Review(String),
    /// A task in review that passed and waits for the core to merge its branch.
    Merge,
}

impl WaitsOn {
    pub(super) fn stored(&self) -> String {
        match self {
            Self::Task(id) => format!("task:{id}"),
            Self::Message(id) => format!("message:{id}"),
            Self::Lead => "lead".to_owned(),
            Self::Review(id) => format!("review:{id}"),
            Self::Merge => "merge".to_owned(),
        }
    }

    fn parse(text: &str) -> Option<Self> {
        if text == "lead" {
            return Some(Self::Lead);
        }
        if text == "merge" {
            return Some(Self::Merge);
        }
        if let Some(id) = text.strip_prefix("task:") {
            return Some(Self::Task(id.to_owned()));
        }
        if let Some(id) = text.strip_prefix("review:") {
            return Some(Self::Review(id.to_owned()));
        }
        text.strip_prefix("message:")?
            .parse()
            .ok()
            .map(Self::Message)
    }
}

/// A task of a plan, every column of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanTask {
    pub task_id: String,
    /// The root thread the plan belongs to.
    pub plan: String,
    pub description: String,
    pub status: PlanStatus,
    pub depends_on: Vec<String>,
    pub role: Option<String>,
    pub phase: String,
    pub acceptance: String,
    pub brief: String,
    pub gate: Option<GoalCheck>,
    pub files: TaskFiles,
    pub owner_thread_id: Option<String>,
    /// The thread that held it when it was last lost or handed back: the next claim
    /// gives it back to that member when it may (`runtime::team::member::give`).
    pub last_owner_thread_id: Option<String>,
    /// How often it was given back to its last owner; names each resume note once.
    pub resumes: u32,
    pub lease_until: Option<i64>,
    pub attempts: u32,
    pub reworks: u32,
    /// Times a failed try was retried in place: `attempts` and `reworks` start again then.
    pub retries: u32,
    /// When it was last retried; the review rounds of the new try count from then.
    pub retried_at: Option<i64>,
    pub waits_on: Option<WaitsOn>,
    pub note: String,
    pub gate_job: Option<String>,
    pub checkpoint: Option<String>,
    pub model: Option<String>,
    /// The tier the lead picked for the member's model; a role's own model is above it.
    pub tier: Option<ModelTier>,
    /// The effort the lead picked for the member.
    pub effort: Option<Effort>,
    /// The member's footer, or a reviewer's verdict; cleaned of secrets. Model text: data.
    pub result: String,
    pub duty: TaskDuty,
    /// For a review: the task it reviews.
    pub review_of: Option<String>,
    /// The lead gave it up, so it holds no wave.
    pub skipped: bool,
    /// Whether it works on a branch of its own: the lead's word, `None` for the team's
    /// default; fixed when it is given out.
    pub isolated: Option<bool>,
    /// Its branch, once it has one, and the worktree its member works in.
    pub branch: Option<String>,
    pub worktree: Option<String>,
    /// Where the merge of its branch stands; `None` while the work goes on.
    pub merge: Option<TaskMerge>,
    /// Why its merge waits for the lead.
    pub merge_note: String,
    /// Since when it waits in the team's merge queue; the oldest is the head.
    pub queued_at: Option<i64>,
    /// What the merge queue does with it now, or that it went back to its member.
    pub queue_step: Option<QueueStep>,
    /// Times the queue sent it back to resolve a conflict, and to fix its gate. Each
    /// count only grows, as each time names the note its member reads
    /// (`member::round_uid`); the lead's decision on a held merge moves both on to a
    /// fresh round (`QUEUE_TRIES`), so `sync_tries` and `gate_tries` start again.
    pub sync_attempts: u32,
    pub gate_attempts: u32,
    /// Its gate must run again on what the queue brought into its branch.
    pub queue_gate: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

impl PlanTask {
    /// Times the queue sent it back for a conflict since the lead last decided on it.
    pub fn sync_tries(&self) -> u32 {
        self.sync_attempts % (super::queue::QUEUE_TRIES + 1)
    }

    /// Times the queue sent it back for its gate since the lead last decided on it.
    pub fn gate_tries(&self) -> u32 {
        self.gate_attempts % (super::queue::QUEUE_TRIES + 1)
    }

    /// Done, or given up by the lead: the next wave does not wait for it.
    pub fn finished(&self) -> bool {
        self.status == PlanStatus::Done || self.skipped
    }
}

/// A task as a lead writes it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewTask {
    /// The lead's label for it, which other tasks of the same `add` name in `after`.
    pub key: Option<String>,
    pub description: String,
    /// What must be done first: keys of this `add`, or ids of tasks of the plan (or the
    /// ends of them). A key wins over an id that ends the same.
    pub after: Vec<String>,
    pub role: Option<String>,
    pub phase: String,
    pub acceptance: String,
    pub brief: String,
    pub gate: Option<GoalCheck>,
    pub files: TaskFiles,
    pub tier: Option<ModelTier>,
    pub effort: Option<Effort>,
    /// Works on a branch of its own; `None` takes the team's default.
    pub isolated: Option<bool>,
}

/// What an `edit` changes; `None` leaves a field as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TaskEdit {
    pub description: Option<String>,
    /// Ids of tasks of the plan, or the ends of them.
    pub after: Option<Vec<String>>,
    pub role: Option<Option<String>>,
    pub phase: Option<String>,
    pub acceptance: Option<String>,
    pub brief: Option<String>,
    pub gate: Option<Option<GoalCheck>>,
    pub files: Option<TaskFiles>,
    pub tier: Option<ModelTier>,
    pub effort: Option<Effort>,
    pub isolated: Option<bool>,
}

/// The columns `decode` reads, in front of the rest of a query.
macro_rules! select_tasks {
    ($rest:literal) => {
        concat!(
            "SELECT t.task_id, t.thread_id, t.description, t.status, t.depends_on, t.role, \
             t.phase, t.acceptance, t.brief, t.gate, t.files, t.owner_thread_id, \
             t.last_owner_thread_id, t.resumes, t.lease_until, t.attempts, t.reworks, \
             t.retries, t.retried_at, t.waits_on, t.note, t.gate_job, t.checkpoint, t.model, \
             t.tier, t.effort, t.result, \
             t.duty, t.review_of, t.skipped, t.isolated, t.branch, t.worktree, \
             CASE WHEN t.no_changes = 1 AND (t.merge = 'merged' OR t.merge IS NULL) \
             THEN 'no_changes' ELSE t.merge END AS merge, \
             t.merge_note, t.queued_at, t.queue_step, t.sync_attempts, t.gate_attempts, \
             t.queue_gate, t.created_at, t.updated_at FROM tasks t ",
            $rest
        )
    };
}
pub(super) use select_tasks;

pub(super) fn decode(row: &SqliteRow) -> Result<PlanTask, PlanError> {
    let status: String = row.try_get("status")?;
    let status = PlanStatus::parse(&status)
        .ok_or_else(|| PlanError::Store(anyhow::anyhow!("unknown task status {status}")))?;
    let depends_on: String = row.try_get("depends_on")?;
    let files: String = row.try_get("files")?;
    let files: Vec<String> = serde_json::from_str(&files)?;
    let gate: Option<String> = row.try_get("gate")?;
    let waits_on: Option<String> = row.try_get("waits_on")?;
    let tier: Option<String> = row.try_get("tier")?;
    let effort: Option<String> = row.try_get("effort")?;
    let effort = effort
        .as_deref()
        .map(Effort::parse)
        .transpose()
        .map_err(PlanError::Store)?
        .flatten();
    let duty: String = row.try_get("duty")?;
    let duty = TaskDuty::parse(&duty)
        .ok_or_else(|| PlanError::Store(anyhow::anyhow!("unknown task duty {duty}")))?;
    let skipped: i64 = row.try_get("skipped")?;
    let isolated: Option<i64> = row.try_get("isolated")?;
    let merge: Option<String> = row.try_get("merge")?;
    let queue_step: Option<String> = row.try_get("queue_step")?;
    let queue_gate: i64 = row.try_get("queue_gate")?;
    let count = |name: &str| -> Result<u32, PlanError> {
        let value: i64 = row.try_get(name)?;
        u32::try_from(value).map_err(|error| PlanError::Store(error.into()))
    };
    Ok(PlanTask {
        task_id: row.try_get("task_id")?,
        plan: row.try_get("thread_id")?,
        description: row.try_get("description")?,
        status,
        depends_on: serde_json::from_str(&depends_on)?,
        role: row.try_get("role")?,
        phase: row.try_get("phase")?,
        acceptance: row.try_get("acceptance")?,
        brief: row.try_get("brief")?,
        gate: gate.as_deref().map(serde_json::from_str).transpose()?,
        files: TaskFiles::new(files)?,
        owner_thread_id: row.try_get("owner_thread_id")?,
        last_owner_thread_id: row.try_get("last_owner_thread_id")?,
        resumes: count("resumes")?,
        lease_until: row.try_get("lease_until")?,
        attempts: count("attempts")?,
        reworks: count("reworks")?,
        retries: count("retries")?,
        retried_at: row.try_get("retried_at")?,
        waits_on: waits_on.as_deref().and_then(WaitsOn::parse),
        note: row.try_get("note")?,
        gate_job: row.try_get("gate_job")?,
        checkpoint: row.try_get("checkpoint")?,
        model: row.try_get("model")?,
        tier: tier.as_deref().and_then(ModelTier::parse),
        effort,
        result: row.try_get("result")?,
        duty,
        review_of: row.try_get("review_of")?,
        skipped: skipped == 1,
        isolated: isolated.map(|isolated| isolated == 1),
        branch: row.try_get("branch")?,
        worktree: row.try_get("worktree")?,
        merge: merge.as_deref().and_then(TaskMerge::parse),
        merge_note: row.try_get("merge_note")?,
        queued_at: row.try_get("queued_at")?,
        queue_step: queue_step.as_deref().and_then(QueueStep::parse),
        sync_attempts: count("sync_attempts")?,
        gate_attempts: count("gate_attempts")?,
        queue_gate: queue_gate == 1,
        created_at: row.try_get("created_at")?,
        updated_at: row.try_get("updated_at")?,
    })
}

/// Refuses text over its cap; the caller cuts, the store never does it silently.
pub(super) fn capped(what: &'static str, text: &str, max: usize) -> Result<(), PlanError> {
    // Bytes first: a text of `max` bytes or fewer cannot have more characters.
    if text.len() > max && text.chars().count() > max {
        return Err(PlanError::TooLong { what, max });
    }
    Ok(())
}

/// The checks of a task's texts that `add` and `edit` share.
pub(super) fn check_texts(
    description: Option<&str>,
    role: Option<&str>,
    phase: Option<&str>,
    acceptance: Option<&str>,
    brief: Option<&str>,
) -> Result<(), PlanError> {
    if let Some(description) = description {
        if description.trim().is_empty() {
            return Err(PlanError::Empty("the task's text"));
        }
        capped("the task's text", description.trim(), MAX_PLAN_TEXT)?;
    }
    if let Some(role) = role {
        if role.is_empty() {
            return Err(PlanError::Empty("the role"));
        }
        capped("the role", role, MAX_ROLE)?;
    }
    capped("the phase", phase.unwrap_or_default(), MAX_PHASE)?;
    capped(
        "the acceptance",
        acceptance.unwrap_or_default(),
        MAX_PLAN_TEXT,
    )?;
    capped("the brief", brief.unwrap_or_default(), MAX_PLAN_TEXT)
}
