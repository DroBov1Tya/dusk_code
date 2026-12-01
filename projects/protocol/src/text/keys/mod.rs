//! API keys, tokens and private keys found in text, so every client hides the same ones
//! in a chat and the core keeps them out of its logs. Found by their well-known prefixes
//! and shapes only, so ordinary words, paths, hashes and ids stay as they are.
//!
//! A hidden key is drawn as its first few characters and a fixed run of dots, so its
//! length is not shown either.

mod find;
#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::ops::Range;

/// What stands for the hidden part of a key; the same length for every key.
pub const KEY_DOTS: &str = "\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}";

/// A key in a text: its bytes, and how many of the first ones stay visible when hidden.
/// The visible bytes are always ASCII, so `start + keep` is a character boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeySpan {
    pub start: usize,
    pub end: usize,
    pub keep: usize,
}

impl KeySpan {
    pub fn range(&self) -> Range<usize> {
        self.start..self.end
    }

    /// The key as drawn hidden: its first `keep` bytes, then the dots.
    pub fn masked(&self, text: &str) -> String {
        format!("{}{KEY_DOTS}", &text[self.start..self.start + self.keep])
    }
}

/// The keys in a finished text, in order.
pub fn find_keys(text: &str) -> Vec<KeySpan> {
    find::find(text, false)
}

/// The keys in a text that is still growing, as a message the model streams: a token at
/// the very end that starts like a key is held hidden until it is finished, so a key is
/// never drawn whole for the moment it is still too short to be recognized.
pub fn find_keys_growing(text: &str) -> Vec<KeySpan> {
    find::find(text, true)
}

/// `text` with every key hidden, for logs and other places nobody reveals a key in.
pub fn mask_keys(text: &str) -> Cow<'_, str> {
    let spans = find_keys(text);
    if spans.is_empty() {
        return Cow::Borrowed(text);
    }
    Cow::Owned(show_keys_in(text, &spans, |_| false).text)
}

/// A text as drawn with its keys hidden or revealed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub text: String,
    /// Each key in order: where it stands in `text`, where it was in the source, and
    /// whether it is hidden. The n-th key here is the n-th of the source.
    pub keys: Vec<ShownKey>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShownKey {
    pub at: Range<usize>,
    pub source: Range<usize>,
    pub hidden: bool,
}

/// `text` as drawn: each key hidden unless `revealed` says so of its index among the keys
/// of this text. `growing` holds back a key still being written (see
/// [`find_keys_growing`]).
pub fn show_keys(text: &str, growing: bool, revealed: impl Fn(usize) -> bool) -> Shown {
    let spans = find::find(text, growing);
    show_keys_in(text, &spans, revealed)
}

fn show_keys_in(text: &str, spans: &[KeySpan], revealed: impl Fn(usize) -> bool) -> Shown {
    let mut shown = String::with_capacity(text.len());
    let mut keys = Vec::with_capacity(spans.len());
    let mut from = 0;
    for (index, span) in spans.iter().enumerate() {
        shown.push_str(&text[from..span.start]);
        let hidden = !revealed(index);
        let start = shown.len();
        match hidden {
            true => shown.push_str(&span.masked(text)),
            false => shown.push_str(&text[span.range()]),
        }
        keys.push(ShownKey {
            at: start..shown.len(),
            source: span.range(),
            hidden,
        });
        from = span.end;
    }
    shown.push_str(&text[from..]);
    Shown { text: shown, keys }
}
