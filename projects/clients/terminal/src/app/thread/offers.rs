//! What an entry of the transcript offers beyond copy and hide: fork the chat from its
//! message, run an answer's shell block or stop a run, open a skill change's diff or
//! undo it. Each is a button over the entry under the mouse or the browsed one, and a
//! key while it is browsed (Shift+Tab).

use crossterm::event::KeyCode;

use super::{Action, App, Button, ChatAction, Panel, panels::sheet::Sheet};

impl App {
    /// The buttons of the entry at `index` from this file, before copy.
    pub fn entry_offers(&self, index: usize) -> Vec<(Button, &'static str)> {
        let transcript = &self.transcript;
        let mut offered = Vec::new();
        if let Some(change) = transcript.skill_change(index) {
            offered.push((Button::Diff, " diff "));
            if change.can_undo && !change.undone {
                offered.push((Button::Undo, " undo "));
            }
        }
        if transcript.running_at(index).is_some() {
            offered.push((Button::Stop, " stop "));
        }
        if !transcript.shell_blocks(index).is_empty() && self.thread_id.is_some() {
            offered.push((Button::Run, " run "));
        }
        if transcript.message_id(index).is_some() && self.thread_id.is_some() {
            offered.push((Button::Fork, " fork "));
        }
        offered
    }

    /// The browsed entry's keys: `f` fork, `r` run, `s` stop, `d` diff, `u` undo.
    pub fn entry_key(&mut self, code: KeyCode, index: usize) -> Option<Action> {
        let button = match code {
            KeyCode::Char('f') => Button::Fork,
            KeyCode::Char('r') => Button::Run,
            KeyCode::Char('s') => Button::Stop,
            KeyCode::Char('d') => Button::Diff,
            KeyCode::Char('u') => Button::Undo,
            _ => return None,
        };
        let offered = self
            .entry_offers(index)
            .iter()
            .any(|(offer, _)| *offer == button);
        offered.then(|| self.entry_button(index, button))
    }

    /// Does what an entry's button of this file says.
    pub fn entry_button(&mut self, index: usize, button: Button) -> Action {
        let transcript = &self.transcript;
        match button {
            Button::Fork => match transcript.message_id(index) {
                Some(message_id) => Action::Chats(ChatAction::ForkAt(message_id.to_owned())),
                None => Action::None,
            },
            Button::Run => {
                let mut blocks = transcript.shell_blocks(index);
                match blocks.len() {
                    0 => Action::None,
                    1 => self.run_block(blocks.remove(0)),
                    _ => {
                        self.panel = Some(Panel::Sheet(Box::new(Sheet::RunPick {
                            blocks,
                            selected: 0,
                            hits: Vec::new(),
                        })));
                        Action::None
                    }
                }
            }
            Button::Stop => match transcript.running_at(index) {
                Some(run) => Action::Chats(ChatAction::StopRun(run)),
                None => Action::None,
            },
            Button::Diff => match transcript.skill_change(index) {
                Some(change) => Action::Chats(ChatAction::SkillDiff(change.id)),
                None => Action::None,
            },
            Button::Undo => match transcript.skill_change(index) {
                Some(change) if change.can_undo && !change.undone => {
                    Action::Chats(ChatAction::UndoSkill(change.id))
                }
                _ => Action::None,
            },
            Button::Hide | Button::Copy | Button::Edit | Button::Background => Action::None,
        }
    }
}
