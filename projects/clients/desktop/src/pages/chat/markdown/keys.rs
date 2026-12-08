//! API keys and tokens in a chat, drawn hidden as their first characters and a run of
//! dots, with an eye that shows one. What is shown is kept per text and per key, in
//! memory only: a chat opened again hides them all. The protocol finds the keys, so every
//! client hides the same ones; the composer's draft is never hidden, only what was sent.
//!
//! The copy rule: a message's copy button copies the real text, which the user owns; a
//! selection copies what is drawn, so a key still hidden copies as its dots.

use crate::ui::Reported;
use std::{borrow::Cow, collections::HashSet, ops::Range};

use dusk_protocol::text::{Shown, mask_keys, show_keys};
use gpui_kit::{
    component::{
        ActiveTheme, Icon, Sizable,
        button::{Button, ButtonVariants},
        text::{
            InlineElement, InlineRenderContext, MarkdownNode, MarkdownParseContext, MarkdownPlugin,
            markdown_ast,
        },
    },
    *,
};

use crate::{ui::icons, workspace::Workspace};

/// The scheme of a key's eye in the markdown the text view parses. Any the model wrote
/// itself is cut before (`links::unschemed`), so only one made here can carry it.
pub const SCHEME: &str = "dusk-key:";
const NODE: &str = "dusk-key";

/// Whether keys are hidden, and the ones shown, by the text they are in and their place
/// among its keys. Beside the window's state, so a text view's eye can change it.
pub struct Keys {
    hide: bool,
    shown: HashSet<(SharedString, usize)>,
    /// Counts each change, so a kept text knows to draw its keys again.
    version: u64,
}

impl Default for Keys {
    /// Hidden until the core's status says otherwise, as the setting is on by default.
    fn default() -> Self {
        Self {
            hide: true,
            shown: HashSet::new(),
            version: 0,
        }
    }
}

impl Global for Keys {}

impl Keys {
    fn shown(&self, text: &str, n: usize) -> bool {
        self.shown
            .contains(&(SharedString::from(text.to_owned()), n))
    }
}

fn keys(cx: &App) -> Option<&Keys> {
    cx.try_global::<Keys>()
}

/// Whether keys are hidden now.
pub fn hidden(cx: &App) -> bool {
    keys(cx).is_none_or(|keys| keys.hide)
}

/// Follows the setting from the core's status; called as the window draws.
pub fn follow(hide: bool, cx: &mut App) {
    if keys(cx).is_some_and(|keys| keys.hide == hide) {
        return;
    }
    let keys = cx.default_global::<Keys>();
    keys.hide = hide;
    keys.version += 1;
}

/// Hides every key again, as when another chat is opened.
pub fn forget(cx: &mut App) {
    if keys(cx).is_none_or(|keys| keys.shown.is_empty()) {
        return;
    }
    let keys = cx.default_global::<Keys>();
    keys.shown.clear();
    keys.version += 1;
}

/// The count of changes, for a kept text to tell when to draw its keys again.
pub fn version(cx: &App) -> u64 {
    keys(cx).map_or(0, |keys| keys.version)
}

/// Shows key `n` of `text`, as the dev pictures do.
#[cfg(feature = "screenshot")]
pub fn show(text: SharedString, n: usize, cx: &mut App) {
    let keys = cx.default_global::<Keys>();
    keys.shown.insert((text, n));
    keys.version += 1;
}

/// Shows key `n` of `text`, or hides it again.
fn toggle(text: SharedString, n: usize, window: &mut Window, cx: &mut App) {
    let keys = cx.default_global::<Keys>();
    if !keys.shown.remove(&(text.clone(), n)) {
        keys.shown.insert((text, n));
    }
    keys.version += 1;
    redraw(window, cx);
}

/// Draws the window's views again: a kept view is drawn anew only when told so.
fn redraw(window: &mut Window, cx: &mut App) {
    if let Some(workspace) = Workspace::of(window, cx) {
        workspace.update(cx, |_, cx| cx.notify());
    }
    cx.refresh_windows();
}

/// Shows keys `0..count` of `text`, or hides them all when they are shown.
fn toggle_all(text: SharedString, count: usize, window: &mut Window, cx: &mut App) {
    let keys = cx.default_global::<Keys>();
    let any_hidden = (0..count).any(|n| !keys.shown.contains(&(text.clone(), n)));
    for n in 0..count {
        match any_hidden {
            true => keys.shown.insert((text.clone(), n)),
            false => keys.shown.remove(&(text.clone(), n)),
        };
    }
    keys.version += 1;
    redraw(window, cx);
}

/// `text` with every key hidden, for places with no room for an eye: previews in lists,
/// search hits, a quiet line. Nothing is hidden while the setting is off.
pub fn mask<'a>(text: &'a str, cx: &App) -> Cow<'a, str> {
    match hidden(cx) {
        true => mask_keys(text),
        false => Cow::Borrowed(text),
    }
}

/// `text` as drawn, its keys hidden unless shown under `name`. `growing` for words the
/// model still writes, so a key is never drawn whole while it streams.
fn drawn(name: &str, text: &str, growing: bool, cx: &App) -> Shown {
    if !hidden(cx) {
        return Shown {
            text: text.to_owned(),
            keys: Vec::new(),
        };
    }
    show_keys(text, growing, |n| {
        keys(cx).is_some_and(|keys| keys.shown(name, n))
    })
}

/// Markdown with each key as drawn: in prose, a link of our scheme the view draws as the
/// key and its eye. A link inside code would show as written, so there the key stays as
/// drawn: a code span that is only the key becomes the link instead, and a code block is
/// followed by a line of its keys, each with its eye. `text` must have had our schemes
/// cut already.
pub fn encode(name: &str, text: &str, growing: bool, cx: &App) -> String {
    let shown = drawn(name, text, growing, cx);
    if shown.keys.is_empty() {
        return shown.text;
    }
    // A name that cannot stand in a link's address leaves the keys without an eye.
    let addressable = !name.contains(['<', '>', '\n', '\\', ' ']);
    let (blocks, spans) = code(text);
    let chip = |n: usize, hidden: bool, words: &str| {
        let state = if hidden { 'h' } else { 's' };
        format!("[{}](<{SCHEME}{state}:{n}:{name}>)", escape(words))
    };
    // Each change to the text: a range and what stands there instead.
    let mut edits: Vec<(Range<usize>, String)> = Vec::new();
    let mut under: Vec<(usize, String)> = Vec::new();
    for (n, key) in shown.keys.iter().enumerate() {
        let words = &shown.text[key.at.clone()];
        let source = key.source.clone();
        let inside = |range: &Range<usize>| range.start <= source.start && source.end <= range.end;
        let crosses = |range: &Range<usize>| range.start < source.end && source.start < range.end;
        if !addressable || words.contains('\n') || in_address(text, &source) {
            edits.push((source, words.to_owned()));
        } else if let Some(block) = blocks.iter().find(|block| crosses(block)) {
            if inside(block) {
                under.push((block.end, chip(n, key.hidden, words)));
            }
            edits.push((source, words.to_owned()));
        } else if let Some(span) = spans.iter().find(|span| crosses(span)) {
            let alone =
                inside(span) && span.start + 1 == source.start && source.end + 1 == span.end;
            match alone {
                true => edits.push((span.clone(), chip(n, key.hidden, words))),
                false => edits.push((source, words.to_owned())),
            }
        } else {
            edits.push((source, chip(n, key.hidden, words)));
        }
    }
    // The keys of a block on a line of their own after it.
    let mut at = 0;
    while at < under.len() {
        let end = under[at].0;
        let line: Vec<&str> = under[at..]
            .iter()
            .take_while(|(block, _)| *block == end)
            .map(|(_, chip)| chip.as_str())
            .collect();
        at += line.len();
        let lead = if text[..end].ends_with('\n') {
            "\n"
        } else {
            "\n\n"
        };
        edits.push((end..end, format!("{lead}{}\n\n", line.join(" "))));
    }
    edits.sort_by_key(|(range, _)| (range.start, range.end));
    let mut out = String::with_capacity(text.len() + edits.len() * 48);
    let mut from = 0;
    for (range, words) in edits {
        // A key inside a span already replaced whole is part of that edit.
        if range.start < from {
            continue;
        }
        out.push_str(&text[from..range.start]);
        out.push_str(&words);
        from = range.end;
    }
    out.push_str(&text[from..]);
    out
}

/// Markdown punctuation escaped, so the key reads as written inside a link's words.
fn escape(words: &str) -> String {
    let mut out = String::with_capacity(words.len() + 4);
    for c in words.chars() {
        if c.is_ascii_punctuation() {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Where code stands in markdown, by the same lines as `links::linkify`: closed fenced
/// blocks from their first line to the end of their last, and as spans, single-backtick
/// spans, lines with a double backtick and a block still open at the end.
fn code(text: &str) -> (Vec<Range<usize>>, Vec<Range<usize>>) {
    let (mut blocks, mut spans) = (Vec::new(), Vec::new());
    let mut open: Option<usize> = None;
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let start = at;
        at += line.len();
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            match open.take() {
                Some(first) => blocks.push(first..at),
                None => open = Some(start),
            }
            continue;
        }
        if open.is_some() {
            continue;
        }
        if line.contains("``") {
            spans.push(start..at);
            continue;
        }
        let mut rest = start;
        while let Some(tick) = text[rest..at].find('`') {
            let tick = rest + tick;
            let Some(close) = text[tick + 1..at].find('`') else {
                break;
            };
            let close = tick + 1 + close;
            spans.push(tick..close + 1);
            rest = close + 1;
        }
    }
    // Still being written: its keys stay as drawn, with no line under it yet.
    if let Some(first) = open {
        spans.push(first..text.len());
    }
    (blocks, spans)
}

/// Whether the key stands inside an address or a link's target, where a link of ours
/// would break the one it is in.
fn in_address(text: &str, key: &Range<usize>) -> bool {
    let start = text[..key.start]
        .rfind(char::is_whitespace)
        .map_or(0, |at| at + 1);
    let end = text[key.end..]
        .find(char::is_whitespace)
        .map_or(text.len(), |at| key.end + at);
    let word = &text[start..end];
    word.contains("://") || word.contains("](") || text[..key.start].ends_with('<')
}

/// A key in the markdown: the text it is in, its place among that text's keys, and
/// whether it is hidden.
struct Chip {
    name: SharedString,
    n: usize,
    hidden: bool,
}

/// The plugin that draws each key with its eye.
pub struct KeyChip;

impl MarkdownPlugin for KeyChip {
    fn name(&self) -> &str {
        NODE
    }

    fn parse(
        &self,
        node: &markdown_ast::Node,
        _cx: &MarkdownParseContext<'_>,
    ) -> Option<MarkdownNode> {
        let markdown_ast::Node::Link(link) = node else {
            return None;
        };
        let rest = link.url.strip_prefix(SCHEME)?;
        let (state, rest) = rest.split_once(':')?;
        let (n, name) = rest.split_once(':')?;
        let chip = Chip {
            name: SharedString::from(name.to_owned()),
            n: n.parse().ok()?,
            hidden: state == "h",
        };
        let mut words = String::new();
        for child in &link.children {
            let markdown_ast::Node::Text(text) = child else {
                return None;
            };
            words.push_str(&text.value);
        }
        // A selection copies the key as drawn: its dots while it is hidden.
        Some(
            MarkdownNode::new(NODE, chip)
                .text(words.clone())
                .markdown(words)
                .accessibility_label(SharedString::from("Key")),
        )
    }

    fn render_inline(
        &self,
        node: &MarkdownNode,
        context: &InlineRenderContext,
        _window: &mut Window,
        cx: &mut App,
    ) -> Option<InlineElement> {
        let chip = node.data::<Chip>()?;
        let muted = cx.theme().muted_foreground;
        let (name, n) = (chip.name.clone(), chip.n);
        let size = context.font_size() * 0.9;
        Some(InlineElement::new(
            div()
                .id(SharedString::from(format!("key-{name}-{n}")))
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .cursor_pointer()
                .child(node.as_text().to_owned())
                .child(
                    Icon::default()
                        .path(if chip.hidden {
                            icons::EYE
                        } else {
                            icons::EYE_OFF
                        })
                        .size(size)
                        .text_color(muted),
                )
                .on_press("chat.key_eye", move |_, window, cx| {
                    cx.stop_propagation();
                    toggle(name.clone(), n, window, cx);
                }),
        ))
    }
}

/// A plain text, such as a step's output or a thought, with its keys hidden unless shown
/// under `name`, and when it has any, the eye that shows them all or hides them again.
pub fn plain(name: &str, text: &str, growing: bool, cx: &App) -> (String, Option<Button>) {
    let shown = drawn(name, text, growing, cx);
    if shown.keys.is_empty() {
        return (shown.text, None);
    }
    let hidden = shown.keys.iter().any(|key| key.hidden);
    let count = shown.keys.len();
    let label = match (hidden, count) {
        (true, 1) => "Show key",
        (true, _) => "Show keys",
        (false, 1) => "Hide key",
        (false, _) => "Hide keys",
    };
    let name = SharedString::from(name.to_owned());
    let eye = Button::new(SharedString::from(format!("keys-{name}")))
        .ghost()
        .xsmall()
        .icon(Icon::default().path(if hidden { icons::EYE } else { icons::EYE_OFF }))
        .label(label)
        .on_press("chat.keys_eye", move |_, window, cx| {
            cx.stop_propagation();
            toggle_all(name.clone(), count, window, cx);
        });
    (shown.text, Some(eye))
}

#[cfg(test)]
mod tests {
    use super::{code, escape, in_address};

    // `gpui_kit::*` brings in the toolkit's own `test` macro; this is the standard one.
    #[::core::prelude::v1::test]
    fn code_is_found_where_linkify_finds_it() {
        let text = "a `sk-x` b\n```\nkey\n```\nplain ``x`` line\nend\n```\nopen";
        let (blocks, spans) = code(text);
        let at = |word: &str| text.find(word).unwrap_or(usize::MAX);
        let block = text.find("```").unwrap_or(0)..text.find("plain").unwrap_or(0);
        assert_eq!(blocks, [block]);
        let in_span = |word: &str| spans.iter().any(|span| span.contains(&at(word)));
        assert!(in_span("sk-x") && in_span("plain") && in_span("open"));
        assert!(!in_span("a ") && !in_span("end"));
    }

    #[::core::prelude::v1::test]
    fn a_key_in_an_address_gets_no_link() {
        let text = "see https://x.test/?k=sk-abc and <sk-def> or (sk-ghi)";
        let at = |word: &str| {
            let start = text.find(word).unwrap_or(0);
            start..start + word.len()
        };
        assert!(in_address(text, &at("sk-abc")));
        assert!(in_address(text, &at("sk-def")));
        assert!(!in_address(text, &at("sk-ghi")));
        assert_eq!(escape("a_b-c"), "a\\_b\\-c");
    }
}
