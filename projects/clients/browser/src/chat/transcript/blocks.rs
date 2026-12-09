//! The transcript: the items of a chat, with runs of tool steps folded into one line.
//!
//! The list is drawn in pieces that each follow only what they show. Which blocks there
//! are follows the chat's shape, which a streamed piece of text does not change; each item
//! follows its own revision. So a token redraws its answer alone, and a fold the reader
//! opened stays open while the turn under it goes on.

use super::{file_diff::FileChanges, skill_change::SkillChanges, working::Working};
use crate::chat::data::{ChatData, Item};
use crate::chat::{
    composer::voice,
    keys::{KeyedText, masked},
    markdown::Markdown,
    shown::ShownBlock,
};
use crate::{
    state::{Chat, View, state},
    ui::{Fold, Icon, IconName},
};
use dusk_protocol::thread::{ChatLog, GoalVerdict, Tool, ToolState, labelled};
use dusk_protocol::tools::Card;
use leptos::{html, prelude::*};
use std::collections::HashMap;
use std::sync::LazyLock;
use wasm_bindgen::JsCast;

/// The chat a transcript draws: one of the page's chats, or the chat of a subagent of it.
#[derive(Clone, Copy)]
pub struct Source {
    chat: Chat,
    agent: Option<StoredValue<String>>,
}

/// What a subagent's chat is before its first event.
static EMPTY: LazyLock<ChatLog> = LazyLock::new(ChatLog::default);

impl Source {
    pub fn of(chat: Chat) -> Self {
        Self { chat, agent: None }
    }

    pub fn subagent(chat: Chat, thread_id: String) -> Self {
        Self {
            chat,
            agent: Some(StoredValue::new(thread_id)),
        }
    }

    pub fn chat(self) -> Chat {
        self.chat
    }

    fn pick<R>(self, data: &ChatData, f: impl FnOnce(&ChatLog) -> R) -> R {
        match self.agent {
            None => f(&data.log),
            Some(agent) => agent.with_value(|id| f(data.agent_chats.get(id).unwrap_or(&EMPTY))),
        }
    }

    /// Reads the chat, following its changes but not streamed text.
    pub fn with<R>(self, f: impl FnOnce(&ChatLog) -> R) -> R {
        self.chat.with(|data| {
            if self.agent.is_some() {
                data.subagents.track();
            }
            self.pick(data, f)
        })
    }

    pub fn with_untracked<R>(self, f: impl FnOnce(&ChatLog) -> R) -> R {
        self.chat.with_untracked(|data| self.pick(data, f))
    }

    /// Follows streamed text as well as every other change.
    fn track_all(self) {
        self.chat
            .with(|data| data.track_streams(self.agent.is_some()));
    }

    /// Changes the chat and tells every view of it.
    pub fn update(self, f: impl FnOnce(&mut ChatLog)) {
        self.chat.update(|data| match self.agent {
            None => f(&mut data.log),
            Some(agent) => {
                agent.with_value(|id| f(data.agent_chats.entry(id.clone()).or_default()))
            }
        });
    }
}

/// What of an item a block draws: all of it, an answer's words without its thinking, or
/// its thinking alone, folded with the steps of its turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Part {
    Whole,
    Said,
    Thought,
}

/// What the list draws: one item, a turn's final answer with the pictures its tools
/// showed, or what the agent did on its way to an answer, folded into one line. Items by
/// their ID.
#[derive(Clone, Debug, PartialEq)]
enum Block {
    One(u64, Part),
    /// The answer a finished turn ended on, and under it the pictures the agent showed
    /// with a tool on the way, once each.
    Final(u64, Part, Vec<u64>),
    Turn {
        /// The item the turn starts from, which names the fold.
        opener: u64,
        steps: Vec<(u64, Part)>,
        /// How long a finished turn worked; `None` while it goes on.
        took: Option<i64>,
        /// The turn ended on its answer: the fold is one line, "Worked for …", above it.
        settled: bool,
    },
}

/// What a block is: an item, the steps of a turn that runs or ended on its steps, or the
/// way of a turn that ended on its answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Kind {
    Item,
    Steps,
    Worked,
}

/// What tells one drawn block from another: its kind, and its item, or for a fold the
/// item its turn starts from. What a fold holds changes as its turn goes on, but its name
/// does not, so an open fold stays open; a turn that ends on its answer folds anew into
/// one closed line.
type BlockKey = (Kind, u64);

impl Block {
    fn key(&self) -> BlockKey {
        match self {
            Block::One(id, _) | Block::Final(id, _, _) => (Kind::Item, *id),
            Block::Turn {
                opener, settled, ..
            } => (if *settled { Kind::Worked } else { Kind::Steps }, *opener),
        }
    }
}

/// What opens a turn: the user's words or a job's result.
fn opens_turn(item: &Item) -> bool {
    matches!(item, Item::User { .. } | Item::Job(_))
}

/// What a finished turn folds away: all but its answer, the user's words, the blocks and
/// Workshop cards the agent showed, the runs it started, the goal's verdict on it,
/// notices and errors.
fn folds(item: &Item) -> bool {
    !matches!(
        item,
        Item::User { .. }
            | Item::Job(_)
            | Item::Block(_)
            | Item::Suggestion(_)
            | Item::Proposal { .. }
            | Item::Run(_)
            | Item::Goal(_)
            | Item::Notice(_)
            | Item::Error(_)
    )
}

/// A step on the agent's way: a tool, a subagent's report, or thinking with no words.
fn step(item: &Item) -> bool {
    matches!(item, Item::Tool(_) | Item::Agent { .. })
        || matches!(item, Item::Assistant { text, .. } if text.trim().is_empty())
}

/// A picture the agent showed with a tool, for the user to see.
fn shown_picture(item: &Item) -> bool {
    matches!(
        item,
        Item::Image {
            call_id: Some(_),
            aside: false,
            ..
        }
    )
}

/// When the turn whose items end before `end` ended: the boundary that closed it, else
/// its last item.
fn ended(chat: &ChatLog, end: usize) -> Option<i64> {
    chat.activity_boundaries
        .binary_search(&end)
        .ok()
        .and_then(|at| chat.boundary_times.get(at).copied())
        .or_else(|| chat.at(end.checked_sub(1)?))
}

/// The chat as blocks: each turn's way to its answer in one, the rest one by one.
#[cfg(test)]
fn blocks(chat: &ChatLog) -> Vec<Block> {
    blocks_holding(chat, None)
}

/// The chat as blocks; the turn opened by `held` is drawn as it was while it ran, its way
/// not yet folded, as the reader reads it.
fn blocks_holding(chat: &ChatLog, held: Option<u64>) -> Vec<Block> {
    let items = &chat.items;
    let mut blocks = Vec::new();
    let mut at = 0;
    while at < items.len() {
        blocks.push(Block::One(chat.id(at), Part::Whole));
        let end = items[at + 1..]
            .iter()
            .position(opens_turn)
            .map_or(items.len(), |offset| at + 1 + offset);
        let open = (end == items.len() && chat.working) || held == Some(chat.id(at));
        // The answer is the last thing said; while the turn goes on, everything is on
        // the way.
        let answer = (!open)
            .then(|| {
                (at + 1..end).rev().find(|&index| {
                    matches!(&items[index], Item::Assistant { text, .. } if !text.trim().is_empty())
                })
            })
            .flatten();
        let started = opens_turn(&items[at]).then(|| chat.at(at)).flatten();
        // A turn that ended on its answer, no step after it.
        let settled = answer.filter(|&index| !items[index + 1..end].iter().any(step));
        // The pictures its tools showed go under the answer, each once.
        let mut pictures = Vec::new();
        let mut cards: Vec<&str> = Vec::new();
        if settled.is_some() {
            for (index, item) in items.iter().enumerate().take(end).skip(at + 1) {
                if let Item::Image { card, .. } = item
                    && shown_picture(item)
                    && !cards.contains(&card.id.as_str())
                {
                    cards.push(&card.id);
                    pictures.push(chat.id(index));
                }
            }
        }
        // Those pictures are drawn there alone.
        let attached = |item: &Item| settled.is_some() && shown_picture(item);
        // While the turn goes on, what the agent says stays in sight and only its steps
        // fold; once it is over, all but the answer folds.
        let folds_now = |item: &Item| {
            if open {
                step(item)
            } else {
                folds(item) && !attached(item)
            }
        };
        let mut steps: Vec<(u64, Part)> = (at + 1..end)
            .filter(|&index| Some(index) != answer && folds_now(&items[index]))
            .map(|index| (chat.id(index), Part::Whole))
            .collect();
        // The answer's own thinking folds with the rest; the answer shows only what it says.
        let mut answer_part = Part::Whole;
        if let Some(index) = answer
            && let Item::Assistant { reasoning, .. } = &items[index]
            && !reasoning.trim().is_empty()
        {
            steps.push((chat.id(index), Part::Thought));
            answer_part = Part::Said;
        }
        let rows = |blocks: &mut Vec<Block>, from: usize, to: usize| {
            for (index, item) in items.iter().enumerate().take(to).skip(from) {
                if Some(index) == answer {
                    blocks.push(match settled {
                        Some(_) => Block::Final(chat.id(index), answer_part, pictures.clone()),
                        None => Block::One(chat.id(index), answer_part),
                    });
                } else if !folds_now(item) && !attached(item) {
                    blocks.push(Block::One(chat.id(index), Part::Whole));
                }
            }
        };
        match settled {
            // What the turn showed on its way stays in sight above one line that holds
            // the rest, then the answer and what came after it.
            Some(index) => {
                rows(&mut blocks, at + 1, index);
                if !steps.is_empty() {
                    let done = chat.answered_at(index).or_else(|| chat.at(index));
                    blocks.push(Block::Turn {
                        opener: chat.id(at),
                        steps,
                        took: done.zip(started).map(|(done, started)| done - started),
                        settled: true,
                    });
                }
                rows(&mut blocks, index, end);
            }
            None => {
                if !steps.is_empty() {
                    let took = (!open)
                        .then(|| ended(chat, end).zip(started))
                        .flatten()
                        .map(|(done, started)| done - started);
                    blocks.push(Block::Turn {
                        opener: chat.id(at),
                        steps,
                        took,
                        settled: false,
                    });
                }
                rows(&mut blocks, at + 1, end);
            }
        }
        at = end;
    }
    blocks
}

use dusk_protocol::thread::duration_words as duration;

#[component]
pub fn Transcript(
    source: Source,
    thread: Option<String>,
    /// Nothing here may be answered: a subagent's chat, which the user only reads.
    #[prop(optional)]
    read_only: bool,
) -> impl IntoView {
    let scroller = NodeRef::<html::Div>::new();
    // The blocks follow the chat's shape alone: streamed text leaves them be.
    let shape = Memo::new(move |_| source.with(|c| (c.shape(), c.working)));
    // The turn whose way the reader read when it ended, open until they leave it.
    let held = StoredValue::new(None::<u64>);
    let left = ArcTrigger::new();
    let folding = StoredValue::new_local(None::<Folding>);
    let all = Memo::new({
        let left = left.clone();
        move |before: Option<&Vec<Block>>| {
            shape.track();
            left.track();
            let mut now = source.with_untracked(|c| blocks_holding(c, held.get_value()));
            // A turn that ends on its answer folds its way into one line above it, read
            // here before the list is drawn anew: in motion at the end of the list, at
            // once out of sight, and not while the reader reads it.
            let Some((opener, answer, gone)) = before.and_then(|before| new_fold(before, &now))
            else {
                return now;
            };
            let Some(div) = scroller.get_untracked() else {
                return now;
            };
            let list: &web_sys::Element = div.unchecked_ref();
            let way = elements(list, &gone);
            match fold_way(
                near_end(list),
                in_sight(list, &way),
                reduced(),
                tall(list, &way, answer),
            ) {
                Way::Hold => {
                    held.set_value(Some(opener));
                    now = source.with_untracked(|c| blocks_holding(c, Some(opener)));
                }
                Way::Instant => hold_in_place(scroller, answer),
                Way::Animate => {
                    folding.set_value(ghost(list, &way, answer).map(|(from, nodes)| Folding {
                        opener,
                        answer,
                        from,
                        nodes,
                    }))
                }
            }
            now
        }
    });
    // A held way folds once the reader is at the end again or it is out of sight.
    let leave = move |_| {
        let Some(opener) = held.get_value() else {
            return;
        };
        let Some(div) = scroller.get_untracked() else {
            return;
        };
        let list: &web_sys::Element = div.unchecked_ref();
        let unheld = source.with_untracked(|c| blocks_holding(c, None));
        let gone = all
            .with_untracked(|now| new_fold(now, &unheld))
            .filter(|(at, ..)| *at == opener)
            .map(|(_, _, gone)| gone)
            .unwrap_or_default();
        if fold_way(
            near_end(list),
            in_sight(list, &elements(list, &gone)),
            true,
            false,
        ) != Way::Hold
        {
            held.set_value(None);
            left.notify();
        }
    };
    let index = Memo::new(move |_| {
        all.with(|all| {
            all.iter()
                .enumerate()
                .map(|(at, block)| (block.key(), at))
                .collect::<HashMap<_, _>>()
        })
    });
    let firsts = Memo::new(move |_| all.with(|all| all.iter().map(Block::key).collect::<Vec<_>>()));
    let chat = source.chat();
    let own = source.agent.is_none();
    let pending = move || {
        let pending = if own {
            chat.with(|c| c.pending.clone())
        } else {
            Vec::new()
        };
        pending
            .into_iter()
            .enumerate()
            .collect::<Vec<(usize, String)>>()
    };
    // Follow the end unless the reader scrolled up.
    Effect::new(move |_| {
        source.track_all();
        source.with(|c| (c.items.len(), c.working));
        let Some(div) = scroller.get_untracked() else {
            return;
        };
        if near_end(div.unchecked_ref()) {
            request_animation_frame(move || element_to_end(&scroller));
        }
    });
    let empty = move || source.with(|c| c.items.is_empty()) && pending().is_empty();
    let queued_thread = thread.clone();
    view! {
        <div class="transcript" node_ref=scroller on:scroll=leave>
            <Show when=empty>
                <div class="empty chat-empty"><h2>"What are we working on?"</h2><p>"Ask a question, explore your code, or start something new."</p></div>
            </Show>
            <For each=move || firsts.get() key=|key| *key let:key>
                <BlockView all index key source thread=thread.clone() read_only folding />
            </For>
            <For each=pending key=|(at, text)| (*at, text.clone()) let:pair>
                <div class="msg user queued">
                    <div class="bubble"><KeyedText text=pair.1 /></div>
                    <div class="muted">
                        "queued"
                        // The core gives back its newest: only that one can be edited.
                        {
                            let thread = queued_thread.clone();
                            let at = pair.0;
                            move || {
                                let newest = chat.with(|c| c.pending.len()) == at + 1;
                                let thread = thread.clone().filter(|_| newest && !read_only)?;
                                Some(view! {
                                    " · "
                                    <button
                                        class="link quiet"
                                        data-ui="chat.edit_unsent"
                                        title="Back into the composer; it is not sent"
                                        on:click=move |_| crate::chat::composer::message_box::take_back(thread.clone(), chat)
                                    >
                                        "Edit"
                                    </button>
                                })
                            }
                        }
                    </div>
                </div>
            </For>
            // Agents below the chat may work on after its own turn: the row stays for them.
            <Show when=move || source.with(|c| c.work(crate::chat::data::now_ms()).is_some())>
                <Working chat />
            </Show>
        </div>
    }
}

/// Whether the list is read at its end, which it then follows.
fn near_end(element: &web_sys::Element) -> bool {
    element.scroll_height() - element.scroll_top() - element.client_height() < 160
}

/// How a turn's way folds when it ends.
#[derive(Debug, PartialEq)]
enum Way {
    /// Its height runs to the line as it fades.
    Animate,
    /// At once: out of sight, too tall to watch run, or motion is asked to stand still.
    Instant,
    /// Not yet: the reader reads it.
    Hold,
}

/// How a way folds: `following` the list's end or not, the way `seen` or not, motion
/// `still` or not, `tall` (more than a list and a half) or not.
fn fold_way(following: bool, seen: bool, still: bool, tall: bool) -> Way {
    match (seen, following) {
        (false, _) => Way::Instant,
        (true, false) => Way::Hold,
        (true, true) if still || tall => Way::Instant,
        (true, true) => Way::Animate,
    }
}

/// The fold of a turn's way that `now` has and `before` had not: the turn's opener, its
/// answer, and the blocks of `before` the fold takes in.
fn new_fold(before: &[Block], now: &[Block]) -> Option<(u64, u64, Vec<BlockKey>)> {
    let (opener, answer) = now.windows(2).rev().find_map(|pair| match pair {
        [
            turn @ Block::Turn {
                settled: true,
                opener,
                ..
            },
            Block::Final(answer, ..),
        ] if !before.iter().any(|b| b.key() == turn.key()) => Some((*opener, *answer)),
        _ => None,
    })?;
    let from = before
        .iter()
        .position(|b| b.key() == (Kind::Item, opener))?;
    let to = before
        .iter()
        .position(|b| b.key() == (Kind::Item, answer))?;
    let kept: Vec<BlockKey> = now.iter().map(Block::key).collect();
    let gone = before[from + 1..to.max(from + 1)]
        .iter()
        .map(Block::key)
        .filter(|key| !kept.contains(key))
        .collect();
    Some((opener, answer, gone))
}

/// What a way's fold runs from: how tall the way stood, and copies of its blocks.
struct Folding {
    opener: u64,
    answer: u64,
    from: f64,
    nodes: Vec<web_sys::Node>,
}

/// The drawn blocks of `keys` in the list, in order.
fn elements(list: &web_sys::Element, keys: &[BlockKey]) -> Vec<web_sys::Element> {
    keys.iter()
        .filter_map(|(kind, id)| {
            let selector = match kind {
                Kind::Item => format!("[data-item=\"{id}\"]"),
                Kind::Steps => format!("[data-turn=\"{id}\"]"),
                Kind::Worked => return None,
            };
            list.query_selector(&selector).ok().flatten()
        })
        .collect()
}

/// Whether any of `way` is in sight in the list.
fn in_sight(list: &web_sys::Element, way: &[web_sys::Element]) -> bool {
    let view = list.get_bounding_client_rect();
    way.iter().any(|element| {
        let at = element.get_bounding_client_rect();
        at.bottom() > view.top() && at.top() < view.bottom()
    })
}

/// The answer `id` drawn in the list.
fn answer_of(list: &web_sys::Element, id: u64) -> Option<web_sys::Element> {
    list.query_selector(&format!("[data-item=\"{id}\"]"))
        .ok()
        .flatten()
}

/// From the top of the way to its answer, as it stands now.
fn way_height(list: &web_sys::Element, way: &[web_sys::Element], answer: u64) -> Option<f64> {
    let top = way.first()?.get_bounding_client_rect().top();
    Some(answer_of(list, answer)?.get_bounding_client_rect().top() - top)
}

/// A way more than a list and a half tall is not watched run.
fn tall(list: &web_sys::Element, way: &[web_sys::Element], answer: u64) -> bool {
    way_height(list, way, answer)
        .is_some_and(|height| height > 1.5 * f64::from(list.client_height()))
}

/// Whether the system asks for less motion.
fn reduced() -> bool {
    web_sys::window()
        .and_then(|window| {
            window
                .match_media("(prefers-reduced-motion: reduce)")
                .ok()
                .flatten()
        })
        .is_some_and(|query| query.matches())
}

/// How tall a way stands and copies of its blocks, taken before the fold replaces them.
fn ghost(
    list: &web_sys::Element,
    way: &[web_sys::Element],
    answer: u64,
) -> Option<(f64, Vec<web_sys::Node>)> {
    let from = way_height(list, way, answer)?;
    let nodes = way
        .iter()
        .filter_map(|element| element.clone_node_with_deep(true).ok())
        .collect();
    Some((from, nodes))
}

/// Keeps the answer `id` where the reader sees it while the list above it changes: its
/// place is read now, before the change is drawn, and the list scrolled by what it moved
/// once it is. A list that follows its end needs none, and an answer below the list's
/// bottom moves nothing in sight.
fn hold_in_place(scroller: NodeRef<html::Div>, id: u64) {
    let Some(div) = scroller.get_untracked() else {
        return;
    };
    let element: &web_sys::Element = div.unchecked_ref();
    if near_end(element) {
        return;
    }
    let Some(answer) = answer_of(element, id) else {
        return;
    };
    let top = answer.get_bounding_client_rect().top();
    if top > element.get_bounding_client_rect().bottom() {
        return;
    }
    request_animation_frame(move || {
        if let Some(div) = scroller.try_get_untracked().flatten() {
            let element: &web_sys::Element = div.unchecked_ref();
            let moved = answer.get_bounding_client_rect().top() - top;
            element.set_scroll_top(element.scroll_top() + moved.round() as i32);
        }
    });
}

/// A scroll asked for just before the chat on screen changed finds its list gone: it
/// does nothing then, rather than stop the page.
fn element_to_end(scroller: &NodeRef<html::Div>) {
    if let Some(div) = scroller.try_get_untracked().flatten() {
        let element: &web_sys::Element = div.unchecked_ref();
        element.set_scroll_top(element.scroll_height());
    }
}

#[component]
fn BlockView(
    all: Memo<Vec<Block>>,
    index: Memo<HashMap<BlockKey, usize>>,
    key: BlockKey,
    source: Source,
    thread: Option<String>,
    read_only: bool,
    folding: StoredValue<Option<Folding>, LocalStorage>,
) -> impl IntoView {
    let block = Memo::new(move |_| {
        let at = index.with(|index| index.get(&key).copied())?;
        all.with(|all| all.get(at).cloned())
    });
    match key {
        (Kind::Steps, opener) => view! { <TurnView block source opener /> }.into_any(),
        (Kind::Worked, opener) => view! { <WorkedView block source opener folding /> }.into_any(),
        (Kind::Item, id) => {
            let part = Signal::derive(move || match block.get() {
                Some(Block::One(_, part) | Block::Final(_, part, _)) => part,
                _ => Part::Whole,
            });
            let pictures = Memo::new(move |_| match block.get() {
                Some(Block::Final(_, _, pictures)) => pictures,
                _ => Vec::new(),
            });
            view! { <ItemView id part pictures source thread read_only /> }.into_any()
        }
    }
}

/// The revision of the item `id`, following streamed text: what an item's view redraws by.
fn revision(source: Source, id: u64) -> Memo<Option<u64>> {
    Memo::new(move |_| {
        source.track_all();
        source.with(|c| c.index_of(id).map(|at| c.revision(at)))
    })
}

/// The item `id` as it is now, read without following anything.
fn item_now(source: Source, id: u64) -> Option<Item> {
    source.with_untracked(|c| c.index_of(id).map(|at| c.items[at].clone()))
}

/// The words or the thinking of the answer `id`, following its revision.
fn answer_text(source: Source, id: u64, rev: Memo<Option<u64>>, said: bool) -> Signal<String> {
    Signal::derive(move || {
        rev.track();
        source.with_untracked(|c| match c.index_of(id).map(|at| &c.items[at]) {
            Some(Item::Assistant { text, reasoning }) => match said {
                true => text.clone(),
                false => reasoning.clone(),
            },
            _ => String::new(),
        })
    })
}

#[component]
fn ItemView(
    id: u64,
    part: Signal<Part>,
    pictures: Memo<Vec<u64>>,
    source: Source,
    thread: Option<String>,
    read_only: bool,
) -> impl IntoView {
    let rev = revision(source, id);
    // An answer is drawn once and its words follow; anything else is drawn again when
    // it changes, which is rare.
    let answer = Memo::new(move |_| {
        rev.track();
        source.with_untracked(|c| {
            c.index_of(id)
                .map(|at| matches!(c.items[at], Item::Assistant { .. }))
        })
    });
    let thread = StoredValue::new(thread);
    move || match answer.get() {
        Some(true) => {
            let thinking = Signal::derive(move || part.get() == Part::Whole);
            assistant_view(id, thinking, rev, pictures, source, thread.get_value()).into_any()
        }
        Some(false) => (move || {
            rev.track();
            item_now(source, id)
                .map(|item| item_view(id, item, source, thread.get_value(), read_only))
        })
        .into_any(),
        None => ().into_any(),
    }
}

fn item_view(
    id: u64,
    item: Item,
    source: Source,
    thread: Option<String>,
    read_only: bool,
) -> impl IntoView {
    let chat = source.chat();
    match item {
        Item::User { answered, .. } if !answered.is_empty() => view! {
            <div class="msg user"><div class="answered">
                {answered.into_iter().map(|answer| view! {
                    <div class="answered-row">
                        <div>{answer.question.clone()}</div>
                        {answer.lines().into_iter().map(|line| view! {
                            <div class="answered-text"><KeyedText text=line /></div>
                        }).collect_view()}
                    </div>
                }).collect_view()}
            </div></div>
        }
        .into_any(),
        Item::User { text, .. } => {
            let sent = sent(source, id);
            let fresh = RwSignal::new(());
            view! {
            <div class="msg user" on:mouseenter=move |_| fresh.set(())>
                <div class="bubble"><Fold text=user_text(&text)><KeyedText text=user_text(&text) /></Fold></div>
                <div class="msg-actions">
                    <Stamp time=sent fresh />
                    {fork_button(id, source, thread.clone())}
                </div>
            </div>
            }
            .into_any()
        }
        Item::Job(result) => {
            let title = result.title();
            let class = if result.failed() {
                "steps error"
            } else {
                "steps"
            };
            let output = result.output;
            view! { <details class=class><summary>{title}</summary><Fold text=output.clone()><pre class="tool-out"><KeyedText text=output /></pre></Fold></details> }.into_any()
        }
        Item::Agent { from, text, .. } => view! {
            <div class="msg agent">
                <div class="muted">{format!("From {from}")}</div>
                <Markdown text=text />
            </div>
        }
        .into_any(),
        // Drawn by `ItemView` with words that follow the stream.
        Item::Assistant { .. } | Item::Tool(_) | Item::Local(_) => ().into_any(),
        Item::Summary(text) => {
            view! { <div class="msg assistant"><Markdown text=text /></div> }.into_any()
        }
        Item::Block(block) => view! { <ShownBlock block id chat thread read_only /> }.into_any(),
        Item::Suggestion(card) => {
            view! { <crate::pages::customize::SuggestedCard card /> }.into_any()
        }
        Item::Proposal { proposal, state } => {
            view! { <ProposalCard proposal settled=state thread read_only /> }.into_any()
        }
        Item::Image { card, .. } => view! { <ImageCard card /> }.into_any(),
        Item::Audio(card) => view! { <AudioCard card /> }.into_any(),
        Item::Run(_) => view! { <RunCardView id source /> }.into_any(),
        Item::Notice(text) => view! { <div class="notice"><KeyedText text /></div> }.into_any(),
        // The evaluator's verdict on the goal; its reason unfolds under it.
        Item::Goal(evaluation) => {
            let tone = match evaluation.verdict {
                GoalVerdict::NotMet => "",
                GoalVerdict::Met => "good",
                GoalVerdict::Impossible => "bad",
            };
            view! {
                <details class=format!("notice goal-verdict {tone}")>
                    <summary>{format!("\u{25CE} {}", evaluation.title())}</summary>
                    <div class="goal-reason"><KeyedText text=evaluation.reason /></div>
                </details>
            }
            .into_any()
        }
        Item::Error(text) => view! { <ErrorRow id text source thread /> }.into_any(),
    }
}

/// A message as the user wrote it: each paste and kept file as a short label.
fn user_text(text: &str) -> String {
    labelled(text, |pasted| {
        format!("pasted {} lines", pasted.lines().count().max(1))
    })
}

/// A new chat from the history up to this item; none while its stored message is not
/// known yet, as an answer still being written.
fn fork_button(id: u64, source: Source, thread: Option<String>) -> Option<impl IntoView> {
    let message_id = source.with_untracked(|c| {
        c.index_of(id)
            .and_then(|at| c.message_id(at))
            .map(str::to_owned)
    })?;
    let thread = thread?;
    Some(view! {
        <button class="icon" data-ui="chat.fork" title="Fork from here" aria-label="Fork from here"
            on:click=move |_| state().fork_at(thread.clone(), message_id.clone())>
            <Icon name=IconName::GitFork />
        </button>
    })
}

fn assistant_view(
    id: u64,
    thinking: Signal<bool>,
    rev: Memo<Option<u64>>,
    pictures: Memo<Vec<u64>>,
    source: Source,
    thread: Option<String>,
) -> impl IntoView {
    let text = answer_text(source, id, rev, true);
    let reasoning = answer_text(source, id, rev, false);
    let thread = StoredValue::new(thread);
    // The answer's ID comes as its turn ends; the fork button with it.
    let fork = move || {
        rev.track();
        fork_button(id, source, thread.get_value())
    };
    // The answer being written has a soft caret at its growing end.
    let writing = writing(source, id);
    let received = received(source, id);
    let fresh = RwSignal::new(());
    view! {
        <div class="msg assistant" data-item=id class:writing=writing on:mouseenter=move |_| fresh.set(())>
            <Show when=move || thinking.get() && !reasoning.with(String::is_empty)>
                <details class="reasoning">
                    <summary>"Thinking"</summary>
                    <Markdown text=reasoning growing=writing />
                </details>
            </Show>
            <Markdown text=text marks=true growing=writing />
            // The pictures the agent showed on its way, whose steps are folded above.
            <For each=move || pictures.get() key=|picture| *picture let:picture>
                {match item_now(source, picture) {
                    Some(Item::Image { card, .. }) => Some(view! { <ImageCard card /> }),
                    _ => None,
                }}
            </For>
            <div class="msg-foot">
            <div class="msg-actions">
                <CopyButton text label="Copy the answer" />
                // A key read aloud is as good as shown, so it is read hidden.
                <button class="icon" data-ui="chat.listen" title="Listen" aria-label="Listen" on:click=move |_| voice::speak(text.with_untracked(|t| masked(t)))>
                    <Icon name=IconName::Play />
                </button>
                {fork}
                <Stamp time=received fresh />
            </div>
            </div>
        </div>
    }
}

/// When the answer `id` was received, as the user asked times written, when it is its
/// turn's final answer and the setting shows it.
fn received(source: Source, id: u64) -> Signal<Option<(String, Option<String>)>> {
    let status = state().status;
    Signal::derive(move || {
        let format =
            status.with(|s| s.as_ref().filter(|s| s.answer_time).map(|s| s.time_format))?;
        source
            .with(|c| c.index_of(id).and_then(|at| c.answered_at(at)))
            .map(|at| crate::ui::clock(at, format))
    })
}

/// When the user's message `id` was sent, as the user asked times written, when the
/// setting shows it.
fn sent(source: Source, id: u64) -> Signal<Option<(String, Option<String>)>> {
    let status = state().status;
    Signal::derive(move || {
        let format =
            status.with(|s| s.as_ref().filter(|s| s.message_time).map(|s| s.time_format))?;
        source
            .with(|c| c.index_of(id).and_then(|at| c.sent_at(at)))
            .map(|at| crate::ui::clock(at, format))
    })
}

/// A time beside a message's actions, the whole date under the pointer when it says how
/// long ago. Written again when `fresh` is set, as the pointer comes over the message,
/// so how long ago stays true with no timer.
#[component]
fn Stamp(time: Signal<Option<(String, Option<String>)>>, fresh: RwSignal<()>) -> impl IntoView {
    move || {
        fresh.track();
        time.get()
            .map(|(words, full)| view! { <span class="msg-time" title=full>{words}</span> })
    }
}

/// Whether the answer `id` is the one being written now.
fn writing(source: Source, id: u64) -> Signal<bool> {
    Signal::derive(move || {
        source.with(|c| {
            c.writing(crate::chat::data::now_ms())
                .is_some_and(|at| c.id(at) == id)
        })
    })
}

/// A button that copies `text` and shows a check mark for a moment; it comes up with
/// the other actions of what it sits in.
///
/// Copying keys: this button copies the real text, keys and all, since the message is the
/// user's own and copying it whole is asking for it. A selection copies what is drawn,
/// so a key still hidden copies as its dots and a revealed one as itself.
#[component]
fn CopyButton(#[prop(into)] text: Signal<String>, label: &'static str) -> impl IntoView {
    let copied = RwSignal::new(false);
    let on_click = move |_| {
        copy(&text.get_untracked());
        copied.set(true);
        leptos::task::spawn_local(async move {
            crate::ui::sleep(1500).await;
            copied.set(false);
        });
    };
    view! {
        <button class="icon" data-ui="chat.copy" class:copied=move || copied.get() title=label aria-label=label on:click=on_click>
            {move || if copied.get() {
                view! { <Icon name=IconName::Check /> }.into_any()
            } else {
                view! { <Icon name=IconName::Copy /> }.into_any()
            }}
        </button>
    }
}

pub(in crate::chat) fn copy(text: &str) {
    // The clipboard API is still unstable in web-sys, so it is reached by name.
    let Some(window) = web_sys::window() else {
        return;
    };
    let clipboard = js_sys::Reflect::get(&window.navigator(), &"clipboard".into()).ok();
    if let Some(clipboard) = clipboard
        && let Ok(write) = js_sys::Reflect::get(&clipboard, &"writeText".into())
        && let Some(write) = write.dyn_ref::<js_sys::Function>()
    {
        let _ = write.call1(&clipboard, &text.into());
    }
}

/// What a turn's fold line says: its latest step, the tools by name, and how many failed.
#[derive(Clone, PartialEq)]
struct Heading {
    running: bool,
    title: String,
    names: String,
    failed: usize,
}

fn heading(chat: &ChatLog, steps: &[(u64, Part)], took: Option<i64>) -> Heading {
    let tools: Vec<&Tool> = steps
        .iter()
        .filter_map(
            |(id, _)| match chat.index_of(*id).map(|at| &chat.items[at]) {
                Some(Item::Tool(tool)) => Some(tool),
                _ => None,
            },
        )
        .collect();
    // The latest step's command or path, as the program read it, finished or not: the
    // line unfolds the rest. What the model said the step does is on the step's own row,
    // inside the fold; how long a finished turn worked, under its answer.
    let title = tools
        .iter()
        .rev()
        .map(|tool| match tool.detail.trim().is_empty() {
            true => tool.name.clone(),
            false => masked(&tool.detail),
        })
        .next()
        .unwrap_or_else(|| "Thinking".to_owned());
    Heading {
        // A step that runs marks the turn's line; what else the turn does, the row
        // below says.
        running: took.is_none()
            && chat.working
            && tools.iter().any(|tool| tool.state == ToolState::Running),
        title,
        names: summary_line(&tools),
        failed: tools
            .iter()
            .filter(|tool| tool.state == ToolState::Failed)
            .count(),
    }
}

fn head_of(block: Memo<Option<Block>>, source: Source) -> Memo<Heading> {
    Memo::new(move |_| match block.get() {
        Some(Block::Turn { steps, took, .. }) => source.with(|c| heading(c, &steps, took)),
        _ => source.with(|c| heading(c, &[], None)),
    })
}

/// The steps of a turn's fold, as they are now.
fn steps_of(block: Memo<Option<Block>>) -> Memo<Vec<(u64, Part)>> {
    Memo::new(move |_| match block.get() {
        Some(Block::Turn { steps, .. }) => steps,
        _ => Vec::new(),
    })
}

/// How long a finished turn worked, as its fold says it.
fn took_of(block: Memo<Option<Block>>) -> Memo<Option<String>> {
    Memo::new(move |_| match block.get() {
        Some(Block::Turn { took: Some(ms), .. }) => Some(format!("Worked for {}", duration(ms))),
        _ => None,
    })
}

/// A folded turn still shows what its steps changed in files and skills, as the desktop
/// does.
#[component]
fn TurnChanges(steps: Memo<Vec<(u64, Part)>>, source: Source) -> impl IntoView {
    let calls = move || {
        steps.with(|steps| {
            source.with(|c| {
                steps
                    .iter()
                    .filter_map(|(id, _)| match c.index_of(*id).map(|at| &c.items[at]) {
                        Some(Item::Tool(tool)) => Some(tool.call_id.clone()),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            })
        })
    };
    view! {
        <For each=calls key=|call_id| call_id.clone() let:call_id>
            <FileChanges call_id=call_id.clone() source />
            <SkillChanges call_id source />
        </For>
    }
}

/// A turn's way while it goes on, or of a turn that ended on its steps: one line that
/// says its latest step, and under it every step, thought and remark; once the turn is
/// over, how long it worked, as plain text after it. The fold is drawn once: steps come
/// and change under it, and the reader's open or closed stays.
#[component]
fn TurnView(block: Memo<Option<Block>>, source: Source, opener: u64) -> impl IntoView {
    let steps = steps_of(block);
    let head = head_of(block, source);
    let title = Memo::new(move |_| head.with(|h| h.title.clone()));
    let took = took_of(block);
    let drawn = StoredValue::new(false);
    view! {
        <details class="steps" data-turn=opener>
            <summary>
                {move || head.with(|h| h.running).then(|| view! { <span class="act-slot" aria-hidden="true"><span class="act-live"></span></span> })}
                {move || {
                    // A phrase that takes another's place comes in softly; the one a
                    // turn is first drawn with simply stands.
                    let title = title.get();
                    let coming = drawn.get_value();
                    drawn.set_value(true);
                    view! { <span class="steps-title" class:coming=coming>{title}</span> }
                }}
                <span class="muted">{move || head.with(|h| h.names.clone())}</span>
                {move || {
                    let failed = head.with(|h| h.failed);
                    (failed > 0).then(|| view! { <span class="bad">{format!("{failed} failed")}</span> })
                }}
            </summary>
            <For each=move || steps.get() key=|step| *step let:step>
                <StepView id=step.0 part=step.1 source />
            </For>
        </details>
        {move || took.get().map(|words| view! { <p class="worked">{words}</p> })}
        <TurnChanges steps source />
    }
}

/// The way of a turn that ended on its answer: one quiet line above the answer, "Worked
/// for …", that unfolds all the agent did and said on its way, in order.
#[component]
fn WorkedView(
    block: Memo<Option<Block>>,
    source: Source,
    opener: u64,
    folding: StoredValue<Option<Folding>, LocalStorage>,
) -> impl IntoView {
    let steps = steps_of(block);
    let took = took_of(block);
    let runs = Memo::new(move |_| steps.with(|steps| source.with(|c| runs(c, steps))));
    let line = NodeRef::<html::Details>::new();
    let away = NodeRef::<html::Div>::new();
    // Just folded at the end of the list: the way's copies stand under the line, kept to
    // the bottom, and their room closes as they fade; the line comes in at the end.
    Effect::new(move |_| {
        let (Some(line), Some(away)) = (line.get(), away.get()) else {
            return;
        };
        let Some(folding) = folding
            .try_update_value(|folding| folding.take_if(|folding| folding.opener == opener))
            .flatten()
        else {
            return;
        };
        let line: &web_sys::Element = line.unchecked_ref();
        let away: &web_sys::HtmlElement = away.unchecked_ref();
        let Some(answer) = line
            .parent_element()
            .and_then(|list| answer_of(&list, folding.answer))
        else {
            return;
        };
        let rest = answer.get_bounding_client_rect().top() - line.get_bounding_client_rect().top();
        let Ok(copies) = web_sys::window()
            .and_then(|window| window.document())
            .ok_or(())
            .and_then(|document| document.create_element("div").map_err(|_| ()))
        else {
            return;
        };
        for node in &folding.nodes {
            let _ = copies.append_child(node);
        }
        let _ = away.append_child(&copies);
        let _ = away
            .style()
            .set_property("--from", &format!("{}px", (folding.from - rest).max(0.)));
        let _ = away.class_list().add_1("going");
        let _ = line.class_list().add_1("coming");
    });
    let done = move |_| {
        if let Some(away) = away.get_untracked() {
            let away: &web_sys::Element = away.unchecked_ref();
            away.set_inner_html("");
            let _ = away.class_list().remove_1("going");
        }
        if let Some(line) = line.get_untracked() {
            let line: &web_sys::Element = line.unchecked_ref();
            let _ = line.class_list().remove_1("coming");
        }
    };
    view! {
        <details class="worked-fold" node_ref=line>
            <summary data-ui="chat.fold_turn">
                <span>{move || took.get().unwrap_or_else(|| "Worked".to_owned())}</span>
                <Icon name=IconName::ChevronRight />
            </summary>
            <div class="worked-history">
                <For each=move || runs.get() key=|run| run.clone() let:run>
                    {match run {
                        Run::Said(id) => view! {
                            <div class="worked-said"><StepView id part=Part::Said source /></div>
                        }.into_any(),
                        Run::Steps(steps, count) => view! {
                            <div class="worked-steps">
                                {(count > 0).then(|| view! {
                                    <div class="worked-steps-count">
                                        {if count == 1 { "1 step".to_owned() } else { format!("{count} steps") }}
                                    </div>
                                })}
                                {steps.into_iter().map(|(id, part)| view! { <StepView id part source /> }).collect_view()}
                            </div>
                        }.into_any(),
                    }}
                </For>
            </div>
        </details>
        <div class="fold-away" aria-hidden="true" node_ref=away on:animationend=done></div>
        <TurnChanges steps source />
    }
}

/// A part of a finished turn's way: words the agent said on it, or a run of steps and
/// thoughts between two of them, with how many of those are steps.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Run {
    Said(u64),
    Steps(Vec<(u64, Part)>, usize),
}

/// The turn's way cut where the agent said something: its words stand apart from the
/// steps around them. A message's thinking stays with the steps before its words.
fn runs(chat: &ChatLog, steps: &[(u64, Part)]) -> Vec<Run> {
    let mut runs = Vec::new();
    let mut run: Vec<(u64, Part)> = Vec::new();
    let mut count = 0;
    let flush = |runs: &mut Vec<Run>, run: &mut Vec<(u64, Part)>, count: &mut usize| {
        if !run.is_empty() {
            runs.push(Run::Steps(std::mem::take(run), std::mem::take(count)));
        }
    };
    for &(id, part) in steps {
        match chat.index_of(id).map(|at| &chat.items[at]) {
            Some(Item::Assistant { text, reasoning })
                if part == Part::Whole && !text.trim().is_empty() =>
            {
                if !reasoning.trim().is_empty() {
                    run.push((id, Part::Thought));
                }
                flush(&mut runs, &mut run, &mut count);
                runs.push(Run::Said(id));
            }
            item => {
                count += usize::from(matches!(item, Some(Item::Tool(_))));
                run.push((id, part));
            }
        }
    }
    flush(&mut runs, &mut run, &mut count);
    runs
}

#[component]
fn StepView(id: u64, part: Part, source: Source) -> impl IntoView {
    let rev = revision(source, id);
    let answer = Memo::new(move |_| {
        rev.track();
        source.with_untracked(|c| {
            c.index_of(id).map(|at| match &c.items[at] {
                Item::Assistant { .. } => 1,
                Item::Tool(_) => 2,
                _ => 0,
            })
        })
    });
    move || {
        match answer.get() {
        Some(1) => {
            let text = answer_text(source, id, rev, true);
            let reasoning = answer_text(source, id, rev, false);
            let said = part != Part::Thought;
            let growing = writing(source, id);
            view! {
                <div class="step-said">
                    <Show when=move || part != Part::Said && !reasoning.with(|r| r.trim().is_empty())>
                        <details class="reasoning"><summary>"Thinking"</summary><Markdown text=reasoning growing /></details>
                    </Show>
                    <Show when=move || said && !text.with(|t| t.trim().is_empty())>
                        <Markdown text marks=true growing />
                    </Show>
                </div>
            }
            .into_any()
        }
        Some(2) => {
            let tool = Memo::new(move |_| {
                rev.track();
                match item_now(source, id) {
                    Some(Item::Tool(tool)) => Some(tool),
                    _ => None,
                }
            });
            view! { <ToolStep tool /> }.into_any()
        }
        Some(_) => (move || {
            rev.track();
            item_now(source, id).map(|item| match item {
                Item::Agent { from, text, .. } => view! {
                    <div class="step-said"><div class="muted">{format!("From {from}")}</div><Markdown text=text /></div>
                }.into_any(),
                Item::Image { card, .. } => view! { <ImageCard card /> }.into_any(),
                Item::Audio(card) => view! { <AudioCard card /> }.into_any(),
                Item::Summary(text) => {
                    view! { <div class="step-said muted"><KeyedText text /></div> }.into_any()
                }
                _ => ().into_any(),
            })
        })
        .into_any(),
        None => ().into_any(),
    }
    }
}

/// The tools of a run by name with counts, such as `bash x3, read x2`.
fn summary_line(tools: &[&Tool]) -> String {
    let mut counts: Vec<(String, usize)> = Vec::new();
    for tool in tools {
        // An MCP server's tool by its server and its own name.
        let name = match dusk_protocol::tools::mcp_call(&tool.name) {
            Some((server, name)) => format!("{server} \u{00B7} {name}"),
            None => tool.name.clone(),
        };
        match counts.iter_mut().find(|(seen, _)| *seen == name) {
            Some((_, n)) => *n += 1,
            None => counts.push((name, 1)),
        }
    }
    counts
        .into_iter()
        .map(|(name, n)| {
            if n == 1 {
                name
            } else {
                format!("{name} ×{n}")
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// One step, drawn once: its state and what it answered follow, so a step the reader
/// opened stays open as it finishes.
#[component]
fn ToolStep(tool: Memo<Option<Tool>>) -> impl IntoView {
    let field = move |get: fn(&Tool) -> String| {
        move || tool.with(|t| t.as_ref().map(get).unwrap_or_default())
    };
    let state_class = move || {
        let state = tool.with(|t| t.as_ref().map(|t| t.state));
        match state {
            Some(ToolState::Running) | None => "tool running",
            Some(ToolState::Done) => "tool done",
            Some(ToolState::Failed) => "tool failed",
        }
    };
    let name_class = move || {
        let agent = tool.with(|t| {
            t.as_ref()
                .is_some_and(|t| dusk_protocol::tools::is_agent_tool(&t.name))
        });
        let described = tool.with(|t| t.as_ref().is_some_and(|t| t.description.is_some()));
        match (agent, described) {
            (true, true) => "tool-name agent described",
            (true, false) => "tool-name agent",
            (false, true) => "tool-name described",
            (false, false) => "tool-name",
        }
    };
    // The model's own words for the call title the step when it gave them; the phrase
    // stays on hover, and the command or path beside it either way.
    // An MCP server's tool: its server in a tag, then the tool's own name, which says more
    // than a phrase could, in the place of `server__tool`.
    let server = field(|t| {
        dusk_protocol::tools::mcp_call(&t.name)
            .map(|(server, _)| server.to_owned())
            .unwrap_or_default()
    });
    let name = field(|t| {
        dusk_protocol::tools::mcp_call(&t.name)
            .map_or(t.name.as_str(), |(_, name)| name)
            .to_owned()
    });
    let phrase = field(|t| match dusk_protocol::tools::mcp_call(&t.name) {
        Some((_, name)) => name.to_owned(),
        None => dusk_protocol::tools::phrase(&t.name, &t.call_id).to_owned(),
    });
    let described = move || tool.with(|t| t.as_ref().and_then(|t| t.description.clone()));
    let title = move || described().map(|d| masked(&d)).unwrap_or_else(&phrase);
    let output = field(|t| t.output.clone());
    // The state at the end of the line: a live mark while it runs, then a check or a
    // cross. One that finishes while it is on the page settles in once; one that was
    // finished when it was drawn simply stands.
    let state = Memo::new(move |_| tool.with(|t| t.as_ref().map(|t| t.state)));
    let ran = StoredValue::new(false);
    let mark = move || {
        let settles = ran.get_value();
        let class = if settles { "glyph-settle" } else { "" };
        match state.get() {
            Some(ToolState::Running) | None => {
                ran.set_value(true);
                view! { <span class="act-live"></span> }.into_any()
            }
            Some(ToolState::Done) => {
                view! { <span class=class><Icon name=IconName::Check /></span> }.into_any()
            }
            Some(ToolState::Failed) => {
                view! { <span class=class><Icon name=IconName::Close /></span> }.into_any()
            }
        }
    };
    view! {
        <details class=state_class>
            <summary>
                <Show when=move || !server().is_empty()>
                    <span class="state-chip mcp-server" title=move || format!("MCP server {}", server())>{server}</span>
                </Show>
                <span class=name_class title=move || described().is_some().then(phrase)>{title}</span>
                <span class="muted">{field(|t| masked(&t.detail))}</span>
                <Show when=move || state.get() == Some(ToolState::Failed)>
                    <span class="tool-failed">"Failed"</span>
                </Show>
                <span class="tool-mark" aria-hidden="true">{mark}</span>
            </summary>
            <div class="muted mono">{name}</div>
            <pre class="tool-args"><KeyedText text=Signal::derive(field(|t| t.arguments.clone())) /></pre>
            <Show when=move || !output().is_empty()>
                <Fold text=Signal::derive(output)><pre class="tool-out"><KeyedText text=Signal::derive(output) /></pre></Fold>
            </Show>
        </details>
    }
}

#[component]
fn ImageCard(card: Card) -> impl IntoView {
    let alt = card
        .title
        .clone()
        .or(card.description.clone())
        .unwrap_or_else(|| "picture".to_owned());
    // Its words can be selected, or copied whole from a button that comes up on hover.
    let words = card.text();
    let actions = (!words.is_empty()).then(|| {
        view! {
            <div class="msg-actions"><CopyButton text=words label="Copy the caption" /></div>
        }
    });
    let caption = (card.title.is_some() || card.description.is_some()).then(|| {
        view! {
            <figcaption>
                {card.title.map(|t| view! { <div class="card-title"><KeyedText text=t /></div> })}
                {card.description.map(|d| view! { <div class="muted"><KeyedText text=d /></div> })}
            </figcaption>
        }
    });
    view! {
        <figure class="card">
            <img src=format!("/api/card/{}/image", card.id) alt=alt.clone() loading="lazy" />
            {caption}
            {actions}
        </figure>
    }
}

#[component]
fn AudioCard(card: Card) -> impl IntoView {
    view! {
        <div class="card">
            <div class="muted">{card.title.clone().unwrap_or_else(|| "Sound".to_owned())}</div>
            <audio controls src=format!("/api/card/{}/audio", card.id)></audio>
        </div>
    }
}

/// A failure said quietly: the words in the text color on a raised row with a thin edge
/// in the danger color. The error the chat ends with while no turn runs offers to send
/// the last message once more.
#[component]
fn ErrorRow(id: u64, text: String, source: Source, thread: Option<String>) -> impl IntoView {
    let last_sent = move || {
        source.with(|c| {
            let last = c.items.len().checked_sub(1)?;
            let ends_here = !c.working && c.id(last) == id;
            ends_here.then(|| {
                c.items.iter().rev().find_map(|item| match item {
                    Item::User { text, .. } => Some(text.clone()),
                    _ => None,
                })
            })?
        })
    };
    let thread = StoredValue::new(thread);
    view! {
        <div class="error-row" role="alert">
            <Icon name=IconName::TriangleAlert />
            <span class="error-text"><KeyedText text /></span>
            {move || thread.get_value().and(last_sent()).map(|again| view! {
                <button class="ghost quiet" data-ui="chat.send_again" title="Send your last message once more" on:click=move |_| {
                    crate::state::state().send(thread.get_value(), again.clone(), false, Vec::new());
                }>"Send again"</button>
            })}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dusk_protocol::{
        model::{ModelEvent, ToolCall},
        thread::{ThreadEvent, Turn, TurnStatus},
    };

    fn running_turn() -> Turn {
        Turn {
            turn_id: "turn".into(),
            thread_id: "thread".into(),
            last_sequence: 1,
            response_message_id: None,
            status: TurnStatus::Running,
            started_at: 0,
            finished_at: None,
            error_message: None,
            waiting: None,
            steps: 0,
            tokens: 0,
            cost_micro_usd: 0,
        }
    }

    fn said(chat: &ChatLog, block: &Block) -> Option<String> {
        let (Block::One(id, _) | Block::Final(id, _, _)) = block else {
            return None;
        };
        match &chat.items[chat.index_of(*id)?] {
            Item::Assistant { text, .. } => Some(text.clone()),
            _ => None,
        }
    }

    /// A turn of thinking and an answer, with no tool: the fold holds only the answer's
    /// thinking. Two blocks under one key made the list draw the fold twice and never
    /// the answer.
    #[test]
    fn a_turn_of_thought_and_answer_draws_each_block_once() {
        let mut chat = ChatLog::default();
        // Any item opens the turn the way the user's message does.
        chat.apply(
            ThreadEvent::Rejected {
                reason: "first".into(),
            },
            0,
        );
        chat.apply(ThreadEvent::Model(ModelEvent::Reasoning("hm".into())), 0);
        chat.apply(ThreadEvent::Model(ModelEvent::Text("done".into())), 0);
        let blocks = blocks(&chat);
        assert_eq!(blocks.len(), 3);
        // The fold stands before the answer: the turn ended on it.
        assert!(matches!(&blocks[1], Block::Turn { settled: true, .. }));
        assert_eq!(said(&chat, &blocks[2]).as_deref(), Some("done"));
        assert!(matches!(blocks[2], Block::Final(_, Part::Said, _)));
        assert_ne!(blocks[1].key(), blocks[2].key());
    }

    /// A client that joins a turn in flight must keep its earlier remarks in sight: it
    /// missed the turn's start, but the fold of a finished turn would hide them.
    #[test]
    fn a_turn_joined_midway_keeps_its_earlier_remark_in_sight() {
        let call = ToolCall {
            id: "call".into(),
            name: "bash".into(),
            arguments: serde_json::json!({ "command": "ls" }),
        };
        let mut chat = ChatLog::default();
        chat.add_user("go".into(), Some(1), 1);
        chat.push(
            Item::Assistant {
                text: "first".into(),
                reasoning: String::new(),
            },
            2,
        );
        chat.push(Item::Tool(Tool::new(&call, ToolState::Done)), 3);
        chat.apply(ThreadEvent::TurnRunning(running_turn()), 4);
        chat.apply(ThreadEvent::Model(ModelEvent::Text("second".into())), 4);
        let blocks = blocks(&chat);
        let texts: Vec<String> = blocks.iter().filter_map(|b| said(&chat, b)).collect();
        assert_eq!(texts, ["first", "second"]);
    }

    /// The goal's verdict comes after a turn and is the user's to read: the finished
    /// turn's fold must not take it in, where nothing draws it.
    #[test]
    fn a_goal_verdict_stays_out_of_the_finished_turn() {
        use dusk_protocol::thread::GoalEvaluation;
        let mut chat = ChatLog::default();
        chat.add_user("go".into(), Some(1), 1);
        chat.apply(ThreadEvent::Model(ModelEvent::Reasoning("hm".into())), 2);
        chat.apply(ThreadEvent::Model(ModelEvent::Text("done".into())), 2);
        let verdict = GoalEvaluation {
            verdict: GoalVerdict::NotMet,
            reason: "run the tests".into(),
            turn: 1,
            tokens: 10,
            elapsed_ms: 10,
        };
        chat.apply(ThreadEvent::GoalEvaluated(verdict.clone()), 3);
        let blocks = blocks(&chat);
        assert!(blocks.iter().any(|block| matches!(block, Block::One(id, _)
            if chat.items[chat.index_of(*id).unwrap()] == Item::Goal(verdict.clone()))));
    }

    /// A block is what the agent showed, not a step on its way: a finished turn keeps it
    /// in sight with the answer.
    #[test]
    fn a_finished_turn_keeps_its_block_in_sight() {
        let call = ToolCall {
            id: "show".into(),
            name: dusk_protocol::thread::SHOW_TOOL.into(),
            arguments: serde_json::json!({ "choices": { "labels": ["Yes", "No"] } }),
        };
        let shown = dusk_protocol::thread::Block::asked(&call).expect("a block");
        let mut chat = ChatLog::default();
        chat.apply(
            ThreadEvent::Rejected {
                reason: "first".into(),
            },
            0,
        );
        chat.apply(ThreadEvent::ToolStarted(call), 0);
        chat.apply(
            ThreadEvent::ToolFinished {
                call_id: "show".into(),
                result: dusk_protocol::tools::ToolResult::text(shown.text()),
            },
            0,
        );
        chat.apply(ThreadEvent::Model(ModelEvent::Text("Pick one".into())), 0);
        let blocks = blocks(&chat);
        assert!(blocks.iter().any(|block| matches!(block, Block::One(id, _)
            if matches!(&chat.items[chat.index_of(*id).unwrap()], Item::Block(block) if *block == shown))));
        assert!(
            !blocks
                .iter()
                .any(|block| matches!(block, Block::Turn { .. }))
        );
    }

    /// A Workshop card is what the agent showed too: a finished turn keeps it in sight,
    /// where its rows can still be read and opened.
    #[test]
    fn a_finished_turn_keeps_its_workshop_card_in_sight() {
        use dusk_protocol::plugin::{Listing, SUGGEST_TOOL, Suggested, Suggestion};
        let card = Suggestion {
            label: "Design skills".into(),
            listings: vec![Suggested::of(&Listing {
                source: "official".into(),
                name: "motion".into(),
                ..Listing::default()
            })],
        };
        let call = ToolCall {
            id: "card".into(),
            name: SUGGEST_TOOL.into(),
            arguments: serde_json::json!({ "ids": ["official/motion"], "label": "x" }),
        };
        let mut chat = ChatLog::default();
        chat.add_user("go".into(), Some(1), 0);
        chat.apply(ThreadEvent::TurnStarted(running_turn()), 0);
        chat.apply(ThreadEvent::ToolStarted(call), 0);
        chat.apply(
            ThreadEvent::ToolFinished {
                call_id: "card".into(),
                result: dusk_protocol::tools::ToolResult::text(card.result()),
            },
            0,
        );
        chat.apply(ThreadEvent::Model(ModelEvent::Text("Here".into())), 0);
        chat.apply(ThreadEvent::Idle, 0);
        let blocks = blocks(&chat);
        assert!(blocks.iter().any(|block| matches!(block, Block::One(id, _)
            if matches!(&chat.items[chat.index_of(*id).unwrap()], Item::Suggestion(shown) if *shown == card))));
    }

    /// Streamed text changes no block, so the running turn's fold is not drawn again and
    /// a fold the reader opened stays open.
    #[test]
    fn streamed_text_leaves_the_blocks_as_they_are() {
        let call = ToolCall {
            id: "call".into(),
            name: "bash".into(),
            arguments: serde_json::json!({ "command": "ls" }),
        };
        let mut chat = ChatLog::default();
        chat.add_user("go".into(), Some(1), 0);
        chat.apply(ThreadEvent::TurnStarted(running_turn()), 0);
        chat.apply(
            ThreadEvent::Model(ModelEvent::Reasoning("let me".into())),
            0,
        );
        chat.apply(ThreadEvent::ToolStarted(call), 0);
        chat.apply(ThreadEvent::Model(ModelEvent::Reasoning("so".into())), 0);
        let (shape, before) = (chat.shape(), blocks(&chat));
        for piece in [" then", " more"] {
            let applied = chat.apply(ThreadEvent::Model(ModelEvent::Reasoning(piece.into())), 0);
            assert!(matches!(applied, dusk_protocol::thread::Applied::Item(_)));
        }
        assert_eq!(chat.shape(), shape);
        assert_eq!(blocks(&chat), before);
    }

    /// A fold keeps its name from the turn's start to an end on its steps, though what
    /// it holds changes; a turn that ends on its answer folds anew, closed.
    #[test]
    fn a_fold_keeps_its_name_as_its_turn_ends() {
        let call = ToolCall {
            id: "call".into(),
            name: "bash".into(),
            arguments: serde_json::json!({ "command": "ls" }),
        };
        let fold = |chat: &ChatLog| {
            blocks(chat)
                .iter()
                .find(|block| matches!(block, Block::Turn { .. }))
                .map(Block::key)
        };
        let turn = |answer: bool| {
            let mut chat = ChatLog::default();
            chat.add_user("go".into(), Some(1), 0);
            chat.apply(ThreadEvent::TurnStarted(running_turn()), 0);
            chat.apply(
                ThreadEvent::Model(ModelEvent::Text("Let me look.".into())),
                0,
            );
            chat.apply(ThreadEvent::ToolStarted(call.clone()), 0);
            let running = fold(&chat);
            assert!(running.is_some());
            if answer {
                chat.apply(ThreadEvent::Model(ModelEvent::Text("Found it.".into())), 0);
            }
            chat.apply(ThreadEvent::TurnFinished(running_turn()), 0);
            (running, fold(&chat))
        };
        let (running, ended) = turn(false);
        assert_eq!(ended, running);
        let (running, answered) = turn(true);
        assert_eq!(answered.map(|(kind, _)| kind), Some(Kind::Worked));
        assert_eq!(answered.map(|(_, id)| id), running.map(|(_, id)| id));
    }

    #[test]
    fn what_a_turn_said_on_its_way_stands_apart_from_its_steps() {
        let call = |id: &str| ToolCall {
            id: id.into(),
            name: "bash".into(),
            arguments: serde_json::json!({ "command": "ls" }),
        };
        let mut chat = ChatLog::default();
        chat.add_user("go".into(), Some(1), 0);
        chat.apply(ThreadEvent::TurnStarted(running_turn()), 0);
        chat.apply(ThreadEvent::ToolStarted(call("a")), 0);
        chat.apply(ThreadEvent::Model(ModelEvent::Reasoning("hm".into())), 0);
        chat.apply(
            ThreadEvent::Model(ModelEvent::Text("Now the tests.".into())),
            0,
        );
        chat.apply(ThreadEvent::ToolStarted(call("b")), 0);
        chat.apply(ThreadEvent::Model(ModelEvent::Text("Done.".into())), 0);
        chat.apply(ThreadEvent::TurnFinished(running_turn()), 0);
        let Some(Block::Turn { steps, .. }) = blocks(&chat)
            .into_iter()
            .find(|block| matches!(block, Block::Turn { .. }))
        else {
            panic!("the turn folds");
        };
        let said = chat.id(2);
        assert_eq!(
            runs(&chat, &steps),
            vec![
                Run::Steps(vec![(chat.id(1), Part::Whole), (said, Part::Thought)], 1),
                Run::Said(said),
                Run::Steps(vec![(chat.id(3), Part::Whole)], 1),
            ]
        );
    }

    fn picture(id: &str, call_id: Option<&str>) -> Item {
        Item::Image {
            card: Card {
                id: id.into(),
                ..Card::default()
            },
            call_id: call_id.map(str::to_owned),
            aside: false,
        }
    }

    /// A turn of remarks, steps and pictures shown with a tool, read back finished.
    fn finished_turn() -> ChatLog {
        let call = ToolCall {
            id: "show".into(),
            name: "display_image".into(),
            arguments: serde_json::json!({ "path": "a.png" }),
        };
        let mut chat = ChatLog::default();
        chat.add_user("go".into(), Some(1), 1_000);
        chat.push(
            Item::Assistant {
                text: "Let me look.".into(),
                reasoning: "hm".into(),
            },
            2_000,
        );
        chat.push(Item::Tool(Tool::new(&call, ToolState::Done)), 3_000);
        chat.push(picture("photo", Some("show")), 3_000);
        chat.push(Item::Notice("Model changed".into()), 4_000);
        chat.push(picture("photo", Some("show")), 4_000);
        chat.push(picture("pasted", None), 4_000);
        chat.push(
            Item::Assistant {
                text: "Here it is.".into(),
                reasoning: String::new(),
            },
            28_000,
        );
        chat
    }

    /// A turn that ended on its answer draws what it showed, then one line that holds
    /// all it did and said on its way, in order, then the answer with the pictures its
    /// tools showed, once each.
    #[test]
    fn a_turn_that_ends_on_its_answer_folds_its_way_above_it() {
        let chat = finished_turn();
        let blocks = blocks(&chat);
        let id = |index: usize| chat.id(index);
        assert_eq!(
            blocks,
            [
                Block::One(id(0), Part::Whole),
                Block::One(id(4), Part::Whole),
                Block::Turn {
                    opener: id(0),
                    steps: vec![
                        (id(1), Part::Whole),
                        (id(2), Part::Whole),
                        (id(6), Part::Whole),
                    ],
                    took: Some(27_000),
                    settled: true,
                },
                Block::Final(id(7), Part::Whole, vec![id(3)]),
            ]
        );
    }

    /// A way folds in motion at the end of the list, at once out of sight or with motion
    /// stilled, and not while the reader reads it; held, it is drawn as it ran.
    #[test]
    fn a_way_folds_as_the_reader_stands() {
        assert_eq!(fold_way(true, true, false, false), Way::Animate);
        assert_eq!(fold_way(false, true, false, false), Way::Hold);
        assert_eq!(fold_way(false, false, false, false), Way::Instant);
        assert_eq!(fold_way(true, false, false, false), Way::Instant);
        assert_eq!(fold_way(true, true, true, false), Way::Instant);
        assert_eq!(fold_way(true, true, false, true), Way::Instant);
        let chat = finished_turn();
        let held = blocks_holding(&chat, Some(chat.id(0)));
        assert!(
            !held
                .iter()
                .any(|block| matches!(block, Block::Turn { settled: true, .. }))
        );
        let (opener, answer, gone) = new_fold(&held, &blocks(&chat)).unwrap();
        assert_eq!((opener, answer), (chat.id(0), chat.id(7)));
        assert!(!gone.is_empty() && !gone.contains(&(Kind::Item, chat.id(7))));
        assert!(new_fold(&blocks(&chat), &blocks(&chat)).is_none());
    }

    /// While the turn goes on, its pictures and remarks stay where they came.
    #[test]
    fn a_running_turn_keeps_its_pictures_where_they_came() {
        let mut chat = finished_turn();
        chat.apply(ThreadEvent::TurnRunning(running_turn()), 30_000);
        let blocks = blocks(&chat);
        assert!(
            !blocks
                .iter()
                .any(|block| matches!(block, Block::Final(..) | Block::Turn { settled: true, .. }))
        );
        for index in [1, 3, 5, 6, 7] {
            assert!(
                blocks.contains(&Block::One(chat.id(index), Part::Whole)),
                "{index}"
            );
        }
    }

    /// A turn that ends on its steps keeps its fold and says how long it worked after it;
    /// a turn with nothing before its answer has no line.
    #[test]
    fn a_turn_without_a_final_answer_keeps_its_fold() {
        let call = ToolCall {
            id: "call".into(),
            name: "bash".into(),
            arguments: serde_json::json!({ "command": "ls" }),
        };
        let mut chat = ChatLog::default();
        chat.add_user("go".into(), Some(1), 1_000);
        chat.push(Item::Tool(Tool::new(&call, ToolState::Failed)), 5_000);
        chat.add_user("hi".into(), Some(2), 6_000);
        chat.push(
            Item::Assistant {
                text: "Hello.".into(),
                reasoning: String::new(),
            },
            7_000,
        );
        let blocks = blocks(&chat);
        assert_eq!(
            blocks,
            [
                Block::One(chat.id(0), Part::Whole),
                Block::Turn {
                    opener: chat.id(0),
                    steps: vec![(chat.id(1), Part::Whole)],
                    took: Some(4_000),
                    settled: false,
                },
                Block::One(chat.id(2), Part::Whole),
                Block::Final(chat.id(3), Part::Whole, Vec::new()),
            ]
        );
    }
}

/// A team or subagents the chat started, as a card where it began: its title, "Team ·
/// 5 agents · 1m 12s" and a square a task or agent. A click opens its tab in the right
/// column: the tasks for a team, the agents for subagents. While it runs, its clock is
/// read once a second, and not while the page is hidden.
#[component]
fn RunCardView(id: u64, source: Source) -> impl IntoView {
    use dusk_protocol::thread::{RunKind, RunMark};
    let now = RwSignal::new(crate::chat::data::now_ms());
    let card = Memo::new(move |_| {
        source.with(|c| c.index_of(id).and_then(|at| c.run_card(at, now.get())))
    });
    let handle = set_interval_with_handle(
        move || {
            let hidden = web_sys::window()
                .and_then(|w| w.document())
                .is_some_and(|d| d.hidden());
            let running =
                card.with_untracked(|card| card.as_ref().is_some_and(|card| card.running));
            if running && !hidden {
                now.set(crate::chat::data::now_ms());
            }
        },
        std::time::Duration::from_secs(1),
    )
    .ok();
    on_cleanup(move || {
        if let Some(handle) = handle {
            handle.clear();
        }
    });
    move || {
        let card = card.get()?;
        let tab = match card.kind {
            RunKind::Team => crate::chat::inspector::Tab::Tasks,
            RunKind::Subagents => crate::chat::inspector::Tab::Agents,
        };
        let marks = card
            .marks
            .iter()
            .map(|mark| {
                let class = match mark {
                    RunMark::Done => "run-mark done",
                    RunMark::Running => "run-mark running",
                    RunMark::Waiting | RunMark::Confirm => "run-mark waiting",
                    RunMark::Open => "run-mark open",
                    RunMark::Blocked => "run-mark blocked",
                    RunMark::Failed => "run-mark failed",
                };
                view! { <i class=class></i> }
            })
            .collect_view();
        let line = card.line();
        let shown = !card.marks.is_empty();
        // The row takes the chat's lane, so the card stands at its start at any width.
        Some(view! {
            <div class="run-row">
                <button class="run-card" data-ui="chat.open_run" title=masked(&card.title)
                    on:click=move |_| state().show_inspector(tab)>
                    <span class="run-card-head">
                        <span class="run-card-title">{masked(&card.title)}</span>
                        <Icon name=IconName::ChevronRight />
                    </span>
                    <span class="run-card-line">{masked(&line)}</span>
                    {shown.then(|| view! { <span class="run-marks" aria-hidden="true">{marks}</span> })}
                </button>
            </div>
        })
    }
}

/// A session the agent proposed: its title, the brief's first lines that open in full,
/// and Start or Dismiss while it waits; afterwards where it went.
#[component]
fn ProposalCard(
    proposal: dusk_protocol::thread::Proposal,
    settled: dusk_protocol::thread::ProposalState,
    thread: Option<String>,
    read_only: bool,
) -> impl IntoView {
    use dusk_protocol::thread::ProposalState;
    let lines: Vec<&str> = proposal.brief.lines().collect();
    let head = lines.iter().take(3).copied().collect::<Vec<_>>().join("\n");
    let more = lines.len() > 3;
    let mut about = Vec::new();
    about.extend(proposal.mode.clone().map(|mode| format!("mode {mode}")));
    about.extend(
        proposal
            .branch
            .clone()
            .map(|branch| format!("branch {branch}")),
    );
    about.extend(
        proposal
            .project
            .clone()
            .map(|project| format!("in {project}")),
    );
    let about = about.join(" \u{b7} ");
    let actions = match (settled, thread) {
        (ProposalState::Pending, Some(thread)) if !read_only => {
            let id = proposal.id.clone();
            let (start_thread, start_id) = (thread.clone(), id.clone());
            view! {
                <div class="proposal-actions">
                    <button class="primary" data-ui="chat.start_proposal" on:click=move |_| {
                        state().start_proposal(start_thread.clone(), start_id.clone())
                    }>"Start session"</button>
                    <button class="ghost" data-ui="chat.dismiss_proposal" on:click=move |_| {
                        state().dismiss_proposal(thread.clone(), id.clone())
                    }>"Dismiss"</button>
                </div>
            }
            .into_any()
        }
        (ProposalState::Pending, _) => {
            view! { <p class="proposal-state">"Waiting for the user"</p> }.into_any()
        }
        (ProposalState::Started { thread_id }, _) => view! {
            <button class="ghost proposal-state" data-ui="chat.open_proposal" on:click=move |_| {
                state().show(View::Chat(Some(thread_id.clone())))
            }>"Started \u{2192} open the session"</button>
        }
        .into_any(),
        (ProposalState::Dismissed, _) => {
            view! { <p class="proposal-state">"Dismissed"</p> }.into_any()
        }
    };
    let brief = proposal.brief.clone();
    view! {
        <section class="proposal" aria-label="Proposed session">
            <p class="proposal-kicker">"Proposed session"</p>
            <h3>{proposal.title}</h3>
            {(!about.is_empty()).then(|| view! { <p class="proposal-about">{about}</p> })}
            {match more {
                true => view! {
                    <details class="proposal-brief">
                        <summary>{masked(&head)}</summary>
                        <pre><KeyedText text=brief /></pre>
                    </details>
                }
                .into_any(),
                false => view! { <pre class="proposal-brief"><KeyedText text=brief /></pre> }.into_any(),
            }}
            {actions}
        </section>
    }
}
