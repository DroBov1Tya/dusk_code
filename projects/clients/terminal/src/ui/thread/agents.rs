//! The subagents where there is no rail: a strip of them over the message box, a row
//! each with a mark that says what it does, and the line of views that heads an agent's
//! own view, `main` first.
//!
//! The mark is two symbols a state, turned on the frames the screen already draws while
//! anything works: no clock of its own. It stands still with `NO_COLOR` set or
//! `DUSKCODE_MOTION=off`, and is ASCII where the locale is not UTF-8.

use std::sync::OnceLock;

use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::{Line, Span},
    widgets::Paragraph,
};
use unicode_width::UnicodeWidthStr;

use dusk_protocol::{agent::AgentPhase, thread::AgentState};

use super::{
    theme::{
        ACCENT, DEEP, DUSK, NEGATIVE, POSITIVE, SELECTED, TEXT, TEXT_MUTED, TEXT_SOFT, WARNING,
        bold, dim, fg, no_color,
    },
    wrap,
};
use crate::app::{App, SubagentView, ViewHit, ViewTarget};
use crate::ui::{
    layout::{Class, Shape},
    loader::agent_name,
    text::format::one_line,
};

/// Rows of agents the strip shows before the rest become `+N more`.
const MOST_ROWS: usize = 3;
/// Frames a symbol of a mark stays: about half a second at the screen's pace.
const BEAT: usize = 6;

/// How an agent stands, as the strip tells them apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    Working,
    /// It waits for the user's yes.
    Asks,
    /// It is held: paused, or its events stopped coming.
    Waiting,
    Done,
    Failed,
}

impl Standing {
    pub fn of(app: &App, agent: &SubagentView) -> Self {
        let paused = matches!(agent.phase, Some((AgentPhase::Paused, _)));
        match agent.state {
            AgentState::Failed => Self::Failed,
            _ if app.agent_asks(&agent.thread_id) => Self::Asks,
            AgentState::Done => Self::Done,
            _ if !agent.is_working() => Self::Done,
            _ if paused => Self::Waiting,
            _ => Self::Working,
        }
    }

    /// The two symbols it alternates, and the two an ASCII terminal gets.
    fn symbols(self) -> ([&'static str; 2], [&'static str; 2]) {
        match self {
            Self::Working => (["\u{25C7}", "\u{25C6}"], ["*", "+"]),
            Self::Asks => (["?", "\u{00B7}"], ["?", "."]),
            Self::Waiting => (["\u{00B7}", " "], [".", " "]),
            Self::Done => (["\u{2713}", "\u{2713}"], ["v", "v"]),
            Self::Failed => (["\u{2717}", "\u{2717}"], ["x", "x"]),
        }
    }

    fn color(self) -> Color {
        match self {
            Self::Working => DUSK,
            Self::Asks => WARNING,
            Self::Waiting => TEXT_MUTED,
            Self::Done => POSITIVE,
            Self::Failed => NEGATIVE,
        }
    }
}

/// Whether marks turn: not when the user asked for a plain or still screen.
fn moves() -> bool {
    static MOVES: OnceLock<bool> = OnceLock::new();
    *MOVES.get_or_init(|| {
        let still = std::env::var("DUSKCODE_MOTION").is_ok_and(|value| value == "off");
        !still && !no_color()
    })
}

/// Whether the terminal's locale says it shows UTF-8.
fn utf8() -> bool {
    static UTF8: OnceLock<bool> = OnceLock::new();
    *UTF8.get_or_init(|| {
        let said = ["LC_ALL", "LC_CTYPE", "LANG"]
            .iter()
            .find_map(|name| std::env::var(name).ok().filter(|value| !value.is_empty()));
        // Nothing said is no reason to draw worse than the rest of the screen does.
        said.is_none_or(|value| {
            let value = value.to_lowercase();
            value.contains("utf-8") || value.contains("utf8")
        })
    })
}

/// The mark of `standing` on frame `frame`.
pub fn mark(standing: Standing, frame: usize) -> Span<'static> {
    mark_as(standing, frame, moves(), utf8())
}

fn mark_as(standing: Standing, frame: usize, moves: bool, utf8: bool) -> Span<'static> {
    let (rich, plain) = standing.symbols();
    let symbols = if utf8 { rich } else { plain };
    let at = if moves { (frame / BEAT) % 2 } else { 0 };
    Span::styled(symbols[at], fg(standing.color()))
}

/// What the agent does now, in a few words: what it said of its phase, else its step.
fn doing(standing: Standing, agent: &SubagentView) -> String {
    match standing {
        Standing::Asks => "asks for your approval".into(),
        Standing::Failed => "failed".into(),
        Standing::Done => "done".into(),
        Standing::Waiting => "waits".into(),
        Standing::Working => match &agent.phase {
            Some((_, note)) if !note.trim().is_empty() => {
                format!("{} \u{00B7} {}", agent.doing(), one_line(note))
            }
            _ => agent.doing().to_owned(),
        },
    }
}

/// Rows the strip wants on this screen: none without agents, one line that sums them
/// up where a class is tiny, else a row each up to [`MOST_ROWS`].
pub fn strip_rows(app: &App, shape: Shape) -> u16 {
    let count = app.subagents.len();
    if count == 0 || shape.rail_docked() {
        0
    } else if shape.columns <= Class::Tiny || shape.rows <= Class::Tiny {
        1
    } else {
        count.min(MOST_ROWS) as u16
    }
}

/// `3 agents · 1 asks · 2 at work`, the strip in one line.
fn summary(app: &App) -> Vec<Span<'static>> {
    let agents = app.agents_in_order();
    let count = |wanted: Standing| {
        agents
            .iter()
            .filter(|agent| Standing::of(app, agent) == wanted)
            .count()
    };
    let (work, asks, failed) = (
        count(Standing::Working),
        count(Standing::Asks),
        count(Standing::Failed),
    );
    let loudest = match () {
        _ if asks > 0 => Standing::Asks,
        _ if failed > 0 => Standing::Failed,
        _ if work > 0 => Standing::Working,
        _ => Standing::Done,
    };
    let mut spans = vec![
        Span::raw(" "),
        mark(loudest, app.frame),
        Span::styled(
            format!(" {}", dusk_protocol::thread::plural(agents.len(), "agent")),
            fg(TEXT_SOFT),
        ),
    ];
    if asks > 0 {
        spans.push(Span::styled(
            format!(" \u{00B7} {asks} asks"),
            bold(WARNING),
        ));
    }
    if failed > 0 {
        spans.push(Span::styled(
            format!(" \u{00B7} {failed} failed"),
            fg(NEGATIVE),
        ));
    }
    // What needs the user leads; a narrow line cuts how many are at work first.
    if work > 0 {
        spans.push(Span::styled(format!(" \u{00B7} {work} at work"), dim()));
    }
    spans
}

/// The strip in `area`, as many rows as it has: an agent a row, the shown one raised,
/// and `+N more` in the last when they do not all fit. Leaves where each can be clicked.
pub fn draw_strip(frame: &mut Frame, area: Rect, app: &mut App) {
    if area.is_empty() || app.subagents.is_empty() {
        return;
    }
    let width = area.width as usize;
    let shown = app.shown_agent().map(str::to_owned);
    let mut lines = Vec::new();
    let mut hits = Vec::new();
    let agents = app.agents_in_order();
    let rows = area.height as usize;
    if rows == 1 && agents.len() > 1 {
        lines.push(Line::from(summary(app)));
        hits.push(ViewHit {
            area,
            target: ViewTarget::More,
        });
    } else {
        let more = agents.len().saturating_sub(rows);
        // The last row says how many have none, so it is one agent fewer.
        let listed = if more > 0 { rows - 1 } else { rows };
        for (row, agent) in agents.iter().take(listed).enumerate() {
            let standing = Standing::of(app, agent);
            let name = agent_name(&agent.thread_id);
            let here = shown.as_deref() == Some(agent.thread_id.as_str());
            let name_style = match here {
                true => bold(TEXT),
                false => fg(TEXT_SOFT),
            };
            let room = width.saturating_sub(4 + name.width());
            let line = Line::from(vec![
                Span::raw(" "),
                mark(standing, app.frame),
                Span::styled(format!(" {name}"), name_style),
                Span::styled(
                    format!(" {}", wrap::clip(&doing(standing, agent), room)),
                    match standing {
                        Standing::Asks => fg(WARNING),
                        _ => dim(),
                    },
                ),
            ]);
            lines.push(match here {
                true => line.style(Style::new().bg(SELECTED)),
                false => line,
            });
            hits.push(ViewHit {
                area: Rect {
                    y: area.y + row as u16,
                    height: 1,
                    ..area
                },
                target: ViewTarget::Agent(agent.thread_id.clone()),
            });
        }
        if more > 0 {
            let asks = agents
                .iter()
                .skip(listed)
                .any(|agent| Standing::of(app, agent) == Standing::Asks);
            let note = match asks {
                true => " \u{00B7} one asks",
                false => "",
            };
            lines.push(Line::from(Span::styled(
                wrap::clip(&format!("   +{} more{note}", more + 1), width),
                dim(),
            )));
            hits.push(ViewHit {
                area: Rect {
                    y: area.y + listed as u16,
                    height: 1,
                    ..area
                },
                target: ViewTarget::More,
            });
        }
    }
    frame.render_widget(Paragraph::new(lines).style(Style::new().bg(DEEP)), area);
    app.view_hits.extend(hits);
}

/// The line of views that heads an agent's view in place of the chat: `main` first,
/// then the agents, the shown one raised. What does not fit is counted, never the shown
/// one or `main`. A click shows a view.
pub fn draw_views(frame: &mut Frame, area: Rect, app: &mut App) {
    if area.is_empty() {
        return;
    }
    let shown = app.shown_agent().map(str::to_owned);
    let agents = app.agents_in_order();
    let mut spans = Vec::new();
    let mut hits = Vec::new();
    let mut x = area.x;
    let mut place = |label: String, style: Style, target: Option<ViewTarget>| {
        let width = label.width() as u16;
        if let Some(target) = target {
            hits.push(ViewHit {
                area: Rect::new(x, area.y, width.min(area.right().saturating_sub(x)), 1),
                target,
            });
        }
        x = x.saturating_add(width);
        spans.push(Span::styled(label, style));
    };
    // The chat asks something while its agent is looked at: said on its name.
    let main_asks = !app.approvals.is_empty() || app.poll.is_some();
    let main = match main_asks {
        true => " main ? ",
        false => " main ",
    };
    place(
        main.to_owned(),
        match main_asks {
            true => bold(WARNING),
            false => fg(TEXT_SOFT),
        },
        Some(ViewTarget::Main),
    );
    // The shown agent always has its place; the others share what is left, in order.
    let shown_width = shown.as_deref().map_or(0, |id| agent_name(id).width() + 2);
    let mut room = (area.width as usize).saturating_sub(main.width() + shown_width + 4);
    let mut left_out = 0;
    for agent in &agents {
        let name = agent_name(&agent.thread_id);
        let here = shown.as_deref() == Some(agent.thread_id.as_str());
        let label = format!(" {name} ");
        if !here {
            if label.width() > room {
                left_out += 1;
                continue;
            }
            room -= label.width();
        }
        let style = match here {
            true => bold(ACCENT).bg(SELECTED),
            false => fg(TEXT_MUTED),
        };
        place(
            label,
            style,
            Some(ViewTarget::Agent(agent.thread_id.clone())),
        );
    }
    if left_out > 0 {
        place(format!(" +{left_out}"), dim(), Some(ViewTarget::More));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
    app.view_hits.extend(hits);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_alternates_two_symbols_and_stands_still_when_asked() {
        let symbol = |frame, moves, utf8| mark_as(Standing::Working, frame, moves, utf8).content;
        assert_eq!(symbol(0, true, true), "\u{25C7}");
        assert_eq!(symbol(BEAT, true, true), "\u{25C6}");
        assert_eq!(symbol(2 * BEAT, true, true), "\u{25C7}");
        // Still: the first symbol on every frame.
        assert_eq!(symbol(BEAT, false, true), "\u{25C7}");
        // Not UTF-8: ASCII, turning the same way.
        assert_eq!(symbol(0, true, false), "*");
        assert_eq!(symbol(BEAT, true, false), "+");
        // A finished agent's mark does not move.
        let done = |frame| mark_as(Standing::Done, frame, true, true).content;
        assert_eq!(done(0), done(BEAT));
        for standing in [
            Standing::Working,
            Standing::Asks,
            Standing::Waiting,
            Standing::Done,
            Standing::Failed,
        ] {
            let (rich, plain) = standing.symbols();
            assert!(rich.iter().chain(&plain).all(|symbol| symbol.width() <= 1));
            assert!(plain.iter().all(|symbol| symbol.is_ascii()));
        }
    }
}
