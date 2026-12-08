//! A thread's entries laid out as lines.

use super::blocks::{
    answered, fold_mark, folded, from_agent, indent, job, plain, tokens, tool, user,
};
use super::pull_links::mark;
use super::{proposal, shown, spinner, suggested};
use crate::app::{App, Entry, ImageSpot, Tone, Transcript};
use crate::ui::thread::{
    markdown,
    theme::{
        ACCENT, DONE, DOT, FAILED, FOLDED, GUTTER, NEGATIVE, POSITIVE, RAISED, TEXT_MUTED,
        TEXT_SOFT, USER_BAR, WARNING, bold, dim, fg, thought,
    },
    wrap,
};
use dusk_protocol::{
    system::now_ms,
    thread::{GoalVerdict, RunCard, RunMark},
};
use ratatui::{
    style::Style,
    text::{Line, Span},
};

/// Image cards sit this far in, under their tool call.
pub(super) const CARD_INDENT: &str = "   ";

/// Lines of a tool result shown when it is open.
pub(super) const MAX_RESULT_LINES: usize = 40;

/// Every entry of a thread as lines, and the line each entry starts on. With `live`,
/// the last entry is still being written; `browsed` is highlighted.
pub fn thread_lines(
    transcript: &Transcript,
    width: usize,
    live: Option<&App>,
    browsed: Option<usize>,
) -> (Vec<Line<'static>>, Vec<usize>) {
    // Agent windows keep the half blocks; their pictures are not placed.
    let mut placed = Placed::default();
    for index in 0..transcript.entries.len() {
        let writing = live.filter(|_| index + 1 == transcript.entries.len());
        append_entry(transcript, index, width, writing, browsed, &mut placed);
    }
    placed.lines.push(Line::default());
    (placed.lines, placed.starts)
}

/// Entries laid out: their lines, the line each starts on, and their image previews.
#[derive(Default)]
pub(super) struct Placed {
    pub(super) lines: Vec<Line<'static>>,
    pub(super) starts: Vec<usize>,
    pub(super) images: Vec<ImageSpot>,
}

/// Adds the entry at `index`, after a blank line unless it continues a folded run.
pub(super) fn append_entry(
    transcript: &Transcript,
    index: usize,
    width: usize,
    live: Option<&App>,
    browsed: Option<usize>,
    placed: &mut Placed,
) {
    let text_width = width.saturating_sub(4).max(10);
    let entries = &transcript.entries;
    let entry = &entries[index];
    let folded_run = index > 0 && is_meta(&entries[index - 1]) && is_meta(entry);
    if index > 0 && !folded_run {
        placed.lines.push(Line::default());
    }
    placed.starts.push(placed.lines.len());
    let mut previews = Vec::new();
    let folded_away = transcript.is_folded_away(index);
    let mut drawn = if folded_away {
        Vec::new()
    } else if matches!(entry, Entry::Activity { .. }) {
        activity(transcript, index, width)
    } else if transcript.is_hidden(index) {
        let text = transcript.text(index).unwrap_or_default();
        vec![hidden_line(entry, &text)]
    } else {
        // Keys are hidden here, where the entry's text becomes lines.
        let shown = transcript.shown(index);
        let entry = shown.as_ref().unwrap_or(entry);
        entry_lines(entry, text_width, live, ends_turn(entries, index))
    };
    // A picture stays in the thread whether or not its step is folded.
    if transcript.images.enabled()
        && let Entry::Tool { tool, pictures, .. } = entry
        && tool.state != dusk_protocol::thread::ToolState::Failed
    {
        for artifact in pictures {
            let (card, preview) =
                crate::ui::text::image_card::render(transcript, artifact, text_width);
            if let Some(preview) = preview {
                previews.push((drawn.len() + preview.row, preview, artifact.clone()));
            }
            drawn.extend(indent(card, CARD_INDENT));
        }
    }
    // What a step changed in the files stands under it, folded or not, as its pictures
    // do: an edit is seen when it happens. Unfolded, the step shows every line.
    if let Entry::Tool { open, .. } = entry {
        for change in transcript.changes_at(index) {
            drawn.extend(crate::ui::text::diff::block(change, text_width, *open));
        }
    }
    if browsed == Some(index)
        && let Some(header) = drawn.first_mut()
    {
        *header = std::mem::take(header).style(Style::new().bg(RAISED));
    }
    let first = placed.lines.len();
    placed.images.extend(
        previews
            .into_iter()
            .map(|(row, preview, artifact)| ImageSpot {
                line: first + row,
                column: CARD_INDENT.len() as u16,
                width: preview.width,
                height: preview.height,
                artifact,
            }),
    );
    placed.lines.extend(drawn);
}

/// A run in one line: what goes on while it is the newest thing in the thread, then how
/// many steps it took.
pub(super) fn activity(transcript: &Transcript, index: usize, width: usize) -> Vec<Line<'static>> {
    let open = matches!(transcript.entries[index], Entry::Activity { open: true });
    let mark = Span::styled(format!("   {} ", fold_mark(open)), fg(TEXT_MUTED));
    if let Some(step) = transcript.current_step(index) {
        // One line, however long the model's description of the step is.
        let step = wrap::clip(&step, width.saturating_sub(mark.width() + 1));
        return vec![Line::from(vec![mark, Span::styled(step, bold(ACCENT))])];
    }
    let steps = transcript.run(index).count();
    let failed = transcript
        .run(index)
        .filter(
            |entry| matches!(entry, Entry::Tool { tool, .. } if tool.state == dusk_protocol::thread::ToolState::Failed),
        )
        .count();
    let said = match steps {
        1 => "1 step".to_owned(),
        steps => format!("{steps} steps"),
    };
    let mut spans = vec![mark, Span::styled(said, thought())];
    if failed > 0 {
        spans.push(Span::styled(
            format!("  {FAILED} {failed} failed"),
            fg(NEGATIVE),
        ));
    }
    vec![Line::from(spans)]
}

/// What a hidden entry leaves: what it was and how long, to show it again.
pub(super) fn hidden_line(entry: &Entry, text: &str) -> Line<'static> {
    let what = match entry {
        Entry::User { .. } => "your message",
        Entry::Answer(_) => "answer",
        Entry::Activity { .. } => "activity",
        Entry::Reasoning { .. } => "thinking",
        Entry::Tool { .. } => "tool call",
        Entry::Summary { .. } => "summary",
        Entry::Goal { .. } => "goal verdict",
        Entry::FromAgent { .. } => "agent message",
        Entry::Notice { .. } => "notice",
        Entry::Skill { .. } => "skill change",
        Entry::Job { .. } => "job result",
        Entry::Block(_) => "block",
        Entry::Suggestion(_) => "Workshop card",
        Entry::Proposal { .. } => "proposed session",
        Entry::Run { .. } => "run",
        Entry::Command(_) => "command output",
    };
    let lines = text.lines().count().max(1);
    Line::from(vec![
        Span::styled(format!("   {FOLDED} "), dim()),
        Span::styled(format!("{what} hidden {DOT} {lines} lines"), dim()),
    ])
}

/// Whether the answer at `index` is the last word of its turn: no tool call follows it.
pub(super) fn ends_turn(entries: &[Entry], index: usize) -> bool {
    let next = entries[index + 1..].iter().find(|entry| {
        !matches!(
            entry,
            Entry::Activity { .. }
                | Entry::Reasoning { .. }
                | Entry::Notice { .. }
                | Entry::Skill { .. }
        )
    });
    // A shown block is a step of the turn, as its tool call was.
    let step = matches!(
        next,
        Some(Entry::Tool { .. } | Entry::Block(_) | Entry::Suggestion(_) | Entry::Proposal { .. })
    );
    matches!(entries[index], Entry::Answer(_)) && !step
}

/// `live` is set while the entry is still being written.
pub(super) fn entry_lines(
    entry: &Entry,
    width: usize,
    live: Option<&App>,
    ends_turn: bool,
) -> Vec<Line<'static>> {
    match entry {
        Entry::User {
            text,
            open,
            answered,
        } if answered.is_empty() => user(text, *open, width),
        Entry::User {
            answered: answers, ..
        } => answered(answers, width),
        Entry::Job { result, open } => job(result, *open, width),
        Entry::Answer(text) if ends_turn => markdown::render(&mark(text.trim_end()), width)
            .into_iter()
            .map(|line| {
                let mut spans = vec![Span::styled(format!(" {USER_BAR} "), fg(ACCENT))];
                spans.extend(line.spans);
                Line::from(spans).style(line.style)
            })
            .collect(),
        Entry::Answer(text) => indent(markdown::render(&mark(text.trim_end()), width), "   "),
        Entry::Reasoning { text, open } => {
            let marker = live.map_or(fold_mark(*open), |app| spinner(app));
            let header = Line::from(vec![
                Span::styled(format!("   {marker} "), thought()),
                Span::styled("thinking", thought()),
            ]);
            folded(header, *open, || {
                let body = plain(text.trim(), width.saturating_sub(2), thought());
                indent(body, &format!("   {GUTTER} "))
            })
        }
        Entry::Tool {
            tool: step, open, ..
        } => tool(step, *open, width, live),
        // Drawn from the whole run in `append_entry`.
        Entry::Activity { .. } => Vec::new(),
        Entry::Summary { text, open } => {
            let header = Line::from(vec![
                Span::styled(format!("   {} ", fold_mark(*open)), fg(TEXT_SOFT)),
                Span::styled("summary of the earlier conversation", fg(TEXT_SOFT)),
                Span::styled(format!(" {DOT} ~{} tokens", tokens(text)), dim()),
            ]);
            folded(header, *open, || {
                let body = markdown::render(text, width.saturating_sub(2));
                indent(body, &format!("   {GUTTER} "))
            })
        }
        Entry::Goal { evaluation, open } => {
            let tint = match evaluation.verdict {
                GoalVerdict::NotMet => TEXT_SOFT,
                GoalVerdict::Met => POSITIVE,
                GoalVerdict::Impossible => NEGATIVE,
            };
            let header = Line::from(vec![
                Span::styled(format!("   {} ", fold_mark(*open)), fg(TEXT_SOFT)),
                Span::styled(format!("\u{25CE} {}", evaluation.title()), fg(tint)),
            ]);
            folded(header, *open, || {
                let body = plain(&evaluation.reason, width.saturating_sub(5), dim());
                indent(body, &format!("   {GUTTER} "))
            })
        }
        Entry::FromAgent {
            thread_id,
            text,
            open,
        } => from_agent(thread_id, text, *open, width),
        Entry::Block(block) => shown::render(block, width),
        Entry::Suggestion(card) => suggested::render(card, width),
        Entry::Proposal {
            proposal, state, ..
        } => proposal::render(proposal, state, width),
        Entry::Run { card, seen } => run_line(card, *seen, width),
        Entry::Command(run) => super::command::lines(run, width),
        Entry::Notice { text, tone, .. } | Entry::Skill { text, tone, .. } => {
            let (mark, style) = match tone {
                Tone::Info => (DOT, dim()),
                Tone::Error => (FAILED, fg(NEGATIVE)),
                Tone::Success => (DONE, bold(POSITIVE)),
            };
            // Each line of a notice wraps on its own, so a line break stays a line break.
            text.lines()
                .flat_map(|line| {
                    let spans = vec![Span::styled(line.to_owned(), style)];
                    wrap::words(spans, width.saturating_sub(2), 0)
                })
                .enumerate()
                .map(|(row, spans)| {
                    let lead = if row == 0 {
                        format!("   {mark} ")
                    } else {
                        "     ".into()
                    };
                    Line::from([vec![Span::styled(lead, style)], spans].concat())
                })
                .collect()
        }
    }
}

pub(super) fn is_meta(entry: &Entry) -> bool {
    matches!(
        entry,
        Entry::Activity { .. } | Entry::Reasoning { .. } | Entry::Tool { .. }
    )
}

/// A team or subagents the chat started, in one line: a mark a task or agent, the title,
/// "Team · 5 agents · 1m 12s". The desktop's card, as the terminal draws it.
fn run_line(card: &RunCard, seen: i64, width: usize) -> Vec<Line<'static>> {
    let mut card = card.clone();
    if card.running {
        card.elapsed_ms = card
            .elapsed_ms
            .map(|elapsed| elapsed + (now_ms() - seen).max(0));
    }
    let mut spans = vec![Span::raw("   ")];
    for mark in &card.marks {
        let style = match mark {
            RunMark::Done => fg(TEXT_MUTED),
            RunMark::Running | RunMark::Waiting | RunMark::Confirm => fg(ACCENT),
            RunMark::Failed => fg(NEGATIVE),
            RunMark::Blocked => fg(WARNING),
            RunMark::Open => dim(),
        };
        spans.push(Span::styled(mark.char().to_string(), style));
    }
    if !card.marks.is_empty() {
        spans.push(Span::raw(" "));
    }
    spans.push(Span::styled(card.title.clone(), bold(TEXT_SOFT)));
    spans.push(Span::styled(format!(" {DOT} {}", card.line()), dim()));
    wrap::words(spans, width.saturating_sub(2), 3)
        .into_iter()
        .map(Line::from)
        .collect()
}
