//! The team's integration branch: `<prefix>team/<short id of the chat>`, made from the
//! commit the user's branch is on when a team with isolated tasks starts, in a worktree
//! beside the repository that only the merge queue uses. Isolated tasks branch from its
//! tip when they start, so a later task sees the work that landed before it; the queue
//! lands each on it (`queue`), and the user takes it into their branch once (`delivery`).
//! The user's checkout is only read here; git is told every folder (`git -C`).

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use dusk_protocol::thread::DeliveryState;

use crate::runtime::team::{branches::branch, dispatch};
use crate::{
    project::git,
    runtime::Launcher,
    state::{PlanStatus, TeamBranchRow},
    tools::git::folder,
};

/// The team branch and the worktree the queue works in.
#[derive(Debug, Clone)]
pub(in crate::runtime::team) struct Trunk {
    pub name: String,
    /// The top of its worktree.
    pub dir: PathBuf,
}

/// Makes the team branch when the plan of `lead` has an isolated task still to land and
/// the team has none yet. A folder outside a git repository has no isolated tasks, as
/// before: nothing is made, and such a task fails when it is given out.
pub(in crate::runtime::team) async fn prepare(launcher: &Launcher, lead: &str) -> Result<()> {
    let Some(run) = launcher.state.team_run(lead).await? else {
        return Ok(());
    };
    let plan = launcher.state.plan(lead).await?;
    let team = dispatch::folder(launcher, lead).await?;
    if git::repository(&team).await.is_none() {
        return Ok(());
    }
    let wanted = plan
        .iter()
        .any(|task| branch::isolated(task, &run, true) && task.status != PlanStatus::Done);
    if !wanted {
        return Ok(());
    }
    ensure(launcher, lead).await.map(drop)
}

/// The team branch of `lead`, with its worktree made again when it is gone; a new branch
/// when the team has none, or the last one was delivered or kept.
pub(in crate::runtime::team) async fn ensure(launcher: &Launcher, lead: &str) -> Result<Trunk> {
    let state = &launcher.state;
    let run = state
        .team_run(lead)
        .await?
        .with_context(|| format!("thread {lead} has no team"))?;
    let team = dispatch::folder(launcher, lead).await?;
    let current = run.branch.filter(|row| {
        !matches!(
            row.delivery,
            Some(DeliveryState::Delivered | DeliveryState::Kept)
        )
    });
    match current {
        Some(row) => reopen(launcher, lead, &team, row).await,
        None => make(launcher, lead, &team).await,
    }
}

/// The team branch as the team has it, if it has one that still takes work.
pub(in crate::runtime::team) async fn current(
    launcher: &Launcher,
    lead: &str,
) -> Result<Option<TeamBranchRow>> {
    Ok(launcher
        .state
        .team_run(lead)
        .await?
        .and_then(|run| run.branch)
        .filter(|row| {
            !matches!(
                row.delivery,
                Some(DeliveryState::Delivered | DeliveryState::Kept)
            )
        }))
}

async fn make(launcher: &Launcher, lead: &str, team: &Path) -> Result<Trunk> {
    let repository = git::repository(team)
        .await
        .context("the team's folder is not in a git repository")?;
    let into = repository.branch.clone().context(
        "the team's folder has no branch checked out (a detached HEAD): nothing to deliver into",
    )?;
    let prefix = launcher
        .config
        .current()
        .version_control()
        .branch_prefix
        .clone();
    let taken = git::names(team).await?;
    let name = free_name(&prefix, lead, &taken)?;
    git::add_worktree(&folder(team), &name, Some(&into)).await?;
    let dir = worktree_of(team, &name).await?;
    launcher
        .state
        .set_team_branch(lead, &name, &into, &text(&dir)?)
        .await?;
    Ok(Trunk { name, dir })
}

/// The worktree of a team branch the team has: as recorded, else made again for it.
async fn reopen(launcher: &Launcher, lead: &str, team: &Path, row: TeamBranchRow) -> Result<Trunk> {
    if let Some(dir) = row.dir.as_deref().map(PathBuf::from)
        && dir.is_dir()
        && git::repository(&dir)
            .await
            .is_some_and(|there| there.branch.as_deref() == Some(row.name.as_str()))
    {
        return Ok(Trunk {
            name: row.name,
            dir,
        });
    }
    if !git::names(team).await?.contains(&row.name) {
        bail!(
            "the team branch {} is gone from the repository; its merged work went with it",
            row.name
        );
    }
    git::add_worktree(&folder(team), &row.name, None).await?;
    let dir = worktree_of(team, &row.name).await?;
    launcher
        .state
        .set_team_branch(lead, &row.name, &row.into, &text(&dir)?)
        .await?;
    Ok(Trunk {
        name: row.name,
        dir,
    })
}

/// The top of the worktree git lists for `branch`.
async fn worktree_of(team: &Path, branch: &str) -> Result<PathBuf> {
    git::info(&folder(team))
        .await?
        .worktrees
        .into_iter()
        .find(|tree| tree.branch.as_deref() == Some(branch))
        .context("git made no worktree")?
        .path
        .canonicalize()
        .context("the new worktree is not there")
}

/// Removes the team branch's worktree when nothing is uncommitted in it; the branch
/// stays. Answers why it could not.
pub(in crate::runtime::team) async fn remove_worktree(
    launcher: &Launcher,
    lead: &str,
    team: &Path,
    row: &TeamBranchRow,
) -> Result<()> {
    if let Some(dir) = row.dir.as_deref().map(Path::new)
        && dir.is_dir()
    {
        git::remove_worktree(&folder(team), dir).await?;
    }
    launcher.state.forget_team_dir(lead).await?;
    Ok(())
}

/// Whether git's branch `name` is one `free_name` gives the team of `lead`: its own, or
/// one of the numbered ones beside it.
pub(in crate::runtime::team) fn named_for(prefix: &str, lead: &str, name: &str) -> bool {
    let Ok(base) = free_name(prefix, lead, &[]) else {
        return false;
    };
    name == base
        || name
            .strip_prefix(base.as_str())
            .and_then(|rest| rest.strip_prefix('-'))
            .is_some_and(|number| number.parse::<u32>().is_ok())
}

/// `<prefix>team/<the end of the chat's id>`, a number added while git has the name.
fn free_name(prefix: &str, lead: &str, taken: &[String]) -> Result<String> {
    let short: String = lead
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect();
    let short = &short[short.len().saturating_sub(8)..];
    if short.is_empty() {
        bail!("the chat's id has no letters or digits for a branch name");
    }
    for number in 1..100 {
        let name = match number {
            1 => format!("{prefix}team/{short}"),
            _ => format!("{prefix}team/{short}-{number}"),
        };
        git::check_branch(&name)?;
        if !taken.contains(&name) {
            return Ok(name);
        }
    }
    bail!("every name for {prefix}team/{short} is taken")
}

fn text(path: &Path) -> Result<String> {
    path.to_str()
        .map(str::to_owned)
        .context("the folder is not valid UTF-8")
}

#[cfg(test)]
mod tests {
    use super::free_name;

    #[test]
    fn a_team_branch_is_named_for_its_chat_with_the_prefix() {
        let lead = "0193a7c2-77aa-7bcd-8e01-1234abcd5678";
        assert_eq!(free_name("", lead, &[]).unwrap(), "team/abcd5678");
        assert_eq!(free_name("dusk/", lead, &[]).unwrap(), "dusk/team/abcd5678");
        let taken = ["dusk/team/abcd5678".to_owned()];
        assert_eq!(
            free_name("dusk/", lead, &taken).unwrap(),
            "dusk/team/abcd5678-2"
        );
    }
}
