//! Keys of /files and of a store listing's contents: Tab between the project's files,
//! this chat's changes and the outputs, Enter into a folder or a file, the viewer's
//! scrolling, and the `y` that deletes an output.

use crossterm::event::{KeyCode, KeyEvent};

use crate::app::{Action, App, FilesAction, FilesTab, Panel, Viewer, panels::step};

impl App {
    pub(super) fn files_key(&mut self, key: KeyEvent) -> Action {
        let Some(Panel::Files(view)) = &mut self.panel else {
            return Action::None;
        };
        if let Some(viewer) = &mut view.viewer {
            if !scroll(viewer, key.code) {
                view.viewer = None;
            }
            return Action::None;
        }
        if view.deleting {
            view.deleting = false;
            let path = view.outputs.get(view.selected).map(|o| o.path.clone());
            return match (key.code, path) {
                (KeyCode::Char('y'), Some(path)) => Action::Files(FilesAction::DeleteOutput(path)),
                _ => Action::None,
            };
        }
        view.note = None;
        let down = matches!(key.code, KeyCode::Down | KeyCode::Char('j'));
        let up = matches!(key.code, KeyCode::Up | KeyCode::Char('k'));
        match key.code {
            _ if up || down => {
                let count = view.count();
                step(&mut view.selected, count, down)
            }
            KeyCode::Tab => {
                view.tab = view.tab.next();
                view.selected = 0;
                return match view.tab {
                    FilesTab::Project => Action::None,
                    FilesTab::Changed => Action::Files(FilesAction::Changed),
                    FilesTab::Outputs => Action::Files(FilesAction::Outputs),
                };
            }
            KeyCode::Enter | KeyCode::Right => {
                return view.open().map_or(Action::None, Action::Files);
            }
            KeyCode::Backspace | KeyCode::Left
                if view.tab == FilesTab::Project && !view.folder.is_empty() =>
            {
                return Action::Files(FilesAction::Folder(view.parent()));
            }
            KeyCode::Char('d') if view.tab == FilesTab::Outputs && view.count() > 0 => {
                view.deleting = true;
            }
            KeyCode::Char('o') if view.tab == FilesTab::Outputs => {
                if let Some(output) = view.outputs.get(view.selected) {
                    let path = output.path.display().to_string();
                    return Action::OpenLink(path);
                }
            }
            KeyCode::Esc => self.panel = None,
            _ => {}
        }
        Action::None
    }

    pub(super) fn contents_key(&mut self, key: KeyEvent) -> Action {
        let Some(Panel::Contents(view)) = &mut self.panel else {
            return Action::None;
        };
        if let Some(viewer) = &mut view.viewer {
            if !scroll(viewer, key.code) {
                view.viewer = None;
            }
            return Action::None;
        }
        let down = matches!(key.code, KeyCode::Down | KeyCode::Char('j'));
        let up = matches!(key.code, KeyCode::Up | KeyCode::Char('k'));
        match key.code {
            _ if up || down => {
                let count = view.count();
                step(&mut view.selected, count, down)
            }
            KeyCode::Enter => {
                let path = view
                    .contents
                    .as_ref()
                    .and_then(|contents| contents.files.get(view.selected))
                    .map(|file| file.path.clone());
                if let Some(path) = path {
                    return Action::Contents(Some(path));
                }
            }
            KeyCode::Esc => {
                let Some(Panel::Contents(view)) = self.panel.take() else {
                    return Action::None;
                };
                self.panel = Some(Panel::Workshop(view.back));
            }
            _ => {}
        }
        Action::None
    }

    /// Ctrl+F in the Workshop: the chosen listing's files.
    pub(in crate::app::keys) fn open_contents(&mut self) -> Action {
        let listing = match &self.panel {
            Some(Panel::Workshop(view)) => match view.shown().get(view.selected) {
                Some(crate::app::Row::Listing(listing)) => {
                    Some((listing.source.clone(), listing.name.clone()))
                }
                _ => None,
            },
            _ => None,
        };
        let Some((source, name)) = listing else {
            self.flash = Some("choose a listing of the store first".into());
            return Action::None;
        };
        let Some(Panel::Workshop(back)) = self.panel.take() else {
            return Action::None;
        };
        let view = crate::app::ContentsView::new(back, source, name);
        self.panel = Some(Panel::Contents(Box::new(view)));
        Action::Contents(None)
    }
}

/// The viewer's keys; any other key answers false, to close it.
fn scroll(viewer: &mut Viewer, code: KeyCode) -> bool {
    viewer.row = match code {
        KeyCode::Up | KeyCode::Char('k') => viewer.row.saturating_sub(1),
        KeyCode::Down | KeyCode::Char('j') => viewer.row + 1,
        KeyCode::PageUp => viewer.row.saturating_sub(15),
        KeyCode::PageDown | KeyCode::Char(' ') => viewer.row + 15,
        KeyCode::Home | KeyCode::Char('g') => 0,
        _ => return false,
    };
    true
}
