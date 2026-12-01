//! One subagent's thread in a window over the screen: its numbers at the top, beside its
//! loader, and below them its conversation and actions as they happen.

use dusk_protocol::thread::{clock_words, plural};
use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::{Block, BorderType, Clear, Paragraph},
};
use unicode_width::UnicodeWidthStr;

use super::{
    input,
    loader::{Loader, agent_name, identity},
    theme::{
        ACCENT, DEEP, DOT, GUTTER, NEGATIVE, POSITIVE, RAISED, SELECTED, TEXT, TEXT_MUTED,
        TEXT_SOFT, bold, dusk, fg,
    },
    transcript::thread_lines,
    wrap,
};
use crate::app::{App, Panel, TEXT_COLUMN, TranscriptHit, compact_number};
use crate::ui::layout::{self, Place, Shape};
use crate::ui::text::format::one_line;

const STOP: &str = " \u{25A0} stop ";

/// The numbers above the conversation, and the rule under them.
const HEADER_ROWS: u16 = 4;

pub fn draw(frame: &mut Frame, screen: Rect, shape: Shape, app: &mut App) {
    let hide_keys = app.status.hide_keys;
    let Some(Panel::Agent(agent_window)) = &mut app.panel else {
        return;
    };
    agent_window.transcript.set_hide_keys(hide_keys);
    agent_window.stop = None;
    let thread_id = agent_window.thread_id.clone();
    let seed = identity(&thread_id);
    let loader = Loader::new(seed);
    let color = loader.color();
    let card = app
        .subagents
        .iter()
        .find(|card| card.thread_id == thread_id);
    let kind = card.map_or("agent".to_owned(), |card| card.agent.clone());
    let finished = card.is_some_and(|card| !card.is_working());
    let title = Line::from(vec![
        Span::styled(format!(" {} ", agent_name(&thread_id)), bold(color)),
        Span::styled(format!("{DOT} {kind} "), fg(TEXT_SOFT)),
    ]);
    let keys = match finished {
        true => {
            "enter send  tab next agent  PgUp/PgDn scroll  click opens  drag copies  \
             Ctrl+R thinking  Ctrl+X clear  esc close"
        }
        false => {
            "enter send  tab next agent  PgUp/PgDn scroll  click opens  drag copies  \
             Ctrl+R thinking  Ctrl+S stop  esc close"
        }
    };
    let place = Place::new(screen, shape, 140);
    if !place.windowed() {
        return view(frame, screen, shape, app, &thread_id);
    }
    // Room is left around the window, so a click beside it closes it.
    let width = place.width.saturating_sub(4);
    let height = screen.height.saturating_sub(6);
    let area = Rect {
        x: screen.x + (screen.width - width) / 2,
        y: screen.y + (screen.height - height) / 2,
        width,
        height,
    };
    let (keys, _) = layout::keys_line(keys, width.saturating_sub(6) as usize);
    let block = Block::bordered()
        .style(Style::new().fg(TEXT).bg(DEEP))
        .border_type(BorderType::Rounded)
        .border_style(fg(TEXT_MUTED))
        .title(title)
        .title_bottom(Line::from(Span::styled(format!(" {keys} "), fg(TEXT_SOFT))).right_aligned());
    let whole = block.inner(area);
    frame.render_widget(Clear, area);
    frame.render_widget(block, area);
    // The box to write to the agent, at the foot of its window.
    let box_rows = box_rows(app, &thread_id, whole);
    let inner = Rect {
        height: whole.height.saturating_sub(box_rows),
        ..whole
    };
    write_box(
        frame,
        Rect {
            y: inner.bottom(),
            height: box_rows,
            ..whole
        },
        app,
        &thread_id,
    );
    let Some(Panel::Agent(agent_window)) = &mut app.panel else {
        return;
    };
    agent_window.area = area;
    if inner.is_empty() {
        agent_window.body = Rect::default();
        agent_window.selection = None;
        return;
    }
    // Its figure and numbers head the chat where there are rows for both.
    let header_rows = if inner.height >= HEADER_ROWS + 4 {
        HEADER_ROWS
    } else {
        0
    };
    let width = inner.width as usize;
    let running = app
        .subagents
        .iter()
        .any(|card| card.thread_id == thread_id && card.is_working());
    agent_window.stop = None;
    if running && area.width > STOP.len() as u16 + 4 {
        let left = area.right() - STOP.len() as u16 - 2;
        let button = Rect::new(left, area.y, STOP.len() as u16, 1);
        frame.render_widget(
            Paragraph::new(Span::styled(STOP, fg(NEGATIVE).bg(RAISED))),
            button,
        );
        agent_window.stop = Some((area.y, left, button.right()));
    }
    let rows = loader.rows(running.then_some(app.frame));
    let stats = numbers(app, &thread_id, width.saturating_sub(7));
    let header: Vec<Line> = rows
        .into_iter()
        .zip(stats)
        .map(|(icon, numbers)| {
            let mut spans = vec![Span::raw(" ")];
            spans.extend(icon);
            spans.push(Span::raw(" "));
            spans.extend(numbers);
            Line::from(spans)
        })
        .chain([Line::from(Span::styled(
            "\u{2500}".repeat(width),
            fg(TEXT_MUTED),
        ))])
        .collect();
    frame.render_widget(
        Paragraph::new(header).style(Style::new().fg(TEXT).bg(RAISED)),
        Rect {
            height: header_rows,
            ..inner
        },
    );
    let body = Rect {
        y: inner.y + header_rows,
        height: inner.height - header_rows,
        ..inner
    };
    conversation(frame, body, app);
}

/// Rows the box takes under the agent's chat in `area`: its rule, and the text being
/// written, a third of the rows at most.
fn box_rows(app: &mut App, thread_id: &str, area: Rect) -> u16 {
    if area.height < 3 {
        return 0;
    }
    let width = input::text_width(area.width, false);
    let (rows, _) = input::layout(app.agent_draft(thread_id), width);
    let most = (area.height / 3).clamp(1, 6) as usize;
    1 + rows.len().clamp(1, most) as u16
}

/// The box to write to the agent: a rule that says whom it goes to, then the text. What
/// is sent is the user's message in the agent's own thread.
fn write_box(frame: &mut Frame, area: Rect, app: &mut App, thread_id: &str) {
    if area.height < 2 {
        return;
    }
    let cursor_allowed = app.screensaver.is_none() && !app.keys_open;
    let name = agent_name(thread_id);
    let width = area.width as usize;
    // An approval is answered in the chat, where it is shown; said here so it is not
    // waited on unseen.
    let note = match (&app.flash, app.approvals.is_empty()) {
        (Some(flash), _) => flash.clone(),
        (None, false) => "an approval waits in main \u{00B7} esc".to_owned(),
        (None, true) => String::new(),
    };
    let note = match note.is_empty() {
        true => String::new(),
        false => format!(
            " {} ",
            wrap::clip(&note, width.saturating_sub(8 + name.width()))
        ),
    };
    let lead = format!(" to {name} ");
    let rule = width.saturating_sub(lead.width() + note.width());
    let top = Line::from(vec![
        Span::styled(wrap::clip(&lead, width), bold(ACCENT)),
        Span::styled("\u{2500}".repeat(rule), fg(TEXT_MUTED)),
        Span::styled(note, fg(ACCENT)),
    ]);
    frame.render_widget(
        Paragraph::new(top).style(Style::new().bg(DEEP)),
        Rect { height: 1, ..area },
    );
    let text_area = Rect {
        y: area.y + 1,
        height: area.height - 1,
        ..area
    };
    let draft = app.agent_draft(thread_id);
    let prompt = Span::styled(input::PROMPT, bold(ACCENT));
    let lines: Vec<Line> = if draft.text.is_empty() {
        let hint = wrap::clip(
            "write to this agent; it reads it at its next step",
            width.saturating_sub(input::PROMPT.width()),
        );
        vec![Line::from(vec![prompt, Span::styled(hint, fg(TEXT_MUTED))])]
    } else {
        let (rows, _) = input::layout(draft, input::text_width(area.width, false));
        rows.into_iter()
            .enumerate()
            .map(|(row, shown)| {
                let lead = match row {
                    0 => prompt.clone(),
                    _ => Span::raw("   "),
                };
                Line::from([vec![lead], shown.spans].concat())
            })
            .collect()
    };
    let (_, cursor) = input::layout(draft, input::text_width(area.width, false));
    let skip = (cursor.1 + 1).saturating_sub(text_area.height as usize);
    frame.render_widget(
        Paragraph::new(lines)
            .style(Style::new().fg(TEXT).bg(DEEP))
            .scroll((skip.min(u16::MAX as usize) as u16, 0)),
        text_area,
    );
    let x = text_area.x + (input::PROMPT.width() + cursor.0) as u16;
    let y = text_area.y + (cursor.1 - skip) as u16;
    if cursor_allowed && x < text_area.right() && y < text_area.bottom() {
        frame.set_cursor_position(ratatui::layout::Position::new(x, y));
    }
}

/// The agent's view in place of the chat, on a screen too small for a window over it:
/// the line of views with `main` first, the agent's chat, the strip of agents to hop
/// between, and the box to write to it.
fn view(frame: &mut Frame, screen: Rect, shape: Shape, app: &mut App, thread_id: &str) {
    frame.render_widget(Clear, screen);
    frame.render_widget(Block::new().style(Style::new().fg(TEXT).bg(DEEP)), screen);
    // What the chat under it left to click is not on screen now.
    app.view_hits.clear();
    if screen.is_empty() {
        return;
    }
    let top = Rect {
        height: 1,
        ..screen
    };
    let below = Rect {
        y: screen.y + 1,
        height: screen.height - 1,
        ..screen
    };
    // The agent's chat keeps a row; the box comes before the strip.
    let box_rows = box_rows(app, thread_id, below).min(below.height.saturating_sub(1));
    let strip_rows = crate::ui::thread::agents::strip_rows(app, shape)
        .min(below.height.saturating_sub(box_rows + 1));
    let body = Rect {
        height: below.height - box_rows - strip_rows,
        ..below
    };
    let strip = Rect {
        y: body.bottom(),
        height: strip_rows,
        ..below
    };
    let boxed = Rect {
        y: strip.bottom(),
        height: box_rows,
        ..below
    };
    crate::ui::thread::agents::draw_views(frame, top, app);
    if let Some(Panel::Agent(agent_window)) = &mut app.panel {
        agent_window.area = screen;
        agent_window.stop = None;
    }
    conversation(frame, body, app);
    crate::ui::thread::agents::draw_strip(frame, strip, app);
    write_box(frame, boxed, app, thread_id);
}

/// Three rows: how it stands and who asked it, its tokens, its task.
fn numbers(app: &App, thread_id: &str, width: usize) -> [Vec<Span<'static>>; 3] {
    let Some(card) = app
        .subagents
        .iter()
        .find(|card| card.thread_id == thread_id)
    else {
        return [
            vec![Span::styled("no numbers yet", fg(TEXT_SOFT))],
            Vec::new(),
            Vec::new(),
        ];
    };
    let elapsed = clock_words(card.elapsed_ms());
    let state = match (&card.phase, card.unavailable_at, card.is_working()) {
        (_, Some(_), _) => Span::styled(format!("unavailable after {elapsed}"), fg(NEGATIVE)),
        (Some((phase, note)), _, working) => {
            let about = if note.is_empty() {
                String::new()
            } else {
                format!(": {note}")
            };
            let style = if working { bold(ACCENT) } else { fg(TEXT_SOFT) };
            Span::styled(format!("{} {elapsed}{about}", phase.name()), style)
        }
        (None, _, true) => Span::styled(format!("working {elapsed}"), bold(ACCENT)),
        (None, _, false) => Span::styled(format!("done in {elapsed}"), fg(POSITIVE)),
    };
    let parent = match &card.parent {
        Some(parent) if Some(parent) == app.thread_id.as_ref() => {
            app.title.clone().unwrap_or_else(|| "this chat".into())
        }
        Some(parent) => agent_name(parent),
        None => "this chat".into(),
    };
    let effort = card.effort.map_or("default", |effort| effort.name());
    let model = card.model.clone().unwrap_or_else(|| "unknown".into());
    let tokens = card.tokens;
    let fill = if card.limit == 0 {
        0.0
    } else {
        (tokens.context as f64 / card.limit as f64).clamp(0.0, 1.0)
    };
    let percent = fill * 100.0;
    let near = app
        .status
        .auto_compact_at
        .is_some_and(|at| percent >= at as f64);
    let share_color = if near { NEGATIVE } else { dusk(fill) };
    let rate = card
        .tokens_per_second()
        .map_or("-- tok/s".into(), |rate| format!("~{rate:.1} tok/s"));
    [
        vec![
            state,
            Span::styled(format!("  {DOT}  model "), fg(TEXT_SOFT)),
            Span::styled(model, bold(TEXT)),
            Span::styled(format!("  {DOT}  effort "), fg(TEXT_SOFT)),
            Span::styled(effort, bold(TEXT)),
            Span::styled(format!("  {DOT}  asked by "), fg(TEXT_SOFT)),
            Span::raw(wrap::clip(&parent, width.saturating_sub(48))),
        ],
        vec![
            Span::styled(format!("context {percent:.0}%"), bold(share_color)),
            Span::styled(
                format!(
                    " {} / {}  {DOT}  in {}  out {}  cache {}  think {}  {DOT}  calls {}{}  {DOT}  ",
                    compact_number(tokens.context),
                    compact_number(card.limit),
                    compact_number(tokens.spent.prompt_tokens),
                    compact_number(tokens.spent.completion_tokens),
                    compact_number(tokens.spent.cached_prompt_tokens),
                    compact_number(tokens.spent.reasoning_tokens),
                    tokens.model_calls,
                    tokens
                        .cost()
                        .map(|cost| format!("  {DOT}  {cost}"))
                        .unwrap_or_default(),
                ),
                fg(TEXT_SOFT),
            ),
            Span::styled(
                format!("{}  {DOT}  ", plural(card.compactions, "compaction")),
                fg(TEXT_SOFT),
            ),
            Span::styled(rate, fg(TEXT_SOFT)),
        ],
        vec![
            Span::styled(format!("task {GUTTER} "), fg(TEXT_SOFT)),
            Span::styled(
                wrap::clip(&one_line(&card.task), width.saturating_sub(8)),
                bold(TEXT),
            ),
        ],
    ]
}

/// The agent's thread, newest at the bottom unless scrolled up.
fn conversation(frame: &mut Frame, area: Rect, app: &mut App) {
    let Some(Panel::Agent(agent_window)) = &app.panel else {
        return;
    };
    let (lines, starts) = thread_lines(&agent_window.transcript, area.width as usize, None, None);
    let height = area.height as usize;
    let total = lines.len().saturating_sub(1);
    let max_scroll = total.saturating_sub(height);
    let scroll = agent_window.scroll.min(max_scroll);
    let top = total.saturating_sub(height + scroll);
    let hits: Vec<TranscriptHit> = starts
        .iter()
        .enumerate()
        .filter(|&(index, &start)| {
            agent_window.transcript.is_foldable(index) && start >= top && start < top + height
        })
        .map(|(index, &start)| TranscriptHit {
            row: area.y + (start - top) as u16,
            left: area.x,
            right: area.right(),
            index,
        })
        .collect();
    let text: Vec<String> = lines
        .iter()
        .map(|line| {
            line.spans
                .iter()
                .map(|span| span.content.as_ref())
                .collect()
        })
        .collect();
    let visible: Vec<Line> = lines.into_iter().skip(top).take(height).collect();
    frame.render_widget(
        Paragraph::new(visible).style(Style::new().fg(TEXT).bg(DEEP)),
        area,
    );
    if let Some(Panel::Agent(agent_window)) = &mut app.panel {
        if agent_window.body.x != area.x || agent_window.body.width != area.width {
            agent_window.selection = None;
        }
        agent_window.body = area;
        agent_window.drawn_top = top;
        agent_window.drawn_text = text;
        agent_window.max_scroll = max_scroll;
        agent_window.scroll = scroll;
        // Kept by agent, for when its view comes back after another or a resize.
        app.agent_scrolls
            .insert(agent_window.thread_id.clone(), scroll);
        agent_window.hits = hits;
        agent_window.starts = starts;
        if let Some(selection) = agent_window.selection {
            let (start, end) = selection.ordered();
            for row in 0..area.height {
                let line = top + row as usize;
                if line < start.0 || line > end.0 {
                    continue;
                }
                let width = agent_window
                    .drawn_text
                    .get(line)
                    .map_or(0, |text| text.width().min(area.width as usize) as u16);
                let from = if line == start.0 { start.1 } else { area.x }
                    .max(area.x.saturating_add(TEXT_COLUMN));
                let to = if line == end.0 {
                    end.1.saturating_add(1)
                } else {
                    area.right()
                }
                .min(area.x + width)
                .min(area.right());
                for x in from..to {
                    frame.buffer_mut()[(x, area.y + row)].set_bg(SELECTED);
                }
            }
        }
    }
}
