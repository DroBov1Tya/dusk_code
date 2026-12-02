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
};

use super::frame::fit;
use crate::app::{App, Panel, WorkPanel};
use crate::ui::layout::{self, Place, Shape};
use crate::ui::windows::theme::fg;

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

pub fn draw(frame: &mut Frame, screen: Rect, shape: Shape, app: &mut App) {
    let Some(Panel::Work(panel)) = &app.panel else {
        return;
    };
    let place = Place::new(screen, shape, CAP);
    let text = place.text();
    let view = match &**panel {
        WorkPanel::Tasks(list) => tasks::view(app, list, text),
        WorkPanel::Log(log) => log::view(log),
        WorkPanel::Pulls(list) => pulls::view(app, list, text),
    };
    let keep = match view.keep {
        Keep::Line(line) => layout::Keep::Line(line),
        Keep::Top(row) => layout::Keep::Top(row),
    };
    let lines = fit(view.lines, text);
    let placed = place.lines(frame, layout::title(&view.title), &view.hints, lines, keep);
    let (inner, skip) = (placed.inner, placed.skip);
    let hits: Vec<(u16, usize)> = view
        .rows
        .iter()
        .filter(|(line, _)| *line >= skip && *line < skip + inner.height as usize)
        .map(|&(line, index)| (inner.y + (line - skip) as u16, index))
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
            .draw(|frame| {
                let shape = crate::ui::layout::Shape::of(frame.area(), false);
                super::draw(frame, frame.area(), shape, app)
            })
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
