//! The window of the panels about projects and their folders: each builds its lines and
//! says which item each row shows; this draws them in a bordered window, keeps the chosen
//! row or the scrolled line in view, and leaves the rows drawn for clicks.
//!
//! The panels it draws: `projects`, `diff`, `files` (and a store listing's contents),
//! `graph` and the `schedule_editor` with the away report.

mod diff;
mod files;
mod graph;
mod projects;
mod schedule_editor;

use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    text::{Line, Span},
};

use super::frame::fit;
use crate::app::{App, Input, Panel};
use crate::ui::layout::{self, Keep, Place, Shape};
use crate::ui::windows::{
    theme::{ACCENT, NEGATIVE, POSITIVE, RAISED, TEXT_SOFT, bold, fg},
    wrap,
};

/// What one panel shows in the window.
pub struct Sheet {
    pub title: String,
    pub hints: String,
    pub lines: Vec<Line<'static>>,
    /// The item each clickable line shows, as (line, item).
    pub rows: Vec<(usize, usize)>,
    /// The line kept in view: the chosen row's.
    pub focus: Option<usize>,
    /// A text that scrolls by its top line instead: the line asked for.
    pub top: Option<usize>,
}

impl Sheet {
    pub fn new(title: impl Into<String>, hints: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            hints: hints.into(),
            lines: Vec::new(),
            rows: Vec::new(),
            focus: None,
            top: None,
        }
    }

    /// Adds a line that shows `item`, focused when it is the chosen one.
    pub fn row(&mut self, line: Line<'static>, item: usize, chosen: bool) {
        if chosen {
            self.focus = Some(self.lines.len());
        }
        self.rows.push((self.lines.len(), item));
        self.lines.push(line);
    }

    /// What the last step did, green, or why it failed, red.
    pub fn note(&mut self, note: &Option<Result<String, String>>, width: usize) {
        let (text, color) = match note {
            Some(Ok(text)) => (text, POSITIVE),
            Some(Err(text)) => (text, NEGATIVE),
            None => return,
        };
        self.words(text, fg(color), width);
    }

    /// Text wrapped to the window, one space in.
    pub fn words(&mut self, text: &str, style: Style, width: usize) {
        let text = crate::ui::text::format::printable(text);
        for line in wrap::words(vec![Span::styled(text, style)], width.saturating_sub(1), 0) {
            let mut spans = vec![Span::raw(" ")];
            spans.extend(line);
            self.lines.push(Line::from(spans));
        }
    }

    pub fn blank(&mut self) {
        self.lines.push(Line::default());
    }
}

/// Whether the window draws this panel.
pub fn owns(panel: &Panel) -> bool {
    matches!(
        panel,
        Panel::Projects(_)
            | Panel::Diff(_)
            | Panel::Files(_)
            | Panel::ScheduleEdit(_)
            | Panel::Away(_)
            | Panel::Contents(_)
            | Panel::Graph(_)
    )
}

pub fn draw(frame: &mut Frame, screen: Rect, shape: Shape, app: &mut App) {
    let wide = match &app.panel {
        Some(Panel::Diff(_)) => true,
        Some(Panel::Files(view)) => view.viewer.is_some(),
        Some(Panel::Contents(view)) => view.viewer.is_some(),
        // The graph's paths and edges are long: it takes the width there is.
        Some(Panel::Graph(_)) => true,
        _ => false,
    };
    let place = Place::new(screen, shape, if wide { 120 } else { 84 });
    let inner = place.text();
    let sheet = match &app.panel {
        Some(Panel::Projects(view)) => projects::sheet(view, inner),
        Some(Panel::Diff(view)) => diff::sheet(view, inner),
        Some(Panel::Files(view)) => files::sheet(view, inner),
        Some(Panel::Contents(view)) => files::contents(view, inner),
        Some(Panel::ScheduleEdit(editor)) => schedule_editor::sheet(editor, inner),
        Some(Panel::Away(view)) => schedule_editor::away(view, inner),
        Some(Panel::Graph(view)) => graph::sheet(view, inner),
        _ => return,
    };
    let (hits, top) = render(frame, place, sheet);
    match &mut app.panel {
        Some(Panel::Projects(view)) => view.hits = hits,
        Some(Panel::Diff(view)) => {
            view.git.hits = hits;
            if view.open && view.git.branches.is_none() {
                view.scroll = top;
            }
        }
        Some(Panel::Files(view)) => match &mut view.viewer {
            Some(viewer) => viewer.row = top,
            None => view.hits = hits,
        },
        Some(Panel::Contents(view)) => match &mut view.viewer {
            Some(viewer) => viewer.row = top,
            None => view.hits = hits,
        },
        Some(Panel::ScheduleEdit(editor)) => editor.hits = hits,
        Some(Panel::Away(view)) => view.hits = hits,
        Some(Panel::Graph(view)) => view.hits = hits,
        _ => {}
    }
}

/// Draws the sheet; answers the rows drawn with their items, and the top line shown.
fn render(frame: &mut Frame, place: Place, sheet: Sheet) -> (Vec<(u16, usize)>, usize) {
    let keep = match (sheet.top, sheet.focus) {
        (Some(top), _) => Keep::Top(top),
        (None, Some(line)) => Keep::Line(line),
        (None, None) => Keep::Top(0),
    };
    let lines = fit(sheet.lines, place.text());
    let placed = place.lines(
        frame,
        layout::title(&sheet.title),
        &sheet.hints,
        lines,
        keep,
    );
    let (inner, skip) = (placed.inner, placed.skip);
    let hits = sheet
        .rows
        .iter()
        .filter(|(line, _)| (skip..skip + inner.height as usize).contains(line))
        .map(|(line, item)| (inner.y + (line - skip) as u16, *item))
        .collect();
    (hits, skip)
}

/// A labelled text field; the focused one shows its cursor on the raised surface, a
/// masked one stars only.
pub fn field(
    label: &str,
    input: &Input,
    focused: bool,
    masked: bool,
    width: usize,
) -> Line<'static> {
    let shown: String = match masked {
        true => "*".repeat(input.text.chars().count()),
        false => crate::ui::text::format::printable(&input.text),
    };
    let room = width.saturating_sub(16);
    let value = if focused {
        let at = input.text[..input.cursor.min(input.text.len())]
            .chars()
            .count();
        let mut text: String = shown.chars().take(at).collect();
        text.push('\u{258F}');
        text.extend(shown.chars().skip(at));
        // The end with the cursor stays in view.
        let skip = text.chars().count().saturating_sub(room);
        let text: String = text.chars().skip(skip).collect();
        Span::styled(text, fg(ACCENT).bg(RAISED))
    } else {
        Span::raw(wrap::clip(&shown, room))
    };
    Line::from(vec![label_span(label, focused), value])
}

/// A labelled choice that left and right change.
pub fn choice(label: &str, value: &str, focused: bool) -> Line<'static> {
    let value = match focused {
        true => Span::styled(format!("\u{2039} {value} \u{203A}"), fg(ACCENT).bg(RAISED)),
        false => Span::raw(format!("  {value}")),
    };
    Line::from(vec![label_span(label, focused), value])
}

pub fn label_span(label: &str, focused: bool) -> Span<'static> {
    let style = if focused { bold(ACCENT) } else { fg(TEXT_SOFT) };
    Span::styled(format!(" {label:<13} "), style)
}
