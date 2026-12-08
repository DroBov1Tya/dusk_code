//! A listing as a row. A row of what is yours: a small icon, the name with the Verified
//! seal, one state chip and "Kind · source" under it, and a "..." menu. A row of a
//! section: the icon, the name with the seal and a "Not compatible" badge, one line of
//! text and "Kind · By author". The name opens the listing's window and stretches its
//! click over the row; it is cut short only when the row is too narrow for it, never by
//! the badge. Listing text is drawn as text nodes only.

use dusk_protocol::{
    catalog::SkillPack,
    client::SettingsRequest,
    plugin::{Incompatibility, Kind, Listing, Tier, source_label},
};
use leptos::{html, prelude::*};
use wasm_bindgen::JsCast;

use super::{Item, Popup, Shop, card, placeholder::Picture};
use crate::{
    api,
    state::state,
    ui::{Icon, IconName, run},
};

/// A pack's name as shown: its title, else its folder's name.
pub fn pack_title(pack: &SkillPack) -> String {
    match pack.title.is_empty() {
        true => pack.name.clone(),
        false => pack.title.clone(),
    }
}

/// The key of a row's "..." menu.
fn key(item: &Item) -> String {
    match item {
        Item::Listing(listing) => format!("{}/{}", listing.source, listing.name),
        Item::Pack(pack) => format!("pack:{}", pack.name),
    }
}

/// Whether the plugin `name` is installed here and switched off, as the status says.
fn plugin_off(name: &str) -> bool {
    state().status.with(|status| {
        status.as_ref().is_some_and(|status| {
            status
                .plugins
                .iter()
                .any(|plugin| plugin.name == name && !plugin.enabled)
        })
    })
}

/// Whether the plugin `name` is installed here and switched on.
fn plugin_on(name: &str) -> bool {
    state().status.with(|status| {
        status.as_ref().is_some_and(|status| {
            status
                .plugins
                .iter()
                .any(|plugin| plugin.name == name && plugin.enabled)
        })
    })
}

/// The one state a row of yours shows, if any.
fn state_chip(listing: &Listing) -> Option<&'static str> {
    if listing.update.is_some() {
        Some("Update available")
    } else if listing.incompatible.is_some() {
        Some(Incompatibility::BADGE)
    } else if listing.kind == Kind::Plugin && plugin_off(&listing.name) {
        Some("Off")
    } else if listing.tier == Tier::Local {
        Some("Local")
    } else {
        None
    }
}

/// "Kind · source", or the kind alone for a listing with no source.
fn kind_and_source(listing: &Listing) -> String {
    match source_label(&listing.source) {
        "" => card::kind_word(listing.kind).to_owned(),
        source => format!("{} \u{b7} {source}", card::kind_word(listing.kind)),
    }
}

/// "Kind · By author", or the kind alone when the list names no author.
fn kind_and_author(listing: &Listing) -> String {
    match listing.author.as_str() {
        "" => card::kind_word(listing.kind).to_owned(),
        author => format!("{} \u{b7} By {author}", card::kind_word(listing.kind)),
    }
}

/// A listing's icon: its cover, small, redrawn alone when the picture arrives.
fn icon(shop: Shop, listing: &Listing) -> impl IntoView {
    let (kind, name) = (listing.kind, listing.name.clone());
    let sha = listing.cover.as_ref().map(|cover| cover.sha256.clone());
    view! { <div class="row-icon">{move || card::art(kind, &name, shop.picture(sha.as_deref()))}</div> }
}

fn pack_icon(pack: &SkillPack) -> impl IntoView {
    view! { <div class="row-icon">{card::art(Kind::Pack, &pack_title(pack), Picture::Missing)}</div> }
}

/// A menu over the page: it takes the focus as it opens, so the keys reach it, and
/// Escape closes it alone.
pub fn menu(label: &str, items: AnyView, shop: Shop) -> AnyView {
    let node = NodeRef::<html::Div>::new();
    node.on_load(|menu| {
        let first = menu.query_selector("button").ok().flatten();
        if let Some(first) = first.and_then(|first| first.dyn_into::<web_sys::HtmlElement>().ok()) {
            let _ = first.focus();
        }
    });
    view! {
        <div class="pop-menu" role="menu" aria-label=label.to_owned() node_ref=node
            on:keydown=move |ev| if ev.key() == "Escape" {
                ev.stop_propagation();
                shop.popup.set(None);
            }>
            {items}
        </div>
    }
    .into_any()
}

/// A row of yours with its "..." menu: Open, and Disable for a plugin that is on. The
/// server refuses a browser switching a plugin on, updating or removing one, so those
/// stay in the desktop app and the terminal.
pub fn yours(shop: Shop, item: Item) -> AnyView {
    let key = key(&item);
    let name = item.name();
    let tier = match &item {
        Item::Listing(listing) => Some(listing.tier),
        Item::Pack(_) => None,
    };
    let (head, open, chip, line, disable): (AnyView, Callback<()>, _, String, _) = match item {
        Item::Listing(listing) => {
            let opened = (*listing).clone();
            let disable = (listing.kind == Kind::Plugin && plugin_on(&listing.name))
                .then(|| listing.name.clone());
            (
                icon(shop, &listing).into_any(),
                Callback::new(move |()| shop.open_listing(&opened)),
                state_chip(&listing),
                kind_and_source(&listing),
                disable,
            )
        }
        Item::Pack(pack) => {
            let opened = pack.name.clone();
            let on = pack.skills.iter().filter(|skill| skill.enabled).count();
            (
                pack_icon(&pack).into_any(),
                Callback::new(move |()| shop.open.set(Some(opened.clone()))),
                Some(if pack.builtin { "Included" } else { "Local" }),
                format!("Pack \u{b7} {on} of {} skills on", pack.skills.len()),
                None,
            )
        }
    };
    let is_open = {
        let key = key.clone();
        Memo::new(move |_| {
            shop.popup
                .with(|popup| popup == &Some(Popup::Row(key.clone())))
        })
    };
    let toggle = move |_| {
        let next = (!is_open.get_untracked()).then(|| Popup::Row(key.clone()));
        shop.popup.set(next);
    };
    let items = move || {
        let disable = disable.clone().map(|plugin| {
            view! {
                <button class="menu-row" role="menuitem" data-ui="workshop.disable" on:click=move |_| {
                    shop.popup.set(None);
                    let request = SettingsRequest::PluginEnabled { name: plugin.clone(), enabled: false };
                    run(api::set(request), |()| ());
                }>"Disable"</button>
            }
        });
        view! {
            <button class="menu-row" role="menuitem" data-ui="workshop.open" on:click=move |_| {
                shop.popup.set(None);
                open.run(());
            }>"Open"</button>
            {disable}
        }
        .into_any()
    };
    let menu_label = format!("More for {name}");
    view! {
        <div class="yours-row">
            {head}
            <div class="row-text">
                <div class="row-name">
                    <button class="open" title=name.clone() data-ui="workshop.open" on:click=move |_| open.run(())>{name.clone()}</button>
                    {tier.and_then(card::seal)}
                </div>
                <p class="meta">
                    {chip.map(|chip| view! { <span class="state-chip">{chip}</span> })}
                    <span class="line">{line}</span>
                </p>
            </div>
            <div class="pop-anchor row-more" class:open=is_open>
                <button class="icon" aria-label=menu_label.clone() aria-haspopup="menu"
                    aria-expanded=move || is_open.get().to_string() data-ui="workshop.row_menu" on:click=toggle>
                    <Icon name=IconName::Ellipsis /></button>
                {move || is_open.get().then(|| menu(&menu_label, items(), shop))}
            </div>
        </div>
    }
    .into_any()
}

/// A row of a section: it opens the listing's window.
pub fn tile(shop: Shop, listing: Listing) -> AnyView {
    let incompatible = listing.incompatible.is_some();
    let opened = listing.clone();
    view! {
        <article class="tile-row" class:incompatible=incompatible>
            {icon(shop, &listing)}
            <div class="row-text">
                <div class="row-name">
                    <button class="open" title=listing.name.clone()
                        data-ui="workshop.open" on:click=move |_| shop.open_listing(&opened)>{listing.name.clone()}</button>
                    {card::seal(listing.tier)}
                    {incompatible.then(|| view! { <span class="incompatible-badge">{Incompatibility::BADGE}</span> })}
                </div>
                <p class="desc">{listing.description.clone()}</p>
                <p class="meta">{kind_and_author(&listing)}</p>
            </div>
        </article>
    }
    .into_any()
}

/// A pack here that no listing names, as a row of a search: it opens the pack's page.
pub fn pack_tile(shop: Shop, pack: SkillPack) -> AnyView {
    let title = pack_title(&pack);
    let opened = pack.name.clone();
    let on = pack.skills.iter().filter(|skill| skill.enabled).count();
    let origin = if pack.builtin { "Included" } else { "Local" };
    view! {
        <article class="tile-row">
            {pack_icon(&pack)}
            <div class="row-text">
                <div class="row-name">
                    <button class="open" title=title.clone()
                        data-ui="workshop.open_pack" on:click=move |_| shop.open.set(Some(opened.clone()))>{title.clone()}</button>
                    <span class="state-chip">{origin}</span>
                </div>
                <p class="desc">{format!("{on} of {} skills on", pack.skills.len())}</p>
                <p class="meta">"Pack"</p>
            </div>
        </article>
    }
    .into_any()
}

/// Any item as a row of a section.
pub fn item(shop: Shop, item: Item) -> AnyView {
    match item {
        Item::Listing(listing) => tile(shop, *listing),
        Item::Pack(pack) => pack_tile(shop, pack),
    }
}
