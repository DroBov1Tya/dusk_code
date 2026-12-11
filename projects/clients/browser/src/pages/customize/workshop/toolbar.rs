//! The bar over the Workshop: the search, the kind tabs (All and each that holds
//! something), the filter menu, Add and Read again; under it the rail of the categories,
//! "All" and each one with what it holds. Add offers what this page can already do: a
//! connector's server, by the same form as the Connectors shelf.

use dusk_protocol::plugin::{Client, KindTab, Listing, Section, rail as filed};
use leptos::prelude::*;

use super::{Popup, Shop, filters, row};
use crate::{
    api,
    pages::customize::{editor::Editor, mcp::NEW_SERVER},
    state::state,
    ui::{Icon, IconName, run},
};

pub fn bar(shop: Shop) -> impl IntoView {
    view! {
        <div class="store-bar">
            <input type="search" class="store-search" placeholder="Search the Workshop" aria-label="Search the Workshop"
                prop:value=move || shop.query.get()
                on:input=move |ev| shop.search(event_target_value(&ev)) />
            {move || tabs(shop)}
            {filters::button(shop)}
            {add(shop)}
            <button class="icon" title="Read the store again" aria-label="Read the store again"
                data-ui="workshop.reload" on:click=move |_| shop.load()><Icon name=IconName::RefreshCw /></button>
        </div>
    }
}

/// All, and each tab that holds a listing (Skills a local pack, too), and the one open.
fn tabs(shop: Shop) -> impl IntoView {
    let current = shop.tab.get();
    let shown: Vec<KindTab> = shop.list.with(|list| {
        let listings = list.as_ref().map_or(&[][..], |list| &list.listings[..]);
        KindTab::ALL
            .into_iter()
            .filter(|tab| {
                *tab == KindTab::All
                    || *tab == current
                    || listings
                        .iter()
                        .any(|listing| listing.supports(Client::Web) && tab.holds(listing))
                    || (*tab == KindTab::Skills && shop.packs.with(|packs| !packs.is_empty()))
            })
            .collect()
    });
    let buttons = shown
        .into_iter()
        .map(|tab| {
            view! {
                <button class="tab" class:active=tab == current role="tab" aria-selected=(tab == current).to_string()
                    data-ui="workshop.kind_tab" on:click=move |_| {
                        shop.tab.set(tab);
                        shop.show(None);
                    }>{tab.label()}</button>
            }
        })
        .collect_view();
    view! { <div class="kind-tabs" role="tablist" aria-label="Kinds">{buttons}</div> }
}

/// Add, with what this page can add.
fn add(shop: Shop) -> impl IntoView {
    let open = move || shop.popup.with(|popup| popup == &Some(Popup::Add));
    let menu = move || {
        open().then(|| {
            row::menu(
                "Add",
                view! {
                    <button class="menu-row" role="menuitem" data-ui="workshop.add_server" on:click=move |_| {
                        shop.popup.set(None);
                        shop.adding.set(Some(NEW_SERVER.to_owned()));
                    }>"Add a server..."</button>
                }
                .into_any(),
                shop,
            )
        })
    };
    view! {
        <div class="pop-anchor add-anchor">
            <button class="ghost" aria-haspopup="menu" aria-expanded=move || open().to_string()
                data-ui="workshop.add" on:click=move |_| shop.popup.set((!open()).then_some(Popup::Add))>
                "Add"<Icon name=IconName::ChevronDown /></button>
            {menu}
        </div>
    }
}

/// Add's form for a connector's server while it is open: the Connectors shelf's own.
pub fn adding(shop: Shop) -> Option<impl IntoView> {
    let text = shop.adding.get()?;
    let text = RwSignal::new(text);
    Some(view! {
        <Editor title="New server".to_owned() text
            save=move |text| run(api::save_mcp_server(None, text), move |_| {
                shop.adding.set(None);
                state().tell("Server added to your connectors");
            })
            close=move || shop.adding.set(None) />
    })
}

/// The categories of what the tab shows, as chips; one shows that category whole.
pub fn rail(shop: Shop, visible: &[&Listing]) -> AnyView {
    let chosen = shop.section.get();
    let all = !matches!(chosen, Some(Section::Filed(_)));
    let chips = filed(visible)
        .into_iter()
        .map(|(filed, count)| {
            let section = Section::Filed(filed);
            view! {
                <button class="chip" class:active=chosen == Some(section) aria-pressed=(chosen == Some(section)).to_string()
                    data-ui="workshop.category" on:click=move |_| shop.show(Some(section))>
                    {filed.label()}<span class="muted">{count}</span></button>
            }
        })
        .collect_view();
    view! {
        <div class="rail-chips" role="group" aria-label="Categories">
            <button class="chip" class:active=all aria-pressed=all.to_string()
                data-ui="workshop.category_all" on:click=move |_| shop.show(None)>"All"</button>
            {chips}
        </div>
    }
    .into_any()
}
