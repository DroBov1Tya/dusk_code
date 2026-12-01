//! The tasks still open, each folded to its name and progress or unfolded to its steps;
//! an isolated task shows where its branch's merge stands, until it is merged.

use dusk_protocol::thread::{Task, TaskCard, clock_words, task_card};
use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::Paragraph,
};

use super::{
    Sidebar,
    section::{GAUGE, PAD, fill, ruled, scroll_limit, section},
};
use crate::app::work::merge_pending;
use crate::ui::{
    text::{format::printable, wrap},
    theme::{
        ACCENT, DEEP, DONE, DOT, FOLDED, HAIRLINE, ON, POSITIVE, RAISED, TEXT, TEXT_SOFT, UNFOLDED,
        bold, fg, tone_fg,
    },
};
use dusk_protocol::system::now_ms;

impl Sidebar<'_> {
    /// The tasks still open, each in a small block of its own: what it is and how many steps
    /// are done, and once unfolded its steps with how long each ran. Returns the rows used.
    pub fn tasks(&mut self, frame: &mut Frame, area: Rect) -> u16 {
        let width = area.width.saturating_sub(2 * PAD) as usize;
        let now = now_ms();
        // Every open task's rows, a blank row between tasks, each row with its task.
        let mut rows: Vec<(Line<'static>, Option<String>)> = Vec::new();
        // A done task whose branch still waits to merge stays, with its chip.
        let shown = |task: &&Task| !task.done || merge_pending(task);
        for task in self.app.tasks.iter().filter(shown) {
            if !rows.is_empty() {
                rows.push((Line::default(), None));
            }
            let unfolded = self.app.unfolded_tasks.contains(&task.task_id);
            let card = unfolded
                .then(|| task_card(&self.app.tasks, &task.task_id))
                .flatten();
            for line in task_lines(task, unfolded, width, now).into_iter().chain(
                card.map(|card| card_lines(&card, width))
                    .unwrap_or_default(),
            ) {
                rows.push((line, Some(task.task_id.clone())));
            }
        }
        self.app.task_max_scroll = scroll_limit(rows.len(), area);
        self.app.task_scroll = self.app.task_scroll.min(self.app.task_max_scroll);
        self.app.task_area = Some(area);
        let mut block = section(ruled("Tasks", None, width));
        let scrolls = self.app.task_max_scroll > 0 && area.height > 2;
        if scrolls {
            block =
                block.title_bottom(Line::from(Span::styled(" wheel to scroll ", fg(TEXT_SOFT))));
        }
        let inner = block.inner(area);
        let shown = rows
            .iter()
            .skip(self.app.task_scroll)
            .take(inner.height as usize);
        self.app.task_hits = shown
            .clone()
            .enumerate()
            .filter_map(|(row, (_, task_id))| {
                let task_id = task_id.clone()?;
                Some((
                    Rect {
                        y: inner.y + row as u16,
                        height: 1,
                        ..area
                    },
                    task_id,
                ))
            })
            .collect();
        let lines: Vec<Line> = shown.map(|(line, _)| line.clone()).collect();
        let used = 1 + lines.len() as u16 + u16::from(scrolls);
        frame.render_widget(
            Paragraph::new(lines)
                .style(Style::new().fg(TEXT).bg(DEEP))
                .block(block),
            Rect {
                height: used.min(area.height),
                ..area
            },
        );
        // A blank row before the next section.
        (used + 1).min(area.height)
    }
}

/// What the plan holds of an unfolded task beyond its steps: its status, role and model,
/// its member, and each field of its card wrapped to the width. Model text: plain text.
fn card_lines(card: &TaskCard, width: usize) -> Vec<Line<'static>> {
    let mut lines = vec![Line::from(Span::styled(
        fill(&card.head, width),
        fg(tone_fg(card.status.tone())),
    ))];
    let owner = card
        .owner
        .as_ref()
        .map(|owner| ("Member", owner.name.clone()));
    for (label, value) in owner.into_iter().chain(card.fields.iter().cloned()) {
        let spans = vec![
            Span::styled(format!("{label}: "), fg(TEXT_SOFT)),
            Span::styled(printable(&value), fg(TEXT)),
        ];
        lines.extend(wrap::words(spans, width, 2).into_iter().map(Line::from));
    }
    lines
}

fn task_lines(task: &Task, unfolded: bool, width: usize, now: i64) -> Vec<Line<'static>> {
    let finished = task.items.iter().filter(|item| item.done).count();
    let count = format!(" {finished}/{}", task.items.len());
    let fold = if unfolded { UNFOLDED } else { FOLDED };
    let mut lines = vec![Line::from(vec![
        Span::styled(format!("{fold} "), fg(ACCENT)),
        Span::styled(
            fill(&task.description, width.saturating_sub(count.len() + 2)),
            bold(TEXT),
        ),
        Span::styled(count, fg(TEXT_SOFT)),
    ])];
    // An isolated task's branch, and where its merge stands.
    if let Some(branch) = &task.branch {
        let word = format!(" {} ", branch.word());
        let name = fill(&branch.name, width.saturating_sub(word.len() + 3));
        lines.push(Line::from(vec![
            Span::raw("  "),
            Span::styled(word, fg(tone_fg(branch.tone())).bg(RAISED)),
            Span::styled(format!(" {name}"), fg(TEXT_SOFT)),
        ]));
    }
    // How far the task is, as a thin bar under its name.
    let bar = width.saturating_sub(2);
    if !task.items.is_empty() && bar > 0 {
        let done = bar * finished / task.items.len();
        lines.push(Line::from(vec![
            Span::raw("  "),
            Span::styled(GAUGE.repeat(done), fg(POSITIVE)),
            Span::styled(GAUGE.repeat(bar - done), fg(HAIRLINE)),
        ]));
    }
    if !unfolded {
        return lines;
    }
    for item in &task.items {
        let (mark, color) = match (item.done, item.started_at) {
            (true, _) => (DONE, POSITIVE),
            (false, Some(_)) => (ON, ACCENT),
            (false, None) => (DOT, TEXT_SOFT),
        };
        // A running step counts up; a done one shows what it took.
        let time = item
            .started_at
            .map(|start| {
                let end = item.finished_at.unwrap_or(now);
                format!(" {}", clock_words(end.saturating_sub(start)))
            })
            .unwrap_or_default();
        lines.push(Line::from(vec![
            Span::styled(format!("{mark} "), fg(color)),
            Span::styled(
                fill(&item.description, width.saturating_sub(time.len() + 2)),
                fg(if item.done { TEXT_SOFT } else { TEXT }),
            ),
            Span::styled(time, fg(if item.done { TEXT_SOFT } else { ACCENT })),
        ]));
    }
    lines
}
