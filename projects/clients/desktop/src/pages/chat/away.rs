//! The "New" line: a chat left while it worked, opened again once a turn finished, draws a
//! line with "New" above the final answer of the first turn that finished while it was
//! not shown. The line stays while the chat is shown and goes when the user leaves it.
//! Only this window keeps this, in memory.

use std::collections::HashMap;

use gpui_kit::{component::ActiveTheme, *};

use super::{
    messages::final_answer,
    transcript::{Item, Transcript},
};
use crate::{
    ui::Type,
    workspace::{Center, Workspace},
};

#[derive(Default)]
pub struct Away {
    /// The chat shown on the last frame, if a chat was.
    looking: Option<String>,
    /// Each chat left, with how many turn boundaries it had when it was left.
    left: HashMap<String, usize>,
    /// The chat shown and its item the line stands above.
    pub line: Option<(String, usize)>,
    /// The line was just drawn in: the transcript scrolls to it once.
    pub reveal: bool,
}

/// Before each frame: a chat that stopped being shown is left now, one shown again gets
/// its line when a turn finished while it was away.
pub fn settle(ws: &mut Workspace) {
    let looking = ws.shown.clone().filter(|_| ws.center == Center::Chat);
    if looking == ws.away.looking {
        return;
    }
    if let Some(left) = ws.away.looking.take()
        && let Some(chat) = ws.chats.get(&left)
    {
        ws.away.left.insert(left, chat.activity_boundaries.len());
    }
    let line = looking.as_ref().and_then(|id| {
        let mark = ws.away.left.remove(id)?;
        let at = first_new_answer(ws.chats.get(id)?, mark)?;
        Some((id.clone(), at))
    });
    if line.is_some() || ws.away.line.is_some() {
        ws.measure_again = true;
    }
    ws.away.reveal = line.is_some();
    ws.away.line = line;
    ws.away.looking = looking;
}

/// An event came to a chat: an undo while it is away takes back boundaries, so a turn
/// that ends later at the same place still counts as new.
pub fn heard(ws: &mut Workspace, thread_id: &str) {
    if let (Some(mark), Some(chat)) = (ws.away.left.get_mut(thread_id), ws.chats.get(thread_id)) {
        *mark = (*mark).min(chat.activity_boundaries.len());
    }
}

/// The final answer of the first turn that ended after the chat had `mark` boundaries: a
/// turn's items run from one boundary to the next, and it ended when its last one is drawn.
fn first_new_answer(chat: &Transcript, mark: usize) -> Option<usize> {
    let ends = &chat.activity_boundaries;
    (mark.max(1)..ends.len()).find_map(|turn| {
        let (start, end) = (ends[turn - 1], ends[turn]);
        final_answer(&chat.items[start..end]).map(|at| start + at)
    })
}

/// Whether row item `at` of chat `shown` has the line above it.
pub fn marks(ws: &Workspace, shown: &str, at: usize) -> bool {
    ws.away
        .line
        .as_ref()
        .is_some_and(|(chat, item)| chat == shown && *item == at)
        && ws
            .chats
            .get(shown)
            .and_then(|chat| chat.items.get(at))
            .is_some_and(|item| matches!(item, Item::Assistant { .. }))
}

/// The line: a hairline in the border's colour each side of "New" in the accent.
pub fn line(cx: &App) -> Div {
    let theme = cx.theme();
    let rule = || div().flex_1().h(px(1.)).bg(theme.border);
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .pb_3()
        .child(rule())
        .child(
            div()
                .meta()
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.primary)
                .child("New"),
        )
        .child(rule())
}

#[cfg(test)]
mod tests {
    use dusk_protocol::{
        model::ModelEvent,
        thread::{ThreadEvent, Turn, TurnStatus},
    };

    use super::{Transcript, first_new_answer};

    fn turn(status: TurnStatus) -> Turn {
        Turn {
            turn_id: "t".into(),
            thread_id: "a".into(),
            last_sequence: 1,
            response_message_id: None,
            status,
            started_at: 0,
            finished_at: None,
            error_message: None,
            waiting: None,
            steps: 0,
            tokens: 0,
            cost_micro_usd: 0,
        }
    }

    /// A message and a turn that thinks, then answers `answer` when it is given.
    fn ask(chat: &mut Transcript, sequence: u64, answer: Option<&str>) {
        chat.add_user("Do it.".into(), Some(sequence), 0);
        chat.apply(ThreadEvent::TurnStarted(turn(TurnStatus::Running)));
        chat.apply(ThreadEvent::Model(ModelEvent::Reasoning(
            "Let me look.".into(),
        )));
        chat.apply(ThreadEvent::Model(ModelEvent::Text(
            "Working on it.".into(),
        )));
        if let Some(answer) = answer {
            chat.apply(ThreadEvent::Model(ModelEvent::Reasoning("Done.".into())));
            chat.apply(ThreadEvent::Model(ModelEvent::Text(answer.into())));
            chat.apply(ThreadEvent::TurnFinished(turn(TurnStatus::Completed)));
        }
    }

    fn text(chat: &Transcript, at: usize) -> &str {
        match &chat.items[at] {
            super::Item::Assistant { text, .. } => text,
            _ => "",
        }
    }

    #[test]
    fn the_line_stands_above_the_first_answer_that_finished_while_away() {
        let mut chat = Transcript::default();
        ask(&mut chat, 1, Some("First."));
        let mark = chat.activity_boundaries.len();
        assert_eq!(first_new_answer(&chat, mark), None, "nothing finished");
        ask(&mut chat, 2, Some("Second."));
        ask(&mut chat, 3, Some("Third."));
        let at = first_new_answer(&chat, mark).expect("a line");
        assert!(text(&chat, at).ends_with("Second."), "{}", text(&chat, at));
    }

    #[test]
    fn a_turn_still_running_on_return_has_no_line() {
        let mut chat = Transcript::default();
        ask(&mut chat, 1, Some("First."));
        let mark = chat.activity_boundaries.len();
        ask(&mut chat, 2, None);
        assert_eq!(first_new_answer(&chat, mark), None);
    }

    #[test]
    fn a_turn_left_running_that_finished_while_away_has_the_line() {
        let mut chat = Transcript::default();
        ask(&mut chat, 1, None);
        let mark = chat.activity_boundaries.len();
        chat.apply(ThreadEvent::Model(ModelEvent::Text(" All done.".into())));
        chat.apply(ThreadEvent::TurnFinished(turn(TurnStatus::Completed)));
        let at = first_new_answer(&chat, mark).expect("a line");
        assert!(
            text(&chat, at).ends_with("All done."),
            "{}",
            text(&chat, at)
        );
    }
}
