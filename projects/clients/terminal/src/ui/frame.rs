//! One frame: the split between transcript and sidebar, the windows over them, and the tab title.

use thread::{header, input, sky, transcript};
use windows::panels;

use ratatui::{
    Frame,
    buffer::CellDiffOption,
    layout::Rect,
    style::Color,
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::app::App;

use super::{
    layout::{self, Class, Shape},
    sidebar,
    theme::{DOT, DUSK, WARNING, bold, dim, fg},
    thread, windows,
};

const SIDEBAR_WIDTH: u16 = 30;
/// Columns of air between the rail and the thread; the rail's own colour divides them.
const GAP: u16 = 2;

/// Braille dots that turn in the tab title while the agent works, as the tab is all a
/// user sees of a terminal in the background.
pub const TITLE_SPINNER: [&str; 10] = [
    "\u{280B}", "\u{2819}", "\u{2839}", "\u{2838}", "\u{283C}", "\u{2834}", "\u{2826}", "\u{2827}",
    "\u{2807}", "\u{280F}",
];
const TITLE_IDLE: &str = "\u{2733}";

/// The terminal tab's title: a mark that turns while work goes on, then the thread.
/// With `turning` off the mark stands still, so the title changes only with the state;
/// an editor that shows it redraws its window on every change.
pub fn tab_title(app: &App, turning: bool) -> String {
    let mark = if app.is_busy() || app.agents_at_work() || app.tabs_working() {
        let frame = if turning { app.frame / 2 } else { 0 };
        TITLE_SPINNER[frame % TITLE_SPINNER.len()]
    } else {
        TITLE_IDLE
    };
    let title = app.title.as_deref().unwrap_or("duskcode");
    format!(
        "{mark} {}",
        crate::app::keys_hidden(app.status.hide_keys, title)
    )
}

pub fn draw(frame: &mut Frame, app: &mut App) {
    let screen = frame.area();
    let shape = Shape::of(screen, app.compact);
    app.compact_layout = !shape.rail_docked();
    forget_hits(app);
    if shape.floor() {
        floor(frame, screen, app);
        return super::theme::recolor(frame.buffer_mut(), &app.status.theme);
    }
    let sidebar_visible = shape.rail_docked() && app.sidebar_visible;
    let main = if sidebar_visible {
        Rect {
            x: screen.x + SIDEBAR_WIDTH + GAP,
            width: screen.width - SIDEBAR_WIDTH - GAP,
            ..screen
        }
    } else {
        screen
    };
    // The card reaches back to the rail, so no strip of the terminal shows beside it.
    let card = if sidebar_visible {
        Rect {
            x: main.x - GAP,
            width: main.width + GAP,
            ..main
        }
    } else {
        main
    };
    // The header, a row of sky where there are rows for it, then the thread over the
    // box. The box and what it is asked take their rows first; the thread has the rest.
    let top = Rect { height: 1, ..main };
    let sky_rows = u16::from(shape.sky());
    let below = main.height - 1 - sky_rows;
    let plan = input::plan(app, card.width, shape, below);
    let body = Rect {
        y: main.y + 1 + sky_rows,
        height: below - plan.height(),
        ..main
    };
    let bottom = Rect {
        y: body.bottom(),
        height: plan.height(),
        ..main
    };
    header::draw(frame, top, app, shape);
    if shape.sky() {
        sky::draw(
            frame,
            Rect {
                height: 1 + sky_rows,
                ..top
            },
            app,
        );
    }
    if sidebar_visible {
        let sidebar_area = Rect {
            width: SIDEBAR_WIDTH,
            ..screen
        };
        app.sidebar_area = Some(sidebar_area);
        sidebar::Sidebar { app }.draw(frame, sidebar_area, false);
    }
    transcript::TranscriptView { app }.draw(frame, body, shape);
    input::InputView { app }.draw(
        frame,
        Rect {
            x: card.x,
            width: card.width,
            ..bottom
        },
        shape,
        &plan,
    );
    input::InputView { app }.draw_commands(frame, body);
    input::InputView { app }.draw_paths(frame, body);
    if !shape.rail_docked() && app.sidebar_overlay_open {
        // Over the thread; where the columns are few, over the box too.
        let under = body.union(bottom);
        let overlay = match shape.columns {
            Class::Tiny => under,
            _ => Rect {
                width: SIDEBAR_WIDTH.min(under.width.saturating_sub(2)),
                ..under
            },
        };
        app.sidebar_overlay = Some(overlay);
        app.sidebar_area = Some(overlay);
        sidebar::Sidebar { app }.draw(frame, overlay, true);
    }
    layout::forget_keys();
    panels::draw(frame, screen, app);
    if app.keys_open {
        match app.panel {
            Some(_) => layout::all_keys(frame, screen, shape),
            None => app.keys_open = false,
        }
    }
    pressed(frame, app);
    // Over everything, pictures too: the terminal would paint those above the window.
    if let Some(playing) = &app.screensaver {
        playing.draw(frame);
    } else {
        pictures(frame, app);
    }
    super::theme::recolor(frame.buffer_mut(), &app.status.theme);
}

/// What the last frame left to click, forgotten before this one draws its own: a part
/// that is not drawn at this size must not answer the mouse.
fn forget_hits(app: &mut App) {
    app.sidebar_overlay = None;
    app.sidebar_area = None;
    app.agent_area = None;
    app.mcp_area = None;
    app.task_hits.clear();
    app.task_area = None;
    app.agent_max_scroll = 0;
    app.mcp_max_scroll = 0;
    app.tab_hits.clear();
    app.pulls_mark = None;
    app.transcript_area = None;
    app.transcript_hits.clear();
    app.button_hits.clear();
    app.previews.clear();
    app.approval_hits.clear();
    app.queue_hits.clear();
    app.goal_hits.clear();
    app.input_chips.clear();
    app.input_rows.clear();
    app.input_area = None;
    app.command_popup = None;
    app.editor_hits.clear();
    app.view_hits.clear();
    if let Some(poll) = &mut app.poll {
        poll.hits.clear();
    }
}

/// A screen under the floor: how the chat stands and its title, and nothing to click.
fn floor(frame: &mut Frame, screen: Rect, app: &App) {
    let asks = !app.approvals.is_empty() || app.poll.is_some();
    let (state, style) = if asks {
        ("? asks you".to_owned(), bold(WARNING))
    } else if app.is_busy() || app.agents_at_work() {
        let mark = TITLE_SPINNER[(app.frame / 2) % TITLE_SPINNER.len()];
        (format!("{mark} working"), fg(DUSK))
    } else {
        (format!("{DOT} idle"), dim())
    };
    let title = app.title.as_deref().unwrap_or("new thread");
    let title = crate::app::keys_hidden(app.status.hide_keys, title);
    let line = Line::from(vec![
        Span::styled(state, style),
        Span::raw(" "),
        Span::styled(crate::ui::text::format::printable(&title), dim()),
    ]);
    // One line, cut at the edge: wrapped, the title would push the state off a short screen.
    frame.render_widget(
        Paragraph::new(line),
        Rect {
            height: 1,
            ..screen
        },
    );
}

/// The button just clicked, a shade darker, so the click is felt.
fn pressed(frame: &mut Frame, app: &mut App) {
    let Some(pressed) = &app.pressed else {
        return;
    };
    if pressed.at.elapsed() >= crate::app::PRESS {
        app.pressed = None;
        return;
    }
    let buffer = frame.buffer_mut();
    for x in pressed.left..pressed.right {
        if let Some(cell) = buffer.cell_mut((x, pressed.row)) {
            let shade = match cell.bg {
                Color::Rgb(r, g, b) => Color::Rgb(r / 2, g / 2, b / 2),
                _ => Color::Black,
            };
            cell.set_bg(shade);
        }
    }
}

/// Explicitly requested pictures over the previews, unless something is drawn on top
/// of the thread: the terminal paints them above every cell, hiding a window under them.
fn pictures(frame: &mut Frame, app: &App) {
    // Detection cannot confirm that a payload was displayed. Keep the cell preview
    // by default; replacing it with an unacknowledged picture can leave a blank card.
    if !matches!(
        std::env::var("DUSKCODE_GRAPHICS").as_deref(),
        Ok("kitty" | "iterm2" | "sixel")
    ) {
        return;
    }
    let covered = app.panel.is_some()
        || app.sidebar_overlay.is_some()
        || app.command_popup.is_some()
        || app.paths.is_some();
    if covered {
        return;
    }
    let image_fg = if frame.count() % 2 == 0 {
        Color::Reset
    } else {
        Color::Black
    };
    for shown in &app.previews {
        let artifact = &shown.artifact;
        app.pictures
            .draw(frame, shown.area, shown.card, shown.skip, artifact, || {
                app.transcript.images.original(artifact)
            });
        // Reissue the iTerm payload on each frame: equal ForcedWidth cells are skipped.
        // Its foreground does not colour the image; keep its width and covered cells.
        if let Some(cell) = frame.buffer_mut().cell_mut(shown.area)
            && matches!(cell.diff_option, CellDiffOption::ForcedWidth(width) if width.get() == 1)
            && cell.symbol().contains("\x1b]1337;File=")
        {
            cell.set_fg(image_fg);
        }
    }
}
