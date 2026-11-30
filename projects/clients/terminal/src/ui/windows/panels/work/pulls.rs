//! /pulls: the chat's pull requests, newest first, each with its state and how its checks
//! stand; the chosen one unfolds to its checks. Enter opens its page in the browser. The
//! forge's text is plain and capped by the core; it is drawn plain all the same.

use ratatui::{
    style::Color,
    text::{Line, Span},
};

use dusk_protocol::project::{CheckStage, CheckState, Checks, PullState, PullStatus, ThreadPull};

use super::{Keep, View, chip};
use crate::app::{App, PullList, work::listed};
use crate::ui::text::format::printable;
use crate::ui::windows::{
    panels::{frame::selectable, threads::PULL_MARK},
    theme::{
        ACCENT, DONE, DOT, FAILED, NEGATIVE, ON, POSITIVE, TEXT, TEXT_MUTED, TEXT_SOFT, WARNING,
        dim, fg,
    },
    wrap,
};

/// The checks an unfolded pull request lists; the forge's page has the rest.
const CHECKS_SHOWN: usize = 8;

pub fn view(app: &App, list: &PullList, width: usize) -> View {
    let pulls = listed(&app.pulls);
    let selected = list.selected.min(pulls.len().saturating_sub(1));
    let mut lines = Vec::new();
    let mut rows = Vec::new();
    let mut keep = 0;
    for (index, kept) in pulls.iter().enumerate() {
        let pull = list.status(kept);
        let chosen = index == selected;
        if chosen {
            keep = lines.len();
        }
        rows.push((lines.len(), index));
        lines.push(head(kept, pull, width, chosen));
        if let Some(pull) = pull {
            lines.push(Line::from(vec![
                Span::raw("     "),
                checks_span(&pull.checks),
            ]));
            if chosen {
                lines.extend(check_lines(&pull.checks, width));
                keep = lines.len() - 1;
            }
        }
    }
    lines.push(Line::default());
    let note = match (&list.note, list.reading) {
        (_, true) => Some("reading the forge\u{2026}".to_owned()),
        (Some(note), false) => Some(printable(note)),
        (None, false) => None,
    };
    if let Some(note) = note {
        lines.push(Line::styled(format!(" {note}"), dim()));
    }
    View {
        title: "pull requests".into(),
        hints: "up/down choose  enter open  c checks page  r read again  t tasks  l log  esc close"
            .into(),
        lines,
        keep: Keep::Line(keep),
        rows,
    }
}

/// `⑂ merged  owner/repo #12  Fix the theme      +10 −3`.
fn head(kept: &ThreadPull, pull: Option<&PullStatus>, width: usize, chosen: bool) -> Line<'static> {
    let place = format!("{} #{}", printable(&kept.repository), kept.number);
    let (word, color) = pull.map_or(("unknown", TEXT_MUTED), |pull| state(pull.state));
    let title = pull.map(|pull| printable(&pull.title)).unwrap_or_default();
    let room = width.saturating_sub(place.len() + 30);
    let left = vec![
        Span::styled(format!(" {PULL_MARK} "), fg(color)),
        chip(word, color),
        Span::raw(format!(" {place}  ")),
        Span::styled(wrap::clip(&title, room), fg(TEXT)),
    ];
    let size = pull.map_or_else(String::new, |pull| {
        format!("+{} \u{2212}{} ", pull.added, pull.removed)
    });
    selectable(left, Span::styled(size, dim()), chosen)
}

/// The words and colour of a pull request's state, as the Overview says it.
pub fn state(state: PullState) -> (&'static str, Color) {
    match state {
        PullState::Open => ("open", POSITIVE),
        PullState::Merged => ("merged", ACCENT),
        PullState::Draft => ("draft", TEXT_MUTED),
        PullState::Closed => ("closed", TEXT_MUTED),
    }
}

/// `checks 4/6 passed · 1 failing · 1 running`, or that it has none.
fn checks_span(checks: &Checks) -> Span<'static> {
    if checks.total == 0 {
        return Span::styled("no checks", dim());
    }
    let mut text = format!("checks {}/{} passed", checks.passed, checks.total);
    if checks.failed > 0 {
        text.push_str(&format!(" {DOT} {} failing", checks.failed));
    }
    if checks.running > 0 {
        text.push_str(&format!(" {DOT} {} running", checks.running));
    }
    let color = match checks.state {
        Some(CheckState::Failing) => NEGATIVE,
        Some(CheckState::Pending) => WARNING,
        Some(CheckState::Passing) => POSITIVE,
        None => TEXT_SOFT,
    };
    Span::styled(text, fg(color))
}

/// The checks themselves, failed first as the core orders them.
fn check_lines(checks: &Checks, width: usize) -> Vec<Line<'static>> {
    let mut lines: Vec<Line> = checks
        .list
        .iter()
        .take(CHECKS_SHOWN)
        .map(|check| {
            let (mark, color) = match check.stage {
                CheckStage::Passed => (DONE, POSITIVE),
                CheckStage::Skipped => (DOT, TEXT_MUTED),
                CheckStage::Failed => (FAILED, NEGATIVE),
                CheckStage::Running => (ON, ACCENT),
                CheckStage::Queued => (DOT, TEXT_SOFT),
            };
            let name = match check.workflow.is_empty() {
                true => printable(&check.name),
                false => format!(
                    "{} {DOT} {}",
                    printable(&check.workflow),
                    printable(&check.name)
                ),
            };
            Line::from(vec![
                Span::styled(format!("       {mark} "), fg(color)),
                Span::raw(wrap::clip(&name, width.saturating_sub(10))),
            ])
        })
        .collect();
    let more = (checks.total as usize).saturating_sub(lines.len());
    if more > 0 {
        lines.push(Line::styled(
            format!("       {more} more: c opens the checks page"),
            dim(),
        ));
    }
    lines
}

#[cfg(test)]
mod tests {
    use dusk_protocol::project::{
        Check, CheckStage, CheckState, Checks, PullState, PullStatus, ThreadPull,
    };

    use crate::app::{Panel, PullList, WorkPanel, test_app};
    use crate::ui::windows::panels::work::tests::{drawn, keep};

    fn pull(number: u64, state: PullState, checks: Checks) -> PullStatus {
        PullStatus {
            number,
            title: format!("Pull {number}"),
            state,
            branch: "topic".into(),
            author: "someone".into(),
            created: None,
            updated: None,
            added: 10,
            removed: 3,
            files: Some(2),
            url: format!("https://github.com/o/r/pull/{number}"),
            checks_url: format!("https://github.com/o/r/pull/{number}/checks"),
            checks,
        }
    }

    /// Each pull request says its state and checks; the chosen one lists them.
    #[test]
    fn pulls_show_state_and_checks() {
        let mut app = test_app();
        let failing = Checks {
            total: 3,
            passed: 1,
            failed: 1,
            running: 1,
            state: Some(CheckState::Failing),
            list: vec![Check {
                name: "test".into(),
                workflow: "CI".into(),
                stage: CheckStage::Failed,
                url: String::new(),
                started: None,
                finished: None,
            }],
        };
        app.pulls = vec![
            ThreadPull {
                repository: "o/r".into(),
                number: 7,
                pull: Some(pull(7, PullState::Merged, Checks::default())),
                url: "https://github.com/o/r/pull/7".into(),
            },
            ThreadPull {
                repository: "o/r".into(),
                number: 9,
                pull: Some(pull(9, PullState::Open, failing)),
                url: "https://github.com/o/r/pull/9".into(),
            },
        ];
        app.panel = Some(Panel::Work(Box::new(WorkPanel::Pulls(PullList::default()))));
        let lines = drawn(&mut app, 100, 16);
        keep("pull-requests", &lines);
        let text = lines.join("\n");
        for wanted in [
            " open ",
            " merged ",
            "o/r #9",
            "1 failing",
            "CI \u{00B7} test",
        ] {
            assert!(text.contains(wanted), "{wanted}: {text}");
        }
    }
}
