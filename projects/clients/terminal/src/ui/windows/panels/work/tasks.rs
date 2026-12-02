//! /team: the lead's tasks in plan order, each with its state, member and where its
//! branch's merge stands; enter opens the chosen one's card: its whole text, gate,
//! member, branch and what it handed in. Every text from the lead, a member or a program
//! is model text, drawn plain.

use ratatui::text::{Line, Span};

use dusk_protocol::thread::{
    DeliveryState, QueueStep, Task, TaskStatus, Team, TeamDelivery, task_card,
};

use super::{Keep, View, chip};
use crate::app::{
    App, TaskAsk, TaskList,
    work::{RETRY_NOTE, delivery_asked, retryable, team_runs, waits_for_user, work_tasks},
};
use crate::ui::text::format::printable;
use crate::ui::windows::{
    panels::frame::selectable,
    theme::{
        ACCENT, DONE, DOT, FAILED, NEGATIVE, ON, POSITIVE, TEXT, TEXT_MUTED, TEXT_SOFT, TOOL, bold,
        dim, fg, tone_fg,
    },
    wrap,
};

pub fn view(app: &App, list: &TaskList, width: usize) -> View {
    let tasks = work_tasks(&app.tasks);
    let selected = list.selected.min(tasks.len().saturating_sub(1));
    let chosen = tasks.get(selected).map(|(_, task)| *task);
    let team = app.team.as_ref();
    let hints = hints(list, chosen, delivery_asked(team), team_runs(team));
    if list.card
        && let Some(task) = chosen
    {
        return View {
            title: "task".into(),
            hints,
            lines: card(app, task, width),
            keep: Keep::Top(list.row),
            rows: Vec::new(),
        };
    }
    let mut lines = vec![Line::from(Span::styled(
        format!(" {}", summary(&tasks)),
        fg(TEXT_SOFT),
    ))];
    lines.extend(queue(app.team.as_ref(), &app.tasks, width));
    lines.push(Line::default());
    let mut rows = Vec::new();
    let title_room = width.saturating_sub(34);
    for (index, (number, task)) in tasks.iter().enumerate() {
        rows.push((lines.len(), index));
        lines.push(row(task, *number, title_room, index == selected));
    }
    View {
        title: "team tasks".into(),
        hints,
        keep: Keep::Line(rows.get(selected).map_or(0, |(line, _)| *line)),
        lines,
        rows,
    }
}

/// `2 running · 3 done · 1 needs you · 1 failed`.
fn summary(tasks: &[(usize, &Task)]) -> String {
    let count = |status: TaskStatus| tasks.iter().filter(|(_, t)| t.status == status).count();
    let needs = tasks
        .iter()
        .filter(|(_, task)| waits_for_user(task))
        .count();
    let mut parts = vec![
        format!("{} running", count(TaskStatus::Running)),
        format!("{} done", count(TaskStatus::Done)),
    ];
    if needs > 0 {
        parts.push(format!("{needs} needs you"));
    }
    for (status, word) in [
        (TaskStatus::Blocked, "blocked"),
        (TaskStatus::Failed, "failed"),
    ] {
        if count(status) > 0 {
            parts.push(format!("{} {word}", count(status)));
        }
    }
    parts.join(&format!(" {DOT} "))
}

/// `● #3 Write the tests  merge conflict      running`: its mark, number and words, the
/// chip of its branch, and its state.
fn row(task: &Task, number: usize, room: usize, selected: bool) -> Line<'static> {
    let (mark, color) = mark(task);
    let mut left = vec![
        Span::styled(format!(" {mark} "), fg(color)),
        Span::styled(format!("#{number} "), dim()),
        Span::raw(wrap::clip(&printable(&task.title()), room)),
    ];
    if let Some(branch) = &task.branch {
        left.push(Span::raw(" "));
        left.push(chip(branch.word(), tone_fg(branch.tone())));
        if let Some(place) = branch.queue {
            left.push(Span::styled(format!(" {place}."), dim()));
        }
    }
    let word = match waits_for_user(task) {
        true => "needs you",
        false => task.status.member_word(),
    };
    let owner = task
        .owner
        .as_ref()
        .map(|owner| format!("{} {DOT} ", printable(&owner.name)))
        .unwrap_or_default();
    selectable(
        left,
        Span::styled(format!("{owner}{word} "), fg(color)),
        selected,
    )
}

fn mark(task: &Task) -> (&'static str, ratatui::style::Color) {
    match task.status {
        _ if waits_for_user(task) => (ON, ACCENT),
        TaskStatus::Done => (DONE, POSITIVE),
        TaskStatus::Failed => (FAILED, NEGATIVE),
        TaskStatus::Running | TaskStatus::Review => (ON, ACCENT),
        TaskStatus::Blocked => (TOOL, tone_fg(task.status.tone())),
        TaskStatus::Open | TaskStatus::Claimed => (DOT, TEXT_MUTED),
    }
}

/// The team branch and its merge queue in order, the head with its step; then the
/// ended team's question, or what came of it. Nothing without a team branch.
fn queue(team: Option<&Team>, tasks: &[Task], width: usize) -> Vec<Line<'static>> {
    let Some(branch) = team.and_then(|team| team.branch.as_ref()) else {
        return Vec::new();
    };
    let title = |id: &str| {
        tasks
            .iter()
            .find(|task| task.task_id == id)
            .map_or_else(|| id.to_owned(), |task| printable(&task.title()))
    };
    let mut spans = vec![
        Span::styled(" merge queue ", fg(TEXT_SOFT)),
        Span::styled(printable(&branch.name), fg(TEXT)),
        Span::styled(format!(" from {}", printable(&branch.into)), dim()),
    ];
    if branch.queue.is_empty() {
        spans.push(Span::styled(format!(" {DOT} empty"), dim()));
    }
    for entry in &branch.queue {
        let color = match entry.step {
            QueueStep::Held | QueueStep::Resolving => tone_fg(dusk_protocol::thread::Tone::Warning),
            QueueStep::Waiting => TEXT_MUTED,
            _ => ACCENT,
        };
        let place = branch
            .position(&entry.task_id)
            .map_or_else(String::new, |place| format!("{place}. "));
        spans.push(Span::styled(format!(" {DOT} "), dim()));
        spans.push(Span::raw(format!(
            "{place}{} ",
            wrap::clip(&title(&entry.task_id), 28)
        )));
        spans.push(Span::styled(entry.step.word(), fg(color)));
    }
    let mut lines = margin(spans, width, 2);
    if let Some(delivery) = &branch.delivery {
        let (head, color) = match delivery.state {
            DeliveryState::PendingApproval => (
                format!("{}? m to answer", TeamDelivery::question(branch)),
                ACCENT,
            ),
            DeliveryState::Delivered => (format!("merged into {}", branch.into), POSITIVE),
            DeliveryState::Kept => (format!("kept as {}", branch.name), TEXT_SOFT),
        };
        let spans = vec![
            Span::styled(format!(" {}", printable(&head)), fg(color)),
            Span::styled(format!(" {DOT} {}", delivery.summary()), dim()),
        ];
        lines.extend(margin(spans, width, 2));
        if !delivery.note.trim().is_empty() {
            lines.extend(margin(
                vec![Span::styled(
                    format!(" {}", printable(&delivery.note)),
                    dim(),
                )],
                width,
                2,
            ));
        }
    }
    lines
}

/// The task's card: its title and head, its whole text, then each field the plan holds,
/// its member and what it handed in, and what the keys do for it.
fn card(app: &App, task: &Task, width: usize) -> Vec<Line<'static>> {
    let Some(card) = task_card(&app.tasks, &task.task_id) else {
        return vec![Line::styled(" This task is no longer in the plan.", dim())];
    };
    let mut lines = vec![
        Line::from(Span::styled(
            format!(
                " {}",
                wrap::clip(&printable(&card.title), width.saturating_sub(2))
            ),
            bold(TEXT),
        )),
        Line::from(Span::styled(
            format!(" {}", printable(&card.head)),
            fg(tone_fg(card.status.tone())),
        )),
        Line::default(),
    ];
    for part in task
        .description
        .lines()
        .filter(|line| !line.trim().is_empty())
    {
        lines.extend(margin(vec![Span::raw(printable(part))], width, 0));
    }
    lines.push(Line::default());
    let owner = card
        .owner
        .as_ref()
        .map(|owner| ("Member", printable(&owner.name)));
    let result =
        Some(("Result", task.result.trim().to_owned())).filter(|(_, text)| !text.is_empty());
    for (label, value) in owner
        .into_iter()
        .chain(card.fields.iter().cloned())
        .chain(result)
    {
        let mut first = true;
        for part in value.lines().filter(|line| !line.trim().is_empty()) {
            let head = match first {
                true => format!("{label:<11} "),
                false => " ".repeat(12),
            };
            first = false;
            let spans = vec![
                Span::styled(head, fg(TEXT_SOFT)),
                Span::styled(printable(part), fg(TEXT)),
            ];
            lines.extend(margin(spans, width, 12));
        }
    }
    let mut keys = Vec::new();
    if waits_for_user(task) {
        keys.push("c confirm: its gate is your confirmation".to_owned());
    }
    if retryable(task) {
        keys.push(format!("r retry: {RETRY_NOTE}"));
    }
    if let Some(owner) = &card.owner {
        keys.push(format!("o open {}'s chat", printable(&owner.name)));
    }
    if !keys.is_empty() {
        lines.push(Line::default());
        for key in keys {
            lines.extend(margin(vec![Span::styled(key, dim())], width, 2));
        }
    }
    lines
}

/// Spans wrapped to the width a space in from the window's edge; `indent` lines up the
/// rows after the first.
fn margin(spans: Vec<Span<'static>>, width: usize, indent: usize) -> Vec<Line<'static>> {
    wrap::words(spans, width.saturating_sub(1), indent)
        .into_iter()
        .map(|row| {
            let mut spans = vec![Span::raw(" ")];
            spans.extend(row);
            Line::from(spans)
        })
        .collect()
}

/// The keys at the bottom: a question while one is asked, else what the chosen task
/// allows.
fn hints(list: &TaskList, chosen: Option<&Task>, deliver: bool, stop: bool) -> String {
    match &list.asking {
        Some(TaskAsk::Deliver) => {
            return "merge the team branch into your branch? y merges  n keeps the branch  \
                    any other key asks later"
                .into();
        }
        Some(TaskAsk::Confirm(_)) => {
            return "confirm this task? y confirms  any other key keeps it waiting".into();
        }
        Some(TaskAsk::Retry(_)) => {
            return "retry this task and the ones after it? y retries  any other key keeps it"
                .into();
        }
        Some(TaskAsk::StopTeam) => {
            return "stop the team? y stops it  any other key keeps it working".into();
        }
        None => {}
    }
    let mut keys = vec![match list.card {
        true => "up/down scroll  enter list",
        false => "up/down choose  enter card",
    }];
    if chosen.is_some_and(waits_for_user) {
        keys.push("c confirm");
    }
    if chosen.is_some_and(retryable) {
        keys.push("r retry");
    }
    if chosen.is_some_and(|task| task.owner.is_some()) {
        keys.push("o its chat");
    }
    if deliver {
        keys.push("m merge team branch");
    }
    if stop {
        keys.push("s stop team");
    }
    keys.push("l log  p pulls");
    keys.push(if list.card { "esc list" } else { "esc close" });
    keys.join("  ")
}

#[cfg(test)]
mod tests {
    use dusk_protocol::thread::{GoalCheck, Task, TaskBranch, TaskMerge, TaskOwner, TaskStatus};

    use crate::app::{Panel, TaskList, WorkPanel, test_app};
    use crate::ui::windows::panels::work::tests::{drawn, keep};

    fn task(id: &str, status: TaskStatus, text: &str) -> Task {
        Task {
            task_id: id.into(),
            description: text.into(),
            done: status == TaskStatus::Done,
            status,
            ..Task::default()
        }
    }

    fn plan() -> Vec<Task> {
        let mut merged = task("a", TaskStatus::Done, "Add the cache layer");
        merged.branch = Some(Box::new(TaskBranch {
            name: "agent/team-aa".into(),
            merge: Some(TaskMerge::Merged),
            note: String::new(),
            queue: None,
            sync_attempts: 0,
            gate_attempts: 0,
        }));
        let mut conflict = task("b", TaskStatus::Done, "Expire entries in get()");
        conflict.branch = Some(Box::new(TaskBranch {
            name: "agent/team-bb".into(),
            merge: Some(TaskMerge::Conflict),
            note: "src/cache.rs".into(),
            queue: None,
            sync_attempts: 0,
            gate_attempts: 0,
        }));
        let mut waiting = task("c", TaskStatus::Review, "Check the release notes read well");
        waiting.gate = Some(GoalCheck::UserConfirmation);
        waiting.result = "Notes rewritten; three entries merged into one.".into();
        waiting.owner = Some(TaskOwner {
            thread_id: "t-c".into(),
            name: "Ember-0c".into(),
        });
        let mut failed = task("d", TaskStatus::Failed, "Write tests for expiry");
        failed.note = "cargo test failed: 2 of 14".into();
        vec![merged, conflict, waiting, failed]
    }

    /// The list says each task's merge, and a task that waits for the user says so.
    #[test]
    fn the_list_shows_merge_chips_and_who_waits() {
        let mut app = test_app();
        app.tasks = plan();
        app.panel = Some(Panel::Work(Box::new(WorkPanel::Tasks(TaskList::default()))));
        let lines = drawn(&mut app, 100, 20);
        keep("team-tasks", &lines);
        let text = lines.join("\n");
        assert!(text.contains(" merged "), "{text}");
        assert!(text.contains(" merge conflict "), "{text}");
        assert!(text.contains("needs you"), "{text}");
        assert!(text.contains("1 needs you"), "{text}");
    }

    /// The card holds the task's whole text, its gate, member, branch and result.
    #[test]
    fn the_card_holds_gate_member_and_result() {
        let mut app = test_app();
        app.tasks = plan();
        let list = TaskList {
            selected: 2,
            card: true,
            ..TaskList::default()
        };
        app.panel = Some(Panel::Work(Box::new(WorkPanel::Tasks(list))));
        let lines = drawn(&mut app, 100, 30);
        keep("team-card", &lines);
        let text = lines.join("\n");
        for wanted in [
            "Check the release notes read well",
            "your confirmation",
            "Ember-0c",
            "three entries merged",
            "c confirm",
        ] {
            assert!(text.contains(wanted), "{wanted}: {text}");
        }
    }
}
