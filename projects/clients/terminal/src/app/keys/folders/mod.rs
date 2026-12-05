//! Keys, clicks and pastes of the panels about projects and their folders: /projects,
//! /diff with its git actions, /files, the schedule form, the away report, a listing's
//! contents and the project graph. Each panel's keys are in its own file; a click chooses a row, a click on the
//! chosen row does what Enter does, and the wheel moves as the arrows do.

mod files;
mod git;
mod graph;
mod projects;
mod schedule_edit;

use crossterm::event::{
    KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers, MouseButton, MouseEvent,
    MouseEventKind,
};

use crate::app::{Action, App, Input, Panel};

/// Whether the panel's keys are handled here.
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

impl App {
    pub(super) fn folders_key(&mut self, key: KeyEvent) -> Action {
        match &self.panel {
            Some(Panel::Projects(_)) => self.projects_key(key),
            Some(Panel::Diff(_)) => self.diff_key(key),
            Some(Panel::Files(_)) => self.files_key(key),
            Some(Panel::Contents(_)) => self.contents_key(key),
            Some(Panel::ScheduleEdit(_)) => self.schedule_edit_key(key),
            Some(Panel::Away(_)) => self.away_key(key),
            Some(Panel::Graph(_)) => self.graph_key(key),
            _ => Action::None,
        }
    }

    pub(super) fn folders_mouse(&mut self, mouse: MouseEvent) -> Action {
        let press = |code| KeyEvent {
            code,
            modifiers: KeyModifiers::NONE,
            kind: KeyEventKind::Press,
            state: KeyEventState::NONE,
        };
        match mouse.kind {
            MouseEventKind::ScrollUp => return self.folders_key(press(KeyCode::Up)),
            MouseEventKind::ScrollDown => return self.folders_key(press(KeyCode::Down)),
            MouseEventKind::Down(MouseButton::Left) => {}
            _ => return Action::None,
        }
        let Some(panel) = &mut self.panel else {
            return Action::None;
        };
        let Some(item) = hits(panel)
            .iter()
            .find(|(row, _)| *row == mouse.row)
            .map(|(_, item)| *item)
        else {
            return Action::None;
        };
        if choose(panel, item) {
            Action::None
        } else {
            self.folders_key(press(KeyCode::Enter))
        }
    }

    /// Pasted text goes into the line being typed, one line of it.
    pub(super) fn folders_paste(&mut self, text: &str) {
        let single: String = text.chars().filter(|c| !c.is_control()).collect();
        let input = match &mut self.panel {
            Some(Panel::Projects(view)) => view.form.as_mut().and_then(|form| form.input()),
            Some(Panel::Diff(view)) => view.git.line.as_mut().map(|line| line.input()),
            Some(Panel::ScheduleEdit(editor)) => match editor.focus {
                crate::app::Field::Prompt => Some(&mut editor.prompt),
                crate::app::Field::Time => Some(&mut editor.time),
                _ => None,
            },
            _ => None,
        };
        if let Some(input) = input {
            input.insert(&single);
        }
    }
}

/// The rows the last frame drew with the item each shows.
fn hits(panel: &Panel) -> &[(u16, usize)] {
    match panel {
        Panel::Projects(view) => &view.hits,
        Panel::Diff(view) => &view.git.hits,
        Panel::Files(view) => &view.hits,
        Panel::ScheduleEdit(editor) => &editor.hits,
        Panel::Away(view) => &view.hits,
        Panel::Contents(view) => &view.hits,
        Panel::Graph(view) => &view.hits,
        _ => &[],
    }
}

/// Chooses the item; false when it was chosen already, so the click acts on it.
fn choose(panel: &mut Panel, item: usize) -> bool {
    // A click answers a waiting question with no, as any key other than y does.
    match panel {
        Panel::Projects(view) => view.removing = None,
        Panel::Diff(view) => view.git.asking = None,
        Panel::Files(view) => view.deleting = false,
        _ => {}
    }
    let selected = match panel {
        Panel::Projects(view) => match &mut view.form {
            Some(form) => return focus(&form.fields(), &mut form.focus, item),
            None => &mut view.selected,
        },
        Panel::ScheduleEdit(editor) => return focus(&editor.fields(), &mut editor.focus, item),
        Panel::Diff(view) => match &mut view.git.branches {
            Some(row) => row,
            None => &mut view.selected,
        },
        Panel::Files(view) => &mut view.selected,
        Panel::Away(view) => &mut view.selected,
        Panel::Contents(view) => &mut view.selected,
        Panel::Graph(view) => match &mut view.level {
            crate::app::GraphLevel::File(focus) => &mut focus.selected,
            crate::app::GraphLevel::Users(focus) => &mut focus.selected,
            crate::app::GraphLevel::Files => &mut view.selected,
            crate::app::GraphLevel::Loading(_) => return true,
        },
        _ => return true,
    };
    let again = *selected == item;
    *selected = item;
    !again
}

/// A form's rows are its fields: the click focuses one.
fn focus<F: Copy + PartialEq>(fields: &[F], focus: &mut F, item: usize) -> bool {
    let Some(field) = fields.get(item).copied() else {
        return true;
    };
    let again = *focus == field;
    *focus = field;
    !again
}

/// The keys that edit a line being typed; true when the key was one of them.
pub(super) fn edit_line(input: &mut Input, key: KeyEvent) -> bool {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let alt = key.modifiers.contains(KeyModifiers::ALT);
    match key.code {
        KeyCode::Char(c) if !ctrl && !alt && !c.is_control() => {
            input.insert(c.encode_utf8(&mut [0; 4]))
        }
        KeyCode::Backspace => input.backspace(),
        KeyCode::Delete => input.delete(),
        KeyCode::Left => input.left(),
        KeyCode::Right => input.right(),
        KeyCode::Home => input.home(),
        KeyCode::End => input.end(),
        _ => return false,
    }
    true
}
