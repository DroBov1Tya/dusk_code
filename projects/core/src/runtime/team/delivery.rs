//! The one question at the end of a team with a team branch: take it into the user's
//! branch, or keep it. Asked when the team ends, done or stopped (`offer`); answered by
//! the user from a client (`Launcher::team_deliver`). Neither runs while the merge queue
//! lands a task: the worker asks again once it is done.
//!
//! A yes merges the team branch into the user's checkout, the one git call there that
//! changes it: a fast-forward when the user's branch has nothing new, else a merge
//! commit. A checkout on another branch, with uncommitted changes, or whose branch
//! conflicts with the team branch is not touched: the branch is kept and the note says
//! so with its name. After a delivery the team's worktree goes, and the team branch and
//! each landed task's branch are deleted only as merged (`branch -d`). A no keeps the
//! branch; only the queue's worktree goes, so the user can check the branch out. Nothing
//! is ever pushed.

use std::path::Path;

use anyhow::{Context, Result, bail, ensure};
use dusk_protocol::thread::{DeliveryState, TaskMerge, TeamStatus, plural};
use tracing::{info, warn};

use super::{dispatch, events, integration, queue};
use crate::{
    project::git,
    runtime::Launcher,
    state::{PlanTask, TeamBranchRow, timestamp_ms},
    tools::git::folder,
};

/// The team of `lead` ended: asks the user to take its branch, with what it holds now.
/// A branch that holds nothing goes. Answers what the lead's end line adds: where the
/// work is.
pub(super) async fn offer(launcher: &Launcher, lead: &str) -> String {
    match ask(launcher, lead).await {
        Ok(words) => words,
        Err(error) => {
            warn!("team of thread {lead}: cannot offer its branch: {error:#}");
            String::new()
        }
    }
}

async fn ask(launcher: &Launcher, lead: &str) -> Result<String> {
    let state = &launcher.state;
    let Some(row) = integration::current(launcher, lead).await? else {
        return Ok(String::new());
    };
    // The head the queue lands now may still change the team branch: the worker asks
    // once its outcome is written (`queue::run`).
    if queue::busy(launcher, lead) {
        return Ok(format!(
            " The merge queue still lands a task on the team branch {}; the user is asked \
             once it is done.",
            row.name
        ));
    }
    let team = dispatch::folder(launcher, lead).await?;
    let plan = state.plan(lead).await?;
    let unmerged = unmerged_branches(&plan);
    let (commits, _) = git::apart(&team, &row.into, &row.name).await?;
    if commits == 0 {
        // Nothing landed: the branch and its worktree go, and the next run makes anew.
        integration::remove_worktree(launcher, lead, &team, &row).await?;
        if !git::remove_merged(&team, &row.name).await? {
            warn!("team of thread {lead}: the empty branch {} stays", row.name);
        }
        state.forget_team_branch(lead).await?;
        return Ok(unmerged);
    }
    let files = git::files_between(&team, &row.into, &row.name).await?.len();
    let mut tasks: Vec<String> = Vec::new();
    for subject in git::merges_between(&team, &row.into, &row.name, &[]).await? {
        if let Some(task) = queue::named_task(&subject, &plan)
            && !tasks.contains(&task.task_id)
        {
            tasks.push(task.task_id.clone());
        }
    }
    tasks.reverse();
    let commits = u32::try_from(commits).unwrap_or(u32::MAX);
    let files = u32::try_from(files).unwrap_or(u32::MAX);
    state.offer_delivery(lead, commits, files, &tasks).await?;
    Ok(format!(
        " The work is on the team branch {}: {}, {}, {}; the user is asked once to merge it \
         into {}.{unmerged}",
        row.name,
        plural(commits, "commit"),
        plural(files, "file"),
        plural(tasks.len(), "task"),
        row.into
    ))
}

/// ` Task branches not landed: agent/team-1, agent/team-2.`: where the work of tasks
/// the queue did not land is.
fn unmerged_branches(plan: &[PlanTask]) -> String {
    let branches: Vec<&str> = plan
        .iter()
        .filter(|task| task.merge != Some(TaskMerge::Merged))
        .filter_map(|task| task.branch.as_deref())
        .collect();
    match branches.is_empty() {
        true => String::new(),
        false => format!(" Task branches not landed: {}.", branches.join(", ")),
    }
}

impl Launcher {
    /// The user's answer to the ended team's question: `approve` merges the team branch
    /// into their branch, else it is kept. What was done is the delivery's note.
    pub async fn team_deliver(&self, lead: &str, approve: bool) -> Result<()> {
        let _one = self.team.pass.lock().await;
        let run = self
            .state
            .team_run(lead)
            .await?
            .context("no team has run in this chat")?;
        ensure!(
            run.status != TeamStatus::Running,
            "the team still runs; it asks once it is over"
        );
        // The worker holds the pass lock from its outcome until it asks again.
        ensure!(
            !queue::busy(self, lead),
            "the merge queue is still landing a task; the team asks again once it is done"
        );
        let row = run
            .branch
            .filter(|row| row.delivery == Some(DeliveryState::PendingApproval))
            .context("the team asks nothing about its branch now")?;
        let team = dispatch::folder(self, lead).await?;
        let (state, note) = match approve {
            true => deliver(self, lead, &team, &row).await?,
            false => {
                let removed = integration::remove_worktree(self, lead, &team, &row).await;
                let note = match removed {
                    Ok(()) => format!("Kept as {}; nothing was merged.", row.name),
                    Err(error) => format!(
                        "Kept as {}; nothing was merged. Its worktree stays: {error:#}",
                        row.name
                    ),
                };
                (DeliveryState::Kept, note)
            }
        };
        info!("team of thread {lead}: {note}");
        if !self.state.answer_delivery(lead, state, &note).await? {
            bail!("the team asks nothing about its branch now");
        }
        events::team(self, lead, timestamp_ms()?, true).await;
        Ok(())
    }
}

/// Merges the team branch into the user's checkout when it is ready for it, then
/// clears away what the team made; else keeps the branch, saying why.
async fn deliver(
    launcher: &Launcher,
    lead: &str,
    team: &Path,
    row: &TeamBranchRow,
) -> Result<(DeliveryState, String)> {
    let kept = |why: String| {
        Ok((
            DeliveryState::Kept,
            format!(
                "{why}. Nothing was merged; the team branch {} is kept for you.",
                row.name
            ),
        ))
    };
    let checkout = git::repository(team)
        .await
        .with_context(|| format!("{} is no longer a repository", team.display()))?;
    if checkout.branch.as_deref() != Some(row.into.as_str()) {
        return kept(format!(
            "{} is on {} now, not {}",
            checkout.top.display(),
            checkout.branch.as_deref().unwrap_or("a detached HEAD"),
            row.into
        ));
    }
    let dirty = git::unsaved(team, false).await?;
    if !dirty.is_empty() {
        return kept(format!(
            "{} has uncommitted changes ({})",
            checkout.top.display(),
            crate::tools::git::listed(&dirty)
        ));
    }
    let (_, behind) = git::apart(team, &row.into, &row.name).await?;
    let user = folder(&checkout.top);
    let how = match behind {
        0 => match git::fast_forward(&user, &row.name).await {
            Ok(_) => "fast-forwarded",
            Err(error) => return kept(format!("the fast-forward failed: {error:#}")),
        },
        _ => {
            if git::merges_cleanly(team, &row.into, &row.name).await? == Some(false) {
                return kept(format!("{} conflicts with {}", row.into, row.name));
            }
            let title = format!("Merge team branch {}", row.name);
            match git::merge_titled(&user, &row.name, &title).await {
                Ok(outcome) if outcome.conflicts.is_empty() => "merged with a merge commit",
                Ok(outcome) => {
                    // Only an old git that cannot check first gets here.
                    git::abort_merge(&user)
                        .await
                        .context("the conflicted merge could not be aborted")?;
                    return kept(format!(
                        "{} conflicts with {} in {}",
                        row.into,
                        row.name,
                        crate::tools::git::listed(&outcome.conflicts)
                    ));
                }
                Err(error) => return kept(format!("the merge failed: {error:#}")),
            }
        }
    };
    let left = clear(launcher, lead, team, row).await;
    Ok((
        DeliveryState::Delivered,
        format!("{} into {} ({how}).{left}", row.name, row.into),
    ))
}

/// After a delivery: the queue's worktree, the team branch and the branches of the
/// tasks it holds go, each deleted only as merged into the user's branch. Answers what
/// stayed.
async fn clear(launcher: &Launcher, lead: &str, team: &Path, row: &TeamBranchRow) -> String {
    let mut stayed: Vec<String> = Vec::new();
    if let Err(error) = integration::remove_worktree(launcher, lead, team, row).await {
        warn!("team of thread {lead}: its worktree stays: {error:#}");
        stayed.push("its worktree".into());
    }
    let mut branches = vec![row.name.clone()];
    let plan = launcher.state.plan(lead).await.unwrap_or_default();
    branches.extend(
        plan.iter()
            .filter(|task| row.tasks.contains(&task.task_id))
            .filter(|task| task.worktree.is_none())
            .filter_map(|task| task.branch.clone()),
    );
    for branch in branches {
        match git::remove_merged(team, &branch).await {
            Ok(true) => {}
            Ok(false) => stayed.push(branch),
            Err(error) => {
                warn!("team of thread {lead}: {branch} stays: {error:#}");
                stayed.push(branch);
            }
        }
    }
    match stayed.is_empty() {
        true => String::new(),
        false => format!(" Kept: {}.", stayed.join(", ")),
    }
}
