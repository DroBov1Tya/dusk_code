//! Keys of the schedule form and of the away report. In the form, up and down move
//! between rows, left and right change a choice, space turns a day or the task on or off,
//! Ctrl+S or Enter on the last row saves.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use dusk_protocol::project::RepeatKind;

use super::edit_line;
use crate::app::{Action, App, Field, Panel, panels::step, schedule::ScheduleAction};

impl App {
    pub(super) fn schedule_edit_key(&mut self, key: KeyEvent) -> Action {
        let Some(Panel::ScheduleEdit(editor)) = &mut self.panel else {
            return Action::None;
        };
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let save = |editor: &mut crate::app::ScheduleEditor| match editor.draft() {
            Ok(draft) => {
                editor.error = None;
                Action::Schedule(ScheduleAction::Save(draft))
            }
            Err(error) => {
                editor.error = Some(error);
                Action::None
            }
        };
        let text = matches!(editor.focus, Field::Prompt | Field::Time);
        match key.code {
            KeyCode::Esc => return Action::Schedule(ScheduleAction::Open),
            KeyCode::Char('s') if ctrl => return save(editor),
            KeyCode::Up | KeyCode::BackTab => editor.step(false),
            KeyCode::Down | KeyCode::Tab => editor.step(true),
            KeyCode::Enter if editor.focus == Field::On => return save(editor),
            KeyCode::Enter if text => editor.step(true),
            KeyCode::Enter => editor.cycle(true),
            KeyCode::Char(' ')
                if editor.focus == Field::Detail && editor.kind == RepeatKind::Custom =>
            {
                editor.toggle_day()
            }
            KeyCode::Char(' ') if editor.focus == Field::On => editor.cycle(true),
            _ if text => {
                let input = match editor.focus {
                    Field::Prompt => &mut editor.prompt,
                    _ => &mut editor.time,
                };
                edit_line(input, key);
            }
            KeyCode::Left => editor.cycle(false),
            KeyCode::Right => editor.cycle(true),
            _ => {}
        }
        Action::None
    }

    pub(super) fn away_key(&mut self, key: KeyEvent) -> Action {
        let Some(Panel::Away(view)) = &mut self.panel else {
            return Action::None;
        };
        let down = matches!(key.code, KeyCode::Down | KeyCode::Char('j'));
        let up = matches!(key.code, KeyCode::Up | KeyCode::Char('k'));
        match key.code {
            _ if up || down => step(&mut view.selected, view.ran.len(), down),
            KeyCode::Enter => {
                let chat = view
                    .ran
                    .get(view.selected)
                    .and_then(|(task, _)| task.last_thread_id.clone());
                if let Some(thread_id) = chat {
                    self.panel = None;
                    return Action::OpenThread(thread_id);
                }
            }
            KeyCode::Char('g') => return Action::Schedule(ScheduleAction::Seen),
            KeyCode::Esc => self.panel = None,
            _ => {}
        }
        Action::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::ScheduleEditor;

    #[test]
    fn the_form_saves_what_is_typed_and_says_what_is_missing() {
        let mut app = crate::app::test_app();
        let editor = ScheduleEditor::new(vec![("p".into(), "Shop".into())], None);
        app.panel = Some(Panel::ScheduleEdit(Box::new(editor)));
        let ctrl_s = KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL);
        assert!(matches!(app.folders_key(ctrl_s), Action::None));
        let Some(Panel::ScheduleEdit(editor)) = &app.panel else {
            unreachable!()
        };
        assert!(editor.error.is_some(), "the empty prompt is named");
        for c in "check the build".chars() {
            app.folders_key(KeyEvent::from(KeyCode::Char(c)));
        }
        let Action::Schedule(ScheduleAction::Save(draft)) = app.folders_key(ctrl_s) else {
            panic!("the form saves");
        };
        assert_eq!(draft.prompt, "check the build");
        assert_eq!(draft.project_id, None, "no folder here: no project");
    }
}
