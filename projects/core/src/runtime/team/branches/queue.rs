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
//!    the queue again when it hands in. The third conflict holds it for the lead. A
//!    task with no command gate whose branch git says merges cleanly skips this step:
//!    step 4 makes the same merge, and the sync's commit would only repeat it;
//! 3. gating: when the sync brought commits, or it comes back from its member, its
//!    command gate runs again in its worktree. A failure goes back to the member with the
//!    output, the third holds it for the lead;
//! 4. merging: its branch goes into the team branch as a merge commit (`--no-ff`) that
//!    names the task, in the team branch's worktree. The task is done; its worktree goes
//!    and its branch stays until the team branch is delivered (`delivery`).
//!
//! A branch with no commit the team branch lacks is never merged and never counted as
//! one. A task that owns files goes back to its member, as a failed gate does and
//! with the same tries, then to the lead; the note asks for the brief's change or for
//! the words that none is needed, never for a file made up to have something to land.
//! A task that owns no file, or whose member said no change is needed and whose lead
//! accepted that (`NO_CHANGE`), is done so (`TaskMerge::NoChanges`), and its empty
//! branch goes with its worktree.
//!
//! What makes a commit: a member's own commits, or one commit of the core for what it
//! left uncommitted (step 1); a sync that brought commits into a gated task's branch
//! (step 2); and the one merge commit a task that lands (step 4), which the delivery
//! counts and a conflict's note names.
//!
//! The queue's order and the head's step are in the store, so a restart, or a team that
//! runs again, goes on with the head from step 1 (`resume`): every step can run twice.

use std::{future::Future, path::Path, pin::Pin};

use anyhow::{Context, Result};
use dusk_protocol::thread::{TaskMerge, TeamStatus};
use tracing::{info, warn};

use crate::runtime::team::{
    branches::branch, branches::delivery, branches::integration, checks::gate, messages::clean,
    messages::events, messages::lead_lines,
};
use crate::{
    message::plain::plain,
    project::git,
    runtime::Launcher,
    state::{
        GoalCheck, PassedBy, PlanError, PlanStatus, PlanTask, QUEUE_TRIES, QueueStep, SentBack,
        WaitsOn, short_task_id, timestamp_ms,
    },
    tools::git::{conflicts, folder, has_markers, listed},
};

/// How the note of a task sent back with nothing on its branch starts.
pub(in crate::runtime::team) const EMPTY: &str = "nothing to land";

/// How the note of a task starts that is held for the lead because its member said its
/// files need no change. The lead's accept ends such a task without a merge.
pub(in crate::runtime::team) const NO_CHANGE: &str = "its member says no change is needed";

/// The most characters of a commit's subject line.
const SUBJECT_CHARS: usize = 72;

/// The tasks on the other side of a conflict a member is told of.
const MAX_SIDES: usize = 3;

/// How one turn of the queue with its head ended.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::runtime::team) enum Outcome {
    /// On the team branch.
    Merged(String),
    /// Nothing on its branch that the team branch lacks, and the task owns no file:
    /// research or a check, done without a merge.
    NoChanges(String),
    /// Nothing on its branch that the team branch lacks, though the task owns files:
    /// its work is not there. The note its member reads.
    Empty(String),
    /// The team branch conflicts with it in these files; the merge waits in its worktree.
    Conflict(Vec<String>),
    /// Its gate failed on what the sync brought in: the note its member reads.
    GateFailed(String),
    /// It cannot land, for this reason.
    Held(String),
}

/// Starts the queue's worker on its head, unless it runs for the team.
pub(in crate::runtime::team) async fn resume(launcher: &Launcher, lead: &str) -> Result<()> {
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
        // The head counts as worked on until its outcome is written: a pass that came
        // between would start it a second time, and a delivery would take a team branch
        // that is about to change.
        let one = launcher.team.pass.lock().await;
        // A stop of the core cut it off: what it says is no answer.
        if launcher.mailboxes.is_closed() {
            launcher.team.queues.lock().remove(&lead);
            return;
        }
        let settled = settle(&launcher, &lead, &task_id, outcome).await;
        launcher.team.queues.lock().remove(&lead);
        // A team that ended meanwhile asks again with what it holds now.
        if settled.is_ok() && ended(&launcher, &lead).await {
            let offer = delivery::offer(&launcher, &lead).await;
            if let Some(landed) = offer.landed {
                let uid = format!("team:{lead}:landed:{task_id}");
                lead_lines::tell(&launcher, &lead, &lead, &uid, &landed, false).await;
            }
        }
        drop(one);
        match settled {
            Ok(()) => launcher.team_changed(&lead).await,
            Err(error) => warn!("merge queue, task {task_id}: {error:#}"),
        }
    })
}

/// Whether the team of `lead` ran and is over.
async fn ended(launcher: &Launcher, lead: &str) -> bool {
    match launcher.state.team_run(lead).await {
        Ok(run) => run.is_some_and(|run| run.status != TeamStatus::Running),
        Err(error) => {
            warn!("team of thread {lead}: {error:#}");
            false
        }
    }
}

/// Whether the queue of `lead` works on its head now. Read under the pass lock, which
/// the worker holds until the head's outcome is written.
pub(in crate::runtime::team) fn busy(launcher: &Launcher, lead: &str) -> bool {
    launcher.team.queues.lock().contains(lead)
}

/// The steps the module's doc names, up to the outcome.
pub(in crate::runtime::team) async fn land(
    launcher: &Launcher,
    lead: &str,
    task_id: &str,
) -> Result<Outcome> {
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
    // Its member may have switched branches or detached HEAD there: a commit or a sync
    // would then go to the wrong place.
    let checked_out = git::repository(dir).await.and_then(|repo| repo.branch);
    if checked_out.as_deref() != Some(record.branch.as_str()) {
        return Ok(Outcome::Held(format!(
            "its worktree has {} checked out, not its branch {}",
            checked_out.as_deref().unwrap_or("a detached HEAD"),
            record.branch
        )));
    }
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
    // A branch with nothing on it is never merged. Only a task that owns no file may
    // end so; one that does has its work somewhere else, or nowhere.
    if ahead == 0 {
        let how = format!("{} has nothing {} lacks", record.branch, trunk.name);
        // Its merge commit is on the team branch already: a stop came between the merge
        // and its outcome, and the step runs twice.
        let landed = git::merges_between(dir, &record.branch, &trunk.name, &[]).await?;
        if landed.contains(&subject(&task)) {
            return Ok(Outcome::Merged(format!("{how}: it was merged before")));
        }
        // The lead read its member's "no change needed" and accepted it.
        let agreed = task.note.starts_with(NO_CHANGE);
        return Ok(match task.files.entries().is_empty() || agreed {
            true => Outcome::NoChanges(how),
            false => Outcome::Empty(empty_note(&record.branch, task.files.entries())),
        });
    }
    // 2. The team branch's tip into the task's branch, in its worktree. Without a gate
    // to run on the result, a branch that merges cleanly goes straight to step 4.
    let gated = matches!(task.gate, Some(GoalCheck::Command { .. }));
    let sync = behind > 0
        && (gated || git::merges_cleanly(dir, &trunk.name, &record.branch).await? != Some(true));
    if sync {
        // Written before the merge: a stop right after it finds nothing behind, and the
        // gate must still run on what came in.
        gate_due = true;
        step(launcher, lead, task_id, QueueStep::Syncing, gate_due).await?;
        let synced = git::merge(&folder(&top), &trunk.name).await?;
        if !synced.conflicts.is_empty() {
            return Ok(Outcome::Conflict(synced.conflicts));
        }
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

/// What a member sent back with an empty branch reads. It names both ways on: the
/// change, when the brief asks for one, or the words that none is needed, which go to
/// the lead as a question. It never asks for a change by itself: a member told only to
/// "make the changes" for its files made one up to have something to land. Its folder
/// is in its card; a path here would pass the cleaner.
pub(in crate::runtime::team) fn empty_note(branch: &str, files: &[String]) -> String {
    format!(
        "{EMPTY}: nothing was committed on your branch {branch} and nothing is changed in \
         your folder, though the task names {}. Read your brief again. If it asks for a \
         change there, make it in your own folder, the worktree your card names, check \
         it with git status, and hand in. If it asks for no change, create and change \
         nothing, no placeholder either: answer Status: blocked, and under Open write \
         \"no change needed\" and why. The lead decides.",
        listed(files)
    )
}

/// `Team task #77aa01bc: add the login form`: the subject of a task's commits, `SUBJECT_CHARS`
/// at most, which is also how the queue finds the task on the other side of a conflict
/// and how the delivery counts the tasks that landed. The task's first sentence, made
/// plain, without backticks, a path as its last name only.
pub(in crate::runtime::team) fn subject(task: &PlanTask) -> String {
    let head = format!("Team task #{}: ", short_task_id(&task.task_id));
    let words: Vec<String> = plain(&task.description)
        .split_whitespace()
        .map(|word| {
            let word = word.replace('`', "");
            match word.starts_with('/') && word[1..].contains('/') {
                true => word
                    .trim_end_matches(|c: char| !c.is_alphanumeric())
                    .rsplit('/')
                    .next()
                    .unwrap_or_default()
                    .to_owned(),
                false => word,
            }
        })
        .filter(|word| !word.is_empty())
        .collect();
    let text = words.join(" ");
    let sentence = text
        .split_once(". ")
        .map_or(text.as_str(), |(first, _)| first);
    let room = SUBJECT_CHARS.saturating_sub(head.chars().count());
    let mut title: String = sentence.chars().take(room).collect();
    if title.chars().count() < sentence.chars().count() {
        title.pop();
        title = format!("{}\u{2026}", title.trim_end());
    }
    format!("{head}{}", title.trim_end_matches('.'))
}

/// A commit's whole message: the subject, and the task as the lead wrote it when the
/// subject does not hold all of it.
pub(in crate::runtime::team) fn message(task: &PlanTask) -> String {
    let subject = subject(task);
    let whole: String = plain(&task.description).chars().take(1000).collect();
    match subject.ends_with(whole.trim_end_matches('.')) {
        true => subject,
        false => format!("{subject}\n\n{whole}"),
    }
}

/// The task a merge commit's message names, by the short id `message` wrote.
pub(in crate::runtime::team) fn named_task<'a>(
    subject: &str,
    plan: &'a [PlanTask],
) -> Option<&'a PlanTask> {
    let rest = subject.strip_prefix("Team task #")?;
    let short = rest.split(':').next()?;
    plan.iter()
        .find(|task| short_task_id(&task.task_id) == short)
}

/// What the outcome does to the head. Only a task that still waits in the queue is
/// moved: the lead may have failed it meanwhile. The caller holds the pass lock.
async fn settle(launcher: &Launcher, lead: &str, task_id: &str, outcome: Outcome) -> Result<()> {
    let state = &launcher.state;
    let task = state.plan_task(lead, task_id).await?;
    if task.status != PlanStatus::Review || task.waits_on != Some(WaitsOn::Merge) {
        warn!("task {task_id}: left the merge queue meanwhile; {outcome:?} stands as it is");
        return Ok(());
    }
    let (merge, held) = match outcome {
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
        // The conflict stays in its worktree as it is, with whatever its member did on
        // it: the lead's reject hands it to the member again (`branch::resolve`).
        Outcome::Conflict(files) if task.sync_tries() >= QUEUE_TRIES => (
            TaskMerge::Conflict,
            format!(
                "it conflicted with the team branch {} times; last in {}",
                task.sync_tries() + 1,
                listed(&files)
            ),
        ),
        Outcome::Conflict(files) => {
            let note = conflict_note(launcher, lead, &task, &files).await;
            return back(launcher, lead, task_id, SentBack::Conflict, &note).await;
        }
        Outcome::NoChanges(how) => {
            let task = match state.pass_task(lead, task_id, PassedBy::Unchanged).await {
                Ok(task) => task,
                Err(PlanError::Illegal { .. } | PlanError::Gate { .. }) => {
                    warn!("task {task_id}: {how}, but it no longer waited for it");
                    return Ok(());
                }
                Err(error) => return Err(error.into()),
            };
            info!("task {task_id}: done without a merge, {how}");
            branch::finish(launcher, lead, &task).await;
            branch::drop_empty(launcher, lead, &task).await;
            let task = state.plan_task(lead, task_id).await?;
            events::task(launcher, lead, &task).await;
            return Ok(());
        }
        Outcome::Empty(_) if task.gate_tries() >= QUEUE_TRIES => (
            TaskMerge::Held,
            format!(
                "its branch {} had nothing to land {} times: no commit and no change in \
                 its worktree",
                task.branch.as_deref().unwrap_or_default(),
                task.gate_tries() + 1
            ),
        ),
        Outcome::Empty(note) => {
            return back(launcher, lead, task_id, SentBack::Empty, &note).await;
        }
        Outcome::GateFailed(note) if task.gate_tries() >= QUEUE_TRIES => (
            TaskMerge::Held,
            format!("its gate failed on the team branch: {note}"),
        ),
        Outcome::GateFailed(note) => {
            return back(launcher, lead, task_id, SentBack::Gate, &note).await;
        }
        Outcome::Held(why) => (TaskMerge::Held, why),
    };
    let why = clean::note(launcher, lead, &format!("it waits to land: {held}")).await;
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
        // Nothing works on it until the next run: it shows as waiting, not syncing.
        match state.idle_in_queue(lead, task_id).await {
            Ok(task) => events::task(launcher, lead, &task).await,
            Err(PlanError::Illegal { .. }) => {}
            Err(error) => return Err(error.into()),
        }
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
    let tail = " The result must hold what both tasks changed, not your side alone.";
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
