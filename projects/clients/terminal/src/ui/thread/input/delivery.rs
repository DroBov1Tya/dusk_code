//! The ended team's one question, shown over the input, where the user is: merge its
//! branch into theirs, or keep it. `y` and `n` answer it while the box is empty
//! (`App::delivery_key`); the team's tasks (`/team`, `m`) ask the same.

use super::{InputView, approval::fitting};
use crate::app::{App, work::delivery_asked};
use crate::ui::thread::theme::{ACCENT, TEXT, bold, dim, fg};
use dusk_protocol::thread::TeamDelivery;
use ratatui::{
    Frame,
    layout::Rect,
    text::{Line, Span},
    widgets::Paragraph,
};
use unicode_width::UnicodeWidthStr;

/// What the keys do, the longest wording that fits.
const KEYS: [&str; 2] = ["y merge \u{00B7} n keep", "y/n"];
/// With text in the box the keys go to it.
const KEYS_TYPING: [&str; 2] = ["empty the box, then y or n", "empty box: y/n"];

/// The question in rows `width` columns wide, each as (what is asked, how much, the
/// keys): one row where it fits, else the question over its keys. Empty when no team
/// asks.
fn rows(app: &App, width: u16) -> Vec<[String; 3]> {
    if !delivery_asked(app.team.as_ref()) {
        return Vec::new();
    }
    let Some(branch) = app.team.as_ref().and_then(|team| team.branch.as_ref()) else {
        return Vec::new();
    };
    let Some(delivery) = &branch.delivery else {
        return Vec::new();
    };
    let width = width as usize;
    let keys = match app.input.text.is_empty() {
        true => KEYS,
        false => KEYS_TYPING,
    };
    let question = format!(" {}?", TeamDelivery::question(branch));
    let summary = format!("  {}", delivery.summary());
    let long = format!("   {}", keys[0]);
    if question.width() + summary.width() + long.width() <= width {
        return vec![[question, summary, long]];
    }
    if question.width() + long.width() <= width {
        return vec![[question, String::new(), long]];
    }
    let short = [
        question.as_str(),
        &format!(" Merge into {}?", branch.into),
        " Merge?",
    ];
    vec![
        [fitting(&short, width), String::new(), String::new()],
        [
            String::new(),
            String::new(),
            format!(" {}", fitting(&keys, width.saturating_sub(1))),
        ],
    ]
}

/// Rows the question wants, and the one it can be read and answered in.
pub(super) fn delivery_rows(app: &App, width: u16) -> (u16, u16) {
    let rows = rows(app, width).len() as u16;
    (rows, rows.min(1))
}

impl InputView<'_> {
    pub(super) fn draw_delivery(&mut self, frame: &mut Frame, area: Rect) {
        if area.is_empty() {
            return;
        }
        let mut rows = rows(self.app, area.width);
        // One row for two: the branch it goes into and the keys.
        if rows.len() > area.height as usize {
            let into = self
                .app
                .team
                .as_ref()
                .and_then(|team| team.branch.as_ref())
                .map(|branch| branch.into.clone())
                .unwrap_or_default();
            let width = area.width as usize;
            let short = fitting(
                &[
                    &format!(" Merge team branch into {into}? y/n"),
                    &format!(" Merge into {into}? y/n"),
                    " Merge? y/n",
                ],
                width,
            );
            rows = vec![[short, String::new(), String::new()]];
        }
        let lines: Vec<Line> = rows
            .into_iter()
            .map(|[question, summary, keys]| {
                Line::from(vec![
                    Span::styled(question, bold(ACCENT)),
                    Span::styled(summary, dim()),
                    Span::styled(keys, fg(TEXT)),
                ])
            })
            .collect();
        frame.render_widget(Paragraph::new(lines), area);
    }
}
