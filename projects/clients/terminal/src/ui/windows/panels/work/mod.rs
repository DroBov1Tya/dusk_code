//! The team's panels in one window: the plan's tasks or one task's card, the activity
//! log, the pull requests. Each view gives its lines; this file places the window and
//! keeps the rows a click can choose.

mod log;
mod pulls;
mod tasks;

use ratatui::{
    Frame,
    layout::Rect,
    text::{Line, Span},
    widgets::{Block, BorderType, Clear, Paragraph},
};

use super::frame::fit;
use crate::app::{App, Panel, WorkPanel};
use crate::ui::windows::theme::{DUSK, HAIRLINE, bold, dim, fg};

/// The widest the window grows.
const CAP: u16 = 100;

/// What a view draws: its title and keys, its lines, which line to keep in view, and
/// the list rows a click chooses, as (line, index).
pub struct View {
    pub title: String,
    pub hints: String,
    pub lines: Vec<Line<'static>>,
    pub keep: Keep,
    pub rows: Vec<(usize, usize)>,
}

/// How the window scrolls: to keep a chosen line in view, or from a top line.
pub enum Keep {
    Line(usize),
    Top(usize),
}

pub fn draw(frame: &mut Frame, screen: Rect, app: &mut App) {
    let Some(Panel::Work(panel)) = &app.panel else {
        return;
    };
    let width = screen.width.saturating_sub(4).min(CAP);
    let text = width.saturating_sub(2) as usize;
    let view = match &**panel {
        WorkPanel::Tasks(list) => tasks::view(app, list, text),
        WorkPanel::Log(log) => log::view(log),
        WorkPanel::Pulls(list) => pulls::view(app, list, text),
    };
    let height = (view.lines.len() as u16 + 2)
        .min(screen.height.saturating_sub(4))
        .max(3);
    let area = Rect {
        x: screen.x + (screen.width - width) / 2,
        y: screen.y + (screen.height - height) / 3,
        width,
        height,
    };
    let inner = height.saturating_sub(2) as usize;
    let most = view.lines.len().saturating_sub(inner);
    let skip = match view.keep {
        Keep::Line(line) => (line + 1).saturating_sub(inner),
        Keep::Top(row) => row.min(most),
    };
    let hits: Vec<(u16, usize)> = view
        .rows
        .iter()
        .filter(|(line, _)| *line >= skip && *line < skip + inner)
        .map(|&(line, index)| (area.y + 1 + (line - skip) as u16, index))
        .collect();
    if let Some(Panel::Work(panel)) = &mut app.panel {
        match &mut **panel {
            WorkPanel::Tasks(list) => {
                list.hits = hits;
                if list.card {
                    list.row = skip;
                }
            }
            WorkPanel::Log(log) => log.row = skip,
            WorkPanel::Pulls(list) => list.hits = hits,
        }
    }
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(fg(HAIRLINE))
        .title(Line::from(Span::styled(
            format!(" {} ", view.title),
            bold(DUSK),
        )))
        .title_bottom(Line::from(Span::styled(format!(" {} ", view.hints), dim())).right_aligned());
    let lines = fit(view.lines, text);
    frame.render_widget(Clear, area);
    frame.render_widget(
        Paragraph::new(lines).block(block).scroll((skip as u16, 0)),
        area,
    );
}

/// A label for a short state, raised off the line in its tone's colour.
pub fn chip(text: &str, color: ratatui::style::Color) -> Span<'static> {
    Span::styled(
        format!(" {text} "),
        fg(color).bg(crate::ui::windows::theme::RAISED),
    )
}

#[cfg(test)]
pub(crate) mod tests {
    use ratatui::{Terminal, backend::TestBackend};

    use crate::app::App;

    /// The panel drawn on a `width` by `height` screen, as lines of text.
    pub fn drawn(app: &mut App, width: u16, height: u16) -> Vec<String> {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).expect("terminal");
        terminal
            .draw(|frame| super::draw(frame, frame.area(), app))
            .expect("draw");
        let buffer = terminal.backend().buffer();
        (0..height)
            .map(|y| {
                (0..width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect::<String>()
                    .trim_end()
                    .to_owned()
            })
            .collect()
    }

    /// Saves a drawing for the record, when DUSK_SHOTS names a folder.
    pub fn keep(name: &str, lines: &[String]) {
        if let Ok(folder) = std::env::var("DUSK_SHOTS") {
            std::fs::create_dir_all(&folder).expect("shots folder");
            std::fs::write(format!("{folder}/{name}.txt"), lines.join("\n")).expect("shot");
        }
    }
}
