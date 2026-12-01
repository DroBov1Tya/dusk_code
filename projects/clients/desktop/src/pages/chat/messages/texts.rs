//! The markdown of the shown chat's messages and answers, each parsed once and kept while
//! the chat is shown. A text view made from its words keeps its parse only while it is
//! drawn frame after frame, and one past 4 KiB parses again off the main thread, so a row
//! scrolled back into sight laid out empty for a frame: the list took that for the row's
//! height and the next scroll landed a long way from where the reader was. Kept here, a
//! row comes back at its real height, and when a parse lands its row is measured again.

use std::{cell::RefCell, collections::HashMap};

use gpui_kit::{
    component::text::{TextView, TextViewMotion, TextViewState},
    *,
};

use super::Row;
use crate::{
    pages::chat::{keys, links},
    workspace::Workspace,
};

/// How long the words an answer just grew by take to reach their colour.
const TAIL_FADE: std::time::Duration = std::time::Duration::from_millis(220);

/// Kept behind a cell so rows drawn from a shared `Workspace`, such as an agent's report
/// inside an unfolded activity, keep their texts too.
pub struct Texts {
    kept: RefCell<HashMap<SharedString, Kept>>,
    /// Measures again the row of the list these texts belong to that shows an item.
    changed: fn(&mut Workspace, usize, &mut Context<Workspace>),
}

impl Default for Texts {
    /// The texts of the shown chat's list.
    fn default() -> Self {
        Self::of(Workspace::text_changed)
    }
}

struct Kept {
    state: Entity<TextViewState>,
    source: Source,
    /// Measures the row again when the state changes, as when a long parse lands.
    _changed: Subscription,
}

impl Texts {
    /// The texts of another list, whose row showing an item `changed` measures again.
    pub fn of(changed: fn(&mut Workspace, usize, &mut Context<Workspace>)) -> Self {
        Self {
            kept: RefCell::default(),
            changed,
        }
    }

    /// A message's words, under `key`, for item `item` of the chat. Its keys are hidden
    /// and shown under `key` too.
    pub fn message(
        &self,
        key: SharedString,
        item: usize,
        text: &str,
        cx: &mut Context<Workspace>,
    ) -> TextView {
        links::kept(&self.state(key, item, text, false, false, cx), false)
    }

    /// An answer's words, with its labels, as `message`. `growing` while the model still
    /// writes it, so a key coming in is held hidden until it is whole.
    pub fn answer(
        &self,
        key: SharedString,
        item: usize,
        text: &str,
        growing: bool,
        cx: &mut Context<Workspace>,
    ) -> TextView {
        links::kept(&self.state(key, item, text, true, growing, cx), true)
    }

    fn state(
        &self,
        key: SharedString,
        item: usize,
        text: &str,
        marked: bool,
        growing: bool,
        cx: &mut Context<Workspace>,
    ) -> Entity<TextViewState> {
        let taken = Taken {
            marked,
            growing,
            keys: keys::version(cx),
        };
        let known = self.kept.borrow_mut().get_mut(&key).map(|kept| {
            let changed = kept.source.take(text, taken);
            (kept.state.clone(), changed)
        });
        if let Some((state, changed)) = known {
            if changed {
                // Grown words are parsed as an append; keys are masked again on each.
                let source = links::keyed(&key, text, marked, growing, cx);
                state.update(cx, |state, cx| state.set_text(&source, cx));
            }
            return state;
        }
        let source = links::keyed(&key, text, marked, growing, cx);
        let state = cx.new(|cx| {
            let state = TextViewState::markdown(&source, cx);
            // An answer's words come in softly at its growing end: the text arriving is
            // the sign that the agent writes. Words that are there from the start stand.
            match marked {
                true => state.motion(TextViewMotion::default().with_stream_fade(TAIL_FADE)),
                false => state,
            }
        });
        let measure = self.changed;
        let changed = cx.observe(&state, move |ws, _, cx| measure(ws, item, cx));
        self.kept.borrow_mut().insert(
            key,
            Kept {
                state: state.clone(),
                source: Source {
                    raw: text.to_owned(),
                    taken,
                },
                _changed: changed,
            },
        );
        state
    }
}

/// The words a state was last given, before links were made from them. On most frames
/// they come again unchanged, and then nothing is made or compared but these.
struct Source {
    raw: String,
    taken: Taken,
}

/// How the words were drawn: with labels, still growing, and which change of the shown
/// keys they followed.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Taken {
    marked: bool,
    growing: bool,
    keys: u64,
}

impl Source {
    /// Keeps `text` and says whether it differs from what was kept, so the links must be
    /// made again.
    fn take(&mut self, text: &str, taken: Taken) -> bool {
        if self.taken == taken && self.raw == text {
            return false;
        }
        self.raw.clear();
        self.raw.push_str(text);
        self.taken = taken;
        true
    }
}

impl Workspace {
    /// Measures again the row that shows item `item`: its own, or the activity it is in.
    fn text_changed(&mut self, item: usize, cx: &mut Context<Self>) {
        if let Some(row) = row_of(&self.rows, item) {
            self.list.remeasure_items(row..row + 1);
            cx.notify();
        }
    }
}

/// The row of `rows` that shows item `item`: its own, or the activity it is in.
pub fn row_of(rows: &[Row], item: usize) -> Option<usize> {
    rows.iter().position(|row| match *row {
        Row::Item(at) => at == item,
        Row::Activity { start, end, .. } => (start..end).contains(&item),
        Row::Working => false,
    })
}

#[cfg(test)]
mod tests {
    use super::{Source, Taken};

    #[test]
    fn links_are_made_again_only_when_the_words_change() {
        let plain = Taken {
            marked: false,
            growing: false,
            keys: 0,
        };
        let mut source = Source {
            raw: "Read `src/main.rs`".to_owned(),
            taken: plain,
        };
        assert!(!source.take("Read `src/main.rs`", plain));
        // Streamed words grow, and an answer reads its labels.
        assert!(source.take("Read `src/main.rs` now", plain));
        assert!(!source.take("Read `src/main.rs` now", plain));
        let marked = Taken {
            marked: true,
            ..plain
        };
        assert!(source.take("Read `src/main.rs` now", marked));
        assert_eq!(source.raw, "Read `src/main.rs` now");
        // A key shown or hidden draws the words again.
        assert!(source.take("Read `src/main.rs` now", Taken { keys: 1, ..marked }));
    }
}
