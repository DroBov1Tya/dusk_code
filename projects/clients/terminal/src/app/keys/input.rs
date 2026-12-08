//! Keys of the message box and the command list.

use super::QUIT_WINDOW;
use crate::app::{Action, App, Focus, Panel, QueueButton, commands};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use dusk_protocol::text::ListKey;
use std::time::Instant;

impl App {
    /// Ctrl+C clears the box; a second one within the window quits, so one press
    /// never loses the session.
    pub(super) fn interrupt_key(&mut self) -> Action {
        // Over the empty box it stops a command the user runs first, as in a shell.
        if self.panel.is_none()
            && self.input.text.is_empty()
            && let Some(run) = self.transcript.newest_running()
        {
            self.quit_armed = None;
            return Action::Chats(crate::app::ChatAction::StopRun(run));
        }
        if self
            .quit_armed
            .is_some_and(|armed| armed.elapsed() <= QUIT_WINDOW)
        {
            return Action::Quit;
        }
        if matches!(self.panel, Some(Panel::Connect(_))) {
            self.panel = None;
        }
        self.input.take();
        self.arm_quit("Ctrl+C");
        Action::None
    }

    /// A first quit key asks for a second one; it says what quitting stops and what the
    /// next start does: a turn found soon after goes on by itself, one found late, or cut
    /// off in a command that must not run twice, is asked about.
    pub(super) fn arm_quit(&mut self, key: &str) {
        self.quit_armed = Some(Instant::now());
        self.flash = Some(match self.chats_working() {
            0 => format!("{key} again to quit"),
            1 => format!(
                "A chat is working; {key} again quits. The next start goes on with it, or asks \
                 if it comes late"
            ),
            working => format!(
                "{working} chats are working; {key} again quits. The next start goes on with \
                 them, or asks if it comes late"
            ),
        });
    }

    /// Chats whose agent, or one it asked, is at work: the shown one and the other tabs.
    fn chats_working(&self) -> usize {
        let others = (self.tabs.iter().enumerate())
            .filter(|&(index, tab)| index != self.tab && tab.working())
            .count();
        usize::from(self.working()) + others
    }

    pub(super) fn input_key(&mut self, key: KeyEvent) -> Action {
        if !matches!(key.code, KeyCode::Tab | KeyCode::Esc) {
            self.mode_armed = false;
        }
        if key.code != KeyCode::Tab {
            self.input.command_cycle = None;
            self.end_path_cycle();
        }
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        match key.code {
            // At the end of a list line Shift+Enter starts the next item.
            KeyCode::Enter if shift && self.input.list_key(ListKey::Newline) => {}
            KeyCode::Enter if shift => self.input.insert("\n"),
            // Where Shift+Enter reads as Enter, a backslash before it asks for a new line.
            KeyCode::Enter if self.input.text[..self.input.cursor].ends_with('\\') => {
                self.input.backspace();
                self.input.insert("\n");
            }
            // A command typed in part runs as the one it can only be.
            KeyCode::Enter => {
                self.complete_command();
                return self.submit(alt);
            }
            KeyCode::Char('j') if ctrl => self.input.insert("\n"),
            KeyCode::Char('u') if ctrl => {
                self.input.take();
            }
            KeyCode::Char('e') if ctrl => {
                if let Some(index) = self.input.chip_at_cursor() {
                    self.open_paste(index);
                }
            }
            KeyCode::Char('a') if ctrl => self.input.select_all(),
            // Raw mode leaves Ctrl+Z to us: it undoes here, it does not suspend.
            KeyCode::Char('z') if ctrl && !shift => {
                self.input.undo();
            }
            // Ctrl+Shift+Z reaches only terminals that tell Shift apart; Ctrl+Y works in all.
            KeyCode::Char('z' | 'Z' | 'y') if ctrl => {
                self.input.redo();
            }
            KeyCode::Char('x') if ctrl => {
                if let Some(text) = self.input.selected() {
                    self.input.delete_selection();
                    return Action::Copy(text);
                }
            }
            KeyCode::Char(c) if !ctrl && !alt => self.input.insert(c.encode_utf8(&mut [0; 4])),
            KeyCode::Backspace if self.input.list_key(ListKey::Backspace) => {}
            KeyCode::Backspace => self.input.backspace(),
            KeyCode::Delete => self.input.delete(),
            // Right over the empty box with a suggestion is Tab's alias.
            KeyCode::Right
                if !shift && !ctrl && !alt && self.poll.is_none() && self.accept_suggestion() => {}
            KeyCode::Left | KeyCode::Right | KeyCode::Home | KeyCode::End => {
                self.input.mark(shift);
                match key.code {
                    KeyCode::Left => self.input.left(),
                    KeyCode::Right => self.input.right(),
                    KeyCode::Home => self.input.home(),
                    _ => self.input.end(),
                }
            }
            KeyCode::Up | KeyCode::Down if shift => {
                self.input.mark(true);
                self.input.vertical(key.code == KeyCode::Down);
            }
            // A message the core holds while it compacts comes back the same way.
            KeyCode::Up
                if self.input.text.is_empty()
                    && self.recall.is_none()
                    && self.queued.is_empty()
                    && self.transcript.holds() =>
            {
                return Action::Chats(crate::app::ChatAction::Unqueue);
            }
            // Over the empty box, Up takes the newest queued message back to edit.
            KeyCode::Up
                if self.input.text.is_empty()
                    && self.recall.is_none()
                    && !self.queued.is_empty() =>
            {
                return self.press_queued(self.queued.len() - 1, QueueButton::Edit);
            }
            KeyCode::Up | KeyCode::Down => {
                self.input.mark(false);
                let down = key.code == KeyCode::Down;
                if !self.input.vertical(down) {
                    self.recall(!down);
                }
            }
            KeyCode::Tab if self.cycle_path() => {}
            KeyCode::Tab if self.cycle_command() => {}
            KeyCode::Tab if self.poll.is_some() => {
                if let Some(poll) = &mut self.poll {
                    poll.active = true;
                }
            }
            // Over the empty box, Tab takes in the suggestion shown there.
            KeyCode::Tab if self.accept_suggestion() => {}
            // Over the empty box the agents strip takes Tab, as F3; Esc, then Tab: mode.
            KeyCode::Tab if self.strip_takes_tab() => {
                if let Some(agent) = self.agents_in_order().first() {
                    return Action::OpenAgent(agent.thread_id.clone());
                }
            }
            // On a list line Tab moves the item a level in.
            KeyCode::Tab if self.input.list_key(ListKey::Indent) => {}
            KeyCode::Tab => {
                self.mode_armed = false;
                return Action::NextMode;
            }
            KeyCode::BackTab if self.input.list_key(ListKey::Outdent) => {}
            KeyCode::BackTab => {
                // A key left waiting for `y` does not wait across browsing again.
                self.transcript.disarm();
                if let Some(last) = self.transcript.last_foldable() {
                    self.focus = Focus::Browse(last);
                }
            }
            // A command the user runs stops before the agent: it is what they just started.
            KeyCode::Esc if self.transcript.newest_running().is_some() => {
                if let Some(run) = self.transcript.newest_running() {
                    return Action::Chats(crate::app::ChatAction::StopRun(run));
                }
            }
            // Agents can work on after the turn that asked them; Esc stops them too.
            KeyCode::Esc if self.is_busy() || self.agents_at_work() || self.team_at_work() => {
                // Stopping the chat ends its running team too: asked first, as the
                // Team window and the other clients ask.
                if let Some(question) = self.team_stop_question() {
                    self.stopping_team = self.thread_id.clone();
                    self.flash = Some(question);
                    return Action::None;
                }
                self.unqueue_into_box();
                return Action::Cancel;
            }
            // Esc puts the suggestion away until the next one.
            KeyCode::Esc if self.suggestion_ghost().is_some() => {
                self.suggestion.dismiss();
            }
            KeyCode::Esc if self.strip_takes_tab() => self.mode_armed = true,
            _ => {}
        }
        Action::None
    }

    /// The agents strip shows over the empty box (no sidebar), so Tab opens an agent,
    /// unless Esc came just before it.
    pub(crate) fn strip_takes_tab(&self) -> bool {
        self.input.is_empty()
            && self.compact_layout
            && !self.subagents.is_empty()
            && !self.mode_armed
    }

    /// Tab selects a candidate without submitting or changing the operating mode.
    pub(super) fn cycle_command(&mut self) -> bool {
        let typed = self.input.text.as_str();
        if !typed.starts_with('/') || typed.contains(char::is_whitespace) {
            self.input.command_cycle = None;
            return false;
        }
        let (prefix, previous) = match &self.input.command_cycle {
            Some((prefix, selected)) => (prefix.clone(), Some(*selected)),
            None => (typed.to_owned(), None),
        };
        let fitting: Vec<_> = commands()
            .filter(|(name, _)| name.starts_with(&prefix))
            .collect();
        if !fitting.is_empty() {
            let selected = previous.map_or(0, |selected| (selected + 1) % fitting.len());
            self.input.set(fitting[selected].0.to_owned());
            self.input.command_cycle = Some((prefix, selected));
        }
        // Even an unknown slash token owns Tab until the command token ends.
        true
    }

    /// Finishes a command name when only one fits what is typed.
    pub(super) fn complete_command(&mut self) -> bool {
        let typed = self.input.text.as_str();
        if !typed.starts_with('/') || typed.contains(char::is_whitespace) {
            return false;
        }
        let mut fitting = commands().filter(|(name, _)| name.starts_with(typed));
        match (fitting.next(), fitting.next()) {
            (Some((name, _)), None) => {
                self.input.set(format!("{name} "));
                true
            }
            _ => false,
        }
    }

    pub(super) fn browse_key(&mut self, key: KeyEvent, selected: usize) -> Action {
        if let Some(action) = self.entry_key(key, selected) {
            return action;
        }
        let transcript = &self.transcript;
        let moved = match key.code {
            KeyCode::Up | KeyCode::Char('k') => transcript.next_foldable(selected, false),
            KeyCode::Down | KeyCode::Char('j') => transcript.next_foldable(selected, true),
            KeyCode::Home | KeyCode::Char('g') => transcript.next_foldable(0, true),
            KeyCode::End | KeyCode::Char('G') => transcript.last_foldable(),
            KeyCode::Enter | KeyCode::Char(' ') => {
                self.transcript.toggle(selected);
                None
            }
            KeyCode::Esc | KeyCode::BackTab => {
                self.focus = Focus::Input;
                None
            }
            // Reveals or hides the message's keys; on one without, v types on.
            KeyCode::Char('v') if self.transcript.toggle_keys(selected) => None,
            KeyCode::Char(c) => {
                self.focus = Focus::Input;
                self.input.insert(c.encode_utf8(&mut [0; 4]));
                None
            }
            _ => None,
        };
        if let Some(index) = moved {
            self.focus = Focus::Browse(index);
        }
        Action::None
    }
}
