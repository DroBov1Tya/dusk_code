//! The thread name sits quietly above the transcript, a `+` at its end for another tab;
//! with more than one tab, the tab strip stands in its place.

use super::{
    theme::{
        ACCENT, BULLET, DOT, DUSK, FAILED, HAIRLINE, NEGATIVE, POSITIVE, RAISED, SUN_GLYPH,
        SURFACE, TEXT, TEXT_MUTED, TEXT_SOFT, WARNING, bold, fg, thought,
    },
    wrap,
};
use crate::app::{App, MAX_TABS, Strip};
use crate::ui::frame::TITLE_SPINNER;
use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::Paragraph,
};
use unicode_width::UnicodeWidthStr;

/// Columns of the `+` after the tabs.
const PLUS: u16 = crate::app::PLUS;
const CLOSE_MARK: &str = "\u{00D7}";

pub fn draw(frame: &mut Frame, area: Rect, app: &mut App) {
    let count = app.strip().len();
    let mut brand = vec![
        Span::styled(format!(" {SUN_GLYPH} "), bold(ACCENT)),
        Span::styled("dusk", bold(DUSK)),
        Span::styled(format!("  {DOT}  "), fg(HAIRLINE)),
    ];
    // The rail shows the effort; without it, the header does.
    let mut effort = if app.sidebar_visible && !app.compact_layout {
        String::new()
    } else {
        format!(
            " effort {} ",
            app.effort.map_or("default", |effort| effort.name())
        )
    };
    let mut brand_width: usize = brand.iter().map(|span| span.content.as_ref().width()).sum();
    // Tabs keep the line: the name goes first, then the effort, when they would not fit.
    if count > 1 {
        let need = Strip::least(count) as usize;
        if (area.width as usize) < need + effort.width() + brand_width {
            brand.clear();
            brand_width = 0;
        }
        if (area.width as usize) < need + effort.width() {
            effort.clear();
        }
    }
    let effort_width = effort.width().min(area.width as usize);
    let title_area = Rect {
        width: area.width.saturating_sub(effort_width as u16),
        ..area
    };
    let room = (title_area.width as usize).saturating_sub(brand_width);
    app.tab_hits.clear();
    frame.render_widget(Paragraph::new(Line::from(brand)), title_area);
    let rest = Rect {
        x: title_area.x + brand_width as u16,
        width: room as u16,
        ..title_area
    };
    if count > 1 {
        tabs(frame, app, rest);
    } else {
        title(frame, app, rest);
    }
    frame.render_widget(
        Paragraph::new(Span::styled(effort, thought())).right_aligned(),
        Rect {
            x: area.right().saturating_sub(effort_width as u16),
            width: effort_width as u16,
            ..area
        },
    );
}

/// One tab: the thread's name over a quiet line, with a `+` at its end for another.
fn title(frame: &mut Frame, app: &mut App, area: Rect) {
    let plus = area.width >= 20;
    let room = (area.width - if plus { PLUS } else { 0 }) as usize;
    let mut spans = Vec::new();
    // Said for as long as the chat is open: nothing of it is kept.
    if app.temporary || app.temporary_next {
        spans.push(Span::styled("temporary \u{00B7} ", thought()));
    }
    let title = match &app.title {
        Some(title) => Span::styled(wrap::clip(title, room), ratatui::style::Style::new()),
        None => Span::styled(wrap::clip("new thread", room), thought()),
    };
    let left = room.saturating_sub(title.width());
    spans.push(title);
    // The first pin, as plain text the core cut: `/pins` lists them all.
    if let Some(first) = app.pins.first().filter(|_| left > 16) {
        let pinned = format!("  pinned {}  {}", app.pins.len(), first.excerpt);
        spans.push(Span::styled(wrap::clip(&pinned, left), fg(TEXT_MUTED)));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
    if plus {
        let left = area.right() - PLUS;
        let strip = Strip {
            tabs: Vec::new(),
            width: 0,
            plus: Some(left),
        };
        app.tab_hits = strip.hits(area.y);
        draw_plus(frame, left, area.y, true);
    }
}

/// The tabs, each its thread's name between its number and mark and a close mark; the
/// shown one raised. The mark says the agent works, asks something, failed or finished
/// out of sight.
fn tabs(frame: &mut Frame, app: &mut App, area: Rect) {
    let places = app.strip();
    let strip = Strip::new(area.x, area.width, places.len());
    let width = strip.width as usize;
    for (place, &left) in strip.tabs.iter().enumerate() {
        let index = places[place];
        let shown = index == app.tab;
        let (title, asks, working) = match shown {
            true => (
                app.title.as_deref(),
                !app.approvals.is_empty() || app.poll.is_some(),
                app.working(),
            ),
            false => {
                let tab = &app.tabs[index];
                (tab.title.as_deref(), tab.asks(), tab.working())
            }
        };
        let tab = &app.tabs[index];
        let mark = match () {
            _ if asks => Span::styled("?", bold(WARNING)),
            _ if working => Span::styled(
                TITLE_SPINNER[(app.frame / 2) % TITLE_SPINNER.len()],
                fg(DUSK),
            ),
            _ if !shown && tab.failed => Span::styled(FAILED, fg(NEGATIVE)),
            _ if !shown && tab.unseen => Span::styled(BULLET, fg(POSITIVE)),
            _ => Span::raw(" "),
        };
        let (number, name, close) = match shown {
            true => (bold(ACCENT), bold(TEXT), fg(TEXT_SOFT)),
            false => (fg(TEXT_SOFT), fg(TEXT_MUTED), fg(TEXT_MUTED)),
        };
        let mut spans = vec![Span::styled(format!(" {}", place + 1), number)];
        if strip.titled() {
            let room = width - 8;
            let title = match title {
                Some(title) => Span::styled(wrap::clip(title, room), name),
                None => Span::styled(wrap::clip("new thread", room), name.italic()),
            };
            let pad = room.saturating_sub(title.width());
            spans.extend([Span::raw(" "), mark, Span::raw(" "), title]);
            spans.push(Span::raw(" ".repeat(pad)));
        } else {
            spans.push(mark);
            spans.push(Span::raw(" ".repeat(width - 6)));
        }
        spans.push(Span::styled(format!(" {CLOSE_MARK} "), close));
        let background = if shown { RAISED } else { SURFACE };
        let line = Line::from(spans).style(Style::new().bg(background));
        let cell = Rect {
            x: left,
            width: strip.width,
            ..area
        };
        frame.render_widget(Paragraph::new(line), cell);
    }
    if let Some(left) = strip.plus {
        draw_plus(frame, left, area.y, places.len() < MAX_TABS);
    }
    app.tab_hits = strip.hits(area.y);
}

/// The `+` that opens a tab; dim at the limit, where it says why instead.
fn draw_plus(frame: &mut Frame, left: u16, row: u16, open: bool) {
    let style = if open { fg(TEXT_SOFT) } else { fg(HAIRLINE) };
    let area = Rect {
        x: left,
        y: row,
        width: PLUS,
        height: 1,
    };
    frame.render_widget(Paragraph::new(Span::styled(" + ", style)), area);
}
