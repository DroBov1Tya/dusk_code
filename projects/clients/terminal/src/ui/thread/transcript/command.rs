//! A shell block the user ran from an answer: its command line, then while it runs a
//! line that says so, then its output as a code block or its error, as the desktop's
//! command card.

use ratatui::text::{Line, Span};

use super::blocks::indent;
use crate::app::CommandRun;
use crate::ui::thread::{
    markdown,
    theme::{ELLIPSIS, FAILED, NEGATIVE, TEXT_MUTED, dim, fg},
    wrap,
};

pub(super) fn lines(run: &CommandRun, width: usize) -> Vec<Line<'static>> {
    let mut lines: Vec<Line<'static>> = run
        .command
        .lines()
        .flat_map(|line| {
            let spans = vec![Span::styled(format!("$ {line}"), fg(TEXT_MUTED))];
            wrap::words(spans, width.saturating_sub(4), 2)
        })
        .map(|spans| Line::from([vec![Span::raw("   ")], spans].concat()))
        .collect();
    match &run.result {
        None => lines.push(Line::from(Span::styled(
            format!("   running{ELLIPSIS}"),
            dim(),
        ))),
        Some(Ok(output)) if output.trim().is_empty() => {
            lines.push(Line::from(Span::styled("   no output", dim())));
        }
        Some(Ok(output)) => {
            let fenced = format!("```\n{}\n```", output.trim_end());
            lines.extend(indent(
                markdown::render(&fenced, width.saturating_sub(3)),
                "   ",
            ));
        }
        Some(Err(error)) => {
            for line in error.lines() {
                let spans = vec![Span::styled(line.to_owned(), fg(NEGATIVE))];
                for (row, spans) in wrap::words(spans, width.saturating_sub(5), 0)
                    .into_iter()
                    .enumerate()
                {
                    let lead = if row == 0 {
                        format!("   {FAILED} ")
                    } else {
                        "     ".into()
                    };
                    lines.push(Line::from(
                        [vec![Span::styled(lead, fg(NEGATIVE))], spans].concat(),
                    ));
                }
            }
        }
    }
    lines
}
