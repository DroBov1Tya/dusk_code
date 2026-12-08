//! A listing's window, as a store page: the gallery (the cover, then the screenshots with
//! their captions, a strip to jump, arrows and the Left and Right keys), the whole
//! description and "More in" its category on the left; its name, source, facts,
//! categories and tags, state, warnings, what it may do, its page and its dates on the
//! right. Nothing is installed from here.

use dusk_protocol::plugin::{Filed, Kind, Listing, category_label, category_words, source_label};
use leptos::prelude::*;

use super::{Shop, card, placeholder::Picture, row, shots_key};
use crate::ui::{Icon, IconName};

pub fn window(shop: Shop, source: String, name: String) -> impl IntoView {
    let close = move || shop.window.set(None);
    let Some(listing) = shop.find(&source, &name) else {
        return view! { <div class="overlay" on:click=move |_| close()></div> }.into_any();
    };
    let count = 1 + listing.screenshots.len();
    let step = move |by: isize| {
        shop.gallery
            .update(|index| *index = (*index as isize + by).clamp(0, count as isize - 1) as usize)
    };
    // The window takes the keys as it opens, so Left and Right step the gallery at once.
    let node = NodeRef::<leptos::html::Div>::new();
    Effect::new(move || {
        if let Some(window) = node.get() {
            let _ = window.focus();
        }
    });
    view! {
        <div class="overlay" on:click=move |_| close()>
            <div class="window store-window" node_ref=node role="dialog" aria-modal="true" aria-label=listing.name.clone()
                tabindex="-1" on:click=|ev| ev.stop_propagation()
                on:keydown=move |ev| match ev.key().as_str() {
                    "ArrowLeft" => step(-1),
                    "ArrowRight" => step(1),
                    // The page under it would take Escape as "back" too.
                    "Escape" => {
                        ev.stop_propagation();
                        close();
                    }
                    _ => {}
                }>
                <div class="window-head"><b>{listing.name.clone()}</b><span class="grow"></span>
                    <button class="icon" aria-label="Close" data-ui="workshop.close_details" on:click=move |_| close()><Icon name=IconName::Close /></button></div>
                <div class="store-page">
                    <div class="store-main">
                        {gallery(shop, &listing, step)}
                        <h3>"About"</h3>
                        <p>{listing.description.clone()}</p>
                        {more_in(shop, &listing)}
                    </div>
                    {side(shop, &listing)}
                </div>
            </div>
        </div>
    }
    .into_any()
}

fn gallery(shop: Shop, listing: &Listing, step: impl Fn(isize) + Copy + 'static) -> impl IntoView {
    let shots = shop
        .shots
        .with(|shots| shots.get(&shots_key(listing)).cloned().unwrap_or_default());
    let cover = match shop.picture(listing.cover.as_ref().map(|cover| cover.sha256.as_str())) {
        Picture::Shown(url) => Some(url),
        _ => None,
    };
    let mut media: Vec<(Option<String>, Option<String>)> = vec![(cover, None)];
    for (url, about) in shots.into_iter().zip(&listing.screenshots) {
        media.push(((!url.is_empty()).then_some(url), about.caption.clone()));
    }
    let count = media.len();
    let index = shop.gallery.get().min(count - 1);
    let (shown, caption) = media[index].clone();
    let picture = |url: Option<String>, name: &str, listing: &Listing| match url {
        Some(url) => view! { <div class="art fit"><img src=url alt="" /></div> }.into_any(),
        None => view! { <div class="art">{card::art(listing.kind, name, Picture::Missing)}</div> }
            .into_any(),
    };
    let thumbs = media
        .iter()
        .enumerate()
        .map(|(each, (url, _))| {
            view! {
                <button class="thumb" class:active=each == index aria-label=format!("Picture {}", each + 1)
                    data-ui="workshop.picture" on:click=move |_| shop.gallery.set(each)>{picture(url.clone(), &listing.name, listing)}</button>
            }
        })
        .collect_view();
    view! {
        <div class="media">
            <div class="stage">
                {picture(shown, &listing.name, listing)}
                {(count > 1).then(|| view! {
                    <button class="round back" aria-label="Previous picture" data-ui="workshop.previous_picture" on:click=move |_| step(-1)><Icon name=IconName::ChevronLeft /></button>
                    <button class="round next" aria-label="Next picture" data-ui="workshop.next_picture" on:click=move |_| step(1)><Icon name=IconName::ChevronRight /></button>
                })}
            </div>
            {caption.map(|text| view! { <p class="caption muted">{text}</p> })}
            {(count > 1).then(|| view! { <div class="strip">{thumbs}</div> })}
        </div>
    }
}

fn side(shop: Shop, listing: &Listing) -> impl IntoView {
    let source = match source_label(&listing.source) {
        "" => "duskcode",
        source => source,
    };
    let state = match (&listing.installed, &listing.update) {
        (Some(_), None) if listing.kind == Kind::Connector => "Added to your connectors".to_owned(),
        (None, _) if listing.incompatible.is_some() => {
            "It cannot be installed in this version of Dusk Code".to_owned()
        }
        (None, _) if listing.kind == Kind::Connector => {
            "Add it in the desktop app or the terminal".to_owned()
        }
        (Some(_), Some(update)) => format!("Installed; update to {update} in the desktop app"),
        (Some(version), None) => format!("Installed, {version}"),
        (None, _) => "Install it in the desktop app or the terminal".to_owned(),
    };
    let warnings: Vec<String> =
        listing
            .unvouched()
            .into_iter()
            .chain(listing.clash.then(|| {
                "Another source offers the same name; check where it comes from.".to_owned()
            }))
            .chain(listing.unfit.clone())
            .collect();
    // What a listing this duskcode cannot read asks for is not known.
    let permissions = (matches!(listing.kind, Kind::Plugin | Kind::Connector)
        && listing.incompatible.is_none())
    .then(|| {
        let lines = if listing.permissions.is_empty() {
            vec!["Nothing beyond its own folder".to_owned()]
        } else {
            listing.permissions.clone()
        };
        view! { <p class="menu-title">"It may"</p><ul class="plain">{lines.into_iter().map(|line| view! { <li>{line}</li> }).collect_view()}</ul> }
    });
    let pack = (listing.kind == Kind::Pack).then(|| {
        let opened = listing.name.clone();
        view! {
            <p class="menu-title">{format!("{} skills", listing.skills.len())}</p>
            <ul class="plain">{listing.skills.iter().map(|skill| {
                // The pack is the context, so a skill goes by its own name.
                let short = skill.strip_prefix(&format!("{}/", listing.name)).unwrap_or(skill).to_owned();
                view! { <li title=skill.clone()>{short}</li> }
            }).collect_view()}</ul>
            <button class="link" data-ui="workshop.open_pack" on:click=move |_| { shop.window.set(None); shop.open.set(Some(opened.clone())); }>"Open the pack's page"</button>
        }
    });
    let day = |text: &Option<String>| {
        text.as_deref()
            .and_then(|text| text.get(..10))
            .map(str::to_owned)
    };
    let dates = [
        ("Released", day(&listing.created)),
        ("Updated", day(&listing.updated)),
    ]
    .into_iter()
    .filter_map(|(label, date)| date.map(|date| view! { <dt>{label}</dt><dd>{date}</dd> }))
    .collect_view();
    let homepage = listing
        .homepage
        .clone()
        .filter(|url| url.starts_with("https://"))
        .map(|url| view! { <a class="link" href=url target="_blank" rel="noopener noreferrer"><Icon name=IconName::ExternalLink />"Its page"</a> });
    view! {
        <aside class="store-side">
            <span class="vendor">{format!("From {source}")}</span>
            {card::facts(listing)}
            {chips(listing)}
            <p class="state">{state}</p>
            {warnings.into_iter().map(|text| view! { <p class="warn"><Icon name=IconName::TriangleAlert />{text}</p> }).collect_view()}
            {permissions}
            {pack}
            <dl class="dates">{dates}</dl>
            {homepage}
        </aside>
    }
}

/// Its categories, its primary first, then its tags, as quiet chips.
fn chips(listing: &Listing) -> Option<AnyView> {
    let words: Vec<String> = category_words(listing)
        .into_iter()
        .map(category_label)
        .chain(listing.tags.iter().cloned())
        .collect();
    (!words.is_empty()).then(|| {
        view! { <div class="tags">{words.into_iter().map(|word| view! { <span class="tag">{word}</span> }).collect_view()}</div> }
            .into_any()
    })
}

/// Up to four other listings filed where this one is, each opening its own window.
fn more_in(shop: Shop, listing: &Listing) -> Option<AnyView> {
    let filed = Filed::of(listing);
    let others: Vec<Listing> = shop.list.with_untracked(|list| {
        list.iter()
            .flat_map(|list| &list.listings)
            .filter(|other| Filed::of(other) == filed)
            .filter(|other| !(other.source == listing.source && other.name == listing.name))
            .take(4)
            .cloned()
            .collect()
    });
    (!others.is_empty()).then(|| {
        view! {
            <h3>{format!("More in {}", filed.label())}</h3>
            <div class="tile-rows">{others.into_iter().map(|other| row::tile(shop, other)).collect_view()}</div>
        }
        .into_any()
    })
}
