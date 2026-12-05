//! What a member changed outside its task's files, from the change ledger. The ledger
//! walks the project around each command with the ignore rules, so build output and
//! other ignored paths never show. A change it cannot tell from another member's is
//! left out (`State::task_own_changes`): the check holds what is surely the member's.

use std::{path::Path, time::UNIX_EPOCH};

use anyhow::Result;

use crate::runtime::team::{members::contain, messages::lead_lines};
use crate::{
    project::git,
    runtime::Launcher,
    state::{PlanTask, Turn, overlaps},
};

/// Paths named in the line to the lead, and their most characters together.
const SHOWN: usize = 4;
const SHOWN_CHARS: usize = 160;

/// `changed outside its files: src/x.rs, notes.md and 2 more`, or `None` when every
/// change of the task's turns is inside its files. A task without files (a scout, a
/// reviewer, the critic) may change nothing: any change is `changed files but owns
/// none: ...`.
pub(in crate::runtime::team) async fn line(
    launcher: &Launcher,
    member: &str,
    task: &PlanTask,
) -> Result<Option<String>> {
    let files = task.files.entries();
    let changed = launcher
        .state
        .task_own_changes(member, &task.task_id)
        .await?;
    let outside: Vec<&String> = changed
        .iter()
        .filter(|path| !files.iter().any(|entry| overlaps(entry, path)))
        .collect();
    if outside.is_empty() {
        return Ok(None);
    }
    let mut shown: Vec<String> = Vec::new();
    let mut length = 0;
    for path in outside.iter().take(SHOWN) {
        let path = lead_lines::quoted(path, 80);
        if !shown.is_empty() && length + path.len() > SHOWN_CHARS {
            break;
        }
        length += path.len() + 2;
        shown.push(path);
    }
    let more = match outside.len() - shown.len() {
        0 => String::new(),
        left => format!(" and {left} more"),
    };
    let what = match files.is_empty() {
        true => "changed files but owns none",
        false => "changed outside its files",
    };
    Ok(Some(format!("{what}: {}{more}", shown.join(", "))))
}

/// `wrote outside its worktree, in the user's checkout: a.txt (left there as it is, on
/// no branch)`, or `None`: what the member of an isolated task changed in the checkout the
/// team was started in, during the turn that hands in. Two finds, both kept in the
/// ledger under that checkout: what the walk around its commands saw change there
/// (`contain::Watch`), and the task's own files that are uncommitted there and were
/// written since the turn began, unless another thread was seen to write them. Only
/// this turn's: a task sent back for it is not held again for the same file. The user
/// may have written such a file too: the lead judges, and the core changes nothing
/// there.
pub(in crate::runtime::team) async fn strays(
    launcher: &Launcher,
    member: &str,
    turn: &Turn,
    task: &PlanTask,
) -> Result<Option<String>> {
    let state = &launcher.state;
    let Some(dir) = &task.worktree else {
        return Ok(None);
    };
    let Some(record) = state.worktree_at(dir).await? else {
        return Ok(None);
    };
    let main = contain::checkout_of(Path::new(&record.worktree_of));
    // Not a checkout of its own after all: every change there is the task's.
    if contain::checkout_of(Path::new(dir)) == main {
        return Ok(None);
    }
    let checkout = main.to_string_lossy().into_owned();
    let since = turn.started_at;
    let mut found = state
        .task_strays(member, &task.task_id, &checkout, since)
        .await?;
    let late = written_since(launcher, member, task, &main, &record.worktree_of, since).await?;
    let late: Vec<String> = late
        .into_iter()
        .filter(|path| !found.contains(path))
        .collect();
    if !late.is_empty() {
        state
            .record_strays(member, &turn.turn_id, &checkout, &late)
            .await?;
        found.extend(late);
    }
    if found.is_empty() {
        return Ok(None);
    }
    let shown: Vec<String> = found
        .iter()
        .take(SHOWN)
        .map(|path| lead_lines::quoted(path, 80))
        .collect();
    let more = match found.len() - shown.len() {
        0 => String::new(),
        left => format!(" and {left} more"),
    };
    Ok(Some(format!(
        "wrote outside its worktree, in the user's checkout: {}{more} (left there as {}, \
         on no branch)",
        shown.join(", "),
        match found.len() {
            1 => "it is",
            _ => "they are",
        }
    )))
}

/// The task's own files that are uncommitted in the checkout `main` and were written
/// since `began`, relative to that checkout.
async fn written_since(
    launcher: &Launcher,
    member: &str,
    task: &PlanTask,
    main: &Path,
    project: &str,
    began: i64,
) -> Result<Vec<String>> {
    let state = &launcher.state;
    let files = task.files.entries();
    if files.is_empty() {
        return Ok(Vec::new());
    }
    // The task's files are named from the project's folder, git's from the checkout's top.
    let prefix = match git::repository(Path::new(project)).await {
        Some(repository) => repository.prefix,
        None => return Ok(Vec::new()),
    };
    let others = state.changed_by_others(member, project, began).await?;
    let mut late = Vec::new();
    for path in git::unsaved(main, true).await? {
        let Some(inside) = path.strip_prefix(prefix.as_str()) else {
            continue;
        };
        if !files.iter().any(|entry| overlaps(entry, inside)) || others.iter().any(|o| o == inside)
        {
            continue;
        }
        let written = std::fs::metadata(main.join(&path))
            .and_then(|file| file.modified())
            .ok()
            .and_then(|at| at.duration_since(UNIX_EPOCH).ok())
            .and_then(|at| i64::try_from(at.as_millis()).ok());
        if written.is_some_and(|written| written >= began) {
            late.push(path);
        }
    }
    Ok(late)
}
