//! The question for a tool's yes, shown over the input.

use super::InputView;
use crate::app::{App, ApprovalHit, Asked, keys_hidden};
use crate::ui::{
    text::diff,
    thread::{
        theme::{ACCENT, DUSK, NEGATIVE, TEXT, bold, dim, fg},
        wrap,
    },
};
use dusk_protocol::tools::{Decision, Request};
use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::{Block, BorderType, Clear, Paragraph},
};
use unicode_width::UnicodeWidthStr;

/// Rows of a batch's steps the box grows to; more are paged, never cut.
const MAX_STEP_ROWS: usize = 12;

/// Rows the request itself may take before it is cut; the steps and choices follow.
const MAX_TITLE_ROWS: usize = 4;

/// Steps sit under the title, indented past its leading space.
const STEP_INDENT: &str = "   ";

/// What ends the request: its keys, the longest wording that fits.
const KEYS: [&str; 4] = [
    "up/down choose  enter answers  esc denies",
    "enter answers  esc denies",
    "enter ok  esc deny",
    "enter/esc",
];

/// The first of `wordings` that fits `width` columns; the shortest cut when none does.
pub(super) fn fitting(wordings: &[&str], width: usize) -> String {
    wordings
        .iter()
        .find(|wording| wording.width() <= width)
        .map(|wording| (*wording).to_owned())
        .unwrap_or_else(|| wrap::clip(wordings.last().copied().unwrap_or_default(), width))
}

/// The request in rows of text `width` columns wide: nothing of it is cut, so it reads
/// the same in a small split as in a window.
struct Asking {
    title: Vec<String>,
    /// The rows under the title: a batch's steps, or the diff of a proposed write.
    steps: Vec<Line<'static>>,
    /// The rows are a diff: read a page at a time, and a yes does not wait for them.
    diff: bool,
    /// Each choice's rows, the first with room for the pointer.
    choices: Vec<Vec<String>>,
}

impl Asking {
    /// `hide` hides keys in what is asked, as the setting says.
    fn of(asked: &Asked, width: usize, hide: bool) -> Self {
        let clean = |text: &str| -> String {
            text.chars()
                .map(|c| if c.is_control() { '?' } else { c })
                .collect()
        };
        let room = width.saturating_sub(1).max(1);
        let mut title = wrap::lines(&clean(&keys_hidden(hide, &asked.title())), room, 0);
        if title.len() > MAX_TITLE_ROWS {
            title.truncate(MAX_TITLE_ROWS);
            if let Some(last) = title.last_mut() {
                *last = wrap::clip(&format!("{last}{}", "\u{2026}".repeat(2)), room);
            }
        }
        let proposed = proposed_lines(asked, width);
        let steps = match &proposed {
            Some(lines) => lines.clone(),
            None => step_lines(asked, width, hide)
                .into_iter()
                .map(Line::from)
                .collect(),
        };
        Self {
            title,
            steps,
            diff: proposed.is_some(),
            choices: asked
                .choices()
                .iter()
                .map(|(_, label)| {
                    let label = clean(&keys_hidden(hide, label));
                    wrap::lines(&label, width.saturating_sub(3).max(1), 0)
                })
                .collect(),
        }
    }

    fn choice_rows(&self) -> usize {
        self.choices.iter().map(Vec::len).sum()
    }
}

/// Columns inside the request: a card spends two on its edges.
fn inner_width(width: u16, card: bool) -> usize {
    width.saturating_sub(if card { 2 } else { 0 }) as usize
}

/// Rows the request wants, and the fewest it can be read and answered in: a row of what
/// is asked, a row of a batch's steps and its choices.
pub(super) fn approval_rows(app: &App, width: u16, card: bool) -> (u16, u16) {
    app.approvals.first().map_or((0, 0), |asked| {
        let asking = Asking::of(asked, inner_width(width, card), app.status.hide_keys);
        let steps = asking.steps.len();
        let paged = steps > MAX_STEP_ROWS;
        let shown = steps.min(MAX_STEP_ROWS) + usize::from(paged);
        let choices = asking.choice_rows();
        // A card has two edges; without one a rule heads the request.
        let chrome = if card { 2 } else { 1 };
        let wanted = chrome + asking.title.len() + shown + choices + 1;
        // The choices can share one row, the one under the cursor shown.
        let least = asking.title.len() + steps.min(1) + 1;
        (wanted as u16, least as u16)
    })
}

/// Every step of a batch, each wrapped whole to the box: the user answers for all of
/// them, so none is clipped. Control characters are drawn as `?`; `hide` hides keys, as
/// the setting says.
fn step_lines(asked: &Asked, width: usize, hide: bool) -> Vec<String> {
    let room = width.saturating_sub(STEP_INDENT.len()).max(1);
    asked
        .request
        .steps
        .iter()
        .flat_map(|step| {
            let line: String = keys_hidden(hide, &step.line())
                .chars()
                .map(|c| if c.is_control() { '?' } else { c })
                .collect();
            wrap::chars(&line, room)
        })
        .map(|row| format!("{STEP_INDENT}{row}"))
        .collect()
}

/// The diff of a write the request proposes, drawn as a step's diff is: the file, its
/// counts and the hunks. `None` for a request that carries none.
fn proposed_lines(asked: &Asked, width: usize) -> Option<Vec<Line<'static>>> {
    let text = asked.request.diff.as_deref()?;
    let Request::Path { path, .. } = &asked.request.request else {
        return None;
    };
    let name = path.file_name().unwrap_or(path.as_os_str());
    Some(diff::proposed(&name.to_string_lossy(), text, width))
}

pub(super) const SEND: &str = " send ";

pub(super) const SKIP: &str = " skip ";

pub(super) const DECLINE: &str = " decline ";

impl InputView<'_> {
    /// The first request of a tool waiting for the user's yes, with its choices. It fits
    /// the rows it is given: what is asked and the choices come first, then a batch's
    /// steps a page at a time, then the rest of a long request and the keys.
    pub(super) fn draw_approval(&mut self, frame: &mut Frame, area: Rect, card: bool) {
        self.app.approval_hits.clear();
        let Some(asked) = self.app.approvals.first() else {
            return;
        };
        if area.is_empty() {
            return;
        }
        let waiting = self.app.approvals.len();
        let name = match waiting {
            1 => "approval".to_owned(),
            _ => format!("approval 1 of {waiting}"),
        };
        let (_, least) = approval_rows(self.app, area.width, card);
        // The edges are the first to go when the rows are few.
        let card = card && area.height >= least + 2;
        let hide = self.app.status.hide_keys;
        let asking = Asking::of(asked, inner_width(area.width, card), hide);
        frame.render_widget(Clear, area);
        let mut inner = area;
        if card {
            let block = Block::bordered()
                .border_type(BorderType::Rounded)
                .border_style(fg(ACCENT))
                .title(Span::styled(format!(" {name} "), bold(DUSK)));
            inner = block.inner(area);
            frame.render_widget(block, area);
        }
        let width = inner.width as usize;
        let rows = inner.height as usize;
        // What must show: a row of the request, a row of the steps, a row to choose in.
        let title_least = rows.min(1);
        let steps_least = asking.steps.len().min(1).min(rows - title_least);
        let mut left = rows - title_least - steps_least;
        let take = |left: &mut usize, wanted: usize| {
            let taken = wanted.min(*left);
            *left -= taken;
            taken
        };
        let mut choices = take(&mut left, 1);
        // Then, in this order: the whole request, every choice on rows of its own, the
        // keys, the rule that names it, and the steps, with a pager when they are more.
        let title_rows =
            title_least + take(&mut left, asking.title.len().saturating_sub(title_least));
        let listed = left + choices >= asking.choice_rows();
        if listed {
            choices += take(&mut left, asking.choice_rows() - choices);
        }
        let keys = take(&mut left, 1) == 1;
        let heading = !card && take(&mut left, 1) == 1;
        let steps_most = asking.steps.len().min(MAX_STEP_ROWS);
        let paged = asking.steps.len() > steps_least + left;
        let pager = paged && left >= 2 && take(&mut left, 1) == 1;
        let page = steps_least + take(&mut left, steps_most.saturating_sub(steps_least));
        let mut lines = Vec::new();
        if heading {
            let rule = width.saturating_sub(name.width() + 4);
            lines.push(Line::from(vec![
                Span::styled("\u{2500}\u{2500} ", fg(ACCENT)),
                Span::styled(wrap::clip(&name, width.saturating_sub(4)), bold(DUSK)),
                Span::styled(format!(" {}", "\u{2500}".repeat(rule)), fg(ACCENT)),
            ]));
        }
        for (at, row) in asking.title.iter().take(title_rows).enumerate() {
            // Without the rule, the request's own first row says a question waits.
            let lead = match (heading || card, at) {
                (false, 0) => Span::styled("?", bold(ACCENT)),
                _ => Span::raw(" "),
            };
            lines.push(Line::from(vec![
                lead,
                Span::styled(row.clone(), bold(TEXT)),
            ]));
        }
        let first = asked
            .step_scroll
            .min(asking.steps.len().saturating_sub(page));
        let shown = asking.steps.iter().skip(first).take(page);
        lines.extend(shown.cloned());
        if pager {
            let last = (first + page).min(asking.steps.len());
            let rows = format!("rows {}-{last} of {}", first + 1, asking.steps.len());
            // A batch's yes pages on until every step was shown; a diff's answers.
            let first_wording = match asking.diff {
                true => format!("{rows}  pgup/pgdn reads the rest"),
                false => format!("{rows}  pgup/pgdn  a yes shows the rest first"),
            };
            let said = fitting(
                &[&first_wording, &format!("{rows}  pgup/pgdn"), &rows],
                width.saturating_sub(3),
            );
            lines.push(Line::from(Span::styled(format!("   {said}"), dim())));
        }
        let seen = page > 0 && first + page >= asking.steps.len();
        let top = inner.y + lines.len() as u16;
        let offered = asked.choices();
        if listed {
            for (index, ((decision, _), label)) in offered.iter().zip(&asking.choices).enumerate() {
                let here = asked.cursor == index;
                let style = match (here, decision) {
                    (true, Decision::Deny) => bold(NEGATIVE),
                    (true, _) => bold(ACCENT),
                    (false, _) => Style::new(),
                };
                for (at, text) in label.iter().enumerate() {
                    let pointer = if here && at == 0 { " \u{203A} " } else { "   " };
                    self.app.approval_hits.push(ApprovalHit {
                        row: top + (lines.len() as u16 - (top - inner.y)),
                        left: inner.x,
                        right: inner.right(),
                        choice: index,
                    });
                    lines.push(Line::from(Span::styled(format!("{pointer}{text}"), style)));
                }
            }
        } else if choices > 0 {
            // No rows for a list: the choice under the cursor, and which of how many.
            let at = asked.cursor.min(offered.len().saturating_sub(1));
            let count = format!(" {}/{} up/down", at + 1, offered.len());
            let count = if width >= count.width() + 12 {
                count
            } else {
                format!(" {}/{}", at + 1, offered.len())
            };
            let label = offered.get(at).map_or("", |(_, label)| label.as_str());
            let label = keys_hidden(hide, label);
            // The choice is what is answered; how many more there are gives way to it.
            let count = match label.width() + 3 + count.width() <= width {
                true => count,
                false => String::new(),
            };
            let style = match offered.get(at) {
                Some((Decision::Deny, _)) => bold(NEGATIVE),
                _ => bold(ACCENT),
            };
            let room = width.saturating_sub(3 + count.width());
            self.app.approval_hits.push(ApprovalHit {
                row: top,
                left: inner.x,
                right: inner.right(),
                choice: at,
            });
            lines.push(Line::from(vec![
                Span::styled(format!(" \u{203A} {}", wrap::clip(&label, room)), style),
                Span::styled(count, dim()),
            ]));
        }
        if keys {
            let keys = fitting(&KEYS, width.saturating_sub(3));
            lines.push(Line::from(Span::styled(format!("   {keys}"), dim())));
        }
        frame.render_widget(Paragraph::new(lines), inner);
        if let Some(asked) = self.app.approvals.first_mut() {
            asked.step_scroll = first;
            asked.step_page = page;
            if (seen || asking.steps.is_empty()) && asked.steps_seen_at.is_none() {
                asked.steps_seen_at = Some(std::time::Instant::now());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::approval_batch as batch;

    #[test]
    fn every_step_is_drawn_whole_however_long() {
        let text = "x".repeat(150);
        let asked = batch(20, &text);
        let rows = step_lines(&asked, 40, false);
        assert!(rows.len() > MAX_STEP_ROWS);
        assert!(rows.iter().all(|row| row.chars().count() <= 40));
        let drawn: String = rows.iter().map(|row| &row[STEP_INDENT.len()..]).collect();
        let whole: String = asked.request.steps.iter().map(|step| step.line()).collect();
        assert_eq!(drawn, whole);
    }
}
