//! What the lead is told: one line when a task waits for it, failed or is blocked, and
//! one when the team ends or cannot go on. Tasks the core or the user passed meanwhile
//! are named at the start of the next of those. A line is 400 bytes at most; whatever a
//! member wrote is made plain and cut before it goes into one, so a member's answer can
//! neither forge a line nor fill the lead's context.
//!
//! Each line is stored under a uid of its task and state, so a pass that runs again, as
//! after a restart, tells the lead nothing twice.

use std::path::Path;

use dusk_protocol::thread::{TaskDuty, TeamStatus, plural};
use tracing::warn;

use crate::runtime::team::messages::clean;
use crate::{
    catalog::agents::GENERAL_AGENT,
    message::plain::plain,
    runtime::Launcher,
    state::{
        PlanStatus, PlanTask, State, TeamCounts, Thread, member_summary as summary, short_task_id,
        timestamp_ms,
    },
};

/// The most bytes of one line.
pub(in crate::runtime::team) const MAX_LINE: usize = 400;
/// The most characters of a member's text in a line.
const MAX_QUOTED: usize = 300;
/// Tasks named as done meanwhile at the start of a line.
const MAX_FOLDED: usize = 6;

/// The line a lead was last woken with: what the stall rule waits on.
#[derive(Clone)]
pub(in crate::runtime::team) struct Told {
    pub uid: String,
    /// The plan's newest change when the line was written.
    pub mark: i64,
    /// When it was written; tasks done after it are named in the next line.
    at: i64,
}

/// `text` as one plain piece of a line: a member's or a program's words, made plain
/// and cut to `max` characters. Only the start is read, so megabytes cost nothing.
pub(in crate::runtime::team) fn quoted(text: &str, max: usize) -> String {
    let start: String = text.chars().take(max.saturating_mul(4)).collect();
    let whole = plain(&start);
    let mut cut: String = whole.chars().take(max).collect();
    if cut.len() < whole.len() {
        cut.push('…');
    }
    cut.trim_end_matches('.').to_owned()
}

/// `head`, `text` and `tail` as one line of `MAX_LINE` bytes at most: `text`, the only
/// part of unknown length, is what gets cut.
fn line(head: &str, text: &str, tail: &str) -> String {
    let room = MAX_LINE.saturating_sub(head.len() + tail.len());
    format!("{head}{}{tail}", &text[..text.floor_char_boundary(room)])
}

/// `text` at `MAX_LINE` bytes at most, never inside a character.
fn cut(text: &str) -> &str {
    &text[..text.floor_char_boundary(MAX_LINE)]
}

/// `#77aa01bc`, or with who works on it: `#77aa01bc (Ember-0c, code-writer: add the
/// login form)`. `who` is `who` of the task, or empty.
fn named(task: &PlanTask, who: &str) -> String {
    let id = short_task_id(&task.task_id);
    match who.is_empty() {
        true => format!("#{id}"),
        false => format!("#{id} ({who})"),
    }
}

/// Who works on `task`, as a line names it: the member's name when one holds it, its
/// role and what it does (`Ember-0c, code-writer: add the login form`). Made plain.
pub(in crate::runtime::team) fn who(name: Option<&str>, task: &PlanTask) -> String {
    let role = quoted(task.role.as_deref().unwrap_or(GENERAL_AGENT), 32);
    let what = summary(task.duty, task.review_of.as_deref(), &task.description);
    match name {
        Some(name) => format!("{}, {role}: {what}", quoted(name, 32)),
        None => format!("{role}: {what}"),
    }
}

/// `who` of `task` with the name of its member thread, read from the store.
async fn who_of(launcher: &Launcher, member: Option<&str>, task: &PlanTask) -> String {
    let name = match member {
        Some(member) => match launcher.state.load_thread(member).await {
            Ok(thread) => thread.and_then(|thread| thread.name),
            Err(error) => {
                warn!("cannot read member {member}: {error:#}");
                None
            }
        },
        None => None,
    };
    who(name.as_deref(), task)
}

pub(in crate::runtime::team) fn review_line(
    folded: &str,
    task: &PlanTask,
    who: &str,
    result: &str,
    why: &str,
) -> String {
    let head = format!(
        "{folded}{} waits for you: {why}. Result: ",
        named(task, who)
    );
    // An isolated task's work is not in the lead's folder: a lead that looked there
    // accepted a task whose branch was empty.
    let tail = match task.worktree.is_some() {
        true => {
            ". Its work is in its own worktree, not in your folder: tasks show names it. \
             Accept or reject with tasks review."
        }
        false => ". Accept or reject with tasks review.",
    };
    line(&head, &quoted(result, MAX_QUOTED), tail)
}

pub(in crate::runtime::team) fn confirm_line(
    folded: &str,
    task: &PlanTask,
    who: &str,
    result: &str,
) -> String {
    let head = format!(
        "{folded}{} waits for the user to confirm it. Result: ",
        named(task, who)
    );
    let tail = ". Tell the user what to look at; only they can confirm it, the team goes on.";
    line(&head, &quoted(result, MAX_QUOTED), tail)
}

pub(in crate::runtime::team) fn failed_line(folded: &str, task: &PlanTask, who: &str) -> String {
    let head = format!("{folded}{} failed: ", named(task, who));
    // A task that could not be given out at all failed before any attempt. Each time
    // its work came back to be redone (a failed gate, a rejection) was one more: a task
    // failed by its gate ran it that many times, not once per member.
    let tail = match task.attempts {
        0 => ". Reopen it, edit it, skip it, or stop.".to_owned(),
        attempts => format!(
            " after {}. Reopen it, edit it, skip it, or stop.",
            plural(attempts.saturating_add(task.reworks), "attempt")
        ),
    };
    line(&head, &quoted(&task.note, MAX_QUOTED), &tail)
}

pub(in crate::runtime::team) fn blocked_line(folded: &str, task: &PlanTask, who: &str) -> String {
    let head = format!("{folded}{} blocked: ", named(task, who));
    let tail = ". Answer by reopening it and editing its brief, or skip it.";
    line(&head, &quoted(&task.note, MAX_QUOTED), tail)
}

/// `Nothing can start: 1 waits for you, 1 failed, 2 behind them; wave 2 waits for wave 1:
/// #a failed.` `held` names what holds the next wave, or is empty.
pub(in crate::runtime::team) fn stall_line(counts: &TeamCounts, held: &str) -> String {
    let waits = |count: u32, whom: &str| match count {
        1 => format!("1 waits for {whom}"),
        count => format!("{count} wait for {whom}"),
    };
    let behind = counts.total.saturating_sub(
        counts.done
            + counts.skipped
            + counts.failed
            + counts.review
            + counts.at_work
            + counts.ready,
    );
    let mut parts = Vec::new();
    if counts.for_lead > 0 {
        parts.push(waits(counts.for_lead, "you"));
    }
    let others = counts.review.saturating_sub(counts.for_lead);
    if others > 0 {
        parts.push(waits(others, "the user or a gate"));
    }
    if counts.failed > 0 {
        parts.push(format!("{} failed", counts.failed));
    }
    if behind > 0 {
        parts.push(format!("{behind} behind them"));
    }
    let held = match held.is_empty() {
        true => String::new(),
        false => format!("; {held}"),
    };
    if parts.is_empty() {
        return format!("Nothing can start: the plan has no task to give out{held}.");
    }
    format!("Nothing can start: {}{held}.", parts.join(", "))
}

/// A task waits for the lead's review, for the reason `why`.
pub(in crate::runtime::team) async fn review(
    launcher: &Launcher,
    lead: &str,
    member: &str,
    task: &PlanTask,
    result: &str,
    why: &str,
) {
    let folded = folded(launcher, lead).await;
    let who = who_of(launcher, Some(member), task).await;
    let line = review_line(&folded, task, &who, result, why);
    tell(launcher, lead, member, &uid(task), &line, true).await;
}

/// A task waits for the user's confirmation.
pub(in crate::runtime::team) async fn confirm(
    launcher: &Launcher,
    lead: &str,
    member: &Thread,
    task: &PlanTask,
    result: &str,
) {
    let folded = folded(launcher, lead).await;
    let who = who(member.name.as_deref(), task);
    let line = confirm_line(&folded, task, &who, result);
    tell(launcher, lead, &member.id, &uid(task), &line, true).await;
}

/// A task failed: its member's turns were lost three times, or its gate failed after
/// its last rework.
pub(in crate::runtime::team) async fn failed(launcher: &Launcher, lead: &str, task: &PlanTask) {
    let folded = folded(launcher, lead).await;
    let from = task.owner_thread_id.as_deref().unwrap_or(lead);
    let who = who_of(launcher, task.owner_thread_id.as_deref(), task).await;
    let line = failed_line(&folded, task, &who);
    tell(launcher, lead, from, &uid(task), &line, true).await;
}

/// A member said it cannot go on.
pub(in crate::runtime::team) async fn blocked(
    launcher: &Launcher,
    lead: &str,
    member: &Thread,
    task: &PlanTask,
) {
    let folded = folded(launcher, lead).await;
    let who = who(member.name.as_deref(), task);
    let line = blocked_line(&folded, task, &who);
    tell(launcher, lead, &member.id, &uid(task), &line, true).await;
}

pub(in crate::runtime::team) fn merge_line(
    folded: &str,
    task: &PlanTask,
    who: &str,
    why: &str,
) -> String {
    let head = format!(
        "{folded}{} passed but did not land on the team branch: ",
        named(task, who)
    );
    let tail = ". Accept it with tasks review to put it back in the merge queue, reject it \
                with text to have its member resolve it, or fail and skip it to keep its \
                branch unmerged.";
    line(&head, &quoted(why, MAX_QUOTED), tail)
}

/// The merge of a task that passed conflicted or could not run.
pub(in crate::runtime::team) async fn merge(
    launcher: &Launcher,
    lead: &str,
    task: &PlanTask,
    why: &str,
) {
    let folded = folded(launcher, lead).await;
    let from = task.owner_thread_id.as_deref().unwrap_or(lead);
    let who = who_of(launcher, task.owner_thread_id.as_deref(), task).await;
    let line = merge_line(&folded, task, &who, why);
    // Each hold of a merge is its own line: the task stays in review across them.
    let uid = format!("line:{}:merge:{}", task.task_id, task.updated_at);
    tell(launcher, lead, from, &uid, &line, true).await;
}

/// A line's uid: the task, where it stands, and which round of it this is. The retry
/// counts too: a reopen starts attempts and reworks again, and a line of the second try
/// under the uid of the first was never stored, so its lead read nothing and the stall
/// rule took the old line for the answer.
fn uid(task: &PlanTask) -> String {
    format!(
        "line:{}:{}:{}.{}.{}",
        task.task_id,
        task.status.as_str(),
        task.retries,
        task.attempts,
        task.reworks
    )
}

/// Stores `line` for the lead under `uid`, once. `wake` starts the lead's next turn on
/// it; without it the line waits for the lead's next request, as after a stop, which
/// must not start work again.
pub(in crate::runtime::team) async fn tell(
    launcher: &Launcher,
    lead: &str,
    from: &str,
    uid: &str,
    line: &str,
    wake: bool,
) {
    let state = &launcher.state;
    // A team that winds down wakes its lead with nothing: it was stopped, and a woken
    // lead could start the work again. The lines wait for its next request.
    let winding = matches!(
        state.team_run(lead).await,
        Ok(Some(run)) if run.status == TeamStatus::Running && run.winding.is_some()
    );
    let wake = wake && !winding;
    // The one way a line reaches the lead: a member's or a program's words in it are
    // cleared of secrets here, whoever built the line.
    let cleaned = clean::text(launcher, lead, line).await;
    let line = cut(&cleaned);
    let stored = match wake {
        // A chat is woken, never started, so no folder is used.
        true => {
            launcher
                .deliver_once(lead, from, uid, line, Path::new(""))
                .await
        }
        false => state.add_pending_once(lead, uid, line, Some(from)).await,
    };
    if let Err(error) = stored {
        return warn!("cannot tell thread {lead} of its team: {error:#}");
    }
    if !wake {
        return;
    }
    let (Ok(mark), Ok(at)) = (plan_mark(state, lead).await, timestamp_ms()) else {
        return;
    };
    let told = Told {
        uid: uid.to_owned(),
        mark,
        at,
    };
    launcher.team.told.lock().insert(lead.to_owned(), told);
}

/// When the plan last changed: the newest `updated_at` of its tasks.
pub(in crate::runtime::team) async fn plan_mark(state: &State, lead: &str) -> anyhow::Result<i64> {
    let plan = state.plan(lead).await?;
    Ok(plan.iter().map(|task| task.updated_at).max().unwrap_or(0))
}

/// The line the lead was last woken with, if this process wrote one.
pub(in crate::runtime::team) fn last_told(launcher: &Launcher, lead: &str) -> Option<Told> {
    launcher.team.told.lock().get(lead).cloned()
}

/// `Done meanwhile: #a (reviewed) #b. `: the tasks a gate, a reviewer or the user passed
/// since the lead was last told anything, which it was not woken for. Empty when there is none. After a
/// restart the last line is not known, and the tasks done since the run began are named.
async fn folded(launcher: &Launcher, lead: &str) -> String {
    let state = &launcher.state;
    let since = match last_told(launcher, lead) {
        Some(told) => told.at,
        None => match state.team_run(lead).await {
            Ok(Some(run)) => run.started_at,
            _ => return String::new(),
        },
    };
    let Ok(plan) = state.plan(lead).await else {
        return String::new();
    };
    let reviewed = |task: &PlanTask| {
        plan.iter()
            .any(|row| row.review_of.as_deref() == Some(task.task_id.as_str()))
    };
    // The lead passes a task without a gate or a review itself, and knows. Reviews and
    // the critic are the core's own rows.
    let done: Vec<&PlanTask> = plan
        .iter()
        .filter(|task| task.status == PlanStatus::Done && task.duty == TaskDuty::Work)
        .filter(|task| task.gate.is_some() || reviewed(task))
        .filter(|task| task.updated_at > since)
        .collect();
    if done.is_empty() {
        return String::new();
    }
    let mut ids: Vec<String> = done
        .iter()
        .take(MAX_FOLDED)
        .map(|task| match reviewed(task) {
            true => format!("#{} (reviewed)", short_task_id(&task.task_id)),
            false => format!("#{}", short_task_id(&task.task_id)),
        })
        .collect();
    if done.len() > MAX_FOLDED {
        ids.push(format!("and {} more", done.len() - MAX_FOLDED));
    }
    format!("Done meanwhile: {}. ", ids.join(" "))
}
