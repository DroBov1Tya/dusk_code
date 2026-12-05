//! The branch of an isolated task: a worktree beside the repository where its member
//! works, so members whose files overlap do not write over each other. It is cut from the
//! tip of the team branch (`integration`) when the task is given out, goes with the task
//! to its next member, and its worktree is removed once the merge queue landed it
//! (`queue`) or, when the team ends, if nothing is left uncommitted in it. The branch
//! itself stays until the team branch is delivered. A worktree with work in it is never
//! removed; a branch with commits is never deleted. The record in `thread_worktrees`
//! moves the member's tools there, across a restart too (`tools::git::scope_for`).

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use dusk_protocol::thread::{TaskDuty, TaskMerge};
use tracing::warn;

use crate::runtime::team::{branches::integration, dispatch, messages::events};
use crate::{
    project::git,
    runtime::Launcher,
    state::{Delivery, PlanStatus, PlanTask, TeamRun, ThreadWorktree, short_task_id},
    tools::git::{folder, free_name, listed},
};

/// Whether `task` works on a branch of its own. The lead's word for it decides; left
/// out, a task that names files does in a git repository (`git`), since two members
/// that write in the user's checkout write over each other and past the user's one
/// approval, and a task that names none (a scout) does when the team's `isolate` says
/// so. Reviews and the critic read and change nothing, so they never do.
pub(in crate::runtime::team) fn isolated(task: &PlanTask, run: &TeamRun, git: bool) -> bool {
    let default = run.worktrees || (git && !task.files.entries().is_empty());
    task.duty == TaskDuty::Work && task.isolated.unwrap_or(default)
}

/// Whether `task` writes in the user's checkout: work that names files and has no
/// branch of its own.
pub(in crate::runtime::team) fn writes_in_place(task: &PlanTask) -> bool {
    task.duty == TaskDuty::Work && task.isolated != Some(true) && !task.files.entries().is_empty()
}

/// The worktree of `task`, ready for `member`: the one it has, moved to `member` when
/// another held it; else one for its branch, made again when the team removed it; else a
/// new branch from the tip of the team branch. Run again, it changes nothing. Answers why
/// it cannot, for a task that then fails.
pub(in crate::runtime::team) async fn prepare(
    launcher: &Launcher,
    lead: &str,
    task: &PlanTask,
    member: &str,
) -> Result<Option<String>> {
    if task.isolated != Some(true) {
        return Ok(None);
    }
    match make(launcher, lead, task, member).await {
        Ok(()) => Ok(None),
        Err(error) => Ok(Some(format!("its own branch could not be made: {error:#}"))),
    }
}

async fn make(launcher: &Launcher, lead: &str, task: &PlanTask, member: &str) -> Result<()> {
    let state = &launcher.state;
    if let Some(dir) = &task.worktree
        && let Some(record) = state.worktree_at(dir).await?
    {
        if usable(Path::new(dir), &record.branch).await {
            if record.thread_id != member {
                state.move_thread_worktree(dir, member).await?;
            }
            return Ok(());
        }
        // Gone from disk: the record goes, and the branch gets a worktree again.
        state.remove_thread_worktree(&record.thread_id).await?;
    }
    if let Some(other) = state.thread_worktree(member).await? {
        bail!("its member works on {} already", other.branch);
    }
    let team = dispatch::folder(launcher, lead).await?;
    let repository = git::repository(&team)
        .await
        .context("the team's folder is not in a git repository")?;
    let trunk = integration::ensure(launcher, lead).await?;
    let base = trunk.name.clone();
    let names = git::names(&trunk.dir).await?;
    let branch = match &task.branch {
        Some(branch) => branch.clone(),
        None => {
            let name = format!("team-{}", short_task_id(&task.task_id));
            free_name(Some(&name), &task.task_id, &names)?
        }
    };
    // A branch git has is checked out as it is; a new one starts from the team branch's
    // tip. Git runs in the queue's worktree, never in the user's checkout.
    git::add_worktree(&folder(&trunk.dir), &branch, Some(&base)).await?;
    let made = git::info(&folder(&trunk.dir))
        .await?
        .worktrees
        .into_iter()
        .find(|tree| tree.branch.as_deref() == Some(branch.as_str()))
        .context("git made no worktree")?;
    let top = made
        .path
        .canonicalize()
        .context("the new worktree is not there")?;
    // A project inside a repository keeps its place inside the new checkout.
    let inner = top.join(&repository.prefix);
    let dir = match inner.is_dir() {
        true => inner.canonicalize()?,
        false => top.clone(),
    };
    let dir = text(&dir)?;
    let record = ThreadWorktree {
        thread_id: member.to_owned(),
        dir: dir.clone(),
        worktree_of: text(&team)?,
        project: text(&team)?,
        branch: branch.clone(),
        base,
        made_by: member.to_owned(),
    };
    if let Err(error) = state.add_thread_worktree(&record).await {
        // Nothing is in the new checkout yet, so it goes again without a trace.
        let _ = git::remove_worktree(&folder(&trunk.dir), &top).await;
        return Err(error);
    }
    state
        .set_task_branch(lead, &task.task_id, &branch, Some(&dir))
        .await?;
    Ok(())
}

/// Whether `dir` is still a checkout of `branch`.
async fn usable(dir: &Path, branch: &str) -> bool {
    dir.is_dir()
        && git::repository(dir)
            .await
            .is_some_and(|there| there.branch.as_deref() == Some(branch))
}

/// The folder a reviewer of `row` reads: the worktree of the task it reviews, when that
/// one has a branch of its own.
pub(in crate::runtime::team) fn review_folder(
    row: &PlanTask,
    plan: &[PlanTask],
) -> Option<PathBuf> {
    let reviewed = plan
        .iter()
        .find(|task| Some(&task.task_id) == row.review_of.as_ref())?;
    reviewed.worktree.as_deref().map(PathBuf::from)
}

/// The words a member sent back to resolve a merge conflict reads after the note: the
/// team branch comes into its worktree first, and the files left in conflict are named.
/// Done once, before the rework note `uid` is delivered; a merge already waiting there
/// is left as it is.
pub(in crate::runtime::team) async fn resolve(
    launcher: &Launcher,
    task: &PlanTask,
    uid: &str,
) -> Result<String> {
    if task.merge != Some(TaskMerge::Conflict) {
        return Ok(String::new());
    }
    let state = &launcher.state;
    if state.delivery(uid).await? != Delivery::None {
        return Ok(String::new());
    }
    let record = match &task.worktree {
        Some(dir) => state.worktree_at(dir).await?,
        None => None,
    };
    let Some(record) = record else {
        return Ok(String::new());
    };
    let dir = Path::new(&record.dir);
    let top = git::repository(dir)
        .await
        .context("the worktree is no repository")?
        .top;
    // The team branch it lands on now; an older task's record names the user's branch.
    let base = match integration::current(launcher, &task.plan).await? {
        Some(trunk) => trunk.name,
        None => record.base.clone(),
    };
    let conflicts = match git::merging(dir).await {
        true => crate::tools::git::conflicts(dir).await?,
        false => git::merge(&folder(&top), &base).await?.conflicts,
    };
    Ok(match conflicts.is_empty() {
        true => {
            format!("\n{base} merges into your branch cleanly now; check the work and hand in.")
        }
        false => format!(
            "\nMerging {base} into your branch left conflicts in {}. Resolve every conflict \
             marker there so that the file holds what both tasks changed: the other \
             side's lines are another task's finished work, and keeping only yours undoes \
             it. Where both cannot stand, as when one line must have one value, do not \
             choose: leave that conflict, answer Status: blocked and say under Open which \
             task's change would be lost, so the lead decides. Otherwise run your checks \
             and hand in; the core commits the merge. In Result say how each conflict \
             was resolved, and name any line of the other task that is not in the result.",
            listed(&conflicts)
        ),
    })
}

/// After the queue landed its branch: the worktree and its record go. The branch stays
/// until the team branch is delivered (`delivery`). Whatever cannot go is a warning; the
/// merge stands.
pub(in crate::runtime::team) async fn finish(launcher: &Launcher, lead: &str, task: &PlanTask) {
    let Some(dir) = &task.worktree else { return };
    let state = &launcher.state;
    let record = match state.worktree_at(dir).await {
        Ok(Some(record)) => record,
        Ok(None) => return,
        Err(error) => return warn!("task {}: {error:#}", task.task_id),
    };
    if let Err(error) = remove(launcher, lead, task, &record).await {
        warn!("task {}: the worktree {dir} stays: {error:#}", task.task_id);
    }
}

/// A task done with nothing on its branch: the branch goes, once git itself says the
/// team branch has every commit of it (`branch --delete` in the team branch's worktree,
/// never forced). Whatever cannot go is a warning.
pub(in crate::runtime::team) async fn drop_empty(launcher: &Launcher, lead: &str, task: &PlanTask) {
    let Some(branch) = &task.branch else { return };
    let gone = async {
        let trunk = integration::ensure(launcher, lead).await?;
        let (ahead, _) = git::apart(&trunk.dir, &trunk.name, branch).await?;
        anyhow::ensure!(ahead == 0, "it has {ahead} commits {} lacks", trunk.name);
        git::remove_merged(&trunk.dir, branch).await
    };
    match gone.await {
        Ok(true) => {}
        Ok(false) => warn!("task {}: the empty branch {branch} stays", task.task_id),
        Err(error) => warn!(
            "task {}: the branch {branch} stays: {error:#}",
            task.task_id
        ),
    }
}

/// The team of `lead` ended: the worktrees of its tasks still to do go when nothing is
/// uncommitted in them, so the next run makes them again from their branch; one with
/// work in it stays for the next member. A task in review keeps its worktree: its gate,
/// review or merge goes on with the next run. Answers the end line's note of what stayed.
pub(in crate::runtime::team) async fn wind_down(launcher: &Launcher, lead: &str) -> String {
    let plan = match launcher.state.plan(lead).await {
        Ok(plan) => plan,
        Err(error) => {
            warn!("team of thread {lead}: {error:#}");
            return String::new();
        }
    };
    let mut kept = Vec::new();
    for task in &plan {
        let Some(dir) = &task.worktree else { continue };
        if matches!(task.status, PlanStatus::Review | PlanStatus::Done) {
            continue;
        }
        match clean_up(launcher, lead, task, dir).await {
            Ok(true) => {}
            Ok(false) => kept.push(format!("#{}", short_task_id(&task.task_id))),
            Err(error) => warn!("task {}: its worktree stays: {error:#}", task.task_id),
        }
    }
    match kept.len() {
        0 => String::new(),
        1 => format!(
            " {} keeps its worktree: work is uncommitted there.",
            kept[0]
        ),
        _ => format!(
            " {} keep their worktrees: work is uncommitted there.",
            kept.join(" ")
        ),
    }
}

/// Removes the worktree at `dir` when it is clean; false when work is left in it.
async fn clean_up(launcher: &Launcher, lead: &str, task: &PlanTask, dir: &str) -> Result<bool> {
    let state = &launcher.state;
    let Some(record) = state.worktree_at(dir).await? else {
        if let Some(branch) = &task.branch {
            state
                .set_task_branch(lead, &task.task_id, branch, None)
                .await?;
        }
        return Ok(true);
    };
    if Path::new(dir).is_dir() && !git::unsaved(Path::new(dir), true).await?.is_empty() {
        return Ok(false);
    }
    remove(launcher, lead, task, &record).await?;
    // A branch with no commit of its own is gone with it; one with commits stays. Asked
    // where the team branch is checked out, which an empty task branch is merged into
    // even when the user's branch is not there yet.
    let merged_into = match integration::current(launcher, lead).await {
        Ok(Some(row)) => row.dir.map(PathBuf::from).filter(|dir| dir.is_dir()),
        _ => None,
    }
    .unwrap_or_else(|| PathBuf::from(&record.worktree_of));
    let _ = git::remove_merged(&merged_into, &record.branch).await;
    Ok(true)
}

/// Removes the worktree, its record and the task's note of it.
async fn remove(
    launcher: &Launcher,
    lead: &str,
    task: &PlanTask,
    record: &ThreadWorktree,
) -> Result<()> {
    let state = &launcher.state;
    let dir = Path::new(&record.dir);
    if dir.is_dir() {
        let top = git::repository(dir)
            .await
            .context("the worktree is no repository")?
            .top;
        git::remove_worktree(&folder(Path::new(&record.worktree_of)), &top).await?;
    }
    state.remove_thread_worktree(&record.thread_id).await?;
    let task = state
        .set_task_branch(lead, &task.task_id, &record.branch, None)
        .await?;
    events::task(launcher, lead, &task).await;
    Ok(())
}

fn text(path: &Path) -> Result<String> {
    path.to_str()
        .map(str::to_owned)
        .context("the folder is not valid UTF-8")
}
