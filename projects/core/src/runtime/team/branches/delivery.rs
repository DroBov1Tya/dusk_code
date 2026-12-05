//! The one question at the end of a team with a team branch: take it into the user's
//! branch, or keep it. Asked when the team ends, done or stopped (`offer`); answered by
//! the user from a client (`Launcher::team_deliver`). Neither runs while the merge queue
//! lands a task: the worker asks again once it is done. Only the user answers: the
//! lead's `deliver` raises the question again (`Launcher::team_raise_delivery`), as when
//! the user writes "merge it" to the chat, and merges nothing.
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

use crate::runtime::team::{
    branches::integration, branches::queue, dispatch, messages::events, messages::lead_lines,
};
use crate::{
    project::git,
    runtime::Launcher,
    state::{PlanTask, TeamBranchRow, timestamp_ms},
    tools::git::folder,
};

/// Files named in the line that says what landed.
const MAX_LANDED: usize = 12;

/// What the end of a team says of its branch.
#[derive(Default)]
pub(in crate::runtime::team) struct Offer {
    /// What the lead's end line adds: where the work is.
    pub words: String,
    /// A line of its own for the lead: the files on the team branch, read from git.
    pub landed: Option<String>,
}

/// The team of `lead` ended: asks the user to take its branch, with what it holds now.
/// A branch that holds nothing goes.
pub(in crate::runtime::team) async fn offer(launcher: &Launcher, lead: &str) -> Offer {
    let offer = match integration::current(launcher, lead).await {
        Ok(Some(row)) => ask(launcher, lead, row).await,
        Ok(None) => Ok(Offer::default()),
        Err(error) => Err(error),
    };
    // The queue still lands a task: what it works on stays until it asks again.
    if !queue::busy(launcher, lead) {
        sweep(launcher, lead).await;
    }
    offer.unwrap_or_else(|error| {
        warn!("team of thread {lead}: cannot offer its branch: {error:#}");
        Offer::default()
    })
}

/// What the ended team of `lead` leaves that holds nothing of its own goes: a branch
/// named for the team other than the one recorded (a step after the end made it again),
/// and the branches of its tasks that have no worktree, each only when the user's
/// branch has every commit of it. A worktree goes only when clean, a branch only by
/// `branch --delete`, never forced. Whatever stays is a warning.
async fn sweep(launcher: &Launcher, lead: &str) {
    let swept = async {
        let team = dispatch::folder(launcher, lead).await?;
        let Some(into) = git::repository(&team).await.and_then(|repo| repo.branch) else {
            return anyhow::Ok(());
        };
        let recorded = launcher
            .state
            .team_run(lead)
            .await?
            .and_then(|run| run.branch)
            .map(|row| row.name);
        let prefix = launcher
            .config
            .current()
            .version_control()
            .branch_prefix
            .clone();
        let known = git::names(&team).await?;
        let mut names: Vec<String> = known
            .iter()
            .filter(|name| integration::named_for(&prefix, lead, name))
            .filter(|name| recorded.as_deref() != Some(name.as_str()))
            .cloned()
            .collect();
        let plan = launcher.state.plan(lead).await?;
        names.extend(
            plan.iter()
                .filter(|task| task.worktree.is_none())
                .filter_map(|task| task.branch.clone())
                .filter(|name| known.contains(name) && recorded.as_ref() != Some(name)),
        );
        let trees = git::info(&folder(&team)).await?.worktrees;
        for name in names {
            let gone = async {
                let (ahead, _) = git::apart(&team, &into, &name).await?;
                if ahead > 0 {
                    return Ok(false);
                }
                if let Some(tree) = trees
                    .iter()
                    .find(|tree| tree.branch.as_ref() == Some(&name))
                {
                    git::remove_worktree(&folder(&team), &tree.path).await?;
                }
                git::remove_merged(&team, &name).await
            };
            match gone.await {
                Ok(_) => {}
                Err(error) => warn!("team of thread {lead}: {name} stays: {error:#}"),
            }
        }
        Ok(())
    };
    if let Err(error) = swept.await {
        warn!("team of thread {lead}: cannot clear what it left: {error:#}");
    }
}

/// The user kept the team branch: the task branches it has every commit of go, deleted
/// where it is checked out, as `branch --delete` takes a branch merged into HEAD there.
async fn drop_landed(launcher: &Launcher, lead: &str, row: &TeamBranchRow) {
    let Some(dir) = row.dir.as_deref().map(Path::new).filter(|dir| dir.is_dir()) else {
        return;
    };
    let plan = launcher.state.plan(lead).await.unwrap_or_default();
    for branch in plan
        .iter()
        .filter(|task| task.worktree.is_none())
        .filter_map(|task| task.branch.as_deref())
    {
        let gone = async {
            let (ahead, _) = git::apart(dir, &row.name, branch).await?;
            anyhow::ensure!(ahead == 0, "it has {ahead} commits {} lacks", row.name);
            git::remove_merged(dir, branch).await
        };
        if let Err(error) = gone.await {
            info!("team of thread {lead}: {branch} stays: {error:#}");
        }
    }
}

/// Asks the user about the team branch `row`, which the queue does not work on now.
async fn ask(launcher: &Launcher, lead: &str, row: TeamBranchRow) -> Result<Offer> {
    let state = &launcher.state;
    // The head the queue lands now may still change the team branch: the worker asks
    // once its outcome is written (`queue::run`).
    if queue::busy(launcher, lead) {
        return Ok(Offer {
            words: format!(
                " The merge queue still lands a task on the team branch {}; the user is \
                 asked once it is done.",
                row.name
            ),
            landed: None,
        });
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
        return Ok(Offer {
            words: unmerged,
            landed: Some(
                "Landed: nothing. No task of this team left a change on the team branch, \
                 so no file was created or changed by it."
                    .to_owned(),
            ),
        });
    }
    let changed = git::files_between(&team, &row.into, &row.name).await?;
    let files = changed.len();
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
    let ids: Vec<String> = tasks
        .iter()
        .map(|id| format!("#{}", crate::state::short_task_id(id)))
        .collect();
    let named: Vec<String> = changed
        .iter()
        .take(MAX_LANDED)
        .map(|path| lead_lines::quoted(path, 80))
        .collect();
    let more = match changed.len().saturating_sub(MAX_LANDED) {
        0 => String::new(),
        left => format!(" and {left} more"),
    };
    let landed = format!(
        "Landed on {} ({}), read from git: {}{more}. Not in {} until the user merges. Your \
         report's Changed names these files, whatever a member's report says.",
        row.name,
        ids.join(" "),
        named.join(", "),
        row.into
    );
    Ok(Offer {
        words: format!(
            " The work is on the team branch {}: {}, {}, {}; the user is asked in the chat \
             to merge it into {}, and only they answer.{unmerged}",
            row.name,
            plural(commits, "commit"),
            plural(files, "file"),
            plural(tasks.len(), "task"),
            row.into
        ),
        landed: Some(landed),
    })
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
    /// The lead's `deliver`: the question about the team branch is put to the user
    /// again, as when they wrote "merge it" to the chat instead of answering it. Nothing
    /// is merged here; only `team_deliver`, a client's request, answers. A branch the
    /// user kept before is offered again while git still has it. Answers what the lead
    /// reads.
    pub(crate) async fn team_raise_delivery(&self, lead: &str) -> Result<String> {
        let _one = self.team.pass.lock().await;
        let run = self
            .state
            .team_run(lead)
            .await?
            .context("no team has run in this chat: there is nothing to deliver")?;
        ensure!(
            run.status != TeamStatus::Running,
            "the team still runs; the user is asked when it ends"
        );
        ensure!(
            !queue::busy(self, lead),
            "the merge queue is still landing a task; the user is asked once it is done"
        );
        let row = run.branch.context(
            "this team has no team branch: its tasks were not isolated, so their work is \
             in the user's folder already and nothing waits to be merged",
        )?;
        match row.delivery {
            Some(DeliveryState::PendingApproval) => {}
            Some(DeliveryState::Delivered) => {
                bail!("the team branch was merged already: {}", row.note)
            }
            None | Some(DeliveryState::Kept) => {
                let team = dispatch::folder(self, lead).await?;
                ensure!(
                    git::names(&team).await?.contains(&row.name),
                    "the team branch {} is gone from the repository",
                    row.name
                );
                ask(self, lead, row.clone()).await?;
                let asked = self
                    .state
                    .team_run(lead)
                    .await?
                    .and_then(|run| run.branch)
                    .is_some_and(|row| row.delivery == Some(DeliveryState::PendingApproval));
                ensure!(asked, "the team branch {} holds nothing to merge", row.name);
            }
        }
        events::team(self, lead, timestamp_ms()?, true).await;
        Ok(format!(
            "asked: the user sees \"Merge team branch into {}\" in the chat and answers it \
             there, yes or no. Only they can; you merge nothing and add no task for it. \
             Tell them in one line to answer the merge question, and end your turn.",
            row.into
        ))
    }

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
                drop_landed(self, lead, &row).await;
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
        sweep(self, lead).await;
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
