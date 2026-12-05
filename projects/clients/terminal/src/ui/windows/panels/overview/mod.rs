//! /overview: how the thread's work stands, as text, in the Overview's order: progress,
//! members, isolated tasks' branches, tokens, context, changes, activity and the event
//! log. A section with nothing to say is left out; the last line names the keys of the
//! team's own panels.
//!
//! `context` (/context) and `jobs` (/jobs) are the Overview's parts that open on their own.

mod context;
mod jobs;

pub use context::context;
pub use jobs::jobs;

use ratatui::text::{Line, Span};

use dusk_protocol::thread::{
    LogKind, PlanCounts, Team, TeamMember, ThreadTokens, plural, role_name,
};

use dusk_protocol::project::{PullState, ThreadPull};

use super::chats::PULL_MARK;
use crate::app::{
    App, AtOnceEdit, OverviewView, compact_number,
    work::{waits_for_user, work_tasks},
};
use crate::ui::text::format::printable;
use crate::ui::windows::theme::{
    ACCENT, DONE, DOT, FAILED, NEGATIVE, ON, POSITIVE, TEXT, TEXT_MUTED, bold, dim, fg, tone_fg,
};

pub fn overview(app: &App, view: &OverviewView) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    if let Some(counts) = app.plan.filter(|counts| counts.total() > 0) {
        heading(&mut lines, "progress", plan_line(counts));
        if let Some(team) = &app.team {
            lines.push(status_line(team, "   "));
            if let Some(edit) = &view.at_once {
                lines.extend(at_once_lines(edit));
            }
            // What it used: shown, never a limit.
            let used = format!(
                "   {} {DOT} {} of {} at once",
                team.used_line(),
                team.used.at_once,
                team.at_once
            );
            lines.push(Line::from(Span::styled(used, dim())));
        }
    }
    if let Some(team) = app.team.as_ref().filter(|team| !team.members.is_empty()) {
        heading(&mut lines, "members", format!("{} at work", team.at_work()));
        // Each with its task, model and spend under it; tab chooses one, enter opens it.
        for (index, row) in team.member_rows(&app.tasks).iter().enumerate() {
            let chosen = view.member == Some(index);
            let mut line = member_line(
                &team.members[index],
                if chosen { " \u{203A} " } else { "   " },
            );
            if chosen {
                line = line.style(bold(TEXT));
            }
            lines.push(line);
            lines.push(Line::from(Span::styled(
                format!("     {}", printable(&row.line())),
                dim(),
            )));
        }
    }
    let tasks = work_tasks(&app.tasks);
    let waiting = tasks
        .iter()
        .filter(|(_, task)| waits_for_user(task))
        .count();
    if waiting > 0 {
        lines.push(Line::default());
        lines.push(Line::from(Span::styled(
            match waiting {
                1 => "   1 task waits for your confirmation: t lists it to confirm".to_owned(),
                count => format!("   {count} tasks wait for your confirmation: t lists them"),
            },
            bold(ACCENT),
        )));
    }
    let isolated: Vec<_> = tasks
        .iter()
        .filter_map(|(number, task)| Some((number, task, task.branch.as_ref()?)))
        .collect();
    if !isolated.is_empty() {
        heading(
            &mut lines,
            "branches",
            plural(isolated.len(), "isolated task"),
        );
        for (number, task, branch) in isolated {
            lines.push(Line::from(vec![
                Span::raw(format!("   #{number} {}", printable(&task.title()))),
                Span::raw("\t"),
                Span::styled(format!("{}  ", branch.word()), fg(tone_fg(branch.tone()))),
            ]));
        }
    }
    if app.tokens.model_calls > 0 {
        heading(&mut lines, "tokens", tokens_line(&app.tokens));
    }
    if !app.pulls.is_empty() {
        heading(
            &mut lines,
            "pull requests",
            plural(app.pulls.len(), "pull request"),
        );
        lines.extend(app.pulls.iter().rev().map(pull_line));
    }
    lines.push(Line::default());
    lines.extend(context(&view.context));
    let changes = &view.overview.changes;
    if changes.files > 0 {
        heading(&mut lines, "changes", changes.summary());
        for path in &changes.newest {
            lines.push(Line::from(vec![
                Span::raw(format!("   {}", printable(&path.path))),
                Span::raw("\t"),
                Span::styled(format!("+{} \u{2212}{}  ", path.added, path.removed), dim()),
            ]));
        }
    }
    let activity = &view.overview.activity;
    if activity.tool_runs > 0 || activity.agents_asked > 0 {
        heading(&mut lines, "activity", activity.summary());
        for tool in &activity.by_tool {
            lines.push(Line::from(vec![
                Span::raw(format!("   {}", printable(&tool.name))),
                Span::raw("\t"),
                Span::styled(format!("{}  ", tool.runs), dim()),
            ]));
        }
    }
    if !view.overview.log.is_empty() {
        heading(&mut lines, "event log", "newest first".into());
        for entry in &view.overview.log {
            let (glyph, color) = match entry.kind {
                LogKind::Started => (ON, ACCENT),
                LogKind::Done => (DONE, POSITIVE),
                LogKind::Stopped => (DOT, TEXT_MUTED),
                LogKind::Failed => (FAILED, NEGATIVE),
            };
            lines.push(Line::from(vec![
                Span::styled(format!("   {}  ", clock(entry.at)), dim()),
                Span::styled(format!("{glyph} "), fg(color)),
                Span::raw(entry.text.to_string()),
            ]));
        }
    }
    lines.push(Line::default());
    let mut more = vec!["l the whole activity log"];
    if !tasks.is_empty() {
        more.insert(0, "t the team's tasks");
    }
    if !app.pulls.is_empty() {
        more.push("p the pull requests and their checks");
    }
    lines.push(Line::from(Span::styled(
        format!(" {}", more.join(&format!(" {DOT} "))),
        dim(),
    )));
    lines
}

/// `⑂ Merged  owner/repo #12  Fix the theme  +10 −3`; one not read yet says so.
fn pull_line(kept: &ThreadPull) -> Line<'static> {
    let place = format!("{} #{}", printable(&kept.repository), kept.number);
    let Some(pull) = &kept.pull else {
        return Line::from(vec![
            Span::styled(format!("   {PULL_MARK} "), dim()),
            Span::styled("state unknown  ", dim()),
            Span::raw(place),
            Span::raw("\t"),
            Span::styled(format!("{}  ", printable(&kept.url)), dim()),
        ]);
    };
    let (word, color) = match pull.state {
        PullState::Open => ("open", POSITIVE),
        PullState::Merged => ("merged", ACCENT),
        PullState::Draft => ("draft", TEXT_MUTED),
        PullState::Closed => ("closed", TEXT_MUTED),
    };
    Line::from(vec![
        Span::styled(format!("   {PULL_MARK} "), fg(color)),
        Span::styled(format!("{word}  "), fg(color)),
        Span::raw(place),
        Span::styled(format!("  {}", printable(&pull.title)), dim()),
        Span::raw("\t"),
        Span::styled(format!("+{} \u{2212}{}  ", pull.added, pull.removed), dim()),
    ])
}

/// `plan 4/7 · ● 2 · ◆ 1`: done of all, at work, blocked.
pub fn plan_line(counts: PlanCounts) -> String {
    format!(
        "plan {}/{} {DOT} {ON} {} {DOT} \u{25C6} {}",
        counts.done,
        counts.total(),
        counts.at_work(),
        counts.blocked
    )
}

/// `running · 23 min`, or how the team ended and why, in a warning once it did.
pub fn status_line(team: &Team, indent: &str) -> Line<'static> {
    Line::from(Span::styled(
        format!("{indent}{}", team.progress_note()),
        fg(tone_fg(team.tone())),
    ))
}

/// `● Ember-0c coder running`, the dot in the colour of its task's state.
pub fn member_line(member: &TeamMember, indent: &str) -> Line<'static> {
    let (word, color) = (member.status.member_word(), tone_fg(member.status.tone()));
    let role = role_name(member.role.as_deref());
    Line::from(vec![
        Span::styled(format!("{indent}{ON} "), fg(color)),
        Span::styled(printable(&member.name), bold(TEXT)),
        Span::styled(format!(" {}", printable(role)), dim()),
        Span::raw("\t"),
        Span::styled(format!("{word}  "), fg(color)),
    ])
}

/// Members at once being changed, between the marks left and right step them by, and
/// why the last save was refused.
fn at_once_lines(edit: &AtOnceEdit) -> Vec<Line<'static>> {
    let mut lines = vec![Line::from(vec![
        Span::styled("   members at once  ", bold(TEXT)),
        Span::styled(format!("\u{2039} {} \u{203A}", edit.at_once), bold(ACCENT)),
    ])];
    if let Some(error) = &edit.error {
        lines.push(Line::from(Span::styled(
            format!("     {}", printable(error)),
            fg(NEGATIVE),
        )));
    }
    lines
}

fn tokens_line(tokens: &ThreadTokens) -> String {
    let mut line = format!(
        "{} spent {DOT} {}% from cache {DOT} {}",
        compact_number(tokens.spent_tokens()),
        tokens.cached_percent(),
        plural(tokens.model_calls, "call")
    );
    if let Some(cost) = tokens.cost() {
        line.push_str(&format!(" {DOT} {cost}"));
    }
    line
}

fn heading(lines: &mut Vec<Line<'static>>, name: &str, value: String) {
    lines.push(Line::default());
    lines.push(Line::from(vec![
        Span::styled(format!(" {name}"), bold(TEXT)),
        Span::raw("\t"),
        Span::styled(format!("{value}  "), bold(TEXT)),
    ]));
}

fn clock(at: i64) -> String {
    use chrono::{Local, TimeZone};
    Local
        .timestamp_millis_opt(at)
        .single()
        .map_or_else(|| "--:--".into(), |time| time.format("%H:%M").to_string())
}
