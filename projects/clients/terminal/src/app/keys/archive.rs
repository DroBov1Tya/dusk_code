//! Keys of the archive in the chats list: `u` or Enter restores, `d` then `y` deletes for
//! good, Esc goes back to the chats.

use crossterm::event::{KeyCode, KeyEvent};

use crate::app::{
    Action, App, ChatAction, Panel,
    panels::{archive::ArchiveAction, step},
};

impl App {
    pub(super) fn archive_key(&mut self, key: KeyEvent) -> Action {
        let Some(Panel::Threads(list)) = &mut self.panel else {
            return Action::None;
        };
        let Some(view) = &mut list.view.archive else {
            return Action::None;
        };
        if view.deleting {
            view.deleting = false;
            return match (key.code, view.chosen()) {
                (KeyCode::Char('y'), Some(entry)) => archive(ArchiveAction::Delete(entry)),
                _ => Action::None,
            };
        }
        let down = matches!(key.code, KeyCode::Down | KeyCode::Char('j'));
        let up = matches!(key.code, KeyCode::Up | KeyCode::Char('k'));
        match key.code {
            _ if up || down => {
                let rows = view.rows().len();
                step(&mut view.selected, rows, down);
            }
            KeyCode::Char('u') | KeyCode::Enter => {
                return view
                    .chosen()
                    .map_or(Action::None, |entry| archive(ArchiveAction::Restore(entry)));
            }
            KeyCode::Char('d') if view.chosen().is_some() => view.deleting = true,
            KeyCode::Esc | KeyCode::Char('A') => list.view.archive = None,
            _ => {}
        }
        Action::None
    }
}

fn archive(action: ArchiveAction) -> Action {
    Action::Chats(ChatAction::Archive(action))
}

/// `a` on a chat's row asks first; a second `a` archives it.
pub fn archive_row(armed: &mut bool, thread_id: Option<String>) -> Action {
    match (std::mem::take(armed), thread_id) {
        (true, Some(thread_id)) => archive(ArchiveAction::Chat(thread_id)),
        (false, Some(_)) => {
            *armed = true;
            Action::None
        }
        _ => Action::None,
    }
}
