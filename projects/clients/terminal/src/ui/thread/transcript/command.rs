//! A command the user ran, from an answer's shell block or a `!` line: its command line,
//! then while it runs a line that says so, then its output as a code block, cut as a
//! tool's output is, and its exit code; or its error. As the desktop's command card.

use ratatui::text::{Line, Span};

use super::blocks::indent;
use super::lines::MAX_RESULT_LINES;
use crate::app::CommandRun;
use crate::ui::thread::{
    markdown,
    theme::{DONE, ELLIPSIS, FAILED, NEGATIVE, POSITIVE, TEXT_MUTED, dim, fg},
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
        Some(Ok(output)) => {
            // The core's report starts with the exit code; it is said last, as a shell does.
            let (code, output) = match output.split_once('\n') {
                Some((first, rest)) if first.starts_with("exit code: ") => (Some(first), rest),
                None if output.starts_with("exit code: ") => (Some(output.as_str()), ""),
                _ => (None, output.as_str()),
            };
            if output.trim().is_empty() {
                lines.push(Line::from(Span::styled("   no output", dim())));
            } else {
                let all: Vec<&str> = output.trim_end().lines().collect();
                let fenced = format!(
                    "```\n{}\n```",
                    all[..all.len().min(MAX_RESULT_LINES)].join("\n")
                );
                lines.extend(indent(
                    markdown::render(&fenced, width.saturating_sub(3)),
                    "   ",
                ));
                if all.len() > MAX_RESULT_LINES {
                    let more = format!(
                        "   {} more lines; copy takes them all",
                        all.len() - MAX_RESULT_LINES
                    );
                    lines.push(Line::from(Span::styled(more, dim())));
                }
            }
            if let Some(code) = code {
                let (mark, color) = match code == "exit code: 0" {
                    true => (DONE, POSITIVE),
                    false => (FAILED, NEGATIVE),
                };
                lines.push(Line::from(vec![
                    Span::styled(format!("   {mark} "), fg(color)),
                    Span::styled(code.to_owned(), dim()),
                ]));
            }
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

#[cfg(test)]
mod tests {
    use super::lines;
    use crate::app::CommandRun;

    fn ended(output: &str) -> Vec<String> {
        let run = CommandRun {
            id: 1,
            command: "make".into(),
            started: 0,
            result: Some(Ok(output.into())),
        };
        lines(&run, 60)
            .iter()
            .map(|line| {
                line.spans
                    .iter()
                    .map(|span| span.content.as_ref())
                    .collect()
            })
            .collect()
    }

    /// The exit code comes last, as in a shell, and long output is cut as a tool's is.
    #[test]
    fn a_run_ends_with_its_exit_code_and_long_output_is_cut() {
        let shown = ended("exit code: 2\nstdout:\nbuilt\nstderr:\nno rule");
        assert_eq!(shown.first().map(String::as_str), Some("   $ make"));
        assert!(shown.iter().any(|line| line.contains("no rule")));
        assert!(
            shown
                .last()
                .is_some_and(|line| line.ends_with("exit code: 2"))
        );
        assert!(shown.last().is_some_and(|line| line.contains('\u{2717}')));

        let long: Vec<String> = (0..100).map(|n| format!("line {n}")).collect();
        let shown = ended(&format!("exit code: 0\n{}", long.join("\n")));
        assert!(shown.iter().any(|line| line.contains("60 more lines")));
        assert!(!shown.iter().any(|line| line.contains("line 99")));
        assert!(shown.last().is_some_and(|line| line.contains('\u{2713}')));

        assert!(
            ended("exit code: 0")
                .iter()
                .any(|line| line.contains("no output"))
        );
    }
}
