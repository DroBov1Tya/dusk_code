//! API keys and tokens in chat text, drawn hidden with an eye beside each that shows it.
//! The protocol finds them, so every client hides the same ones. What the reader revealed
//! lives in the view of one message and nowhere else: it is never saved, and a chat
//! opened again hides every key once more.
//!
//! Places with no room for an eye (lists, toasts, titles) draw `masked` text and never
//! reveal. The composer is left alone: a key being typed or pasted is the user's own.

use crate::state::state;
use dusk_protocol::text::{find_keys, find_keys_growing, mask_keys};
use leptos::{html, prelude::*};
use std::collections::HashSet;
use wasm_bindgen::JsCast;
use web_sys::{Document, Element, Event};

const SVG: &str = "http://www.w3.org/2000/svg";

/// Whether keys are drawn hidden: the user's switch, on until the core has said.
pub fn hiding() -> bool {
    state()
        .status
        .with(|status| status.as_ref().is_none_or(|s| s.hide_keys))
}

/// `text` for a place where a key is never revealed.
pub fn masked(text: &str) -> String {
    match hiding() {
        true => mask_keys(text).into_owned(),
        false => text.to_owned(),
    }
}

#[derive(Debug, PartialEq)]
pub enum Piece<'a> {
    Text(&'a str),
    Key { real: &'a str, hidden: String },
}

/// `text` cut at its keys. `growing` is for an answer still being written: a key-like
/// token at its end is held hidden before it is long enough to be sure of.
pub fn pieces(text: &str, growing: bool) -> Vec<Piece<'_>> {
    let spans = match growing {
        true => find_keys_growing(text),
        false => find_keys(text),
    };
    let mut pieces = Vec::with_capacity(spans.len() * 2 + 1);
    let mut from = 0;
    for span in spans {
        if from < span.start {
            pieces.push(Piece::Text(&text[from..span.start]));
        }
        pieces.push(Piece::Key {
            real: &text[span.range()],
            hidden: span.masked(text),
        });
        from = span.end;
    }
    if from < text.len() {
        pieces.push(Piece::Text(&text[from..]));
    }
    pieces
}

/// The keys of one message as last drawn, each by its place among the keys of that
/// message, and the places the reader revealed.
#[derive(Clone, Copy)]
pub struct KeyView {
    revealed: StoredValue<HashSet<usize>>,
    drawn: StoredValue<Vec<(String, String)>>,
}

impl KeyView {
    pub fn new() -> Self {
        Self {
            revealed: StoredValue::new(HashSet::new()),
            drawn: StoredValue::new(Vec::new()),
        }
    }

    /// The message is drawn again: its keys are counted from the first once more.
    pub fn restart(self) {
        self.drawn.update_value(Vec::clear);
    }

    /// Appends `text` to `parent` as text nodes, each key as a hidden span and its eye.
    /// The text and its hiding are one step, so a key is never painted whole first.
    pub fn add(self, document: &Document, parent: &Element, text: &str, growing: bool, hide: bool) {
        if !hide {
            let _ = parent.append_child(&document.create_text_node(text));
            return;
        }
        for piece in pieces(text, growing) {
            match piece {
                Piece::Text(text) => {
                    let _ = parent.append_child(&document.create_text_node(text));
                }
                Piece::Key { real, hidden } => {
                    let index = self.drawn.with_value(Vec::len);
                    let shown = self.revealed.with_value(|r| r.contains(&index));
                    if let Some(key) = key_node(document, index, real, &hidden, shown) {
                        let _ = parent.append_child(&key);
                    }
                    self.drawn
                        .update_value(|drawn| drawn.push((real.to_owned(), hidden)));
                }
            }
        }
    }

    /// A click anywhere in the message: an eye flips its own key in place, so the
    /// button keeps the focus and the rest of the message is not drawn again.
    pub fn click(self, event: &Event) {
        let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
            return;
        };
        let Ok(Some(button)) = target.closest("button.key-eye") else {
            return;
        };
        // A key inside a link is not a click on the link.
        event.prevent_default();
        event.stop_propagation();
        let index = button
            .get_attribute("data-key")
            .and_then(|i| i.parse().ok());
        let Some(index) = index else {
            return;
        };
        let Some((real, hidden)) = self.drawn.with_value(|d| d.get(index).cloned()) else {
            return;
        };
        let shown = !self.revealed.with_value(|r| r.contains(&index));
        self.revealed.update_value(|r| match shown {
            true => _ = r.insert(index),
            false => _ = r.remove(&index),
        });
        if let Some(words) = button.previous_element_sibling() {
            words.set_text_content(Some(if shown { &real } else { &hidden }));
        }
        label_eye(&button, shown);
    }
}

/// `<span class="key"><span class="key-text">…</span><button class="key-eye">` with an
/// eye; text nodes and attributes only.
fn key_node(
    document: &Document,
    index: usize,
    real: &str,
    hidden: &str,
    shown: bool,
) -> Option<Element> {
    let key = document.create_element("span").ok()?;
    key.set_class_name("key");
    let words = document.create_element("span").ok()?;
    words.set_class_name("key-text");
    words.set_text_content(Some(if shown { real } else { hidden }));
    let button = document.create_element("button").ok()?;
    button.set_class_name("key-eye");
    let _ = button.set_attribute("type", "button");
    let _ = button.set_attribute("data-key", &index.to_string());
    let svg = document.create_element_ns(Some(SVG), "svg").ok()?;
    let _ = svg.set_attribute("class", "glyph");
    let _ = svg.set_attribute("viewBox", "0 0 24 24");
    let _ = svg.set_attribute("aria-hidden", "true");
    let _ = svg.set_attribute("focusable", "false");
    let glyph = document.create_element_ns(Some(SVG), "use").ok()?;
    let _ = svg.append_child(&glyph);
    let _ = button.append_child(&svg);
    label_eye(&button, shown);
    let _ = key.append_child(&words);
    let _ = key.append_child(&button);
    Some(key)
}

fn label_eye(button: &Element, shown: bool) {
    let (label, icon) = match shown {
        true => ("Hide the key", "#dusk-icon-eye-off"),
        false => ("Show the key", "#dusk-icon-eye"),
    };
    let _ = button.set_attribute("title", label);
    let _ = button.set_attribute("aria-label", label);
    let _ = button.set_attribute("aria-pressed", if shown { "true" } else { "false" });
    if let Ok(Some(glyph)) = button.query_selector("use") {
        let _ = glyph.set_attribute("href", icon);
    }
}

/// Plain text from a message, a tool or a command, with its keys hidden and an eye for
/// each. Not markdown: for that, `Markdown` draws keys the same way.
#[component]
pub fn KeyedText(#[prop(into)] text: Signal<String>) -> impl IntoView {
    let root = NodeRef::<html::Span>::new();
    let keys = KeyView::new();
    // A memo, so a status that changes something else does not draw the text again.
    let hide = Memo::new(move |_| hiding());
    Effect::new(move |_| {
        let text = text.get();
        let hide = hide.get();
        if let Some(root) = root.get() {
            root.set_text_content(None);
            keys.restart();
            if let Some(document) = root.owner_document() {
                keys.add(&document, &root, &text, false, hide);
            }
        }
    });
    view! { <span class="keyed" node_ref=root on:click=move |event| keys.click(&event)></span> }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dusk_protocol::text::KEY_DOTS;

    // Made up for the test; not a real key.
    const KEY: &str = "s\x6b-proj-Q1w2E3r4T5y6U7i8O9p0A1s2D3f4";

    #[test]
    fn a_key_is_cut_out_and_hidden_without_its_length() {
        let text = format!("use {KEY} now");
        let found = pieces(&text, false);
        assert_eq!(found.len(), 3);
        assert_eq!(found[0], Piece::Text("use "));
        assert_eq!(found[2], Piece::Text(" now"));
        let Piece::Key { real, hidden } = &found[1] else {
            panic!("no key in {found:?}");
        };
        assert_eq!(*real, KEY);
        assert!(hidden.ends_with(KEY_DOTS) && !hidden.contains(&KEY[12..]));
    }

    #[test]
    fn text_with_no_key_is_one_piece() {
        assert_eq!(
            pieces("a path/to/file and 3f2a9c", false),
            [Piece::Text("a path/to/file and 3f2a9c")]
        );
        assert!(pieces("", false).is_empty());
    }

    #[test]
    fn a_key_still_being_written_is_held_hidden() {
        let text = format!("here: {}", &KEY[..10]);
        let found = pieces(&text, true);
        assert!(
            found
                .iter()
                .all(|p| !matches!(p, Piece::Text(t) if t.contains(&KEY[..10]))),
            "{found:?}"
        );
    }
}
