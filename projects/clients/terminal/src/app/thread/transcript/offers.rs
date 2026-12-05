//! What an entry of the transcript offers beyond copy and hide: fork the chat from its
//! message, run an answer's shell block or stop a run, open a skill change's diff or
//! undo it. Each is a button over the entry under the mouse or the browsed one, and a
//! key while it is browsed (Shift+Tab).

use std::sync::atomic::{AtomicBool, Ordering};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::app::{Action, App, Button, ChatAction, Focus, Panel, panels::sheet::Sheet};

/// Whether a runner for shell blocks is attached: without a core in this process the
/// commands cannot run, and Run is not offered.
static RUNS: AtomicBool = AtomicBool::new(false);

/// Says that shell blocks can run from here.
pub fn allow_runs() {
    RUNS.store(true, Ordering::Relaxed);
}

fn runs_here() -> bool {
    RUNS.load(Ordering::Relaxed)
}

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
        if !transcript.shell_blocks(index).is_empty() && self.thread_id.is_some() && runs_here() {
            offered.push((Button::Run, " run "));
        }
        if transcript.message_id(index).is_some() && self.thread_id.is_some() {
            offered.push((Button::Fork, " fork "));
        }
        offered
    }

    /// The browsed entry's keys: `f` fork, `r` run, `s` stop, `d` diff, `u` undo, each
    /// confirmed with `y`. Browsing ends where typing starts, so a letter alone never runs
    /// a command or forks: the first asks, and any key but `y` takes the letter and what
    /// follows to the box, as typed.
    pub fn entry_key(&mut self, key: KeyEvent, index: usize) -> Option<Action> {
        let plain = !key
            .modifiers
            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT);
        if let Some((at, button, letter)) = self.transcript.disarm() {
            if plain && key.code == KeyCode::Char('y') && at == index && self.offered(index, button)
            {
                return Some(self.entry_button(index, button));
            }
            if let (true, KeyCode::Char(typed)) = (plain, key.code) {
                self.focus = Focus::Input;
                self.input.insert(letter.encode_utf8(&mut [0; 4]));
                self.input.insert(typed.encode_utf8(&mut [0; 4]));
                return Some(Action::None);
            }
            return None;
        }
        let (KeyCode::Char(letter), true) = (key.code, plain) else {
            return None;
        };
        let button = match letter {
            'f' => Button::Fork,
            'r' => Button::Run,
            's' => Button::Stop,
            'd' => Button::Diff,
            'u' => Button::Undo,
            _ => return None,
        };
        if !self.offered(index, button) {
            return None;
        }
        let what = match button {
            Button::Fork => "fork the chat from this message".to_owned(),
            Button::Run => match self.transcript.shell_blocks(index).as_slice() {
                [command] => format!("run `{}`", command.lines().next().unwrap_or_default()),
                _ => "choose a shell block to run".to_owned(),
            },
            Button::Stop => "stop the run".to_owned(),
            Button::Diff => "show the skill change".to_owned(),
            _ => "undo the skill change".to_owned(),
        };
        self.transcript.arm(index, button, letter);
        self.flash = Some(format!("y to {what}; any other key types on"));
        Some(Action::None)
    }

    fn offered(&self, index: usize, button: Button) -> bool {
        self.entry_offers(index)
            .iter()
            .any(|(offer, _)| *offer == button)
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

#[cfg(test)]
mod tests {
    use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
    use dusk_protocol::thread::{Message, MessageRole};

    use super::allow_runs;
    use crate::app::thread::transcript::Transcript;
    use crate::app::{Action, App, ChatAction, Focus, test_app};

    fn browsing_a_shell_answer() -> App {
        allow_runs();
        let mut app = test_app();
        app.thread_id = Some("t".into());
        let answer = Message {
            message_id: String::new(),
            thread_id: "t".into(),
            sequence: 0,
            role: MessageRole::Assistant,
            content: "```sh\nls\n```".into(),
            reasoning: None,
            tool_calls: Vec::new(),
            tool_call_id: None,
            artifacts: Vec::new(),
            from_thread_id: None,
            from_job_id: None,
            content_tokens: 0,
            tool_calls_tokens: 0,
            reasoning_tokens: 0,
            created_at: 0,
        };
        app.transcript = Transcript::from_history(&[answer]);
        app.focus = Focus::Browse(app.transcript.last_foldable().expect("the answer"));
        app
    }

    fn press(app: &mut App, letter: char) -> Action {
        app.handle(Event::Key(KeyEvent::new(
            KeyCode::Char(letter),
            KeyModifiers::NONE,
        )))
    }

    #[test]
    fn a_letter_typed_while_browsing_goes_to_the_box() {
        let mut app = browsing_a_shell_answer();
        assert!(matches!(press(&mut app, 'r'), Action::None));
        assert!(matches!(press(&mut app, 'u'), Action::None));
        assert!(matches!(press(&mut app, 'n'), Action::None));
        assert_eq!(app.input.text, "run");
        assert!(matches!(app.focus, Focus::Input));
    }

    #[test]
    fn y_confirms_the_run() {
        let mut app = browsing_a_shell_answer();
        assert!(matches!(press(&mut app, 'r'), Action::None));
        assert!(
            app.flash
                .as_deref()
                .is_some_and(|flash| flash.contains("`ls`"))
        );
        let action = press(&mut app, 'y');
        assert!(
            matches!(action, Action::Chats(ChatAction::Run { command, .. }) if command == "ls")
        );
    }
}
