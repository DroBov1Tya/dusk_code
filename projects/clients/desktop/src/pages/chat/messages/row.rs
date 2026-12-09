//! One row of the list: the user's words, an answer, a command, a block, a picture, a
//! notice, the working row; and going back to a sent message.

use crate::ui::Reported;
use gpui_kit::{
    component::{
        ActiveTheme, Disableable, IconName, Sizable,
        button::{Button, ButtonVariants},
    },
    prelude::FluentBuilder,
    *,
};

use super::{
    Row,
    activity::{agent_report, notice, turn_activity},
    block,
    command::command_card,
    cost::spend_label,
    error_row::error_row,
    picture::picture,
    sent_picture::{is_picture_name, sent_pictures},
};

use crate::{
    pages::chat::transcript::{Item, Transcript},
    ui::{Type, clipboard, motion},
    workspace::Workspace,
};

impl Workspace {
    pub fn transcript_row(&mut self, ix: usize, cx: &mut Context<Self>) -> AnyElement {
        let shown = self.shown.clone().unwrap_or_default();
        // A user's pictures are asked of the core before the chat is borrowed to draw.
        if let Some(Row::Item(at)) = self.rows.get(ix).copied()
            && let Some(Item::User { text, .. }) =
                self.chats.get(&shown).and_then(|chat| chat.items.get(at))
        {
            let text = text.clone();
            self.load_sent_pictures(&shown, &text, cx);
        }
        let arriving = self.arriving(&shown, ix);
        let drawn = match self.folding_row(ix, cx) {
            Some(drawn) => Some(drawn),
            None => match self.rows.get(ix).copied() {
                Some(row) => self.row_element(row, self.row_place(ix), cx),
                None => None,
            },
        };
        let Some(row) = drawn else {
            return div().into_any_element();
        };
        match arriving {
            Some((at, since)) => {
                let id = SharedString::from(format!("arrive-{shown}-{at}"));
                motion::arrive(id, row, since).into_any_element()
            }
            None => row.into_any_element(),
        }
    }

    /// Where row `ix` stands in the list, which sets the air around it.
    pub(super) fn row_place(&self, ix: usize) -> Place {
        Place {
            first: ix == 0,
            last: ix + 1 == self.rows.len(),
            next: self.rows.get(ix + 1).copied(),
        }
    }

    /// One row as the list draws it at `place`, the air above and under it included.
    pub(super) fn row_element(
        &mut self,
        row: Row,
        place: Place,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let shown = self.shown.clone().unwrap_or_default();
        // The first answer that came while the chat was away has the "New" line over it.
        let new_line =
            matches!(row, Row::Item(at) if crate::pages::chat::away::marks(self, &shown, at));
        let chat = self.chats.get(&shown)?;
        let theme = cx.theme();
        let (muted, accent) = (theme.muted_foreground, theme.primary);
        // Space between rows lives in the rows, as the list has no gap of its own.
        let content = match row {
            Row::Working => super::working_row::render(chat, cx),
            Row::Activity {
                start,
                end,
                span,
                spent,
                live,
                turn,
            } => {
                let spend = spend_of(chat, spent);
                // A turn's fold stands just above its answer.
                let answer = match (turn, place.next) {
                    (true, Some(Row::Item(answer))) => Some(answer),
                    _ => None,
                };
                turn_activity(
                    self,
                    &shown,
                    start,
                    &chat.items[start..end],
                    span,
                    spend,
                    live,
                    answer,
                    cx,
                )
                .into_any_element()
            }
            Row::Item(at) => {
                let key = format!("{shown}-{at}");
                match &chat.items[at] {
                    Item::User {
                        text,
                        sequence,
                        answered,
                    } => {
                        let group = SharedString::from(format!("user-row-{key}"));
                        // The message says when it was sent, before its tools.
                        let format = self.status.time_format;
                        let sent = chat
                            .sent_at(at)
                            .filter(|_| self.status.message_time)
                            .and_then(|at| crate::pages::chat::timing::received(at, format));
                        let mut tools = div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            // Faded out, not hidden, as an answer's tools are: a hidden
                            // element paints none of its buttons' mouse listeners, so a
                            // tooltip up when the row slid from under a resting pointer
                            // (a scroll, a growing answer) never heard the pointer leave.
                            .opacity(0.)
                            .group_hover(group.clone(), |tools| tools.opacity(1.))
                            .children(sent.map(|time| {
                                crate::pages::chat::timing::stamp(
                                    SharedString::from(format!("sent-time-{key}")),
                                    time,
                                    cx,
                                )
                                .pr_1()
                            }));
                        // The copy rule (`keys`): the whole message copies its real text,
                        // keys and all; a selection copies a hidden key as its dots.
                        let copied = text.clone();
                        let copy_id = SharedString::from(format!("copy-{key}"));
                        tools = tools.child(
                            Button::new(copy_id.clone())
                                .ghost()
                                .small()
                                .icon(clipboard::icon(&copy_id, cx))
                                .tooltip("Copy the message")
                                .on_press("chat.copy_message", move |_, _, cx| {
                                    clipboard::copy(&copy_id, copied.clone(), cx)
                                }),
                        );
                        tools =
                            tools.children(crate::pages::chat::pins::button(self, &shown, at, cx));
                        tools = tools
                            .children(crate::pages::chat::pins::fork_button(self, &shown, at, cx));
                        // The core refuses to go back inside a turn, so the button waits.
                        if let (Some(sequence), false) = (*sequence, chat.working) {
                            let (thread_id, text) = (shown.clone(), text.clone());
                            tools = tools.child(
                                Button::new(SharedString::from(format!("rollback-{key}")))
                                    .ghost()
                                    .small()
                                    .icon(IconName::Undo2)
                                    .tooltip("Go back to this message")
                                    .on_press(
                                        "chat.rollback",
                                        cx.listener(move |ws, _, _, cx| {
                                            ws.ask_rollback(&thread_id, sequence, at, &text, cx)
                                        }),
                                    ),
                            );
                        }
                        // A bubble hugs its words, so its width comes from them. The rows
                        // of a markdown list, quote or table are sized that way with their
                        // words on one line, and wrap only afterwards: the bubble was then
                        // drawn taller than the room the list gave its row, and the row
                        // after it (the live line of the turn) stood over its last lines.
                        // Such a message takes the full width instead, which is definite.
                        let shown_text = user_text(text);
                        let wide = wraps_late(&shown_text);
                        let row = div()
                            .id(group.clone())
                            .group(group)
                            .max_w_full()
                            .when(wide, |row| row.w_full())
                            .flex()
                            .flex_col()
                            .items_end()
                            .gap_1()
                            .when(!answered.is_empty(), |row| {
                                row.child(super::answered(&key, answered, cx))
                            })
                            .when(
                                answered.is_empty() && !shown_text.trim().is_empty(),
                                |row| {
                                    row.child(
                                        // The user's words carry a breath of the accent, so the
                                        // two sides of the chat part at a glance without glare.
                                        div()
                                            .max_w_full()
                                            .when(wide, |bubble| bubble.w_full())
                                            .px_4()
                                            .py_2()
                                            .rounded(px(crate::ui::radius::L))
                                            .bg(accent.opacity(0.09))
                                            .border_1()
                                            .border_color(accent.opacity(0.16))
                                            // Selectable like the answers; pastes and files show as labels.
                                            .child(self.texts.message(
                                                SharedString::from(format!("user-{key}")),
                                                at,
                                                &shown_text,
                                                cx,
                                            )),
                                    )
                                },
                            )
                            .children(sent_pictures(self, &shown, &key, text, cx))
                            // Sounds the user sent play under the words.
                            .children(sent_sounds(text).iter().enumerate().map(|(n, clip)| {
                                crate::pages::chat::audio::card(
                                    self,
                                    &format!("{key}-sound-{n}"),
                                    clip,
                                    cx,
                                )
                            }))
                            .child(tools);
                        // A definite width up to 600: the bubble is capped by the lane
                        // as well, so on a narrow column it wraps instead of spilling
                        // left over the sidebar. The hover group stays on the bubble.
                        div()
                            .w_full()
                            .max_w(px(600.))
                            .self_end()
                            .flex()
                            .flex_col()
                            .items_end()
                            .child(row)
                            .into_any_element()
                    }
                    Item::Job(result) => {
                        super::job(self, &shown, at, result, cx).into_any_element()
                    }
                    Item::Local(run) => command_card(&key, run, cx),
                    Item::Agent { from, text, .. } => {
                        agent_report(self, &shown, at, (from, text), Some(&self.texts), cx)
                            .into_any_element()
                    }
                    Item::Assistant { text, .. } => {
                        let group = SharedString::from(format!("answer-row-{key}"));
                        let mut answer = div()
                            .id(group.clone())
                            .group(group.clone())
                            .flex()
                            .flex_col()
                            .gap_1();
                        if !text.is_empty() {
                            // Only the chat's last answer while a turn runs still grows.
                            let growing = chat.working && at + 1 == chat.items.len();
                            answer = answer.child(crate::pages::chat::media::render(
                                &format!("answer-{key}"),
                                at,
                                text,
                                growing,
                                &mut self.texts,
                                cx,
                            ));
                            // What a tool showed on the way is the answer's too, under its
                            // words, so the fold over the steps hides none of it.
                            let shown_by_tools = super::completed_answer(chat, at)
                                .map(super::shown_pictures)
                                .unwrap_or_default();
                            answer =
                                answer.children(shown_by_tools.into_iter().map(|card| {
                                    picture(&self.status.artifacts_dir, &card.into(), cx)
                                }));
                            // Copies the real answer, its keys whole, as the user's own.
                            let (copied, spoken) = (text.clone(), text.clone());
                            let listening = self.audio.listening.as_deref() == Some(key.as_str());
                            let (spoken_key, other_busy) =
                                (key.clone(), self.audio.listening.is_some() && !listening);
                            // The answer reads as plain text; its tools come up under the
                            // pointer, or while it is read aloud.
                            let copy_id = SharedString::from(format!("copy-{key}"));
                            // A turn's final answer says when it was received, beside
                            // its tools.
                            let format = self.status.time_format;
                            let received = chat
                                .answered_at(at)
                                .filter(|_| self.status.answer_time)
                                .and_then(|at| crate::pages::chat::timing::received(at, format));
                            let tools = div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_1()
                                .when(!listening, |row| {
                                    row.opacity(0.)
                                        .group_hover(group.clone(), |row| row.opacity(1.))
                                })
                                .child(
                                    Button::new(copy_id.clone())
                                        .ghost()
                                        .small()
                                        .icon(clipboard::icon(&copy_id, cx))
                                        .tooltip("Copy the answer")
                                        .on_press("chat.copy_answer", move |_, _, cx| {
                                            clipboard::copy(&copy_id, copied.clone(), cx)
                                        }),
                                )
                                .child(
                                    Button::new(SharedString::from(format!("listen-{key}")))
                                        .ghost()
                                        .small()
                                        .icon(if listening {
                                            IconName::Square
                                        } else {
                                            IconName::Play
                                        })
                                        .disabled(other_busy)
                                        .tooltip(if listening { "Stop reading" } else { "Listen" })
                                        .on_press(
                                            "chat.listen",
                                            cx.listener(move |ws, _, _, cx| {
                                                if listening {
                                                    ws.stop_listening(cx);
                                                } else {
                                                    ws.speak_answer(&spoken_key, &spoken, cx);
                                                }
                                            }),
                                        ),
                                )
                                .children(crate::pages::chat::pins::button(self, &shown, at, cx))
                                .children(crate::pages::chat::pins::fork_button(
                                    self, &shown, at, cx,
                                ))
                                .children(received.map(|time| {
                                    crate::pages::chat::timing::stamp(
                                        SharedString::from(format!("answer-time-{key}")),
                                        time,
                                        cx,
                                    )
                                    .pl_1()
                                }));
                            answer = answer.child(tools);
                        }
                        answer.into_any_element()
                    }
                    Item::Block(shown_block) => block::render(self, &shown, at, shown_block, cx),
                    Item::Image { card, .. } => {
                        picture(&self.status.artifacts_dir, &card.into(), cx)
                    }
                    Item::Audio(card) => {
                        crate::pages::chat::audio::card(self, &key, &card.into(), cx)
                    }
                    // What a compaction wrote reads as a quiet note.
                    Item::Notice(text) | Item::Summary(text) => {
                        notice(&key, div().meta().text_color(muted), text, cx).into_any_element()
                    }
                    // The evaluator's verdict on the goal, folded over its reason.
                    Item::Goal(evaluation) => {
                        super::goal::verdict(self, &shown, at, evaluation, cx).into_any_element()
                    }
                    Item::Error(text) => {
                        // Only the error the chat ends with can be answered by sending
                        // again, and only while no turn runs.
                        let last = at + 1 == chat.items.len() && !chat.working;
                        let again = (last && chat.last_sent().is_some()).then(|| shown.clone());
                        error_row(&key, text, again, cx)
                    }
                    Item::Suggestion(card) => {
                        crate::pages::customize::plugins::workshop::suggested::render(
                            self, &key, card, cx,
                        )
                    }
                    Item::Run(_) => super::run_card::render(chat, &shown, &key, at, cx),
                    Item::Proposal { proposal, state } => {
                        crate::pages::chat::proposal::card(self, &shown, proposal, state, cx)
                    }
                    Item::Tool(_) => div().into_any_element(),
                }
            }
        };
        let activity = matches!(row, Row::Activity { .. });
        let gutter = if activity { 3. } else { 8. };
        // A message of the user opens a turn: the air above it parts one exchange from the
        // next, so the chat reads in pieces.
        let opens_turn = matches!(row, Row::Item(at) if matches!(chat.items[at], Item::User { sequence: Some(_), .. }));
        let top = match (place.first, opens_turn) {
            (true, _) => 24.,
            (_, true) => TURN_GAP - 8.,
            _ => gutter,
        };
        // The last row stands clear of the foot the transcript runs on under the box.
        let bottom = if place.last {
            crate::pages::chat::UNDER + 14.
        } else {
            gutter
        };
        // A message gone to from the pinned bar is tinted for a moment, then plain.
        let flashed = matches!(row, Row::Item(at) if self.flashed(&shown, at));
        Some(
            div()
                .pt(px(top))
                .pb(px(bottom))
                .when(flashed, |row| row.bg(accent.opacity(0.12)))
                .when(new_line, |row| {
                    row.child(lane(crate::pages::chat::away::line(cx).into_any_element()))
                })
                .child(lane(content)),
        )
    }

    /// The item of row `ix` and when it was first drawn, when it came after the chat was
    /// opened; the ones stored before stand still.
    fn arriving(&mut self, shown: &str, ix: usize) -> Option<(usize, std::time::Instant)> {
        let Some(Row::Item(at)) = self.rows.get(ix).copied() else {
            return None;
        };
        let chat = self.chats.get_mut(shown)?;
        if at < chat.loaded {
            return None;
        }
        let since = *chat
            .arrived
            .entry(at)
            .or_insert_with(std::time::Instant::now);
        Some((at, since))
    }
}

/// Where a row stands in the list: first, last, and the row after it.
#[derive(Clone, Copy, Default)]
pub(super) struct Place {
    pub first: bool,
    pub last: bool,
    pub next: Option<Row>,
}

/// The air between the end of one turn and the message that opens the next.
const TURN_GAP: f32 = crate::ui::size::GAP_XXL;

/// Whether the markdown of `text` has a block whose rows find their height only once
/// their width is set: a list, a quote or a table. Told by how a line starts.
fn wraps_late(text: &str) -> bool {
    text.lines().any(|line| {
        let line = line.trim_start();
        let numbered = line
            .trim_start_matches(|c: char| c.is_ascii_digit())
            .strip_prefix(['.', ')'])
            .is_some_and(|rest| rest.starts_with(' ') && rest.len() < line.len() - 1);
        let bullet = ["- ", "* ", "+ "].iter().any(|mark| line.starts_with(mark));
        numbered || bullet || line.starts_with('>') || line.starts_with('|')
    })
}

/// A sent message as the user wrote it, each paste and kept file as a short label.
fn user_text(text: &str) -> String {
    use dusk_protocol::thread::{Part, split};
    split(text)
        .into_iter()
        .map(|part| match part {
            Part::Text(text) => text.to_owned(),
            Part::Pasted(pasted) => {
                format!("`[{}]`", crate::pages::chat::composer::paste_label(pasted))
            }
            // A picture shows as its thumbnail, under the words.
            Part::Source(name) if is_picture_name(name) => String::new(),
            Part::Source(name) => format!("`[{name}]`"),
            // A sound shows as its card, under the words.
            Part::Sound { .. } => String::new(),
        })
        .collect()
}

/// The sounds a sent message came with, as cards to play.
fn sent_sounds(text: &str) -> Vec<crate::pages::chat::transcript::Clip> {
    use dusk_protocol::thread::{Part, split};
    split(text)
        .into_iter()
        .filter_map(|part| match part {
            Part::Sound { id, path } => Some(crate::pages::chat::transcript::Clip::sent(id, path)),
            _ => None,
        })
        .collect()
}

/// A message as one short line for a list: attachments by name, and an answer to the
/// agent's question as the answer alone.
pub fn label(text: &str) -> String {
    use dusk_protocol::thread::labelled;
    let text = match text
        .strip_prefix("QUESTION: ")
        .and_then(|rest| rest.split_once("\nANSWER: "))
    {
        Some((_, answer)) => format!("Answer: {answer}"),
        None => text.to_owned(),
    };
    let plain = labelled(&text, crate::pages::chat::composer::paste_label);
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What a turn spent as its Worked for line says it, and whether that is dearer than the chat's usual.
fn spend_of(chat: &Transcript, spent: Option<(u64, u64)>) -> Option<(String, bool)> {
    let dear = spent
        .zip(chat.mean_turn_cost())
        .is_some_and(|((_, micro), mean)| micro > 2 * mean.max(1));
    spend_label(spent, dear).map(|text| (text, dear))
}

/// A row at the chat's reading width, centered.
fn lane(content: AnyElement) -> AnyElement {
    crate::pages::chat::composer::text_column(content).into_any_element()
}

impl Workspace {
    fn ask_rollback(
        &mut self,
        thread_id: &str,
        sequence: u64,
        at: usize,
        text: &str,
        cx: &mut Context<Self>,
    ) {
        self.modal = Some(crate::modal::Modal::Rollback {
            thread_id: thread_id.to_owned(),
            sequence,
            at,
            text: text.to_owned(),
        });
        cx.notify();
    }

    /// Takes the chat back to before the message: the core forgets it and all after it,
    /// and the view is cut when the core says so. The message returns to the box.
    pub fn rollback(&mut self, cx: &mut Context<Self>) {
        let Some(crate::modal::Modal::Rollback {
            thread_id,
            sequence,
            at,
            text,
        }) = self.modal.take()
        else {
            return;
        };
        if let Some(chat) = self.chats.get_mut(&thread_id) {
            chat.rollback_at = Some(at);
        }
        let id = thread_id.clone();
        self.core.call(
            cx,
            move |client| async move {
                client
                    .threads()
                    .send(&thread_id, format!("/undo {sequence}"), false)
                    .await
            },
            move |ws, result, cx| match result {
                Ok(()) => ws.edit_draft(
                    Some(id.clone()),
                    crate::pages::chat::composer::Change::Restore(
                        crate::pages::chat::composer::Draft {
                            text,
                            ..Default::default()
                        },
                    ),
                    cx,
                ),
                Err(error) => {
                    if let Some(chat) = ws.chats.get_mut(&id) {
                        chat.rollback_at = None;
                    }
                    ws.fail(error, cx);
                }
            },
        );
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::wraps_late;

    #[test]
    fn a_message_with_a_list_a_quote_or_a_table_takes_the_full_width() {
        for text in [
            "Do this:\n1. Call the tool\n2. Read the files",
            "12) one item that is long enough to wrap in the bubble",
            "Notes\n  - nested\n  * other\n  + more",
            "> quoted",
            "| a | b |\n|---|---|",
        ] {
            assert!(wraps_late(text), "{text}");
        }
        for text in [
            "A plain sentence.",
            "Two lines\nof plain words",
            "Version 1.2 is out, and 3.14 too",
            ". a dot first",
            "-dash without a space, *star*, 2024.",
            "",
        ] {
            assert!(!wraps_late(text), "{text}");
        }
    }
}
