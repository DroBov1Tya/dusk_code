//! Model output as markdown, drawn with DOM text nodes and elements only: there is no
//! HTML path, so what the model writes can only be text. Links open only if they are
//! http(s); pictures are never fetched, they show as their description. In an assistant's
//! text a `{{tone: label}}` is a coloured label, found by the protocol's parser. Keys
//! in any text run are drawn hidden with an eye (see `keys`).

use super::keys::{KeyView, hiding};
use dusk_protocol::thread::{Span, Tone, marks};
use leptos::{html, prelude::*};
use pulldown_cmark::{
    CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd, TextMergeStream,
};
use wasm_bindgen::JsCast;
use web_sys::{Document, Element, Node};

#[component]
pub fn Markdown(
    #[prop(into)] text: Signal<String>,
    /// Draw `{{tone: label}}` as labels: for the assistant's own text only.
    #[prop(optional)]
    marks: bool,
    /// The text is still being written: a key at its end is held hidden while it grows.
    #[prop(optional, into)]
    growing: Signal<bool>,
) -> impl IntoView {
    let root = NodeRef::<html::Div>::new();
    let keys = KeyView::new();
    super::link_card::listen();
    // A memo, so a status that changes something else does not draw the text again.
    let hide = Memo::new(move |_| hiding());
    Effect::new(move |_| {
        let source = text.get();
        let keys = Keys {
            view: keys,
            hide: hide.get(),
            growing: growing.get(),
        };
        if let Some(root) = root.get() {
            draw(&root, &source, marks, keys);
            // A block still being written is not folded under the reader's eyes.
            if !keys.growing {
                fold_code(&root);
            }
            super::pull_link::claim(&root);
        }
    });
    view! { <div class="md" node_ref=root on:click=move |event| {
        if !toggle_code(&event) {
            keys.click(&event);
        }
    }></div> }
}

/// Rows of a code block shown before it is unfolded, as the desktop shows a long diff.
const CODE_ROWS: usize = 14;

/// Folds each code block longer than `CODE_ROWS` lines to its first ones, with a button
/// under it that says how many more there are.
fn fold_code(root: &Element) {
    let (Ok(blocks), Some(document)) = (root.query_selector_all("pre"), root.owner_document())
    else {
        return;
    };
    for at in 0..blocks.length() {
        let Some(pre) = blocks
            .item(at)
            .and_then(|node| node.dyn_into::<Element>().ok())
        else {
            continue;
        };
        let lines = pre
            .text_content()
            .unwrap_or_default()
            .trim_end()
            .lines()
            .count();
        if lines <= CODE_ROWS {
            continue;
        }
        let more = lines - CODE_ROWS;
        let button = make(&document, "button");
        let _ = button.set_attribute("type", "button");
        let _ = button.set_attribute("class", "fold-toggle");
        let _ = button.set_attribute("aria-expanded", "false");
        let _ = button.set_attribute("data-more", &more.to_string());
        button.set_text_content(Some(&more_lines(more)));
        let _ = pre.class_list().add_1("folded");
        if let Some(parent) = pre.parent_node() {
            let _ = parent.insert_before(&button, pre.next_sibling().as_ref());
        }
    }
}

fn more_lines(count: usize) -> String {
    match count {
        1 => "Show 1 more line".to_owned(),
        n => format!("Show {n} more lines"),
    }
}

/// Opens or folds the code block before a clicked fold button; false for any other click.
fn toggle_code(event: &web_sys::Event) -> bool {
    let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
        return false;
    };
    let Ok(Some(button)) = target.closest("button.fold-toggle") else {
        return false;
    };
    let Some(pre) = button.previous_element_sibling() else {
        return false;
    };
    let open = pre
        .class_list()
        .toggle("folded")
        .is_ok_and(|folded| !folded);
    let more = button
        .get_attribute("data-more")
        .and_then(|more| more.parse().ok())
        .unwrap_or(0);
    let _ = button.set_attribute("aria-expanded", if open { "true" } else { "false" });
    button.set_text_content(Some(&if open {
        "Show less".to_owned()
    } else {
        more_lines(more)
    }));
    true
}

/// How the keys of one drawing are drawn.
#[derive(Clone, Copy)]
struct Keys {
    view: KeyView,
    hide: bool,
    growing: bool,
}

/// Whether `url` may be followed from a message: http(s) only.
pub fn safe_link(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    lower.starts_with("https://") || lower.starts_with("http://")
}

fn draw(root: &Element, source: &str, with_marks: bool, keys: Keys) {
    let Some(document) = root.owner_document() else {
        return;
    };
    root.set_text_content(None);
    keys.view.restart();
    let mut stack: Vec<Element> = vec![root.clone()];
    // Labels are never read in code.
    let mut in_code = false;
    let options =
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    // Text runs merged, so a key is never split across two of them.
    let events: Vec<Event> = TextMergeStream::new(Parser::new_ext(source, options)).collect();
    // Only the last run is at the growing end of the text.
    let last = events.iter().rposition(|e| {
        matches!(
            e,
            Event::Text(_) | Event::Code(_) | Event::Html(_) | Event::InlineHtml(_)
        )
    });
    for (at, event) in events.into_iter().enumerate() {
        let keys = Keys {
            growing: keys.growing && Some(at) == last,
            ..keys
        };
        match event {
            Event::Start(tag) => {
                in_code |= matches!(tag, Tag::CodeBlock(_));
                if let Some((outer, inner)) = open(&document, &tag) {
                    append(&stack, &outer);
                    stack.push(inner);
                }
            }
            Event::End(end) => {
                in_code &= !matches!(end, TagEnd::CodeBlock);
                if closes_element(&end) && stack.len() > 1 {
                    stack.pop();
                }
            }
            Event::Text(text) if with_marks && !in_code => {
                add_marked(&document, &stack, &text, keys);
            }
            Event::Text(text) => add_keyed(&document, &stack, &text, keys),
            Event::Code(code) => {
                let element = make(&document, "code");
                keys.view
                    .add(&document, &element, &code, keys.growing, keys.hide);
                append(&stack, &element);
            }
            // Raw HTML in a message is shown as the characters it is.
            Event::Html(html) | Event::InlineHtml(html) => {
                add_keyed(&document, &stack, &html, keys)
            }
            Event::SoftBreak => add_text(&document, &stack, " "),
            Event::HardBreak => append(&stack, &make(&document, "br")),
            Event::Rule => append(&stack, &make(&document, "hr")),
            Event::TaskListMarker(done) => {
                add_text(&document, &stack, if done { "[x] " } else { "[ ] " });
            }
            _ => {}
        }
    }
}

fn make(document: &Document, tag: &str) -> Element {
    document.create_element(tag).expect("a known tag name")
}

fn append(stack: &[Element], child: &Element) {
    if let Some(parent) = stack.last() {
        let node: &Node = child.as_ref();
        let _ = parent.append_child(node);
    }
}

fn add_text(document: &Document, stack: &[Element], text: &str) {
    if let Some(parent) = stack.last() {
        let node = document.create_text_node(text);
        let _ = parent.append_child(&node);
    }
}

/// A text run with its keys hidden, each with its eye.
fn add_keyed(document: &Document, stack: &[Element], text: &str, keys: Keys) {
    if let Some(parent) = stack.last() {
        keys.view
            .add(document, parent, text, keys.growing, keys.hide);
    }
}

/// A text run as the protocol splits it: the words as they are and each label as a span
/// of its own, always a text node.
fn add_marked(document: &Document, stack: &[Element], text: &str, keys: Keys) {
    for piece in pieces(text) {
        match piece {
            Piece::Text(text) => add_keyed(document, stack, text, keys),
            Piece::Mark { class, text } => {
                let span = make(document, "span");
                span.set_class_name(class);
                keys.view
                    .add(document, &span, text, keys.growing, keys.hide);
                append(stack, &span);
            }
        }
    }
}

#[derive(Debug, PartialEq)]
enum Piece<'a> {
    Text(&'a str),
    Mark { class: &'static str, text: &'a str },
}

fn pieces(text: &str) -> Vec<Piece<'_>> {
    marks(text)
        .into_iter()
        .map(|span| match span {
            Span::Text(text) => Piece::Text(text),
            Span::Mark { tone, text } => Piece::Mark {
                class: tone_class(tone),
                text,
            },
        })
        .collect()
}

/// The tones are a closed set; each is a class of the stylesheet, so the model never
/// names a colour.
fn tone_class(tone: Tone) -> &'static str {
    match tone {
        Tone::Neutral => "tone tone-neutral",
        Tone::Info => "tone tone-info",
        Tone::Success => "tone tone-success",
        Tone::Warning => "tone tone-warning",
        Tone::Danger => "tone tone-danger",
        Tone::Accent => "tone tone-accent",
    }
}

fn heading(level: HeadingLevel) -> &'static str {
    match level {
        HeadingLevel::H1 => "h1",
        HeadingLevel::H2 => "h2",
        HeadingLevel::H3 => "h3",
        HeadingLevel::H4 => "h4",
        HeadingLevel::H5 => "h5",
        HeadingLevel::H6 => "h6",
    }
}

/// The element a tag opens, and the one inside it that its content goes to (a code block
/// is `pre > code`); none for a tag that is only a marker here.
fn open(document: &Document, tag: &Tag) -> Option<(Element, Element)> {
    let element = match tag {
        Tag::Paragraph => make(document, "p"),
        Tag::Heading { level, .. } => make(document, heading(*level)),
        Tag::BlockQuote(_) => make(document, "blockquote"),
        Tag::CodeBlock(kind) => {
            let pre = make(document, "pre");
            let code = make(document, "code");
            if let CodeBlockKind::Fenced(language) = kind {
                let language: String = language
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '+')
                    .collect();
                if !language.is_empty() {
                    let _ = code.set_attribute("data-lang", &language);
                }
            }
            let _ = pre.append_child(&code);
            return Some((pre, code));
        }
        Tag::List(Some(_)) => make(document, "ol"),
        Tag::List(None) => make(document, "ul"),
        Tag::Item => make(document, "li"),
        Tag::Table(_) => make(document, "table"),
        Tag::TableHead => make(document, "thead"),
        Tag::TableRow => make(document, "tr"),
        Tag::TableCell => make(document, "td"),
        Tag::Emphasis => make(document, "em"),
        Tag::Strong => make(document, "strong"),
        Tag::Strikethrough => make(document, "del"),
        Tag::Link { dest_url, .. } => {
            let link = make(document, "a");
            if safe_link(dest_url) {
                let _ = link.set_attribute("href", dest_url.trim());
                let _ = link.set_attribute("target", "_blank");
                let _ = link.set_attribute("rel", "noopener noreferrer nofollow");
            }
            link
        }
        Tag::Image { .. } => make(document, "span"),
        _ => return None,
    };
    Some((element.clone(), element))
}

fn closes_element(end: &TagEnd) -> bool {
    matches!(
        end,
        TagEnd::Paragraph
            | TagEnd::Heading(_)
            | TagEnd::BlockQuote(_)
            | TagEnd::CodeBlock
            | TagEnd::List(_)
            | TagEnd::Item
            | TagEnd::Table
            | TagEnd::TableHead
            | TagEnd::TableRow
            | TagEnd::TableCell
            | TagEnd::Emphasis
            | TagEnd::Strong
            | TagEnd::Strikethrough
            | TagEnd::Link
            | TagEnd::Image
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_tone_has_its_own_class() {
        for tone in Tone::ALL {
            let text = format!("a {{{{{}: word}}}} b", tone.name());
            assert_eq!(
                pieces(&text),
                [
                    Piece::Text("a "),
                    Piece::Mark {
                        class: tone_class(tone),
                        text: "word"
                    },
                    Piece::Text(" b")
                ]
            );
            assert_eq!(tone_class(tone), format!("tone tone-{}", tone.name()));
        }
    }

    #[test]
    fn an_unknown_tone_stays_the_text_it_was_written_as() {
        assert_eq!(
            pieces("{{purple: word}}"),
            [Piece::Text("{{purple: word}}")]
        );
        assert_eq!(
            pieces("{{red; background:url(x): w}}"),
            [Piece::Text("{{red; background:url(x): w}}")]
        );
    }

    #[test]
    fn a_hostile_label_stays_text() {
        for hostile in [
            "{{danger: <img src=x onerror=alert(1)>}}",
            "{{info: [click](javascript:x)}}",
            "{{success: `code`}}",
            "{{accent: a\u{202e}b}}",
        ] {
            assert_eq!(pieces(hostile), [Piece::Text(hostile)], "{hostile}");
        }
        // Only the label's own words reach a span, as text.
        let found = pieces("{{warning: <b>}}");
        assert_eq!(found, [Piece::Text("{{warning: <b>}}")]);
    }
}
