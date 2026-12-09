//! The transcript drawn as a virtual list: only the rows in sight are laid out, their
//! heights cached, so a long chat scrolls without lag. Messages are markdown, reasoning
//! folds, pictures are cards, and the agent's steps fold so only the latest shows. The
//! list follows new output while it is scrolled to the end. `row` draws one row, `activity`
//! a group of steps folded into one, `step` the agent's steps, and `command`, `picture` and `cost` the
//! cards and notes beside them; `sent_picture` the pictures a user's message carries;
//! `block` what the model showed with `show`; `working_row` the last row while a turn runs;
//! `texts` the parsed words of the rows, kept while the chat is shown; `run_card` a team
//! or subagents the chat started, where it started them; `warm` the rows above the reader
//! drawn once out of sight before they scroll in; `fold` a finished turn's way folding
//! into its line in motion.

mod block;
mod command;
mod error_row;
mod feedback;
mod pictures;
mod row;
mod run_card;
mod steps;
mod texts;
mod turn;
mod warm;

use pictures::{picture, sent_picture};
use steps::{file_diff, skill_change, step};
use turn::{activity, cost, fold, goal, working_row};

pub use activity::{activity_text, agent_report, notice, selectable};
pub use block::{Pick, pills, render as block};
pub use feedback::{answered, job};
pub use file_diff::block as diff_block;
pub use fold::{Held as HeldFold, Motion as FoldMotion};
pub use picture::picture_path;
pub use row::label;
pub use sent_picture::SentPicture;
pub use skill_change::SkillRow;
pub use step::{run, steps};
pub use texts::{Texts, row_of};
pub use warm::Warm;

use gpui_kit::*;

use super::transcript::{Item, Transcript};
use crate::{ui::widgets, workspace::Workspace};

/// Keys of unfolded things share one set: answers by index, runs and steps apart.
pub(crate) const RUN: usize = 1 << 40;
pub(crate) const STEP: usize = 1 << 41;
pub(crate) const ACTIVITY: usize = 1 << 42;
pub(crate) const SKILL: usize = 1 << 43;
pub(crate) const FILE: usize = 1 << 44;
/// A finished turn's fold over its way to the answer, apart from its first group's.
pub(crate) const TURN: usize = 1 << 45;

/// One row of the list: a visible item, a turn disclosure, or the working figure.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Row {
    Item(usize),
    Activity {
        start: usize,
        end: usize,
        /// The turn's begin and end, for how long it took.
        span: Option<super::timing::Span>,
        /// What it spent, as tokens and micro-dollars, when that was seen.
        spent: Option<(u64, u64)>,
        /// The group the turn works in now, last in the list: its heading is the
        /// working row, so there is no other.
        live: bool,
        /// A finished turn's way to its final answer, every step, thought and word before
        /// it, folded into the line that says how long it worked.
        turn: bool,
    },
    Working,
}

pub fn render(ws: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) -> AnyElement {
    // Rows stand in the text column, as wide as the box under them. An open right dock
    // takes its width from the chat too, or a diagram is laid out wider than its room.
    let room = ws.chat_width(window, cx) - crate::plugins::right_width(ws);
    ws.reading_width = super::composer::lane_width(room);
    let shown = ws.shown.clone().unwrap_or_default();
    let still = crate::ui::motion::still(cx);
    ws.release_held(&shown, still);
    let held = ws.held_turn(&shown);
    let Some(chat) = ws.chats.get(&shown) else {
        // Read again, the chat may be the one the rows were built from: they are not its
        // rows until it is drawn.
        ws.rows_key = None;
        return widgets::muted("Opening...", cx).into_any_element();
    };
    // The rows change only with the chat's shape: streamed text and timers keep them.
    let mut key = (shown.clone(), chat.shape(), chat.working, held);
    let fresh = ws.rows_key.as_ref() != Some(&key);
    let mut rows = match fresh {
        true => transcript_rows(chat, held),
        false => std::mem::take(&mut ws.rows),
    };
    // A turn's way that folds now: in motion at the end of the chat, at once out of sight,
    // and not yet while the reader reads it.
    let same_list = ws.list_chat.as_deref() == Some(shown.as_str())
        && ws.rows_key.as_ref().is_some_and(|key| key.0 == shown);
    if let Some((fold_row, taken)) = fresh
        .then(|| fold::new_fold(&ws.rows, &rows))
        .flatten()
        .filter(|_| same_list)
        && let Row::Activity { start, .. } = fold_row
    {
        match fold::decide(fold::reader(&ws.list, &taken), still, false) {
            fold::Fold::Hold => {
                let turn = fold::turn_of(chat, start);
                let way = taken.iter().map(|&ix| ws.rows[ix]).collect();
                ws.held_fold = Some(fold::Held::new(&shown, turn, way));
                key.3 = Some(turn);
                rows = transcript_rows(chat, Some(turn));
            }
            fold::Fold::Instant => {}
            fold::Fold::Animate | fold::Fold::Fade => {
                let drawn = taken
                    .iter()
                    .filter(|&&ix| ws.list.bounds_for_item(ix).is_some())
                    .map(|&ix| ws.rows[ix])
                    .collect();
                ws.fold_motion = Some(fold::Motion::ended(&shown, start, drawn));
            }
        }
    }
    if fresh {
        ws.sent_rows = sent_rows(&rows, chat);
    }
    // A chat opened from a found message shows that message, not its end.
    let jump = ws
        .jump
        .as_ref()
        .filter(|(chat, _)| *chat == shown)
        .map(|(_, words)| {
            let words = words.to_lowercase();
            let says = |item: &Item| match item {
                Item::User { text, .. } | Item::Assistant { text, .. } => {
                    text.to_lowercase().contains(&words)
                }
                _ => false,
            };
            rows.iter().position(|row| match *row {
                Row::Item(index) => says(&chat.items[index]),
                Row::Activity { .. } | Row::Working => false,
            })
        });
    let changed_from = ws
        .chats
        .get_mut(&shown)
        .and_then(|chat| chat.take_changed());
    sync(ws, &shown, &rows, changed_from, fresh, cx);
    if let Some(at) = jump {
        ws.jump = None;
        if let Some(item_ix) = at {
            ws.list.scroll_to(ListOffset {
                item_ix,
                offset_in_item: px(0.),
            });
        }
    }
    // A chat opened again on an answer that came while it was away shows its line.
    if ws.away.reveal
        && let Some((chat, at)) = &ws.away.line
        && *chat == shown
    {
        ws.away.reveal = false;
        if let Some(item_ix) = rows.iter().position(|row| *row == Row::Item(*at)) {
            ws.list.scroll_to(ListOffset {
                item_ix,
                offset_in_item: px(0.),
            });
        }
    }
    ws.rows = rows;
    ws.rows_key = Some(key);
    ws.advance_fold(window, cx);
    div()
        .relative()
        .size_full()
        .child(
            list(
                ws.list.clone(),
                cx.processor(|ws, ix: usize, _window, cx| ws.transcript_row(ix, cx)),
            )
            .size_full(),
        )
        .child(warm::element(cx))
        .into_any_element()
}

/// The user's sent messages among `rows`: each one's row and its item.
fn sent_rows(rows: &[Row], chat: &Transcript) -> Vec<(usize, usize)> {
    rows.iter()
        .enumerate()
        .filter_map(|(row, entry)| match *entry {
            Row::Item(index) => matches!(
                chat.items[index],
                Item::User {
                    sequence: Some(_),
                    ..
                }
            )
            .then_some((row, index)),
            _ => None,
        })
        .collect()
}

/// `sent` while it was built from the chat shown now, and nothing otherwise. The rows
/// are built only when a chat's transcript is drawn, so over a new chat or one still
/// being opened they are still those of the chat shown before.
fn sent_of<'a>(
    sent: &'a [(usize, usize)],
    built_from: Option<&str>,
    shown: Option<&str>,
) -> &'a [(usize, usize)] {
    match shown {
        Some(shown) if built_from == Some(shown) => sent,
        _ => &[],
    }
}

impl Workspace {
    /// The shown chat's sent messages, by transcript row and item, for the navigator.
    pub fn sent_messages(&self) -> &[(usize, usize)] {
        let built_from = self.rows_key.as_ref().map(|(chat, ..)| chat.as_str());
        sent_of(&self.sent_rows, built_from, self.shown.as_deref())
    }

    /// Whether the transcript's list holds the shown chat's rows, not those of a chat
    /// shown before.
    pub fn list_is_shown_chat(&self) -> bool {
        self.shown.is_some() && self.list_chat == self.shown
    }
}

/// The rows of `chat`; the way of turn `held` stays open as it was drawn while it ran.
fn transcript_rows(chat: &Transcript, held: Option<usize>) -> Vec<Row> {
    let mut rows = Vec::new();
    let mut start = 0;
    for (turn, end) in chat
        .activity_boundaries
        .iter()
        .copied()
        .chain(std::iter::once(chat.items.len()))
        .enumerate()
    {
        let first_row = rows.len();
        let held = held == Some(turn);
        let finished = !held && matches!(chat.span(turn), Some((_, Some(_))));
        // A finished turn's pictures shown by a tool travel with its final answer
        // (`completed_answer`), so the fold over the steps that showed them hides none.
        let answered = finished && final_answer(&chat.items[start..end]).is_some();
        let mut group = start;
        for index in start..end {
            let item = &chat.items[index];
            let visible = match item {
                // A picture the model took to see stays in the right column.
                Item::Image { aside: true, .. } => false,
                Item::Image {
                    call_id: Some(_), ..
                } if answered => false,
                Item::Assistant { text, .. } => !text.trim().is_empty(),
                Item::User { sequence, .. } => sequence.is_some(),
                Item::Tool(_) | Item::Agent { .. } => false,
                _ => true,
            };
            if visible {
                // Reasoning was recorded together with the public text, but it belongs
                // above it. Only the reasoning is drawn in the activity disclosure.
                let through = index + usize::from(primary_activity(item));
                add_activity(&mut rows, &chat.items, group, through, answered);
                rows.push(Row::Item(index));
                group = index + 1;
            }
        }
        add_activity(&mut rows, &chat.items, group, end, answered);
        if answered {
            fold_to_answer(&mut rows, first_row, &chat.items);
        }
        // Elapsed time and spend describe the whole turn. Show them once.
        if let Some(Row::Activity { span, spent, .. }) = rows[first_row..]
            .iter_mut()
            .rfind(|row| matches!(row, Row::Activity { .. }))
        {
            *span = chat
                .span(turn)
                .map(|(began, ended)| (began, ended.filter(|_| !held)));
            *spent = chat.boundary_spend.get(turn).copied().flatten();
        }
        start = end;
    }
    // The group the turn works in, when nothing follows it, says what the turn does on
    // its own heading, as one line. Before any step, after an answer's text, and for
    // agents that work on after the chat's own turn, the working row stands alone.
    if chat.work(dusk_protocol::system::now_ms()).is_some() {
        match rows.last_mut() {
            Some(Row::Activity {
                end, span, live, ..
            }) if chat.working
                && *end == chat.items.len()
                && !matches!(span, Some((_, Some(_)))) =>
            {
                *live = true
            }
            _ => rows.push(Row::Working),
        }
    }
    rows
}

/// Folds a finished turn's way to its final answer, the last row of the turn's own words,
/// into one row before it: every group of steps and every word said before, from the
/// first of them. What the fold does not draw (the user's message, cards, notices, errors)
/// stays in sight above it. A turn that went on working after its last words, or did
/// nothing before them, is left as it is.
fn fold_to_answer(rows: &mut Vec<Row>, turn: usize, items: &[Item]) {
    let said = |row: &Row| matches!(*row, Row::Item(index) if matches!(items[index], Item::Assistant { .. }));
    let Some(answer) = rows[turn..].iter().rposition(said).map(|at| turn + at) else {
        return;
    };
    if rows[answer + 1..]
        .iter()
        .any(|row| matches!(row, Row::Activity { .. }))
    {
        return;
    }
    let Some(start) = rows[turn..answer].iter().find_map(|row| match *row {
        Row::Activity { start, .. } => Some(start),
        Row::Item(index) if matches!(items[index], Item::Assistant { .. }) => Some(index),
        _ => None,
    }) else {
        return;
    };
    let Row::Item(at) = rows[answer] else {
        return;
    };
    let kept: Vec<Row> = rows
        .drain(turn..answer)
        .filter(|row| matches!(*row, Row::Item(index) if !folded(&items[index])))
        .collect();
    let fold = Row::Activity {
        start,
        // The answer's own thinking is the last of the way to it.
        end: at + usize::from(primary_activity(&items[at])),
        span: None,
        spent: None,
        live: false,
        turn: true,
    };
    rows.splice(turn..turn, kept.into_iter().chain(std::iter::once(fold)));
}

/// Whether the fold of a turn draws the item, so it is not a row of its own beside it.
fn folded(item: &Item) -> bool {
    matches!(
        item,
        Item::Assistant { .. } | Item::Agent { .. } | Item::User { sequence: None, .. }
    )
}

/// The turn's final answer among its `items`: its last words.
pub(crate) fn final_answer(items: &[Item]) -> Option<usize> {
    items
        .iter()
        .rposition(|item| matches!(item, Item::Assistant { text, .. } if !text.trim().is_empty()))
}

/// The items of the finished turn whose final answer is item `at`, else none.
pub(crate) fn completed_answer(chat: &Transcript, at: usize) -> Option<&[Item]> {
    let turn = chat.activity_boundaries.partition_point(|&end| end <= at);
    if !matches!(chat.span(turn), Some((_, Some(_)))) {
        return None;
    }
    let start = turn
        .checked_sub(1)
        .map_or(0, |previous| chat.activity_boundaries[previous]);
    let end = chat
        .activity_boundaries
        .get(turn)
        .copied()
        .unwrap_or(chat.items.len());
    let items = &chat.items[start..end];
    (final_answer(items)? + start == at).then_some(items)
}

/// The pictures a tool showed in `items`, each once, in order: what a finished turn's
/// final answer carries under its words.
pub(crate) fn shown_pictures(items: &[Item]) -> Vec<&dusk_protocol::tools::Card> {
    let mut seen = std::collections::HashSet::new();
    items
        .iter()
        .filter_map(|item| match item {
            Item::Image {
                card,
                call_id: Some(_),
                aside: false,
            } => Some(card),
            _ => None,
        })
        .filter(|card| seen.insert(card.id.clone()))
        .collect()
}

/// The rows of `items[start..end]`, which hold no visible item: one group when a step or
/// a thought is among them, else each item alone. `answered`: pictures a tool showed go
/// with the turn's final answer instead.
fn add_activity(rows: &mut Vec<Row>, items: &[Item], start: usize, end: usize, answered: bool) {
    let group = &items[start..end];
    if group.iter().any(primary_activity) {
        rows.push(Row::Activity {
            start,
            end,
            span: None,
            spent: None,
            live: false,
            turn: false,
        });
    } else {
        for (offset, item) in group.iter().enumerate() {
            let shown_by_tool = matches!(
                item,
                Item::Image {
                    call_id: Some(_),
                    ..
                }
            );
            if !matches!(
                item,
                Item::Assistant { .. } | Item::Image { aside: true, .. }
            ) && !(answered && shown_by_tool)
            {
                rows.push(Row::Item(start + offset));
            }
        }
    }
}

/// Tells the list what changed: a new chat is measured anew; rows that came or changed
/// at the end, where streaming text grows, are measured again.
fn sync(
    ws: &mut Workspace,
    shown: &str,
    rows: &[Row],
    changed_from: Option<usize>,
    fresh: bool,
    cx: &mut App,
) {
    if ws.list_chat.as_deref() != Some(shown) {
        ws.list_chat = Some(shown.to_owned());
        ws.texts = Texts::default();
        // Keys shown in a chat are hidden again once another is opened.
        crate::pages::chat::keys::forget(cx);
        ws.list.reset(rows.len());
        ws.list.set_follow_mode(FollowMode::Tail);
        ws.fold_motion = None;
        ws.held_fold = None;
        return;
    }
    // Rows kept from the last frame are the rows the list has.
    let previous = if fresh { ws.rows.as_slice() } else { rows };
    // Rows only added at the end leave the ones above as they were drawn; any other
    // change, as going back to a message, may put other words under the same row.
    if !rows.starts_with(&previous[..previous.len().saturating_sub(1)]) {
        ws.warm = Warm::default();
    }
    sync_list(
        &ws.list,
        previous,
        rows,
        changed_from,
        &mut ws.measure_again,
    );
}

pub(crate) fn sync_list(
    list: &ListState,
    previous: &[Row],
    rows: &[Row],
    changed_from: Option<usize>,
    measure_again: &mut bool,
) {
    // Measuring a row again sends a reader inside it back to its top, which a long last
    // answer shows as a chat that cannot be scrolled down: remember where they are.
    let reading = (!list.is_following_tail()).then(|| list.logical_scroll_top());
    let old = list.item_count();
    let same = old.min(rows.len());
    let changed = previous.iter().zip(rows).position(|(a, b)| a != b);
    let structural = previous
        .iter()
        .zip(rows)
        .position(|(a, b)| match (*a, *b) {
            (Row::Item(a), Row::Item(b)) => a != b,
            (Row::Activity { start: a, .. }, Row::Activity { start: b, .. }) => a != b,
            (Row::Working, Row::Working) => false,
            _ => true,
        })
        .or_else(|| (old != rows.len()).then_some(same));
    let content = changed_from.and_then(|index| {
        rows.iter().position(|row| match *row {
            Row::Item(at) => at >= index,
            Row::Activity { end, .. } => end > index,
            Row::Working => false,
        })
    });
    let content = if std::mem::take(measure_again) {
        Some(0)
    } else {
        changed.into_iter().chain(content).min()
    };
    let Some(first) = structural else {
        // Keep measured height hints and the absolute anchor while a row grows.
        // Timers and unrelated status updates leave every measurement intact.
        if let Some(first) = content {
            list.remeasure_items(first..rows.len());
        }
        return;
    };
    list.splice(first..old, rows.len() - first);
    if let Some(content) = content.filter(|content| *content < first) {
        list.remeasure_items(content..first);
    }
    // As activity groups grow, keep the reader anchored to the same content.
    if let Some(top) = reading.filter(|top| top.item_ix >= first)
        && let Some(was) = previous.get(top.item_ix)
        && let Some(item_ix) = find(rows, was)
    {
        let same_kind = std::mem::discriminant(was) == std::mem::discriminant(&rows[item_ix]);
        list.scroll_to(ListOffset {
            item_ix,
            offset_in_item: if same_kind {
                top.offset_in_item
            } else {
                px(0.)
            },
        });
    }
}

/// Where `rows` now shows what `was` showed: the same item, else the fold that took it in.
fn find(rows: &[Row], was: &Row) -> Option<usize> {
    let item = match *was {
        Row::Item(index) | Row::Activity { start: index, .. } => index,
        Row::Working => return rows.iter().position(|row| *row == Row::Working),
    };
    let exact = |row: &Row| match (*was, *row) {
        (Row::Item(_), Row::Item(index)) => index == item,
        (Row::Activity { .. }, Row::Activity { start, .. }) => start == item,
        _ => false,
    };
    rows.iter().position(exact).or_else(|| {
        rows.iter().position(
            |row| matches!(*row, Row::Activity { start, end, .. } if (start..end).contains(&item)),
        )
    })
}

fn primary_activity(item: &Item) -> bool {
    match item {
        Item::Tool(_) => true,
        Item::Assistant { reasoning, .. } => !reasoning.trim().is_empty(),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use dusk_protocol::{
        model::{ModelEvent, ToolCall},
        thread::{Block, Message, MessageRole, SHOW_TOOL, ThreadEvent, ToolState},
        tools::ToolResult,
    };

    use super::{Item, Row, Transcript, find, sent_of, sent_rows, sync_list, transcript_rows};
    use gpui_kit::{FollowMode, ListAlignment, ListOffset, ListState, px};

    fn call(id: &str) -> ToolCall {
        ToolCall {
            id: id.into(),
            name: "read_file".into(),
            arguments: serde_json::json!({ "path": id }),
        }
    }

    fn layout(chat: &Transcript) -> Vec<(usize, usize)> {
        transcript_rows(chat, None)
            .iter()
            .filter_map(|row| match *row {
                Row::Activity { start, end, .. } => Some((start, end)),
                Row::Item(index) => Some((index, index)),
                Row::Working => None,
            })
            .collect()
    }

    #[test]
    fn public_text_stays_between_activity_groups_as_the_turn_streams() {
        let mut chat = Transcript::default();
        chat.working = true;
        chat.apply(ThreadEvent::ToolStarted(call("a")));
        chat.apply(ThreadEvent::Model(ModelEvent::Reasoning("think".into())));
        chat.apply(ThreadEvent::Model(ModelEvent::Text("intermediate".into())));
        assert_eq!(layout(&chat), [(0, 2), (1, 1)]);

        chat.apply(ThreadEvent::ToolStarted(call("b")));
        assert_eq!(layout(&chat), [(0, 2), (1, 1), (2, 3)]);

        chat.apply(ThreadEvent::Model(ModelEvent::Text("final".into())));
        chat.apply(ThreadEvent::Idle);
        assert_eq!(layout(&chat), [(0, 2), (1, 1), (2, 3), (3, 3)]);
    }

    #[test]
    fn the_live_group_is_the_working_row_and_earlier_ones_are_not() {
        let mut chat = Transcript::default();
        chat.working = true;
        let tail = |chat: &Transcript| {
            transcript_rows(chat, None)
                .iter()
                .rev()
                .take(2)
                .map(|row| match *row {
                    Row::Activity { live, .. } => {
                        if live {
                            "live"
                        } else {
                            "group"
                        }
                    }
                    Row::Item(_) => "item",
                    Row::Working => "working",
                })
                .collect::<Vec<_>>()
        };
        // Before any step there is no group: the working row stands alone.
        assert_eq!(tail(&chat), ["working"]);
        chat.apply(ThreadEvent::ToolStarted(call("a")));
        assert_eq!(tail(&chat), ["live"]);
        // Text after the group: the group is earlier, the working row comes back.
        chat.apply(ThreadEvent::Model(ModelEvent::Text("intermediate".into())));
        assert_eq!(tail(&chat), ["working", "item"]);
        chat.apply(ThreadEvent::ToolStarted(call("b")));
        assert_eq!(tail(&chat), ["live", "item"]);
        chat.apply(ThreadEvent::Idle);
        assert_eq!(tail(&chat), ["group", "item"]);
    }

    /// The owner's case: the model says a line, then writes a file for minutes. The call
    /// being written is a step of the group that unfolds, and the live line says its
    /// kind, never the description the model gave it.
    #[test]
    fn a_file_being_written_has_its_row_and_the_line_says_editing() {
        let mut chat = Transcript::default();
        chat.working = true;
        chat.apply(ThreadEvent::Model(ModelEvent::Text(
            "Writing the file:".into(),
        )));
        chat.apply(ThreadEvent::Model(ModelEvent::ToolCall {
            index: 0,
            id: "w".into(),
            name: "write_file".into(),
        }));
        chat.apply(ThreadEvent::Model(ModelEvent::ToolArguments {
            index: 0,
            fragment: r#"{"description":"Write 3D city driving game HTML","path":"game.html","content":"<html>"#
                .into(),
        }));
        let rows = transcript_rows(&chat, None);
        let Some(Row::Activity {
            start,
            end,
            live: true,
            ..
        }) = rows.last()
        else {
            panic!("the live line is the heading of the group the step is in");
        };
        assert!(chat.items[*start..*end].iter().any(
            |item| matches!(item, Item::Tool(tool) if tool.call_id == "w" && tool.description.is_none())
        ));
    }

    #[test]
    fn a_finished_turn_folds_its_way_into_one_timed_line_above_its_answer() {
        let answer_to = |id: &str| Message {
            tool_call_id: Some(id.into()),
            ..message(MessageRole::Tool, "ok", Vec::new())
        };
        let chat = Transcript::from_history(&[
            message(MessageRole::User, "go", Vec::new()),
            message(MessageRole::Assistant, "", vec![call("a")]),
            answer_to("a"),
            message(MessageRole::Assistant, "Now the rest.", vec![call("b")]),
            answer_to("b"),
            message(MessageRole::Assistant, "Done.", Vec::new()),
            // A turn that ends on a step keeps its groups.
            message(MessageRole::User, "again", Vec::new()),
            message(MessageRole::Assistant, "Looking.", vec![call("c")]),
            answer_to("c"),
        ]);
        let rows = transcript_rows(&chat, None);
        let [
            Row::Item(asked),
            Row::Activity {
                start,
                end,
                span: Some((_, Some(_))),
                turn: true,
                ..
            },
            Row::Item(answer),
            Row::Item(again),
            Row::Item(looking),
            Row::Activity { turn: false, .. },
        ] = rows.as_slice()
        else {
            panic!("one fold, then the answer: {:?}", layout(&chat));
        };
        assert!(matches!(&chat.items[*asked], Item::User { text, .. } if text == "go"));
        assert!(matches!(&chat.items[*answer], Item::Assistant { text, .. } if text == "Done."));
        // The fold holds every step and the words said on the way, in order.
        let said = chat.items[*start..*end]
            .iter()
            .any(|item| matches!(item, Item::Assistant { text, .. } if text == "Now the rest."));
        assert!(said && *end <= *answer);
        assert!(matches!(&chat.items[*again], Item::User { text, .. } if text == "again"));
        assert!(
            matches!(&chat.items[*looking], Item::Assistant { text, .. } if text == "Looking.")
        );
    }

    #[test]
    fn a_turn_under_way_or_with_nothing_before_its_answer_does_not_fold() {
        let mut chat = Transcript::default();
        chat.working = true;
        chat.apply(ThreadEvent::ToolStarted(call("a")));
        chat.apply(ThreadEvent::Model(ModelEvent::Text("final".into())));
        assert!(
            !transcript_rows(&chat, None)
                .iter()
                .any(|row| matches!(row, Row::Activity { turn: true, .. })),
            "nothing folds while the turn works"
        );
        let plain = Transcript::from_history(&[
            message(MessageRole::User, "hi", Vec::new()),
            message(MessageRole::Assistant, "Hello.", Vec::new()),
        ]);
        assert_eq!(layout(&plain), [(0, 0), (1, 1)]);
    }

    #[test]
    fn pictures_a_tool_showed_travel_with_the_finished_answer_once() {
        let show = |id: &str| ToolCall {
            name: "display_image".into(),
            ..call(id)
        };
        let shown = |id: &str, card: &str| Message {
            tool_call_id: Some(id.into()),
            artifacts: vec![dusk_protocol::tools::Card {
                id: card.into(),
                ..Default::default()
            }],
            ..message(MessageRole::Tool, "shown", Vec::new())
        };
        let images = Transcript::from_history(&[
            message(MessageRole::User, "show it", Vec::new()),
            message(MessageRole::Assistant, "", vec![show("one")]),
            shown("one", "photo"),
            message(MessageRole::Assistant, "", vec![show("two")]),
            shown("two", "photo"),
            message(MessageRole::Assistant, "", vec![show("three")]),
            shown("three", "chart"),
            message(MessageRole::Assistant, "Here they are.", Vec::new()),
        ]);
        let answer = images
            .items
            .iter()
            .position(
                |item| matches!(item, Item::Assistant { text, .. } if text == "Here they are."),
            )
            .unwrap();
        let carried = super::shown_pictures(super::completed_answer(&images, answer).unwrap());
        let ids: Vec<&str> = carried.iter().map(|card| card.id.as_str()).collect();
        assert_eq!(ids, ["photo", "chart"]);
        // Only the answer draws them, and only the turn's final answer carries them.
        assert!(!transcript_rows(&images, None).iter().any(|row| matches!(row, Row::Item(index) if matches!(images.items[*index], Item::Image { .. }))));
        assert!(super::completed_answer(&images, 0).is_none());
    }

    #[test]
    fn a_described_step_keeps_its_row_in_the_group_that_unfolds() {
        let described = |id: &str| ToolCall {
            id: id.into(),
            name: "run_command".into(),
            arguments: serde_json::json!({
                "command": "cargo test",
                "description": "Run the cache tests with their output",
            }),
        };
        let mut chat = Transcript::default();
        chat.working = true;
        chat.apply(ThreadEvent::Model(ModelEvent::Reasoning(
            "**Tracing the cache**\n\nLet me look.".into(),
        )));
        chat.apply(ThreadEvent::ToolStarted(described("a")));
        // While it runs: one group that unfolds, holding the thought and the step; its
        // heading is the live line (`working_row` tests what that says).
        let live = [Row::Activity {
            start: 0,
            end: chat.items.len(),
            span: None,
            spent: None,
            live: true,
            turn: false,
        }];
        assert!(transcript_rows(&chat, None) == live);
        let steps = |chat: &Transcript| {
            chat.items
                .iter()
                .filter_map(|item| match item {
                    Item::Tool(tool) => Some((tool.call_id.clone(), tool.description.clone())),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let said = Some("Run the cache tests with their output".to_owned());
        assert_eq!(steps(&chat), [("a".to_owned(), said.clone())]);
        // After the turn: the same group, no longer live, the step still in it.
        chat.apply(ThreadEvent::ToolFinished {
            call_id: "a".into(),
            result: dusk_protocol::tools::ToolResult::text("ok".into()),
        });
        chat.apply(ThreadEvent::Idle);
        assert!(matches!(
            transcript_rows(&chat, None).as_slice(),
            [Row::Activity {
                start: 0,
                live: false,
                ..
            }]
        ));
        assert_eq!(steps(&chat), [("a".to_owned(), said)]);
    }

    #[test]
    fn one_retry_row_is_replaced_and_goes_when_the_call_answers() {
        let retrying = |attempt| ThreadEvent::Retrying {
            attempt,
            error: "timeout".into(),
            kind: dusk_protocol::model::ProviderErrorKind::Overloaded,
            wait_ms: 1000,
            max_attempts: Some(3),
        };
        let mut chat = Transcript::default();
        chat.working = true;
        chat.apply(ThreadEvent::ToolStarted(call("a")));
        chat.apply(ThreadEvent::ToolFinished {
            call_id: "a".into(),
            result: ToolResult::text("done".into()),
        });
        chat.apply(retrying(1));
        chat.apply(retrying(2));

        // No notice per attempt; the one row holds the newest.
        assert_eq!(layout(&chat), [(0, 1)]);
        let held = chat.work(dusk_protocol::system::now_ms()).unwrap();
        assert_eq!(held.kind, dusk_protocol::thread::WorkKind::Held);
        assert!(
            held.label
                .starts_with("Provider overloaded: timeout; trying again, attempt 3 of 3"),
            "{}",
            held.label
        );

        chat.apply(ThreadEvent::Model(ModelEvent::Text("hi".into())));
        let after = chat.work(dusk_protocol::system::now_ms()).unwrap();
        assert_ne!(after.kind, dusk_protocol::thread::WorkKind::Held);
    }

    #[test]
    fn reopened_turn_keeps_public_text_outside_disclosures() {
        let message = |sequence: u64, content: &str, reasoning: Option<&str>, tool_calls| Message {
            message_id: sequence.to_string(),
            thread_id: "thread".into(),
            sequence,
            role: MessageRole::Assistant,
            content: content.into(),
            reasoning: reasoning.map(str::to_owned),
            tool_calls,
            tool_call_id: None,
            artifacts: Vec::new(),
            from_thread_id: None,
            from_job_id: None,
            content_tokens: 0,
            tool_calls_tokens: 0,
            reasoning_tokens: 0,
            created_at: 0,
        };
        let chat = Transcript::from_history(&[
            message(1_u64, "", None, vec![call("a")]),
            message(2, "intermediate", Some("think"), vec![call("b")]),
            message(3, "final", None, Vec::new()),
        ]);
        assert_eq!(layout(&chat), [(0, 2), (1, 1), (2, 3), (3, 3)]);
    }

    #[test]
    fn scroll_anchor_prefers_public_text_to_its_reasoning() {
        let rows = [
            Row::Activity {
                start: 0,
                end: 1,
                span: None,
                spent: None,
                live: false,
                turn: false,
            },
            Row::Item(0),
        ];
        assert_eq!(find(&rows, &Row::Item(0)), Some(1));
    }
    #[test]
    fn repeated_frames_and_streaming_preserve_the_readers_offset() {
        let list = ListState::new(2, ListAlignment::Top, px(800.));
        let rows = [Row::Item(0), Row::Item(1)];
        list.set_follow_mode(FollowMode::Tail);
        list.scroll_to(ListOffset {
            item_ix: 1,
            offset_in_item: px(350.),
        });
        for changed in [None, None, Some(1), None] {
            sync_list(&list, &rows, &rows, changed, &mut false);
            let top = list.logical_scroll_top();
            assert_eq!(top.item_ix, 1);
            assert_eq!(top.offset_in_item, px(350.));
            assert!(!list.is_following_tail());
        }
        list.set_follow_mode(FollowMode::Tail);
        sync_list(&list, &rows, &rows, Some(1), &mut false);
        assert!(list.is_following_tail());
    }

    #[test]
    fn job_results_are_visible_beside_activity() {
        let mut chat = Transcript::default();
        chat.apply(ThreadEvent::ToolStarted(call("a")));
        let message = message(MessageRole::Job, "legacy output", Vec::new());
        chat.apply(ThreadEvent::FromJob(message));
        assert!(matches!(&chat.items[1], Item::Job(result) if result.output == "legacy output"));
        assert_eq!(layout(&chat), [(0, 1), (1, 1)]);
    }
    fn message(role: MessageRole, content: &str, tool_calls: Vec<ToolCall>) -> Message {
        Message {
            message_id: "1".into(),
            thread_id: "thread".into(),
            sequence: 1,
            role,
            content: content.into(),
            reasoning: None,
            tool_calls,
            tool_call_id: None,
            artifacts: Vec::new(),
            from_thread_id: None,
            from_job_id: None,
            content_tokens: 0,
            tool_calls_tokens: 0,
            reasoning_tokens: 0,
            created_at: 0,
        }
    }

    #[test]
    fn answers_use_the_same_question_data_live_and_after_reopening() {
        let question = dusk_protocol::tools::Question {
            question: "Which?".into(),
            options: vec!["First".into(), "Second".into()],
            multiple: false,
        };
        let call = ToolCall {
            id: "q".into(),
            name: "ask_user".into(),
            arguments: serde_json::to_value(&question).unwrap(),
        };
        let answer = message(
            MessageRole::User,
            &question.answer(&[1], "my note"),
            Vec::new(),
        );
        let history = Transcript::from_history(&[
            message(MessageRole::Assistant, "", vec![call.clone()]),
            answer.clone(),
        ]);
        let mut live = Transcript::default();
        live.apply(ThreadEvent::ToolStarted(call));
        live.apply(ThreadEvent::UserMessage(answer));
        let answered = |chat: &Transcript| {
            chat.items.iter().find_map(|item| match item {
                Item::User { answered, .. } => Some(answered.clone()),
                _ => None,
            })
        };
        assert_eq!(answered(&live), answered(&history));
        let answers = answered(&live).unwrap_or_default();
        assert_eq!(
            answers[0].options,
            [("First".into(), false), ("Second".into(), true)]
        );
        assert_eq!(answers[0].own, "my note");
        let plain = Transcript::from_history(&[message(
            MessageRole::User,
            "QUESTION: Which?\nANSWER: Second",
            Vec::new(),
        )]);
        assert_eq!(answered(&plain), Some(Vec::new()));
    }

    fn show(id: &str, arguments: serde_json::Value) -> ToolCall {
        ToolCall {
            id: id.into(),
            name: SHOW_TOOL.into(),
            arguments,
        }
    }

    fn flow() -> serde_json::Value {
        serde_json::json!({ "flow": { "layers": [
            { "title": "Parse", "cards": [{ "title": "lexer", "line": "tokens" }] },
            { "title": "Check", "emphasis": true },
        ] } })
    }

    fn blocks(chat: &Transcript) -> Vec<&Block> {
        chat.items
            .iter()
            .filter_map(|item| match item {
                Item::Block(block) => Some(block),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_shown_block_takes_the_place_of_its_step_in_order() {
        let block: Block = serde_json::from_value(flow()).unwrap();
        let mut chat = Transcript::default();
        chat.apply(ThreadEvent::ToolStarted(call("a")));
        chat.apply(ThreadEvent::ToolStarted(show("s", flow())));
        // Until its result comes it is a step like any other.
        assert!(matches!(&chat.items[1], Item::Tool(tool) if tool.call_id == "s"));
        chat.apply(ThreadEvent::ToolFinished {
            call_id: "s".into(),
            result: ToolResult::text(block.text()),
        });
        chat.apply(ThreadEvent::Model(ModelEvent::Text("after".into())));
        assert_eq!(chat.items.len(), 3);
        assert!(matches!(&chat.items[1], Item::Block(shown) if *shown == block));
        assert_eq!(layout(&chat), [(0, 1), (1, 1), (2, 2)]);
    }

    #[test]
    fn a_show_call_that_was_not_shown_stays_a_step() {
        let long = "x".repeat(100_000);
        let refused = [
            // Out of caps, unknown fields, not an object, and a heading of another kind.
            serde_json::json!({ "flow": { "layers": [{ "title": "only one" }] } }),
            serde_json::json!({ "flow": { "layers": [{ "title": long }, { "title": "b" }] } }),
            serde_json::json!({ "choices": { "labels": ["a", "b"], "style": "danger" } }),
            serde_json::json!("<button>Approve</button>"),
            serde_json::json!({ "checks": { "items": [{ "name": "t", "state": "passed" }] } }),
        ];
        for arguments in refused {
            let mut chat = Transcript::default();
            chat.apply(ThreadEvent::ToolStarted(show("s", arguments)));
            chat.apply(ThreadEvent::ToolFinished {
                call_id: "s".into(),
                result: ToolResult::text(format!("Flow:\n{long}")),
            });
            assert!(blocks(&chat).is_empty());
            assert!(matches!(&chat.items[0], Item::Tool(tool) if tool.call_id == "s"));
        }
        // A refused call answers with an error, not the block's heading.
        let mut chat = Transcript::default();
        chat.apply(ThreadEvent::ToolStarted(show("s", flow())));
        chat.apply(ThreadEvent::ToolFinished {
            call_id: "s".into(),
            result: ToolResult {
                is_error: true,
                ..ToolResult::text("show is switched off".into())
            },
        });
        assert!(blocks(&chat).is_empty());
        assert!(matches!(&chat.items[0], Item::Tool(tool) if tool.state == ToolState::Failed));
    }

    #[test]
    fn a_restored_chat_shows_the_same_blocks() {
        let block: Block = serde_json::from_value(flow()).unwrap();
        let mut live = Transcript::default();
        live.apply(ThreadEvent::Model(ModelEvent::Text("Here it is".into())));
        live.apply(ThreadEvent::ToolStarted(show("s", flow())));
        live.apply(ThreadEvent::ToolFinished {
            call_id: "s".into(),
            result: ToolResult::text(block.text()),
        });
        live.apply(ThreadEvent::Model(ModelEvent::Text("Done".into())));
        live.apply(ThreadEvent::Idle);

        let result = Message {
            tool_call_id: Some("s".into()),
            ..message(MessageRole::Tool, &block.text(), Vec::new())
        };
        let history = Transcript::from_history(&[
            message(
                MessageRole::Assistant,
                "Here it is",
                vec![show("s", flow())],
            ),
            result,
            message(MessageRole::Assistant, "Done", Vec::new()),
        ]);
        assert_eq!(blocks(&live), [&block]);
        assert_eq!(blocks(&history), blocks(&live));
        assert_eq!(layout(&history), layout(&live));
        assert_eq!(layout(&history), [(0, 0), (1, 1), (2, 2)]);
    }

    #[cfg(feature = "screenshot")]
    #[gpui_pre::test]
    fn measured_rows_keep_scroll_position_and_resume_tail(cx: &mut gpui_pre::TestAppContext) {
        use gpui::{
            AppContext, Context, IntoElement, Render, Styled, Window, div, list, point, size,
        };
        let cx = cx.add_empty_window();
        let list_state = ListState::new(2, ListAlignment::Top, px(0.));
        struct View {
            list: ListState,
            height: f32,
        }
        impl Render for View {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let height = self.height;
                list(self.list.clone(), move |_, _, _| {
                    div().h(px(height)).w_full().into_any_element()
                })
                .size_full()
            }
        }
        let view = cx.update(|_, cx| {
            cx.new(|_| View {
                list: list_state.clone(),
                height: 1600.,
            })
        });
        let draw = |cx: &mut gpui::VisualTestContext| {
            cx.draw(point(px(0.), px(0.)), size(px(300.), px(400.)), |_, _| {
                view.clone().into_any_element()
            });
        };
        let rows = [Row::Item(0), Row::Item(1)];
        list_state.set_follow_mode(FollowMode::Tail);
        draw(cx);
        list_state.scroll_to(ListOffset {
            item_ix: 1,
            offset_in_item: px(350.),
        });
        draw(cx);
        for _ in 0..5 {
            sync_list(&list_state, &rows, &rows, None, &mut false);
            draw(cx);
            assert_eq!(list_state.logical_scroll_top().offset_in_item, px(350.));
        }
        cx.update(|_, cx| {
            view.update(cx, |view, cx| {
                view.height = 1900.;
                cx.notify();
            })
        });
        sync_list(&list_state, &rows, &rows, Some(1), &mut false);
        draw(cx);
        assert_eq!(list_state.logical_scroll_top().item_ix, 1);
        assert_eq!(list_state.logical_scroll_top().offset_in_item, px(350.));
        assert!(!list_state.is_following_tail());
        list_state.set_follow_mode(FollowMode::Tail);
        draw(cx);
        assert!(list_state.is_following_tail());
        assert_eq!(list_state.logical_scroll_top().item_ix, 1);
        assert_eq!(list_state.logical_scroll_top().offset_in_item, px(1500.));
    }

    /// A row of wrapped content, read from inside while it grows, as a long output does
    /// in a subagent's chat. A list sized by its rows (`ListSizingBehavior::Infer`)
    /// measures them once more with no width, where nothing wraps: the short row looks
    /// read to its end and the list follows the tail again. Given its size, it stays.
    #[cfg(feature = "screenshot")]
    #[gpui_pre::test]
    fn a_reader_inside_a_wrapped_row_stays_while_it_is_measured_again(
        cx: &mut gpui_pre::TestAppContext,
    ) {
        use gpui::{
            AppContext, Context, IntoElement, ParentElement, Render, Styled, Window, div, list,
            point, size,
        };
        let cx = cx.add_empty_window();
        struct View {
            list: ListState,
            infer: bool,
        }
        impl Render for View {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                // Sixty squares of 100 in a width of 300: twenty lines, or one unwrapped.
                let rows = list(self.list.clone(), move |_, _, _| {
                    div()
                        .w_full()
                        .flex()
                        .flex_wrap()
                        .children((0..60).map(|_| div().size(px(100.))))
                        .into_any_element()
                });
                let rows = match self.infer {
                    true => rows
                        .with_sizing_behavior(gpui::ListSizingBehavior::Infer)
                        .flex_1()
                        .min_h_0(),
                    false => rows.size_full(),
                };
                div().size_full().flex().flex_col().child(rows)
            }
        }
        let rows = [Row::Item(0), Row::Item(1)];
        for infer in [false, true] {
            let list_state = ListState::new(2, ListAlignment::Top, px(0.));
            let view = cx.update(|_, cx| {
                cx.new(|_| View {
                    list: list_state.clone(),
                    infer,
                })
            });
            let draw = |cx: &mut gpui::VisualTestContext| {
                cx.draw(point(px(0.), px(0.)), size(px(300.), px(400.)), |_, _| {
                    view.clone().into_any_element()
                });
            };
            list_state.set_follow_mode(FollowMode::Tail);
            draw(cx);
            list_state.scroll_to(ListOffset {
                item_ix: 1,
                offset_in_item: px(1200.),
            });
            draw(cx);
            for _ in 0..3 {
                sync_list(&list_state, &rows, &rows, Some(1), &mut false);
                draw(cx);
            }
            // Should the list sized by its rows keep the place one day, this says so.
            assert_eq!(list_state.is_following_tail(), infer);
            let top = list_state.logical_scroll_top().offset_in_item;
            assert_eq!(top == px(1200.), !infer);
        }
    }

    #[test]
    fn sent_messages_belong_to_the_chat_they_were_built_from() {
        let chat = Transcript::from_history(&[
            message(MessageRole::User, "first", Vec::new()),
            message(MessageRole::Assistant, "answer", Vec::new()),
            message(MessageRole::User, "second", Vec::new()),
        ]);
        let sent = sent_rows(&transcript_rows(&chat, None), &chat);
        assert_eq!(sent.len(), 2);
        for &(_, item) in &sent {
            assert!(matches!(chat.items[item], Item::User { .. }));
        }

        assert_eq!(sent_of(&sent, Some("a"), Some("a")), sent.as_slice());
        // Another chat shown before its transcript was drawn, as one still being opened.
        assert!(sent_of(&sent, Some("a"), Some("b")).is_empty());
        // A new chat, which has no thread until its first message is sent.
        assert!(sent_of(&sent, Some("a"), None).is_empty());
        assert!(sent_of(&sent, None, None).is_empty());
    }
}
