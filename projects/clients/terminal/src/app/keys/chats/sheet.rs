//! Keys and clicks of the small windows: a skill change's diff (`u` undoes it), the shell
//! block to run, what's new, and the welcome's pages.

use crossterm::event::{KeyCode, KeyEvent, MouseButton, MouseEvent, MouseEventKind};
use dusk_protocol::config::ApprovalPolicy;

use crate::app::{
    Action, App, ChatAction, Connection, Panel,
    panels::{
        sheet::{Page, Sheet, Welcome},
        step,
    },
};

impl App {
    pub(in crate::app::keys) fn sheet_key(&mut self, key: KeyEvent) -> Action {
        let Some(Panel::Sheet(sheet)) = &mut self.panel else {
            return Action::None;
        };
        let down = matches!(key.code, KeyCode::Down | KeyCode::Char('j'));
        let up = matches!(key.code, KeyCode::Up | KeyCode::Char('k'));
        match sheet.as_mut() {
            Sheet::SkillDiff { change, row, .. } => match key.code {
                KeyCode::Char('u') if change.can_undo && !change.undone => {
                    return Action::Chats(ChatAction::UndoSkill(change.id));
                }
                _ if up || down => {
                    *row = if down {
                        *row + 1
                    } else {
                        row.saturating_sub(1)
                    }
                }
                KeyCode::PageDown => *row += 10,
                KeyCode::PageUp => *row = row.saturating_sub(10),
                _ => self.panel = None,
            },
            Sheet::WhatsNew { row, .. } => match key.code {
                _ if up || down => {
                    *row = if down {
                        *row + 1
                    } else {
                        row.saturating_sub(1)
                    }
                }
                KeyCode::PageDown => *row += 10,
                KeyCode::PageUp => *row = row.saturating_sub(10),
                _ => self.panel = None,
            },
            Sheet::RunPick {
                blocks, selected, ..
            } => match key.code {
                _ if up || down => step(selected, blocks.len(), down),
                KeyCode::Enter => {
                    let command = blocks.get(*selected).cloned();
                    self.panel = None;
                    return command.map_or(Action::None, |command| self.run_block(command));
                }
                KeyCode::Esc => self.panel = None,
                _ => {}
            },
            Sheet::Welcome(_) => return welcome_key(self, key, up, down),
        }
        Action::None
    }

    /// The wheel scrolls; a click picks a shell block or an approval mode.
    pub(in crate::app::keys) fn sheet_mouse(&mut self, mouse: MouseEvent) -> Action {
        let Some(Panel::Sheet(sheet)) = &mut self.panel else {
            return Action::None;
        };
        let wheel = match mouse.kind {
            MouseEventKind::ScrollDown => Some(true),
            MouseEventKind::ScrollUp => Some(false),
            _ => None,
        };
        let clicked = |hits: &[(u16, usize)]| {
            (mouse.kind == MouseEventKind::Down(MouseButton::Left))
                .then(|| hits.iter().find(|(row, _)| *row == mouse.row))
                .flatten()
                .map(|(_, index)| *index)
        };
        match sheet.as_mut() {
            Sheet::SkillDiff { row, .. } | Sheet::WhatsNew { row, .. } => match wheel {
                Some(true) => *row += 3,
                Some(false) => *row = row.saturating_sub(3),
                None => {}
            },
            Sheet::RunPick {
                blocks,
                selected,
                hits,
            } => {
                if let Some(down) = wheel {
                    step(selected, blocks.len(), down);
                } else if let Some(index) = clicked(hits) {
                    let command = blocks.get(index).cloned();
                    self.panel = None;
                    return command.map_or(Action::None, |command| self.run_block(command));
                }
            }
            Sheet::Welcome(welcome) if welcome.page == Page::Access => {
                if let Some(down) = wheel {
                    step(&mut welcome.selected, ApprovalPolicy::ALL.len(), down);
                } else if let Some(index) = clicked(&welcome.hits) {
                    welcome.selected = index;
                    return pick(welcome);
                }
            }
            Sheet::Welcome(_) => {}
        }
        Action::None
    }

    /// Starts a shell block of an answer in the chat's folder; its output comes at the end
    /// of the chat. The same block under way is not started twice.
    pub fn run_block(&mut self, command: String) -> Action {
        if self.thread_id.is_none() {
            return Action::None;
        }
        if self.transcript.running(&command).is_some() {
            self.flash = Some("it runs already; s then y on its row stops it".into());
            return Action::None;
        }
        self.scroll = 0;
        let run = self.transcript.start_run(command.clone());
        Action::Chats(ChatAction::Run { run, command })
    }
}

fn welcome_key(app: &mut App, key: KeyEvent, up: bool, down: bool) -> Action {
    let Some(Panel::Sheet(sheet)) = &mut app.panel else {
        return Action::None;
    };
    let Sheet::Welcome(welcome) = sheet.as_mut() else {
        return Action::None;
    };
    let turn = |welcome: &mut Welcome, step: isize| {
        if let Some(page) = welcome.page.turned(step) {
            welcome.page = page;
        }
    };
    match (welcome.page, key.code) {
        // Skip setup: the welcome ends and does not come back.
        (_, KeyCode::Esc) => {
            app.panel = None;
            return Action::Chats(ChatAction::WelcomeDone);
        }
        (Page::Model, KeyCode::Enter) if welcome.model.is_none() => {
            // The connect form opens over it; the welcome comes back once it closes.
            app.panel = Some(Panel::Connect(Connection::of(&app.status)));
        }
        (Page::Access, _) if up || down => {
            step(&mut welcome.selected, ApprovalPolicy::ALL.len(), down);
        }
        (Page::Access, KeyCode::Enter | KeyCode::Char(' ')) => return pick(welcome),
        (Page::Ready, KeyCode::Enter) => {
            app.panel = None;
            return Action::Chats(ChatAction::WelcomeDone);
        }
        (_, KeyCode::Enter | KeyCode::Right | KeyCode::Char('n')) => turn(welcome, 1),
        (_, KeyCode::Left | KeyCode::Backspace | KeyCode::Char('b')) => turn(welcome, -1),
        _ => {}
    }
    Action::None
}

/// Saves the mode under the cursor as the default for new chats, and turns the page.
fn pick(welcome: &mut Welcome) -> Action {
    let policy = ApprovalPolicy::ALL[welcome.selected.min(ApprovalPolicy::ALL.len() - 1)];
    if !welcome.usable(policy) {
        return Action::None;
    }
    welcome.chosen = policy;
    welcome.page = Page::Ready;
    Action::Chats(ChatAction::DefaultAccess(policy))
}
