//! The user's likely next message, as the model proposed it (`suggest_next`): greyed in
//! the empty box in place of its hint. Tab, or Right, takes it in; Esc puts it away.

use super::App;

impl App {
    /// The suggestion shown in the box: only while the box is empty.
    pub fn suggestion_ghost(&self) -> Option<&str> {
        self.input
            .is_empty()
            .then(|| self.suggestion.ghost(""))
            .flatten()
    }

    /// Tab over the empty box with a suggestion: it becomes the text, the cursor at its
    /// end. False leaves Tab its own meaning.
    pub(crate) fn accept_suggestion(&mut self) -> bool {
        let Some(text) = self.suggestion_ghost().map(str::to_owned) else {
            return false;
        };
        self.input.set(text);
        true
    }
}

#[cfg(test)]
mod tests {
    use crate::app::{Action, tabs::tests::app};
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use dusk_protocol::thread::ThreadEvent;

    fn press(app: &mut crate::app::App, code: KeyCode) -> Action {
        app.key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    #[test]
    fn tab_takes_the_suggestion_into_the_empty_box_only() {
        let mut app = app();
        // With nothing suggested Tab switches the mode, as before.
        assert!(matches!(press(&mut app, KeyCode::Tab), Action::NextMode));
        app.apply(ThreadEvent::NextSuggested {
            text: "run the tests".into(),
        });
        assert_eq!(app.suggestion_ghost(), Some("run the tests"));
        // Typing hides it, and Tab over text keeps its meaning.
        press(&mut app, KeyCode::Char('x'));
        assert_eq!(app.suggestion_ghost(), None);
        assert!(matches!(press(&mut app, KeyCode::Tab), Action::NextMode));
        press(&mut app, KeyCode::Backspace);
        assert_eq!(app.suggestion_ghost(), Some("run the tests"));
        assert!(matches!(press(&mut app, KeyCode::Tab), Action::None));
        assert_eq!(app.input.text, "run the tests");
        assert_eq!(app.input.cursor, app.input.text.len());
        // Sending it makes it stale.
        app.submit(false);
        app.input.take();
        assert_eq!(app.suggestion_ghost(), None);
    }

    #[test]
    fn right_is_tabs_alias_over_the_empty_box_only() {
        let mut app = app();
        // Nothing suggested: Right is the caret's.
        assert!(matches!(press(&mut app, KeyCode::Right), Action::None));
        assert_eq!(app.input.text, "");
        app.apply(ThreadEvent::NextSuggested {
            text: "run the tests".into(),
        });
        press(&mut app, KeyCode::Right);
        assert_eq!(app.input.text, "run the tests");
        assert_eq!(app.input.cursor, app.input.text.len());
        // Over text it moves the caret and takes nothing in.
        press(&mut app, KeyCode::Left);
        press(&mut app, KeyCode::Right);
        assert_eq!(app.input.text, "run the tests");
        assert_eq!(app.input.cursor, app.input.text.len());
    }

    #[test]
    fn esc_puts_it_away_until_the_next_one() {
        let mut app = app();
        app.apply(ThreadEvent::NextSuggested {
            text: "commit it".into(),
        });
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.suggestion_ghost(), None);
        assert!(matches!(press(&mut app, KeyCode::Tab), Action::NextMode));
        app.apply(ThreadEvent::NextSuggested {
            text: "push it".into(),
        });
        assert_eq!(app.suggestion_ghost(), Some("push it"));
    }

    /// Without the sidebar the agents strip takes Tab over the empty box, as F3; text in
    /// the box, or Esc first, leaves Tab the mode.
    #[test]
    fn tab_over_the_empty_box_opens_an_agent_of_the_strip() {
        let mut app = app();
        app.apply(ThreadEvent::SubagentStarted {
            call_id: "c".into(),
            thread_id: "agent-1".into(),
            agent: "general".into(),
            task: "look".into(),
            effort: None,
            model: None,
            task_id: None,
        });
        // With the sidebar there is no strip: Tab is the mode.
        assert!(matches!(press(&mut app, KeyCode::Tab), Action::NextMode));
        app.compact_layout = true;
        assert!(matches!(
            press(&mut app, KeyCode::Tab),
            Action::OpenAgent(id) if id == "agent-1"
        ));
        press(&mut app, KeyCode::Char('x'));
        assert!(matches!(press(&mut app, KeyCode::Tab), Action::NextMode));
        press(&mut app, KeyCode::Backspace);
        // Esc over an idle box arms the mode for the next Tab only.
        app.mode_armed = true;
        assert!(matches!(press(&mut app, KeyCode::Tab), Action::NextMode));
        assert!(matches!(
            press(&mut app, KeyCode::Tab),
            Action::OpenAgent(_)
        ));
    }
}
