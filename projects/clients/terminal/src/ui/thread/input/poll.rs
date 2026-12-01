//! The question the agent asks, shown over the input.

use super::InputView;
use super::approval::{DECLINE, SEND, SKIP, fitting};
use super::layout::{MAX_OWN_LINES, OWN_LEAD, own_lines};
use crate::app::{App, PollHit, PollTarget};
use crate::ui::text::format::printable;
use crate::ui::thread::{
    theme::{ACCENT, DOT, DUSK, HAIRLINE, NEGATIVE, RAISED, TEXT, TEXT_SOFT, bold, dim, fg},
    wrap,
};
use ratatui::{
    Frame,
    layout::{Position, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Clear, Paragraph},
};
use unicode_width::UnicodeWidthStr;

/// Rows the question itself may take before it is cut.
const MAX_QUESTION_ROWS: usize = 4;

/// The question in rows of text: what is asked, then each option and the own answer,
/// every one whole.
struct Asking {
    question: Vec<String>,
    /// Each row the cursor reaches, as the lines it takes.
    rows: Vec<Vec<String>>,
}

impl Asking {
    fn of(poll: &crate::app::Poll, width: usize) -> Self {
        let room = width.saturating_sub(1).max(1);
        let mut question = wrap::lines(&printable(&poll.question.question), room, 0);
        if question.len() > MAX_QUESTION_ROWS {
            question.truncate(MAX_QUESTION_ROWS);
            if let Some(last) = question.last_mut() {
                *last = wrap::clip(&format!("{last}\u{2026}\u{2026}"), room);
            }
        }
        let own_row = poll.own_row();
        let rows = (0..=own_row)
            .map(|row| {
                let here = poll.active && poll.cursor == row;
                if row < own_row {
                    let mark = match (poll.question.multiple, poll.checked[row]) {
                        (true, true) => "[x] ",
                        (true, false) => "[ ] ",
                        (false, _) if here => "(\u{2022}) ",
                        (false, _) => "( ) ",
                    };
                    let option = printable(&poll.question.options[row]);
                    // The option hangs under its own text, past the pointer and mark.
                    wrap::lines(
                        &format!("{mark}{option}"),
                        width.saturating_sub(3).max(5),
                        4,
                    )
                } else if poll.own.text.is_empty() && !here {
                    vec!["\u{270E}  your own answer".to_owned()]
                } else {
                    // The first line carries the pencil, the rest line up under it.
                    own_lines(&poll.own.text, width)
                        .into_iter()
                        .enumerate()
                        .map(|(at, line)| match at {
                            0 => format!("\u{270E}  {line}"),
                            _ => format!("   {line}"),
                        })
                        .collect()
                }
            })
            .collect();
        Self { question, rows }
    }

    fn option_rows(&self) -> usize {
        self.rows.iter().map(Vec::len).sum()
    }
}

/// Rows the question wants and the fewest it is read and answered in. A light question
/// is the reply row's, not a card.
pub(super) fn poll_rows(app: &App, width: u16, card: bool) -> (u16, u16) {
    let poll = app.poll.as_ref().filter(|poll| !poll.question.light());
    poll.map_or((0, 0), |poll| {
        let inner = width.saturating_sub(if card { 2 } else { 0 }) as usize;
        let asking = Asking::of(poll, inner);
        let chrome = if card { 2 } else { 1 };
        let rows = asking.option_rows();
        (
            (chrome + asking.question.len() + rows + 1) as u16,
            (asking.question.len() + 1) as u16,
        )
    })
}

/// The reply row: one row, or none.
pub(super) fn reply_rows(app: &App) -> u16 {
    u16::from(!app.reply_labels().is_empty())
}

/// What a keypress does, said last and only when it fits.
const REPLY_HINT: &str = "Alt+number";

impl InputView<'_> {
    /// `reply  [1] Yes  [2] No`: labels the agent offered, answered with Alt+number. Plain
    /// and unfilled, so it does not pass for a button or a prompt of the app, and the
    /// agent's own words are cut to the row.
    pub(super) fn draw_reply(&self, frame: &mut Frame, area: Rect) {
        let labels = self.app.reply_labels();
        if area.height == 0 || labels.is_empty() {
            return;
        }
        let width = area.width as usize;
        let cursor = self
            .app
            .poll
            .as_ref()
            .filter(|poll| poll.active)
            .map(|poll| poll.cursor);
        let long = format!(" reply {DOT} from the agent");
        let caption = if long.width() + 2 + 4 <= width {
            long
        } else {
            " reply".to_owned()
        };
        let mut used = caption.width();
        let mut spans = vec![Span::styled(caption, dim())];
        for (at, label) in labels.iter().enumerate() {
            let number = format!("  [{}] ", at + 1);
            let room = width.saturating_sub(used + number.width());
            if room < 2 {
                break;
            }
            let label = wrap::clip(&printable(label), room);
            let style = match cursor == Some(at) {
                true => bold(TEXT).add_modifier(Modifier::UNDERLINED),
                false => fg(TEXT_SOFT),
            };
            used += number.width() + label.width();
            spans.push(Span::styled(number, dim()));
            spans.push(Span::styled(label, style));
        }
        let hint = match self.app.poll {
            Some(_) => format!("  {REPLY_HINT}  Ctrl+S skips"),
            None => format!("  {REPLY_HINT}"),
        };
        if used + hint.width() <= width {
            spans.push(Span::styled(hint, dim()));
        }
        frame.render_widget(Paragraph::new(Line::from(spans)), area);
    }

    /// The question the agent asked: options to choose, the user's own answer, and
    /// buttons. In few rows the question and the options come first, scrolled so the one
    /// under the cursor shows; the buttons and keys take what is left.
    pub(super) fn draw_poll(&mut self, frame: &mut Frame, area: Rect, card: bool) {
        let cursor_allowed = self.app.screensaver.is_none();
        let (_, least) = poll_rows(self.app, area.width, card);
        let Some(poll) = &mut self.app.poll else {
            return;
        };
        poll.hits.clear();
        if area.is_empty() || poll.question.light() {
            return;
        }
        let card = card && area.height >= least + 2;
        frame.render_widget(Clear, area);
        let mut inner = area;
        let border = if poll.active { ACCENT } else { HAIRLINE };
        if card {
            let block = Block::bordered()
                .border_type(BorderType::Rounded)
                .border_style(fg(border))
                .title(Span::styled(" question ", bold(DUSK)));
            inner = block.inner(area);
            frame.render_widget(block, area);
        }
        let width = inner.width as usize;
        let rows = inner.height as usize;
        let asking = Asking::of(poll, width);
        // What must show: a row of the question and a row to choose in. Then the whole
        // question, every option, the keys, and the rule that names it.
        let question_least = rows.min(1);
        let mut left = rows - question_least;
        let mut take = |wanted: usize| {
            let taken = wanted.min(left);
            left -= taken;
            taken
        };
        let mut options = take(1);
        let question_rows =
            question_least + take(asking.question.len().saturating_sub(question_least));
        options += take(asking.option_rows().saturating_sub(options));
        let foot = take(1) == 1;
        let heading = !card && take(1) == 1;
        let mut lines = Vec::new();
        if heading {
            let rule = width.saturating_sub("question".len() + 4);
            lines.push(Line::from(vec![
                Span::styled("\u{2500}\u{2500} ", fg(border)),
                Span::styled(wrap::clip("question", width.saturating_sub(4)), bold(DUSK)),
                Span::styled(format!(" {}", "\u{2500}".repeat(rule)), fg(border)),
            ]));
        }
        for (at, row) in asking.question.iter().take(question_rows).enumerate() {
            let lead = match (heading || card, at) {
                (false, 0) => Span::styled("?", bold(ACCENT)),
                _ => Span::raw(" "),
            };
            lines.push(Line::from(vec![
                lead,
                Span::styled(row.clone(), bold(TEXT)),
            ]));
        }
        let own_row = poll.own_row();
        let before: usize = asking.rows.iter().take(poll.cursor).map(Vec::len).sum();
        let under = asking.rows.get(poll.cursor).map_or(0, Vec::len);
        let skip = match poll.active {
            true => (before + under).saturating_sub(options).min(before),
            false => 0,
        };
        let top = inner.y + lines.len() as u16;
        let mut at = 0;
        let mut own_top = None;
        for (row, labels) in asking.rows.iter().enumerate() {
            let here = poll.active && poll.cursor == row;
            let style = if here { bold(ACCENT) } else { Style::new() };
            for (line, label) in labels.iter().enumerate() {
                at += 1;
                if at <= skip || at > skip + options {
                    continue;
                }
                let y = top + (at - 1 - skip) as u16;
                if row == own_row && line == 0 {
                    own_top = Some(y);
                }
                let pointer = if here && line == 0 {
                    " \u{203A} "
                } else {
                    "   "
                };
                poll.hits.push(PollHit {
                    row: y,
                    left: inner.x,
                    right: inner.right(),
                    target: PollTarget::Row(row),
                });
                lines.push(Line::from(Span::styled(format!("{pointer}{label}"), style)));
            }
        }
        if foot {
            let keys: &[&str] = if poll.question.multiple {
                &[
                    "space marks  enter sends  ctrl+s skips  tab to the box  esc declines",
                    "space marks  enter sends  esc declines",
                    "space/enter/esc",
                ]
            } else {
                &[
                    "enter sends  ctrl+s skips  tab to the box  esc declines",
                    "enter sends  esc declines",
                    "enter/esc",
                ]
            };
            let buttons_row = inner.y + lines.len() as u16;
            let buttons = [
                (SEND, ACCENT, PollTarget::Send),
                (SKIP, TEXT_SOFT, PollTarget::Skip),
                (DECLINE, NEGATIVE, PollTarget::Decline),
            ];
            let buttons_width: usize = buttons.iter().map(|(label, ..)| label.width() + 1).sum();
            let mut spans = Vec::new();
            let mut used = 0;
            // The buttons are for the mouse; the keys say the same, and stay when the
            // row holds only one of the two.
            if width >= buttons_width + 12 {
                let mut x = inner.x + 1;
                for (label, color, target) in buttons {
                    poll.hits.push(PollHit {
                        row: buttons_row,
                        left: x,
                        right: x + label.width() as u16,
                        target,
                    });
                    spans.push(Span::raw(" "));
                    spans.push(Span::styled(label, fg(color).bg(RAISED)));
                    x += label.width() as u16 + 1;
                }
                used = buttons_width;
            }
            let keys = fitting(keys, width.saturating_sub(used + 2));
            spans.push(Span::styled(format!("  {keys}"), dim()));
            lines.push(Line::from(spans));
        }
        frame.render_widget(Paragraph::new(lines), inner);
        if poll.active
            && poll.cursor == own_row
            && cursor_allowed
            && let Some(own_top) = own_top
        {
            // Wrapping by characters puts the text before the cursor on the same lines.
            let all = wrap::chars(&poll.own.text, width.saturating_sub(OWN_LEAD)).len();
            let before = wrap::chars(
                &poll.own.text[..poll.own.cursor.min(poll.own.text.len())],
                width.saturating_sub(OWN_LEAD),
            );
            let shown_from = all.saturating_sub(MAX_OWN_LINES);
            let line = before.len().saturating_sub(1).saturating_sub(shown_from);
            let column = OWN_LEAD + before.last().map_or(0, |last| last.width());
            let x = (inner.x as usize + column).min(inner.right().saturating_sub(1) as usize);
            let y = own_top + line as u16;
            if y < inner.bottom() && inner.width > 0 {
                frame.set_cursor_position(Position::new(x as u16, y));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::test_app;
    use dusk_protocol::tools::Question;
    use ratatui::{Terminal, backend::TestBackend};

    /// The reply row drawn `width` columns wide, as text.
    fn row(app: &mut App, width: u16) -> String {
        let mut terminal = Terminal::new(TestBackend::new(width, 1)).expect("test terminal");
        terminal
            .draw(|frame| InputView { app }.draw_reply(frame, frame.area()))
            .expect("draw");
        let buffer = terminal.backend().buffer();
        (0..width).map(|x| buffer[(x, 0)].symbol()).collect()
    }

    fn light(options: &[&str]) -> App {
        let mut app = test_app();
        app.ask_question(Question {
            question: "Which?".into(),
            options: options.iter().map(|option| option.to_string()).collect(),
            multiple: false,
        });
        app
    }

    #[test]
    fn the_row_numbers_the_labels_and_says_whose_they_are() {
        let mut app = light(&["Yes", "No", "Later"]);
        assert_eq!(reply_rows(&app), 1);
        assert_eq!(
            poll_rows(&app, 80, true).0,
            0,
            "a light question has no card"
        );
        let drawn = row(&mut app, 80);
        assert!(drawn.contains("reply"), "{drawn}");
        assert!(drawn.contains("from the agent"), "{drawn}");
        assert!(drawn.contains("[1] Yes  [2] No  [3] Later"), "{drawn}");
        assert!(drawn.contains("Alt+number"), "{drawn}");
        assert!(drawn.contains("Ctrl+S skips"), "{drawn}");
    }

    #[test]
    fn a_question_that_is_not_light_has_its_card_and_no_row() {
        let app = light(&["a", "b", "c", "d", "e"]);
        assert_eq!(reply_rows(&app), 0);
        assert!(poll_rows(&app, 80, true).0 > 0);
    }

    #[test]
    fn hostile_labels_cannot_steer_the_terminal_or_overflow_the_row() {
        let wide = "\u{6570}".repeat(12);
        for width in [12, 30, 60, 100] {
            let mut app = light(&[
                "ok\x1b[2J\x1b]0;x\x07",
                "admin\u{202e}txt",
                &wide,
                "\u{1f680}",
            ]);
            let drawn = row(&mut app, width);
            assert!(!drawn.contains(['\x1b', '\x07', '\u{202e}']), "{drawn}");
            // Wide characters fill two cells, so a row too long would lose its tail.
            assert_eq!(drawn.contains("[4]"), width == 100, "{width}: {drawn}");
        }
    }
}
