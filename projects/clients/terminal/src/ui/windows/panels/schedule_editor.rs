//! The schedule form, a row for each choice the desktop's form offers, and the report
//! of the tasks that ran while the user was away.

use dusk_protocol::project::{DAY_NAMES, RepeatKind};
use ratatui::{
    style::Modifier,
    text::{Line, Span},
};

use super::{
    folder_sheet::{Sheet, choice, field, label_span},
    frame::selectable,
};
use crate::app::{AwayView, Field, ScheduleEditor};
use crate::ui::text::format::printable;
use crate::ui::windows::{
    theme::{ACCENT, DOT, NEGATIVE, OFF, ON, POSITIVE, RAISED, TEXT, TEXT_MUTED, bold, dim, fg},
    wrap,
};

pub fn sheet(editor: &ScheduleEditor, width: usize) -> Sheet {
    let title = match editor.id {
        Some(_) => "edit scheduled task",
        None => "new scheduled task",
    };
    let hints = match editor.focus {
        Field::Prompt | Field::Time => "type  up/down row  ctrl+s save  esc back",
        Field::Detail if editor.kind == RepeatKind::Custom => {
            "left/right day  space on/off  up/down row  ctrl+s save  esc back"
        }
        Field::On => "space on/off  enter save  up/down row  esc back",
        _ => "left/right change  up/down row  ctrl+s save  esc back",
    };
    let mut sheet = Sheet::new(title, hints);
    let fields = editor.fields();
    let focused = |field: Field| editor.focus == field;
    let item = |field: Field| fields.iter().position(|f| *f == field).unwrap_or(0);
    for field_ in fields.iter().copied() {
        let line = match field_ {
            Field::Project => {
                let name = editor
                    .projects
                    .get(editor.project)
                    .map_or("Add a project first: /projects", |(_, name)| name.as_str());
                choice("Project", &printable(name), focused(field_))
            }
            Field::Prompt => field(
                "Instructions",
                &editor.prompt,
                focused(field_),
                false,
                width,
            ),
            Field::Repeat => choice("Repeat", editor.kind_name(), focused(field_)),
            Field::Detail if editor.kind == RepeatKind::Custom => days(editor, focused(field_)),
            Field::Detail => choice("", &editor.detail(), focused(field_)),
            Field::Time => field("at", &editor.time, focused(field_), false, width),
            Field::On => {
                let (mark, word, color) = match editor.enabled {
                    true => (ON, "on", POSITIVE),
                    false => (OFF, "off", TEXT_MUTED),
                };
                let mut style = fg(color);
                if focused(field_) {
                    style = style.bg(RAISED);
                }
                Line::from(vec![
                    label_span("Runs", focused(field_)),
                    Span::styled(format!("{mark} {word}"), style),
                ])
            }
        };
        sheet.row(line, item(field_), focused(field_));
        if field_ == Field::Prompt && editor.prompt.text.trim().is_empty() {
            sheet.words(
                "  what the agent does each time, in a new chat",
                dim(),
                width,
            );
        }
    }
    let model = editor.model.as_deref().unwrap_or("the chosen model");
    sheet.blank();
    sheet.words(&format!("Model: {model}"), dim(), width);
    if let Some(error) = &editor.error {
        sheet.words(error, fg(NEGATIVE), width);
    }
    sheet
}

/// Seven days, the chosen ones bright, the one under the cursor underlined.
fn days(editor: &ScheduleEditor, focused: bool) -> Line<'static> {
    let mut spans = vec![label_span("", focused)];
    for (at, name) in DAY_NAMES.iter().enumerate() {
        let on = editor.days & (1 << at) != 0;
        let mut style = if on { bold(ACCENT) } else { dim() };
        if focused && at == usize::from(editor.cursor) {
            style = style.bg(RAISED).add_modifier(Modifier::UNDERLINED);
        }
        spans.push(Span::styled(format!(" {name} "), style));
    }
    Line::from(spans)
}

pub fn away(view: &AwayView, width: usize) -> Sheet {
    let mut sheet = Sheet::new(
        "while you were away",
        "enter open its chat  g got it  esc later",
    );
    let count = dusk_protocol::thread::plural(view.ran.len(), "task");
    sheet.words(
        &format!("While you were away: {count} ran"),
        bold(TEXT),
        width,
    );
    sheet.blank();
    let room = width.saturating_sub(36);
    for (row, (task, project)) in view.ran.iter().enumerate() {
        let title = task.prompt.lines().next().unwrap_or_default();
        let when = task.last_run_at.map(moment).unwrap_or_default();
        let line = selectable(
            vec![Span::raw(format!(
                " {}",
                wrap::clip(&printable(title), room)
            ))],
            Span::styled(format!("{} {DOT} ran {when} ", printable(project)), dim()),
            row == view.selected,
        );
        sheet.row(line, row, row == view.selected);
    }
    sheet
}

fn moment(ms: i64) -> String {
    use chrono::TimeZone;
    chrono::Local
        .timestamp_millis_opt(ms)
        .single()
        .map_or("?".into(), |at| at.format("%a %-d %b %H:%M").to_string())
}
