//! A web link in chat text, under the pointer for a moment, shows a small card: a globe
//! and the link's host, a button that opens it in a new tab, and the page's title and
//! description as the core read them (`Request::LinkPreview`). Nothing of the page is
//! loaded here, no picture and no frame, and every word goes in as a text node. Each
//! address is asked once and its answer kept while the page lives. With
//! `appearance.link_previews` off there is no card and no request; a pull request's chip
//! keeps its own card.

use super::markdown::safe_link;
use crate::{api, state::state};
use dusk_protocol::system::LinkPreview;
use leptos::prelude::{TimeoutHandle, WithUntracked, set_timeout_with_handle};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::time::Duration;
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{Document, Element, HtmlElement};

/// How long the pointer rests on a link before its card comes.
const SHOW_AFTER: Duration = Duration::from_millis(400);
/// How long the card stays once the pointer left, so it can be reached.
const HIDE_AFTER: Duration = Duration::from_millis(200);
/// How many answers the page keeps.
const KEPT: usize = 256;
/// The room between the link and its card, in CSS pixels.
const GAP: f64 = 6.0;

/// The card on screen, for the link it belongs to.
struct Card {
    link: Element,
    url: String,
    root: Element,
}

#[derive(Default)]
struct Hover {
    /// The link the pointer rests on, and the timer that shows its card.
    pending: Option<(Element, TimeoutHandle)>,
    card: Option<Card>,
    hiding: Option<TimeoutHandle>,
}

/// The answers by address, oldest first; `None` while one is asked.
#[derive(Default)]
struct Answers {
    by_url: HashMap<String, Option<Option<LinkPreview>>>,
    order: VecDeque<String>,
}

thread_local! {
    static HOVER: RefCell<Hover> = RefCell::default();
    static ANSWERS: RefCell<Answers> = RefCell::default();
    static LISTENING: Cell<bool> = const { Cell::new(false) };
}

/// Starts following the pointer over the page's links, once for the page.
pub fn listen() {
    if LISTENING.replace(true) {
        return;
    }
    let Some(document) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    let over = Closure::<dyn FnMut(web_sys::Event)>::new(|event: web_sys::Event| over(&event));
    let _ = document.add_event_listener_with_callback("mouseover", over.as_ref().unchecked_ref());
    over.forget();
    // A card stays by its link as anything scrolls.
    let scrolled = Closure::<dyn FnMut()>::new(follow);
    let _ = document.add_event_listener_with_callback_and_bool(
        "scroll",
        scrolled.as_ref().unchecked_ref(),
        true,
    );
    scrolled.forget();
}

fn enabled() -> bool {
    state()
        .status
        .with_untracked(|s| s.as_ref().is_some_and(|s| s.link_previews))
}

/// The web link of chat text that `element` is in, when it may have a card.
fn web_link(element: &Element) -> Option<Element> {
    let link = element.closest(".md a[href]").ok().flatten()?;
    let href = link.get_attribute("href")?;
    (safe_link(&href) && !link.class_list().contains("pr-chip")).then_some(link)
}

fn over(event: &web_sys::Event) {
    let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
        return;
    };
    HOVER.with_borrow_mut(|hover| {
        // On the card itself: it stays.
        if target.closest(".link-card").ok().flatten().is_some() {
            if let Some(hiding) = hover.hiding.take() {
                hiding.clear();
            }
            return;
        }
        let link = web_link(&target).filter(|_| enabled());
        let Some(link) = link else {
            if let Some((_, pending)) = hover.pending.take() {
                pending.clear();
            }
            if hover.card.is_some() && hover.hiding.is_none() {
                hover.hiding = set_timeout_with_handle(hide, HIDE_AFTER).ok();
            }
            return;
        };
        if let Some(hiding) = hover.hiding.take() {
            hiding.clear();
        }
        let same = |other: &Element| other.is_same_node(Some(&link));
        if hover.card.as_ref().is_some_and(|card| same(&card.link))
            || hover.pending.as_ref().is_some_and(|(at, _)| same(at))
        {
            return;
        }
        if let Some((_, pending)) = hover.pending.take() {
            pending.clear();
        }
        let shown = link.clone();
        if let Ok(timer) = set_timeout_with_handle(move || show(shown), SHOW_AFTER) {
            hover.pending = Some((link, timer));
        }
    });
}

/// Takes the card away.
fn hide() {
    HOVER.with_borrow_mut(|hover| {
        if let Some(hiding) = hover.hiding.take() {
            hiding.clear();
        }
        if let Some(card) = hover.card.take() {
            card.root.remove();
        }
    });
}

/// Puts the card by its link again, or takes it away when the link left the page.
fn follow() {
    let shown = HOVER.with_borrow(|hover| {
        hover
            .card
            .as_ref()
            .map(|card| (card.root.clone(), card.link.clone()))
    });
    match shown {
        Some((root, link)) if link.is_connected() => place(&root, &link),
        Some(_) => hide(),
        None => {}
    }
}

fn show(link: Element) {
    hide();
    HOVER.with_borrow_mut(|hover| hover.pending = None);
    // The link may have become a chip, or left the page, while the pointer rested.
    if !link.is_connected() || web_link(&link).is_none() {
        return;
    }
    let (Some(document), Some(url)) = (link.owner_document(), link.get_attribute("href")) else {
        return;
    };
    let url = url.trim().to_owned();
    let Some(body) = document.body() else {
        return;
    };
    let root = append(&document, &body, "div", "link-card", "");
    let _ = root.set_attribute("aria-label", "Link preview");
    let head = append(&document, &root, "div", "link-card-head", "");
    globe(&document, &head);
    let host = web_sys::Url::new(&url)
        .map(|parsed| parsed.host())
        .unwrap_or_else(|_| url.clone());
    append(&document, &head, "span", "link-card-host", &host);
    let open = append(&document, &head, "a", "link-card-open", "Open");
    let _ = open.set_attribute("href", &url);
    let _ = open.set_attribute("target", "_blank");
    let _ = open.set_attribute("rel", "noopener noreferrer");
    HOVER.with_borrow_mut(|hover| {
        hover.card = Some(Card {
            link: link.clone(),
            url: url.clone(),
            root: root.clone(),
        });
    });
    match ANSWERS.with_borrow(|answers| answers.by_url.get(&url).cloned()) {
        Some(Some(answer)) => fill(&root, answer.as_ref()),
        // Asked already: the answer fills the card when it comes.
        Some(None) => {}
        None => ask(url),
    }
    place(&root, &link);
}

/// Asks the core about `url`, once, and fills its card if it is still shown.
fn ask(url: String) {
    ANSWERS.with_borrow_mut(|answers| {
        answers.by_url.insert(url.clone(), None);
        answers.order.push_back(url.clone());
        while answers.order.len() > KEPT {
            if let Some(oldest) = answers.order.pop_front() {
                answers.by_url.remove(&oldest);
            }
        }
    });
    leptos::task::spawn_local(async move {
        // A page the core cannot read is asked no more than one it can.
        let answer = api::link_preview(url.clone()).await.ok().flatten();
        ANSWERS.with_borrow_mut(|answers| {
            if let Some(kept) = answers.by_url.get_mut(&url) {
                *kept = Some(answer.clone());
            }
        });
        let shown = HOVER.with_borrow(|hover| {
            hover
                .card
                .as_ref()
                .filter(|card| card.url == url)
                .map(|card| (card.root.clone(), card.link.clone()))
        });
        if let Some((root, link)) = shown {
            fill(&root, answer.as_ref());
            place(&root, &link);
        }
    });
}

/// The page's title and description under the card's head, as text.
fn fill(root: &Element, answer: Option<&LinkPreview>) {
    let (Some(answer), Some(document)) = (answer, root.owner_document()) else {
        return;
    };
    if !answer.title.trim().is_empty() {
        append(
            &document,
            root,
            "div",
            "link-card-title",
            answer.title.trim(),
        );
    }
    if !answer.description.trim().is_empty() {
        append(
            &document,
            root,
            "div",
            "link-card-about",
            answer.description.trim(),
        );
    }
}

/// Puts the card under its link, or above it when there is no room below, inside the
/// window.
fn place(root: &Element, link: &Element) {
    let (Some(window), Some(card)) = (web_sys::window(), root.dyn_ref::<HtmlElement>()) else {
        return;
    };
    let width = window
        .inner_width()
        .ok()
        .and_then(|w| w.as_f64())
        .unwrap_or(0.0);
    let height = window
        .inner_height()
        .ok()
        .and_then(|h| h.as_f64())
        .unwrap_or(0.0);
    let rect = link.get_bounding_client_rect();
    let size = root.get_bounding_client_rect();
    let left = rect.left().min(width - size.width() - GAP).max(GAP);
    let below = rect.bottom() + GAP;
    let top = if below + size.height() > height && rect.top() - GAP - size.height() > 0.0 {
        rect.top() - GAP - size.height()
    } else {
        below
    };
    let style = card.style();
    let _ = style.set_property("left", &format!("{left}px"));
    let _ = style.set_property("top", &format!("{top}px"));
}

/// The globe from the page's icons, as the `Icon` component draws one.
fn globe(document: &Document, parent: &Element) {
    const SVG: &str = "http://www.w3.org/2000/svg";
    let (Ok(svg), Ok(link)) = (
        document.create_element_ns(Some(SVG), "svg"),
        document.create_element_ns(Some(SVG), "use"),
    ) else {
        return;
    };
    let _ = svg.set_attribute("class", "glyph");
    let _ = svg.set_attribute("viewBox", "0 0 24 24");
    let _ = svg.set_attribute("aria-hidden", "true");
    let _ = link.set_attribute("href", crate::ui::IconName::Globe.href());
    let _ = svg.append_child(&link);
    let _ = parent.append_child(&svg);
}

/// A child element with `text` as a text node.
fn append(document: &Document, parent: &Element, tag: &str, class: &str, text: &str) -> Element {
    let Ok(element) = document.create_element(tag) else {
        return parent.clone();
    };
    element.set_class_name(class);
    if !text.is_empty() {
        element.set_text_content(Some(text));
    }
    let _ = parent.append_child(&element);
    element
}
