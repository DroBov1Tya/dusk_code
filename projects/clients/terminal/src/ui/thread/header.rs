//! The thread name sits quietly above the transcript, a `+` at its end for another tab;
//! with more than one tab, the tab strip stands in its place.

use super::{
    theme::{
        ACCENT, BULLET, DOT, DUSK, FAILED, HAIRLINE, NEGATIVE, POSITIVE, SELECTED, SUN_GLYPH,
        SURFACE, TEXT, TEXT_MUTED, TEXT_SOFT, WARNING, bold, fg, thought,
    },
    wrap,
};
use crate::app::{App, MAX_TABS, Strip, keys_hidden};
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
    // Tabs keep the line: the name goes first when it would leave them no titles, then
    // the effort when they would not fit at all.
    if count > 1 {
        let titled = Strip::titled_width(count) as usize;
        if (area.width as usize) < titled + effort.width() + brand_width {
            brand.clear();
            brand_width = 0;
        }
        if (area.width as usize) < Strip::least(count) as usize + effort.width() {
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
    app.pulls_mark = None;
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
        Some(title) => Span::styled(
            wrap::clip(&keys_hidden(app.status.hide_keys, title), room),
            ratatui::style::Style::new(),
        ),
        None => Span::styled(wrap::clip("new thread", room), thought()),
    };
    let mut left = room.saturating_sub(title.width());
    spans.push(title);
    // The chat's own pull requests: their count; a click lists them.
    if !app.pulls.is_empty() && left > 6 {
        let mark = format!("  \u{2442}{}", app.pulls.len());
        left = left.saturating_sub(mark.width());
        let before: usize = spans.iter().map(Span::width).sum();
        app.pulls_mark = Some(Rect::new(
            area.x + before as u16 + 2,
            area.y,
            mark.width() as u16 - 2,
            1,
        ));
        spans.push(Span::styled(mark, fg(TEXT_MUTED)));
    }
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
                Some(title) => Span::styled(
                    wrap::clip(&keys_hidden(app.status.hide_keys, title), room),
                    name,
                ),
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
        let background = if shown { SELECTED } else { SURFACE };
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{Activity, TabTarget, test_app};
    use ratatui::{Terminal, backend::TestBackend};

    /// The top line drawn `width` columns wide, with the app's hits from that frame.
    fn top_line(app: &mut App, width: u16) -> String {
        drawn(app, width)
            .iter()
            .map(|cell| cell.symbol().to_owned())
            .collect()
    }

    fn drawn(app: &mut App, width: u16) -> Vec<ratatui::buffer::Cell> {
        let mut terminal = Terminal::new(TestBackend::new(width, 1)).expect("a test terminal");
        terminal
            .draw(|frame| draw(frame, frame.area(), app))
            .expect("drawn");
        terminal.backend().buffer().content().to_vec()
    }

    /// The line as HTML with its colours, to look at in a browser.
    fn html(app: &mut App, width: u16) -> String {
        let color = |color: ratatui::style::Color, default: &str| match color {
            ratatui::style::Color::Rgb(r, g, b) => format!("#{r:02x}{g:02x}{b:02x}"),
            _ => default.to_owned(),
        };
        let mut line = String::from("<div>");
        for cell in drawn(app, width) {
            line.push_str(&format!(
                "<span style=\"color:{};background:{}\">{}</span>",
                color(cell.fg, "#e6e8ee"),
                color(cell.bg, "#0b0d12"),
                cell.symbol().replace(' ', "&nbsp;")
            ));
        }
        line + "</div>"
    }

    fn three_tabs() -> App {
        let mut app = test_app();
        app.sidebar_visible = true;
        app.title = Some("fix the login form".into());
        app.thread_id = Some("a".into());
        app.new_tab();
        app.title = Some("a very long name for a chat about the release".into());
        app.thread_id = Some("b".into());
        app.activity = Activity::Thinking;
        app.new_tab();
        app
    }

    /// Each close mark the strip draws is where a click closes that tab, and the `+` is
    /// where a click opens one.
    #[test]
    fn the_close_marks_and_plus_are_drawn_where_clicks_reach_them() {
        let mut app = three_tabs();
        let line = top_line(&mut app, 100);
        let columns: Vec<&str> = (0..100)
            .map(|x| &line[line.char_indices().nth(x).map_or(0, |(at, _)| at)..])
            .collect();
        let glyph = |x: u16| columns[x as usize].chars().next();
        let closes: Vec<u16> = (0..100).filter(|&x| glyph(x) == Some('\u{00D7}')).collect();
        assert_eq!(closes.len(), 3, "{line}");
        for (place, &x) in closes.iter().enumerate() {
            assert_eq!(app.tab_at(x, 0), Some(TabTarget::Close(place)), "{line}");
        }
        let plus = (0..100).find(|&x| glyph(x) == Some('+')).expect("a +");
        assert_eq!(app.tab_at(plus, 0), Some(TabTarget::New));
        assert!(line.contains("1   fix the login form"), "{line}");
        assert!(line.contains("3   new thread"), "{line}");

        // Narrow, the tabs keep their number and close mark only.
        let line = top_line(&mut app, 30);
        assert_eq!(line.matches('\u{00D7}').count(), 3, "{line}");
        assert!(!line.contains("login"), "{line}");
    }

    /// The strip as it looks, for the screenshots: `DUSK_TAB_SHOTS=dir cargo test`.
    #[test]
    fn shots() {
        let Some(dir) = std::env::var_os("DUSK_TAB_SHOTS") else {
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        let mut app = three_tabs();
        app.tabs[0].unseen = true;
        let mut text = String::new();
        let mut page = String::from("<body style=\"background:#0b0d12;font:14px monospace\">");
        let mut shot = |app: &mut App, width: u16, what: &str| {
            text.push_str(&format!(
                "{width} columns, {what}\n{}\n\n",
                top_line(app, width)
            ));
            page.push_str(&format!(
                "<p style=\"color:#888\">{width} columns, {what}</p>"
            ));
            page.push_str(&html(app, width));
        };
        for width in [120, 80, 50, 34] {
            shot(&mut app, width, "3 tabs, the third shown");
        }
        app.new_tab();
        app.new_tab();
        app.go_tab(1);
        for width in [120, 60, 40] {
            shot(&mut app, width, "5 tabs, the second shown");
        }
        let mut single = test_app();
        single.title = Some("one chat".into());
        shot(&mut single, 100, "a single tab");
        std::fs::write(dir.join("top-line.txt"), text).expect("written");
        std::fs::write(dir.join("top-line.html"), page).expect("written");
    }
}
