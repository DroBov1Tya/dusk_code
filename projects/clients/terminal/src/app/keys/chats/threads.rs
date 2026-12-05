//! Keys and clicks of the chats list (Ctrl+L): choose and open, `/` search, `r` rename,
//! `d` delete with `y`, `p` pin to the top, `x` twice archive, `A` the archive, `a` or Tab
//! every project's chats.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use dusk_protocol::client::Command;

use crate::app::{
    Action, App, ChatAction, Panel, ThreadList,
    panels::{step, threads::ListRow},
};

impl App {
    pub(in crate::app::keys) fn threads_key(&mut self, key: KeyEvent) -> Action {
        let Some(Panel::Threads(list)) = &mut self.panel else {
            return Action::None;
        };
        if list.view.archive.is_some() {
            return self.archive_key(key);
        }
        // A first `x` asks; only a second one right after archives.
        if key.code != KeyCode::Char('x') || list.view.typing || list.view.renaming.is_some() {
            list.view.archiving = false;
        }
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let down = matches!(key.code, KeyCode::Down)
            || (!list.view.typing && key.code == KeyCode::Char('j'));
        let up = matches!(key.code, KeyCode::Up)
            || (!list.view.typing && key.code == KeyCode::Char('k'));
        // A delete asks first; `y` erases, any other key keeps the chat.
        if list.view.deleting {
            list.view.deleting = false;
            return match (key.code, list.chosen()) {
                (KeyCode::Char('y'), Some(thread_id)) => {
                    Action::Chats(ChatAction::Delete(thread_id))
                }
                _ => Action::None,
            };
        }
        if let Some(title) = &mut list.view.renaming {
            match key.code {
                KeyCode::Esc => list.view.renaming = None,
                KeyCode::Enter => {
                    let title = title.trim().to_owned();
                    list.view.renaming = None;
                    if let Some(thread_id) = list.chosen().filter(|_| !title.is_empty()) {
                        return Action::Chats(ChatAction::Rename { thread_id, title });
                    }
                }
                KeyCode::Backspace => {
                    title.pop();
                }
                KeyCode::Char(c) if !ctrl => title.push(c),
                _ => {}
            }
            return Action::None;
        }
        if up || down {
            let rows = list.rows().len();
            step(&mut list.selected, rows, down);
            return preview(list);
        }
        if list.view.typing {
            let query = list.view.query.get_or_insert_default();
            match key.code {
                KeyCode::Esc => {
                    list.view.query = None;
                    list.view.typing = false;
                }
                KeyCode::Enter | KeyCode::Tab => list.view.typing = false,
                KeyCode::Backspace => {
                    query.pop();
                }
                KeyCode::Char(c) if !ctrl => query.push(c),
                _ => return Action::None,
            }
            list.selected = 0;
            list.clamp();
            return match list.view.to_search() {
                Some(words) => Action::Chats(ChatAction::Search(words)),
                None => preview(list),
            };
        }
        match key.code {
            KeyCode::Char('/') => {
                list.view.typing = true;
                list.view.query.get_or_insert_default();
            }
            KeyCode::Esc if list.view.query.is_some() => {
                list.view.query = None;
                list.clamp();
            }
            KeyCode::Esc => self.panel = None,
            KeyCode::Enter => {
                let chosen = list.chosen();
                self.panel = None;
                return chosen.map_or(Action::None, Action::OpenThread);
            }
            KeyCode::Char('t') => {
                let chosen = list.chosen();
                if chosen.is_some() {
                    self.panel = None;
                }
                return chosen.map_or(Action::None, Action::OpenInTab);
            }
            KeyCode::Char('y') => return list.chosen().map_or(Action::None, Action::Copy),
            KeyCode::Char('n') => {
                self.panel = None;
                return Action::Command(Command::New);
            }
            KeyCode::Char('r') => {
                if let Some(thread) = list.chosen_thread() {
                    list.view.renaming = Some(thread.title.clone().unwrap_or_default());
                }
            }
            KeyCode::Char('d') if list.chosen_thread().is_some() => list.view.deleting = true,
            KeyCode::Char('p') => {
                if let Some(thread_id) = list.chosen_thread().map(|thread| thread.id.clone()) {
                    let pinned = !list.view.is_pinned(&thread_id);
                    let mut pins = std::mem::take(&mut list.view.pinned);
                    pins.retain(|id| *id != thread_id);
                    if pinned {
                        pins.insert(0, thread_id.clone());
                    }
                    list.view.pinned = pins;
                    list.choose(Some(&thread_id));
                    return Action::Chats(ChatAction::Pin { thread_id, pinned });
                }
            }
            KeyCode::Char('x') => {
                let chosen = list.chosen_thread().map(|thread| thread.id.clone());
                return super::archive::archive_row(&mut list.view.archiving, chosen);
            }
            KeyCode::Char('A') => {
                return Action::Chats(ChatAction::Archive(
                    crate::app::panels::archive::ArchiveAction::Open,
                ));
            }
            KeyCode::Char('a') | KeyCode::Tab => {
                let all = !list.view.all;
                return Action::Chats(ChatAction::List { all });
            }
            _ => {}
        }
        Action::None
    }

    /// A click chooses a row, a click on the chosen one opens it; the wheel moves.
    pub(in crate::app::keys) fn threads_mouse(&mut self, mouse: MouseEvent) -> Action {
        let Some(Panel::Threads(list)) = &mut self.panel else {
            return Action::None;
        };
        let rows = list.rows().len();
        match mouse.kind {
            MouseEventKind::ScrollDown | MouseEventKind::ScrollUp => {
                step(
                    &mut list.selected,
                    rows,
                    mouse.kind == MouseEventKind::ScrollDown,
                );
                preview(list)
            }
            MouseEventKind::Down(MouseButton::Left) => {
                let hit = {
                    let drawn = list.view.drawn.borrow();
                    let area = drawn.area;
                    let inside = mouse.column >= area.x
                        && mouse.column < area.right()
                        && mouse.row >= area.y
                        && mouse.row < area.bottom();
                    let line = drawn.skip + (mouse.row.saturating_sub(area.y)) as usize;
                    inside
                        .then(|| drawn.rows.get(line).copied().flatten())
                        .flatten()
                };
                let Some(row) = hit else {
                    return Action::None;
                };
                list.view.deleting = false;
                list.view.renaming = None;
                if row == list.selected {
                    let chosen = list.chosen();
                    self.panel = None;
                    return chosen.map_or(Action::None, Action::OpenThread);
                }
                list.selected = row;
                preview(list)
            }
            _ => Action::None,
        }
    }
}

/// Loads the chosen chat for its preview, when it is not the one shown.
fn preview(list: &ThreadList) -> Action {
    let shown = list.preview.as_ref().map(|preview| &preview.thread_id);
    match list.chosen_row() {
        Some(ListRow::Chat(index)) => match list.threads.get(index) {
            Some(thread) if shown != Some(&thread.id) => Action::Preview(thread.id.clone()),
            _ => Action::None,
        },
        _ => Action::None,
    }
}
