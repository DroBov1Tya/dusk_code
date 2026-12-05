//! /jobs: background commands and their output.

use ratatui::text::{Line, Span};

use dusk_protocol::thread::{JobInfo, clock_words};

use super::super::frame::selectable;
use crate::app::JobsView;
use crate::ui::text::format::printable;
use crate::ui::windows::{
    theme::{ACCENT, DONE, DOT, FAILED, NEGATIVE, ON, POSITIVE, TEXT, TEXT_MUTED, bold, dim, fg},
    wrap,
};

/// Rows of the chosen job's output the window shows: the end, where a failure is.
pub const JOB_OUTPUT_ROWS: usize = 12;
/// Rows of the chosen job's command the window shows.
const JOB_COMMAND_ROWS: usize = 4;

/// The jobs, one row each by name, and under the chosen one, when it is open, its
/// command and what it printed.
pub fn jobs(view: &JobsView, width: usize) -> Vec<Line<'static>> {
    let now = dusk_protocol::system::now_ms();
    let mut lines: Vec<Line<'static>> = view
        .jobs
        .iter()
        .enumerate()
        .map(|(index, job)| {
            let (mark, color) = job_mark(job);
            let state = if job.running || job.status == "completed" {
                let end = job.finished_at.unwrap_or(now);
                clock_words(end.saturating_sub(job.started_at))
            } else {
                job.status.replace('_', " ")
            };
            let state = wrap::clip(&state, 12);
            let name_width = width.saturating_sub(4 + 2 + 12);
            selectable(
                vec![
                    Span::styled(format!(" {mark} "), fg(color)),
                    Span::raw(format!(
                        "{:<name_width$}  ",
                        wrap::clip(&printable(&job.name), name_width)
                    )),
                    Span::styled(format!("{state:>12}"), fg(color)),
                ],
                Span::raw(" "),
                index == view.selected,
            )
        })
        .collect();
    let Some(job) = view.jobs.get(view.selected).filter(|_| view.open) else {
        return lines;
    };
    lines.push(Line::default());
    lines.push(Line::from(Span::styled(" command", bold(TEXT))));
    for line in job.command.lines().take(JOB_COMMAND_ROWS) {
        lines.push(Line::from(Span::styled(
            format!(" {}", wrap::clip(&printable(line), width.saturating_sub(2))),
            dim(),
        )));
    }
    lines.push(Line::default());
    lines.push(Line::from(Span::styled(" output", bold(TEXT))));
    // A finished job's exit code leads its output; it stays in view above the end.
    let (code, body) = match view.output.split_once('\n') {
        Some((first, rest)) if first.starts_with("exit code:") => (Some(first), rest),
        _ => (None, view.output.as_str()),
    };
    if let Some(code) = code {
        lines.push(Line::from(Span::styled(format!(" {code}"), dim())));
    }
    let printed: Vec<&str> = body
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    if printed.is_empty() {
        lines.push(Line::from(Span::styled(" nothing printed yet", dim())));
    }
    let skip = printed.len().saturating_sub(JOB_OUTPUT_ROWS);
    if skip > 0 {
        lines.push(Line::from(Span::styled(
            format!(" ... {skip} earlier lines"),
            dim(),
        )));
    }
    lines.extend(printed.iter().skip(skip).map(|line| {
        Line::from(Span::raw(format!(
            " {}",
            wrap::clip(&printable(line), width.saturating_sub(2))
        )))
    }));
    lines
}

pub fn job_mark(job: &JobInfo) -> (&'static str, ratatui::style::Color) {
    match job.status.as_str() {
        "completed" => (DONE, POSITIVE),
        "failed" | "timed_out" => (FAILED, NEGATIVE),
        "cancelled" | "interrupted" => (DOT, TEXT_MUTED),
        _ if job.running => (ON, ACCENT),
        _ => (DOT, TEXT_MUTED),
    }
}
