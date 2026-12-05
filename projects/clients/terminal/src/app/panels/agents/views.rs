//! Writing to a subagent, and going between the chat and its agents' views: each agent
//! keeps a draft and a place in its transcript of its own, as the chat does, so hopping
//! or a resize loses neither.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Position, Rect};

use super::SubagentView;
use crate::app::{Action, App, Input, Panel};

/// A place of the agents' strip or the views' line on the last drawn frame.
pub struct ViewHit {
    pub area: Rect,
    pub target: ViewTarget,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewTarget {
    /// The chat itself, shown as `main`.
    Main,
    Agent(String),
    /// The agents that had no row: the whole list.
    More,
}

impl App {
    /// The agents in the order every list of them shows: those at work first, the one
    /// started first leading, then the finished ones, the newest first.
    pub fn agents_in_order(&self) -> Vec<&SubagentView> {
        let mut agents: Vec<&SubagentView> = self.subagents.iter().collect();
        agents.sort_by_key(|agent| match agent.is_working() {
            true => (0, agent.started_at),
            false => (1, -agent.finished_at.or(agent.unavailable_at).unwrap_or(0)),
        });
        agents
    }

    /// The agent whose view is shown, in a window or in place of the chat.
    pub fn shown_agent(&self) -> Option<&str> {
        match &self.panel {
            Some(Panel::Agent(window)) => Some(&window.thread_id),
            _ => None,
        }
    }

    /// An approval this agent asked for waits for the user.
    pub fn agent_asks(&self, thread_id: &str) -> bool {
        self.approvals
            .iter()
            .any(|asked| asked.thread_id.as_deref() == Some(thread_id))
    }

    /// What is being written to the agent `thread_id`.
    pub fn agent_draft(&mut self, thread_id: &str) -> &mut Input {
        self.agent_drafts.entry(thread_id.to_owned()).or_default()
    }

    /// The next view after the shown one, or the one before: `main`, then the agents in
    /// their order, around.
    pub fn hop_view(&mut self, forward: bool) -> Action {
        let agents: Vec<String> = self
            .agents_in_order()
            .iter()
            .map(|agent| agent.thread_id.clone())
            .collect();
        let count = agents.len() + 1;
        let shown = self
            .shown_agent()
            .and_then(|shown| agents.iter().position(|id| id == shown))
            .map_or(0, |at| at + 1);
        let next = match forward {
            true => (shown + 1) % count,
            false => (shown + count - 1) % count,
        };
        match next.checked_sub(1).and_then(|at| agents.get(at)) {
            Some(thread_id) => Action::OpenAgent(thread_id.clone()),
            None => {
                self.panel = None;
                Action::None
            }
        }
    }

    /// What a click at `x`, `y` on the strip or the views' line asks for.
    pub fn view_click(&mut self, x: u16, y: u16) -> Option<Action> {
        let target = self
            .view_hits
            .iter()
            .find(|hit| hit.area.contains(Position::new(x, y)))
            .map(|hit| hit.target.clone())?;
        Some(match target {
            ViewTarget::Main => {
                self.panel = None;
                Action::None
            }
            ViewTarget::Agent(thread_id) if self.shown_agent() == Some(&thread_id) => Action::None,
            ViewTarget::Agent(thread_id) => Action::OpenAgent(thread_id),
            // The rail lists every agent with its task; over the thread at this size.
            ViewTarget::More => {
                self.panel = None;
                self.sidebar_overlay_open = true;
                Action::None
            }
        })
    }

    /// A key of the box under an agent's view. Answers none for a key that is not the
    /// box's, which the view then takes.
    pub fn agent_box_key(&mut self, thread_id: &str, key: KeyEvent) -> Option<Action> {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        let draft = self.agent_draft(thread_id);
        match key.code {
            KeyCode::Enter if shift => draft.insert("\n"),
            KeyCode::Enter if draft.text[..draft.cursor].ends_with('\\') => {
                draft.backspace();
                draft.insert("\n");
            }
            KeyCode::Enter if draft.is_empty() => {}
            KeyCode::Enter => {
                return Some(Action::WriteAgent {
                    thread_id: thread_id.to_owned(),
                    text: draft.take(),
                });
            }
            KeyCode::Char('j') if ctrl => draft.insert("\n"),
            KeyCode::Char('u') if ctrl => {
                draft.take();
            }
            KeyCode::Char('a') if ctrl => draft.select_all(),
            KeyCode::Char('z') if ctrl && !shift => {
                draft.undo();
            }
            KeyCode::Char('z' | 'Z' | 'y') if ctrl => {
                draft.redo();
            }
            KeyCode::Char(c) if !ctrl && !alt => draft.insert(c.encode_utf8(&mut [0; 4])),
            KeyCode::Backspace => draft.backspace(),
            KeyCode::Delete => draft.delete(),
            KeyCode::Left | KeyCode::Right | KeyCode::Home | KeyCode::End if !ctrl => {
                draft.mark(shift);
                match key.code {
                    KeyCode::Left => draft.left(),
                    KeyCode::Right => draft.right(),
                    KeyCode::Home => draft.home(),
                    _ => draft.end(),
                }
            }
            // Over the empty box, Up takes back the newest message the agent has not
            // read yet, as in the chat.
            KeyCode::Up if draft.is_empty() => {
                return Some(Action::UnqueueAgent(thread_id.to_owned()));
            }
            KeyCode::Up | KeyCode::Down if !draft.is_empty() => {
                draft.mark(shift);
                draft.vertical(key.code == KeyCode::Down);
            }
            _ => return None,
        }
        Some(Action::None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::test_app;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[test]
    fn each_agent_keeps_its_own_draft_and_enter_sends_it_there() {
        let mut app = test_app();
        for c in "look again".chars() {
            app.agent_box_key("one", key(KeyCode::Char(c)));
        }
        app.agent_box_key("two", key(KeyCode::Char('x')));
        assert_eq!(app.agent_draft("one").text, "look again");
        assert_eq!(app.agent_draft("two").text, "x");
        let sent = app.agent_box_key("one", key(KeyCode::Enter));
        assert!(matches!(
            sent,
            Some(Action::WriteAgent { thread_id, text }) if thread_id == "one" && text == "look again"
        ));
        assert!(app.agent_draft("one").is_empty());
        assert_eq!(app.agent_draft("two").text, "x");
        // An empty box sends nothing, and Up over it asks the newest message back.
        assert!(matches!(
            app.agent_box_key("one", key(KeyCode::Enter)),
            Some(Action::None)
        ));
        assert!(matches!(
            app.agent_box_key("one", key(KeyCode::Up)),
            Some(Action::UnqueueAgent(thread_id)) if thread_id == "one"
        ));
        // A key that is not the box's is left to the view.
        assert!(app.agent_box_key("one", key(KeyCode::PageUp)).is_none());
    }
}
