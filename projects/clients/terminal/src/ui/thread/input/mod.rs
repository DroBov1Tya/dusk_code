//! The bottom of the screen: a rule that tells what the agent is doing and how full the
//! context is, then the message being typed, on a background of its own. Typing `/`
//! lists the commands.

mod approval;
mod delivery;
mod footer;
mod goal;
mod layout;
mod poll;
mod popups;
mod queue;

use approval::approval_rows;
use delivery::delivery_rows;
use footer::status;
use goal::goal_rows;
use layout::show_cursor;
pub use layout::{layout, text_width};
use poll::{poll_rows, reply_rows};
use queue::queue_rows;

use super::theme::{
    ACCENT, CODE, HAIRLINE, NEGATIVE, SELECTED, SURFACE, TEXT_SOFT, bold, fg, thought,
};
use super::wrap;
use crate::app::{App, ChipHit, InputRow, shell};
use crate::ui::layout::{Class, Shape};
use dusk_protocol::config::ApprovalPolicy;

/// After a suggestion in the empty box: the key that fills it in, and the way to the
/// mode Tab switches otherwise (Shift+Tab browses the transcript here).
const SUGGESTION_KEYS: &str = "  Tab / \u{2192} fills in \u{00B7} Esc, then Tab: mode";
/// With the agents strip over the empty box: Tab opens an agent, as F3 does.
const STRIP_KEYS: &str = "  Tab: agents \u{00B7} Esc, then Tab: mode";
const STRIP_KEYS_BUSY: &str = "  Tab: agents";
use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::{Block, BorderType, Paragraph},
};
use unicode_width::UnicodeWidthStr;

const MAX_ROWS: usize = 10;

pub const PROMPT: &str = " \u{203A} ";
/// The prompt of a `!` line, as wide as `PROMPT`.
const SHELL_PROMPT: &str = " $ ";

/// Columns between the card's edge and its text on each side: the edge and one blank.
const SIDE: u16 = 2;

/// The message box and what sits above it: approvals, polls, the team's question, the
/// goal, the queue and the popups.
pub struct InputView<'a> {
    pub app: &'a mut App,
}

/// The rows each part of the bottom takes on this frame, top to bottom.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Plan {
    pub approval: u16,
    pub reply: u16,
    pub poll: u16,
    /// The ended team's question about its branch.
    pub delivery: u16,
    pub goal: u16,
    pub queue: u16,
    /// The subagents, where no rail shows them: a row each, or one that sums them up.
    pub strip: u16,
    /// A blank row above the card, where there are rows to breathe.
    pub air: u16,
    /// The card's two edges, or the one rule of a box without a card; none when a
    /// question has taken the box's rows.
    pub edges: u16,
    pub text: u16,
    /// The git line under the card.
    pub footer: u16,
}

impl Plan {
    pub fn height(&self) -> u16 {
        self.approval
            + self.reply
            + self.poll
            + self.delivery
            + self.goal
            + self.queue
            + self.strip
            + self.air
            + self.edges
            + self.text
            + self.footer
    }
}

/// Shares `available` rows between the box and what is asked above it. Each part starts
/// with what it wants; when that is too much, what is only said gives way before what
/// must be answered: the queue, the goal, the air, the git line, the rows of typed text,
/// and under a question that takes the keys the box itself, as nothing can be typed
/// into it then. A question keeps the rows it needs to be read and answered to the last.
pub fn plan(app: &App, width: u16, shape: Shape, available: u16) -> Plan {
    let card = shape.card();
    let (rows, _) = layout(&app.input, text_width(width, card));
    let roomy = card && shape.rows >= Class::Regular;
    let most = match roomy {
        true => MAX_ROWS,
        false => (available as usize / 3).clamp(1, MAX_ROWS),
    };
    let (approval, approval_least) = approval_rows(app, width, card);
    let (poll, poll_least) = poll_rows(app, width, card);
    let (delivery, delivery_least) = delivery_rows(app, width);
    let mut plan = Plan {
        approval,
        reply: reply_rows(app),
        poll,
        delivery,
        goal: goal_rows(app),
        queue: queue_rows(app),
        strip: crate::ui::thread::agents::strip_rows(app, shape),
        air: u16::from(roomy),
        edges: if card { 2 } else { 1 },
        text: rows.len().clamp(shape.box_rows().min(most), most) as u16,
        footer: u16::from(card),
    };
    // The keys go to the question, not to the box.
    let asked = approval > 0 || (poll > 0 && app.poll.as_ref().is_some_and(|poll| poll.active));
    let shed = |part: fn(&mut Plan) -> &mut u16, least: u16, plan: &mut Plan| {
        let over = plan.height().saturating_sub(available);
        let part = part(plan);
        *part -= over.min(part.saturating_sub(least));
    };
    shed(|plan| &mut plan.queue, 0, &mut plan);
    shed(|plan| &mut plan.goal, 0, &mut plan);
    shed(|plan| &mut plan.air, 0, &mut plan);
    shed(|plan| &mut plan.footer, 0, &mut plan);
    shed(|plan| &mut plan.strip, 1, &mut plan);
    shed(|plan| &mut plan.text, 1, &mut plan);
    if asked && plan.height() > available {
        plan.text = 0;
        plan.edges = 0;
    }
    shed(|plan| &mut plan.delivery, delivery_least, &mut plan);
    shed(|plan| &mut plan.approval, approval_least, &mut plan);
    shed(|plan| &mut plan.poll, poll_least, &mut plan);
    shed(|plan| &mut plan.reply, 0, &mut plan);
    shed(|plan| &mut plan.strip, 0, &mut plan);
    // Fewer rows than a question needs: it scrolls in what there is. The team's
    // question waits; an approval or a poll holds a turn.
    shed(|plan| &mut plan.delivery, 0, &mut plan);
    shed(|plan| &mut plan.poll, 0, &mut plan);
    shed(|plan| &mut plan.approval, 0, &mut plan);
    shed(|plan| &mut plan.text, 0, &mut plan);
    shed(|plan| &mut plan.edges, 0, &mut plan);
    plan
}

impl InputView<'_> {
    pub fn draw(&mut self, frame: &mut Frame, area: Rect, shape: Shape, plan: &Plan) {
        let card = shape.card();
        let mut next = area.y;
        let mut take = |rows: u16| {
            let rows = rows.min(area.bottom().saturating_sub(next));
            let part = Rect {
                y: next,
                height: rows,
                ..area
            };
            next += rows;
            part
        };
        let approval = take(plan.approval);
        let reply = take(plan.reply);
        let poll = take(plan.poll);
        let delivery = take(plan.delivery);
        let goal = take(plan.goal);
        let queue = take(plan.queue);
        let strip = take(plan.strip);
        take(plan.air);
        let boxed = take(plan.edges + plan.text);
        let footer = take(plan.footer);
        self.draw_approval(frame, approval, card);
        self.draw_reply(frame, reply);
        self.draw_poll(frame, poll, card);
        self.draw_delivery(frame, delivery);
        self.draw_goal(frame, goal);
        self.draw_queue(frame, queue);
        crate::ui::thread::agents::draw_strip(frame, strip, self.app);
        if !footer.is_empty() {
            let approvals = self.app.status.approvals;
            let folder = self.app.shown_folder();
            self.draw_footer(
                frame,
                footer,
                self.app.git.as_ref(),
                self.app.branch.is_some(),
                &folder,
                approvals,
            );
        }
        self.app.input_chips.clear();
        self.app.input_rows.clear();
        self.app.input_area = None;
        // A question took the box's rows: what was typed is kept and comes back with it.
        if plan.edges == 0 || boxed.is_empty() {
            return;
        }
        let text_area = match card && plan.edges == 2 {
            true => self.card(frame, boxed),
            false => self.rule(frame, boxed),
        };
        self.app.input_area = Some(boxed);
        if text_area.is_empty() {
            return;
        }
        let width = text_width(area.width, card);
        let mut prompt = Span::styled(PROMPT, bold(ACCENT));
        if self.app.input.text.is_empty() {
            let room = (text_area.width as usize).saturating_sub(PROMPT.width());
            let hint = if !self.app.provider_available {
                "provider unavailable; /connect or /model to choose a provider"
            } else if let Some(ghost) = self.app.suggestion_ghost() {
                ghost
            } else if self.app.is_busy() && room >= 49 {
                "write to queue it; Alt+Enter sends now, Esc stops"
            } else if self.app.is_busy() {
                "write to queue; Esc stops"
            } else if room >= 38 {
                "write, / for commands, ! for the shell"
            } else {
                "write, or / for commands"
            };
            let mut line = Line::from(vec![
                prompt,
                Span::styled(wrap::clip(hint, room), thought()),
            ]);
            if self.app.provider_available && self.app.suggestion_ghost().is_some() {
                line.push_span(Span::styled(SUGGESTION_KEYS, fg(TEXT_SOFT)));
            } else if self.app.strip_takes_tab() {
                // Esc stops the work while something works, so it leads to the mode only
                // when nothing does.
                let keys = match self.app.is_busy() || self.app.agents_at_work() {
                    true => STRIP_KEYS_BUSY,
                    false => STRIP_KEYS,
                };
                line.push_span(Span::styled(keys, fg(TEXT_SOFT)));
            }
            frame.render_widget(Paragraph::new(line), text_area);
            show_cursor(frame, self.app, text_area, (0, 0));
            return;
        }
        if shell::is_shell(&self.app.input.text) {
            prompt = Span::styled(SHELL_PROMPT, bold(CODE));
        }
        let (rows, cursor) = layout(&self.app.input, width);
        let skip = (cursor.1 + 1).saturating_sub(text_area.height as usize);
        let left = text_area.x + PROMPT.width() as u16;
        let mut lines = Vec::new();
        for (row, shown) in rows
            .into_iter()
            .enumerate()
            .skip(skip)
            .take(text_area.height as usize)
        {
            let y = text_area.y + (row - skip) as u16;
            let right = (left + shown.width as u16).min(text_area.right());
            self.app.input_rows.push(InputRow {
                row: y,
                right,
                cells: shown
                    .cells
                    .iter()
                    .map(|&(column, offset)| (left + column as u16, offset))
                    .collect(),
                end: shown.end,
            });
            for &(from, to, index) in &shown.chips {
                self.app.input_chips.push(ChipHit {
                    row: y,
                    left: left + from as u16,
                    right: (left + to as u16).min(text_area.right()),
                    index,
                });
            }
            let lead = if row == 0 {
                prompt.clone()
            } else {
                Span::raw("   ")
            };
            lines.push(Line::from([vec![lead], shown.spans].concat()));
        }
        frame.render_widget(Paragraph::new(lines), text_area);
        show_cursor(frame, self.app, text_area, (cursor.0, cursor.1 - skip));
    }

    /// Over a `!` line: where it runs, and that the agent does not see it.
    fn shell_hint(&self) -> Option<String> {
        shell::is_shell(&self.app.input.text).then(|| {
            let folder = self.app.shown_folder();
            format!("shell \u{2014} runs in {folder}; the agent does not see it")
        })
    }

    /// The message as a card: what the agent does on its top edge, what is below on the
    /// right of it, and the text inside with a column of air on each side.
    fn card(&self, frame: &mut Frame, area: Rect) -> Rect {
        let (doing, below) = status(self.app, false, area.width as usize);
        let edge = if self.app.is_busy() {
            SELECTED
        } else {
            HAIRLINE
        };
        let mut card = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(fg(edge))
            .style(Style::new().bg(SURFACE))
            .title(Line::from(doing));
        if !below.is_empty() {
            card = card
                .title(Line::from(Span::styled(format!(" {below} "), fg(ACCENT))).right_aligned());
        }
        if let Some(hint) = self.shell_hint() {
            let room = (area.width as usize).saturating_sub(4);
            let hint = format!(" {} ", wrap::clip(&hint, room.saturating_sub(2)));
            card = card.title_bottom(Line::from(Span::styled(hint, fg(CODE))));
        }
        // Put in place by the desktop app's update while this one runs.
        if let Some(tag) = &self.app.status.installed_update {
            let note = format!(" {tag} is installed \u{00B7} restart duskcode ");
            card = card.title_bottom(Line::from(Span::styled(note, fg(TEXT_SOFT))).right_aligned());
        } else if let Some(tag) = &self.app.update_available {
            let note = format!(" {tag} is out \u{00B7} /update ");
            card = card.title_bottom(Line::from(Span::styled(note, fg(TEXT_SOFT))).right_aligned());
        }
        frame.render_widget(card, area);
        Rect {
            x: area.x + SIDE,
            y: area.y + 1,
            width: area.width.saturating_sub(2 * SIDE),
            height: area.height.saturating_sub(2),
        }
    }

    /// The message under a rule, where a card would cost the rows or columns the thread
    /// needs: the rule says what the card's edge says, and the text has the full width.
    fn rule(&self, frame: &mut Frame, area: Rect) -> Rect {
        let (mut doing, below) = status(self.app, true, area.width as usize);
        // The git line is not drawn here, and it is where a wide access mode is said.
        let warned = match self.app.status.approvals {
            ApprovalPolicy::Ask => None,
            ApprovalPolicy::FullAccess => Some(NEGATIVE),
            _ => Some(ACCENT),
        };
        if let Some(color) = warned {
            let label = format!("{} ", self.app.status.approvals.name());
            doing.push(Span::styled(label, bold(color)));
        }
        let width = area.width as usize;
        // No bottom edge here: the shell hint takes the place of what is below.
        let shell = self.shell_hint();
        let note = match (&shell, below.is_empty()) {
            (Some(hint), _) => format!(" {} ", wrap::clip(hint, width * 2 / 3)),
            (None, true) => String::new(),
            (None, false) => format!(" {} ", wrap::clip(&below, width / 2)),
        };
        let note_color = match shell {
            Some(_) => CODE,
            None => ACCENT,
        };
        let mut room = width.saturating_sub(note.width());
        let mut spans = Vec::new();
        for span in doing {
            if room == 0 {
                break;
            }
            let text = wrap::clip(&span.content, room);
            room -= text.width().min(room);
            spans.push(Span::styled(text, span.style));
        }
        let edge = if self.app.is_busy() {
            SELECTED
        } else {
            HAIRLINE
        };
        spans.push(Span::styled("\u{2500}".repeat(room), fg(edge)));
        spans.push(Span::styled(note, fg(note_color)));
        let top = Rect { height: 1, ..area };
        frame.render_widget(Paragraph::new(Line::from(spans)), top);
        Rect {
            y: area.y + 1,
            height: area.height.saturating_sub(1),
            ..area
        }
    }
}
