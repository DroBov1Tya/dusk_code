//! The team's merge queue: isolated tasks that passed land on the team branch
//! (`integration`), strictly one at a time, the oldest to pass first. No model call is
//! made here, and only the queue writes to the team branch. Tasks that do not depend on
//! each other work on while it runs; a task whose dependency has not landed does not
//! start, since a task is done only once it landed.
//!
//! For the head, all in the core, with git told every folder:
//! 1. what its member left uncommitted in its worktree is committed to its branch; a
//!    conflict it was to resolve must be resolved;
//! 2. syncing: the team branch's tip is merged into the task's branch, in its worktree
//!    (a merge, never a rebase or a reset). A conflict is left there and the task goes back to its
//!    member with the files and what the tasks on the other side were for; it enters
//!    the queue again when it hands in. The third conflict holds it for the lead;
//! 3. gating: when the sync brought commits, or it comes back from its member, its
//!    command gate runs again in its worktree. A failure goes back to the member with the
//!    output, the third holds it for the lead;
//! 4. merging: its branch goes into the team branch as a merge commit (`--no-ff`) that
//!    names the task, in the team branch's worktree. The task is done; its worktree goes
//!    and its branch stays until the team branch is delivered (`delivery`).
//!
//! The queue's order and the head's step are in the store, so a restart, or a team that
//! runs again, goes on with the head from step 1 (`resume`): every step can run twice.

use std::{future::Future, path::Path, pin::Pin};

use anyhow::{Context, Result};
use dusk_protocol::thread::{TaskMerge, TeamStatus};
use tracing::{info, warn};

use super::{branch, clean, delivery, events, gate, integration, lead_lines};
use crate::{
    message::plain::plain,
    project::git,
    runtime::Launcher,
    state::{
        GoalCheck, PassedBy, PlanError, PlanTask, QueueStep, SentBack, short_task_id, timestamp_ms,
    },
    tools::git::{conflicts, folder, has_markers, listed},
};

/// Times the queue sends a task back for the same reason before the lead decides.
const MAX_TRIES: u32 = 2;
/// The tasks on the other side of a conflict a member is told of.
const MAX_SIDES: usize = 3;

/// How one turn of the queue with its head ended.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Outcome {
    /// On the team branch, or it had nothing to add.
    Merged(String),
    /// The team branch conflicts with it in these files; the merge waits in its worktree.
    Conflict(Vec<String>),
    /// Its gate failed on what the sync brought in: the note its member reads.
    GateFailed(String),
    /// It cannot land, for this reason.
    Held(String),
}

/// Starts the queue's worker on its head, unless it runs for the team.
pub(super) async fn resume(launcher: &Launcher, lead: &str) -> Result<()> {
    if launcher.team.queues.lock().contains(lead) {
        return Ok(());
    }
    let Some(head) = launcher.state.merge_queue(lead).await?.into_iter().next() else {
        return Ok(());
    };
    if !launcher.team.queues.lock().insert(lead.to_owned()) {
        return Ok(());
    }
    tokio::spawn(run(launcher.clone(), lead.to_owned(), head.task_id));
    Ok(())
}

/// Lands the head and moves it by how that ended. Boxed, since the pass that follows
/// starts the next.
fn run(
    launcher: Launcher,
    lead: String,
    task_id: String,
) -> Pin<Box<dyn Future<Output = ()> + Send>> {
    Box::pin(async move {
        let outcome = match land(&launcher, &lead, &task_id).await {
            Ok(outcome) => outcome,
            Err(error) => Outcome::Held(format!("{error:#}")),
        };
        launcher.team.queues.lock().remove(&lead);
        // A stop of the core cut it off: what it says is no answer.
        if launcher.mailboxes.is_closed() {
            return;
        }
        match settle(&launcher, &lead, &task_id, outcome).await {
            Ok(()) => launcher.team_changed(&lead).await,
            Err(error) => warn!("merge queue, task {task_id}: {error:#}"),
        }
    })
}

/// The steps the module's doc names, up to the outcome.
pub(super) async fn land(launcher: &Launcher, lead: &str, task_id: &str) -> Result<Outcome> {
    let state = &launcher.state;
    let task = state.plan_task(lead, task_id).await?;
    let branch = task.branch.clone().unwrap_or_default();
    let record = match &task.worktree {
        Some(dir) => state.worktree_at(dir).await?,
        None => None,
    };
    let Some(record) = record.filter(|record| Path::new(&record.dir).is_dir()) else {
        return Ok(Outcome::Held(format!(
            "its worktree is gone; the branch {branch} keeps its commits"
        )));
    };
    let trunk = integration::ensure(launcher, lead).await?;
    // The queue's own worktree holds nothing but the team branch: a merge a stop cut off
    // there is undone before anything else.
    if git::merging(&trunk.dir).await {
        git::abort_merge(&folder(&trunk.dir))
            .await
            .context("a merge cut off in the team branch's worktree could not be undone")?;
    }
    let dir = Path::new(&record.dir);
    let top = git::repository(dir)
        .await
        .context("the worktree is no repository")?
        .top;
    let mut gate_due = task.queue_gate;
    step(launcher, lead, task_id, QueueStep::Syncing, gate_due).await?;
    // 1. The member's work, committed; a conflict it was to resolve must be resolved.
    if git::merging(dir).await || !git::unsaved(dir, true).await?.is_empty() {
        let marked: Vec<String> = conflicts(dir)
            .await?
            .into_iter()
            .filter(|path| has_markers(&top.join(path)))
            .collect();
        if !marked.is_empty() {
            return Ok(Outcome::Conflict(marked));
        }
        git::stage_all(&folder(&top)).await?;
        // What was there may have been committed meanwhile, as by a member's own commit.
        if git::merging(dir).await || !git::unsaved(dir, true).await?.is_empty() {
            git::commit(&folder(&top), &message(&task)).await?;
        }
    }
    let (ahead, behind) = git::apart(dir, &trunk.name, &record.branch).await?;
    if ahead == 0 {
        return Ok(Outcome::Merged(format!(
            "{} had nothing {} lacks",
            record.branch, trunk.name
        )));
    }
    // 2. The team branch's tip into the task's branch, in its worktree.
    if behind > 0 {
        let synced = git::merge(&folder(&top), &trunk.name).await?;
        if !synced.conflicts.is_empty() {
            return Ok(Outcome::Conflict(synced.conflicts));
        }
        gate_due = true;
        step(launcher, lead, task_id, QueueStep::Syncing, gate_due).await?;
    }
    // 3. Its gate, on what came in.
    if gate_due && let Some(GoalCheck::Command { command }) = &task.gate {
        step(launcher, lead, task_id, QueueStep::Gating, gate_due).await?;
        match gate::recheck(launcher, lead, &task, command).await {
            Ok(None) => {}
            Ok(Some(note)) => return Ok(Outcome::GateFailed(note)),
            Err(error) => {
                return Ok(Outcome::Held(format!(
                    "its gate could not run again: {error:#}"
                )));
            }
        }
    }
    // 4. Into the team branch, in its worktree.
    step(launcher, lead, task_id, QueueStep::Merging, false).await?;
    let landed = git::merge_titled(&folder(&trunk.dir), &record.branch, &message(&task)).await?;
    if !landed.conflicts.is_empty() {
        // Only the queue moves the team branch, and the task's branch has its tip: this
        // is no conflict of the work. The merge is undone, the lead decides.
        git::abort_merge(&folder(&trunk.dir))
            .await
            .context("a failed merge into the team branch could not be undone")?;
        return Ok(Outcome::Held(format!(
            "merging into {} conflicted in {} although the branch had its tip",
            trunk.name,
            listed(&landed.conflicts)
        )));
    }
    Ok(Outcome::Merged(format!(
        "merged {} into {}",
        record.branch, trunk.name
    )))
}

/// Writes what the queue does with the head. A head the lead took out meanwhile is
/// no error here: the outcome finds it.
async fn step(
    launcher: &Launcher,
    lead: &str,
    task_id: &str,
    step: QueueStep,
    gate_due: bool,
) -> Result<()> {
    match launcher
        .state
        .set_queue_step(lead, task_id, step, gate_due)
        .await
    {
        Ok(task) => events::task(launcher, lead, &task).await,
        Err(PlanError::Illegal { .. }) => {}
        Err(error) => return Err(error.into()),
    }
    Ok(())
}

/// `Team task #77aa01bc: add the login form`, one line: the merge commit's message, which
/// is also how the queue finds the task on the other side of a conflict.
pub(super) fn message(task: &PlanTask) -> String {
    let title: String = plain(&task.description).chars().take(200).collect();
    format!("Team task #{}: {title}", short_task_id(&task.task_id))
}

/// The task a merge commit's message names, by the short id `message` wrote.
pub(super) fn named_task<'a>(subject: &str, plan: &'a [PlanTask]) -> Option<&'a PlanTask> {
    let rest = subject.strip_prefix("Team task #")?;
    let short = rest.split(':').next()?;
    plan.iter()
        .find(|task| short_task_id(&task.task_id) == short)
}

/// What the outcome does to the head. Only a task that still waits in the queue is
/// moved: the lead may have failed it meanwhile.
async fn settle(launcher: &Launcher, lead: &str, task_id: &str, outcome: Outcome) -> Result<()> {
    let state = &launcher.state;
    let _one = launcher.team.pass.lock().await;
    let task = state.plan_task(lead, task_id).await?;
    let held = match outcome {
        Outcome::Merged(how) => {
            let task = match state.pass_task(lead, task_id, PassedBy::Merge).await {
                Ok(task) => task,
                Err(PlanError::Illegal { .. } | PlanError::Gate { .. }) => {
                    warn!("task {task_id}: {how}, but it no longer waited for it");
                    return Ok(());
                }
                Err(error) => return Err(error.into()),
            };
            info!("task {task_id}: {how}");
            branch::finish(launcher, lead, &task).await;
            let task = state.plan_task(lead, task_id).await?;
            events::task(launcher, lead, &task).await;
            // A team that ended meanwhile asks again with what it holds now.
            if let Some(run) = state.team_run(lead).await?
                && run.status != TeamStatus::Running
            {
                delivery::offer(launcher, lead).await;
            }
            return Ok(());
        }
        Outcome::Conflict(files) if task.sync_attempts >= MAX_TRIES => {
            undo_sync(&task).await;
            format!(
                "it conflicted with the team branch {} times; last in {}",
                task.sync_attempts + 1,
                listed(&files)
            )
        }
        Outcome::Conflict(files) => {
            let note = conflict_note(launcher, lead, &task, &files).await;
            return back(launcher, lead, task_id, SentBack::Conflict, &note).await;
        }
        Outcome::GateFailed(note) if task.gate_attempts >= MAX_TRIES => {
            format!("its gate failed on the team branch: {note}")
        }
        Outcome::GateFailed(note) => {
            return back(launcher, lead, task_id, SentBack::Gate, &note).await;
        }
        Outcome::Held(why) => why,
    };
    let why = clean::note(launcher, lead, &format!("it waits to land: {held}")).await;
    let task = match state.hold_merge(lead, task_id, TaskMerge::Held, &why).await {
        Ok(task) => task,
        Err(PlanError::Illegal { .. }) => return Ok(()),
        Err(error) => return Err(error.into()),
    };
    info!("task {task_id}: {why}");
    lead_lines::merge(launcher, lead, &task, &why).await;
    events::task(launcher, lead, &task).await;
    Ok(())
}

/// Sends the head back to its member with `note`, unless the team stopped meanwhile: a
/// member told to stop gets no work, and the head waits in the queue for the next run.
async fn back(
    launcher: &Launcher,
    lead: &str,
    task_id: &str,
    why: SentBack,
    note: &str,
) -> Result<()> {
    let state = &launcher.state;
    let running = state
        .team_run(lead)
        .await?
        .is_some_and(|run| run.status == TeamStatus::Running && run.winding.is_none());
    if !running {
        return Ok(());
    }
    // A build prints what it was given: tokens, URLs with a password.
    let note = clean::note(launcher, lead, note).await;
    let task = match state
        .queue_back(lead, task_id, why, &note, timestamp_ms()?)
        .await
    {
        Ok(task) => task,
        Err(PlanError::Illegal { .. }) => return Ok(()),
        Err(error) => return Err(error.into()),
    };
    info!("task {task_id}: back to its member from the merge queue ({why:?})");
    events::task(launcher, lead, &task).await;
    Ok(())
}

/// A conflicted sync the lead now decides on is undone in the task's worktree, so the
/// worktree holds the member's own work again; the member's commits stay on its branch.
async fn undo_sync(task: &PlanTask) {
    let Some(dir) = task.worktree.as_deref().map(Path::new) else {
        return;
    };
    if !git::merging(dir).await {
        return;
    }
    if let Err(error) = git::abort_merge(&folder(dir)).await {
        warn!(
            "task {}: the conflicted sync stays: {error:#}",
            task.task_id
        );
    }
}

/// What a member sent back to resolve a conflict reads: the files, and what the tasks
/// on the team branch that changed them were for. The rework note adds how to go on
/// (`branch::resolve`).
async fn conflict_note(
    launcher: &Launcher,
    lead: &str,
    task: &PlanTask,
    files: &[String],
) -> String {
    let sides = match other_sides(launcher, lead, task, files).await {
        Ok(sides) => sides,
        Err(error) => {
            warn!("task {}: {error:#}", task.task_id);
            Vec::new()
        }
    };
    let sides = match sides.is_empty() {
        true => String::new(),
        false => format!(" The other side: {}.", sides.join("; ")),
    };
    let head = format!(
        "merge conflict: the team branch conflicts with yours in {}.",
        listed(files)
    );
    let tail = " Keep what both tasks meant, run your checks, and hand in.";
    let room = crate::state::MAX_NOTE.saturating_sub(head.len() + tail.len() + 8);
    let sides: String = sides.chars().take(room).collect();
    format!("{head}{sides}{tail}")
}

/// `#77aa01bc "add the login form"` for each task that landed on the team branch since
/// `task` branched and changed one of `files`, newest first.
async fn other_sides(
    launcher: &Launcher,
    lead: &str,
    task: &PlanTask,
    files: &[String],
) -> Result<Vec<String>> {
    let (Some(dir), Some(branch)) = (task.worktree.as_deref(), task.branch.as_deref()) else {
        return Ok(Vec::new());
    };
    let Some(trunk) = integration::current(launcher, lead).await? else {
        return Ok(Vec::new());
    };
    let dir = Path::new(dir);
    let subjects = git::merges_between(dir, branch, &trunk.name, files).await?;
    let plan = launcher.state.plan(lead).await?;
    let mut sides: Vec<String> = Vec::new();
    for subject in subjects {
        let Some(other) = named_task(&subject, &plan) else {
            continue;
        };
        let side = format!(
            "#{} \"{}\"",
            short_task_id(&other.task_id),
            lead_lines::quoted(&other.description, 120)
        );
        if !sides.contains(&side) {
            sides.push(side);
        }
        if sides.len() == MAX_SIDES {
            break;
        }
    }
    Ok(sides)
}
