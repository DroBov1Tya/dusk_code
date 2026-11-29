//! The merge of an isolated task's branch, once the task passed its gate and review: no
//! model call is made here. A task that passed waits in review for it (`WaitsOn::Merge`)
//! and the wave after it waits too, so the next tasks start from the merged work.
//!
//! One merge runs at a time for a team, the earliest wave first, so they land in the
//! order the plan's dependencies give. Each, in the core:
//! 1. what the member left uncommitted in its worktree is committed to the branch;
//! 2. the branch it merges into comes into it there first, so a conflict shows in the
//!    worktree and never in the user's folder; a conflict is aborted there and the task
//!    waits for the lead with the files named (`TaskMerge::Conflict`);
//! 3. the user's folder must be on that branch, with no uncommitted change in a file the
//!    merge touches;
//! 4. the user says yes to the merge, every time, as to the `branch` tool's merge into a
//!    branch of theirs, unless the chat is in full access;
//! 5. the merge, as a merge commit (`--no-ff`). One that fails is aborted; the folder is
//!    never left mid-merge without saying so.
//!
//! Anything else that stops it holds the task for the lead (`TaskMerge::Held`). The
//! lead's accept tries again; its reject sends the task back to resolve the conflict in
//! its worktree (`branch::resolve`); its skip gives it up and keeps the branch.
//!
//! Nothing of a running merge is stored: after a restart, or a team that ran again, a
//! pass starts the merge of every task that waits for one (`resume`).

use std::{future::Future, path::Path, pin::Pin, sync::Arc};

use anyhow::{Context, Result};
use dusk_protocol::thread::{TaskMerge, team_call_id};
use tracing::{info, warn};

use super::{branch, clean, dispatch, events, lead_lines, member};
use crate::{
    config::ApprovalPolicy,
    project::git,
    runtime::{Launcher, thread::start},
    state::{
        PassedBy, PlanError, PlanStatus, PlanTask, ThreadWorktree, WaitsOn, short_task_id, waves,
    },
    tools::{
        ToolContext,
        git::{conflicts, folder, has_markers, listed, merge_failed},
    },
};

/// How a merge ended.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Outcome {
    /// The branch is in the branch it was made from, or had nothing to add.
    Merged(String),
    /// These files conflict between the branch and the one it merges into.
    Conflict(Vec<String>),
    /// It could not run, for this reason.
    Held(String),
    /// Nobody can be asked now: the chat is not open. The next pass tries again.
    Later,
}

/// Starts the merge of the first task that waits for one, unless one runs for the team.
pub(super) async fn resume(launcher: &Launcher, lead: &str) -> Result<()> {
    if launcher.team.merges.lock().contains(lead) {
        return Ok(());
    }
    let plan = launcher.state.plan(lead).await?;
    let waves = waves(&plan);
    let next = plan
        .iter()
        .zip(&waves)
        .filter(|(task, _)| {
            task.status == PlanStatus::Review && task.waits_on == Some(WaitsOn::Merge)
        })
        .min_by_key(|(task, wave)| (**wave, task.created_at, task.task_id.clone()));
    let Some((task, _)) = next else {
        return Ok(());
    };
    if !launcher.team.merges.lock().insert(lead.to_owned()) {
        return Ok(());
    }
    tokio::spawn(run(launcher.clone(), lead.to_owned(), task.task_id.clone()));
    Ok(())
}

/// Runs one merge and moves its task by how it ended. Boxed, since the pass that follows
/// may start the next.
fn run(
    launcher: Launcher,
    lead: String,
    task_id: String,
) -> Pin<Box<dyn Future<Output = ()> + Send>> {
    Box::pin(async move {
        let outcome = match attempt(&launcher, &lead, &task_id).await {
            Ok(outcome) => outcome,
            Err(error) => Outcome::Held(format!("{error:#}")),
        };
        launcher.team.merges.lock().remove(&lead);
        // A stop of the core cut it off: what it says is no answer.
        if launcher.mailboxes.is_closed() || outcome == Outcome::Later {
            return;
        }
        match settle(&launcher, &lead, &task_id, outcome).await {
            Ok(()) => launcher.team_changed(&lead).await,
            Err(error) => warn!("merge of task {task_id}: {error:#}"),
        }
    })
}

/// The steps the module's doc names, up to the outcome.
pub(super) async fn attempt(launcher: &Launcher, lead: &str, task_id: &str) -> Result<Outcome> {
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
    let dir = Path::new(&record.dir);
    let origin = Path::new(&record.worktree_of);
    let top = git::repository(dir)
        .await
        .context("the worktree is no repository")?
        .top;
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
    let (ahead, behind) = git::apart(dir, &record.base, &record.branch).await?;
    if ahead == 0 {
        return Ok(Outcome::Merged(format!(
            "{} had nothing {} lacks",
            record.branch, record.base
        )));
    }
    // 2. The base into the branch, in the worktree.
    if behind > 0 {
        let outcome = git::merge(&folder(&top), &record.base).await?;
        if !outcome.conflicts.is_empty() {
            git::abort_merge(&folder(&top))
                .await
                .context("the conflicted merge in the worktree could not be aborted")?;
            return Ok(Outcome::Conflict(outcome.conflicts));
        }
    }
    // 3. The user's folder.
    let files = git::files_between(dir, &record.base, &record.branch).await?;
    if let Some(why) = unready(origin, &record, &files).await? {
        return Ok(Outcome::Held(why));
    }
    // 4. The user's yes.
    let config = launcher.config.current();
    let policy = member::lead_policy(state, &config, lead).await?;
    if policy != ApprovalPolicy::FullAccess {
        let Some(context) = asking(launcher, lead, task_id).await? else {
            return Ok(Outcome::Later);
        };
        let action = format!(
            "merge team task #{}'s branch {} ({} file{}: {}) into {} in {}",
            short_task_id(task_id),
            record.branch,
            files.len(),
            if files.len() == 1 { "" } else { "s" },
            listed(&files),
            record.base,
            origin.display()
        );
        if let Err(error) = context.ask_always(&action).await {
            return Ok(Outcome::Held(format!(
                "the merge was not allowed: {error:#}"
            )));
        }
        // The answer can take long: the folder is checked again.
        if let Some(why) = unready(origin, &record, &files).await? {
            return Ok(Outcome::Held(why));
        }
    }
    // 5. The merge.
    match git::merge_recorded(&folder(origin), &record.branch).await {
        Err(error) => Ok(Outcome::Held(format!(
            "{:#}",
            merge_failed(origin, error).await
        ))),
        Ok(outcome) if !outcome.conflicts.is_empty() => {
            let moved = anyhow::anyhow!("{} moved on during the merge", record.base);
            warn!(
                "merge of task {task_id}: {:#}",
                merge_failed(origin, moved).await
            );
            Ok(Outcome::Conflict(outcome.conflicts))
        }
        Ok(_) => Ok(Outcome::Merged(format!(
            "merged {} into {}",
            record.branch, record.base
        ))),
    }
}

/// Why the merge cannot go into the user's folder now: it is on another branch, or has
/// uncommitted changes in a file the merge touches, which git would refuse to overwrite.
async fn unready(
    origin: &Path,
    record: &ThreadWorktree,
    files: &[String],
) -> Result<Option<String>> {
    let there = git::repository(origin)
        .await
        .with_context(|| format!("{} is no longer a repository", origin.display()))?;
    if there.branch.as_deref() != Some(record.base.as_str()) {
        return Ok(Some(format!(
            "{} is on {} now, not {}",
            origin.display(),
            there.branch.as_deref().unwrap_or("a detached HEAD"),
            record.base
        )));
    }
    let touched: Vec<String> = git::unsaved(origin, false)
        .await?
        .into_iter()
        .filter(|path| files.contains(path))
        .collect();
    Ok((!touched.is_empty()).then(|| {
        format!(
            "{} has uncommitted changes in {}, which the merge would overwrite; commit or \
             stash them first",
            origin.display(),
            listed(&touched)
        )
    }))
}

/// The lead's clients, to ask the user through; `None` while the chat is not open.
async fn asking(launcher: &Launcher, lead: &str, task_id: &str) -> Result<Option<ToolContext>> {
    let Some(progress) = launcher
        .mailboxes
        .get(lead)
        .await
        .and_then(|mailbox| mailbox.progress(&team_call_id(task_id)))
    else {
        return Ok(None);
    };
    let state = &launcher.state;
    let team = dispatch::folder(launcher, lead).await?;
    let workspace = start::workspace(state, &launcher.paths, lead).await?;
    Ok(Some(ToolContext {
        scope: Arc::new(launcher.scope(&team, &workspace)?),
        config: launcher.config.current(),
        progress: Some(progress),
        approvals: Some(Arc::clone(&launcher.approvals)),
        state: Some(Arc::clone(state)),
        thread_id: lead.to_owned(),
    }))
}

/// `Team task #77aa01bc: add the login form`, one line.
fn message(task: &PlanTask) -> String {
    let title: String = crate::message::plain::plain(&task.description)
        .chars()
        .take(200)
        .collect();
    format!("Team task #{}: {title}", short_task_id(&task.task_id))
}

/// What the merge's outcome does to its task. Only a task that still waits for its merge
/// is moved: the lead may have failed it meanwhile.
async fn settle(launcher: &Launcher, lead: &str, task_id: &str, outcome: Outcome) -> Result<()> {
    let state = &launcher.state;
    let _one = launcher.team.pass.lock().await;
    let (merge, why) = match outcome {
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
            return Ok(());
        }
        Outcome::Conflict(files) => (
            TaskMerge::Conflict,
            format!("its merge conflicts in {}", listed(&files)),
        ),
        Outcome::Held(why) => (TaskMerge::Held, format!("its merge waits: {why}")),
        Outcome::Later => return Ok(()),
    };
    let why = clean::note(launcher, lead, &why).await;
    let task = match state.hold_merge(lead, task_id, merge, &why).await {
        Ok(task) => task,
        Err(PlanError::Illegal { .. }) => return Ok(()),
        Err(error) => return Err(error.into()),
    };
    info!("task {task_id}: {why}");
    lead_lines::merge(launcher, lead, &task, &why).await;
    events::task(launcher, lead, &task).await;
    Ok(())
}
