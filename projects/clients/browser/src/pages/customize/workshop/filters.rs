//! The filter menu: one button beside the search, with a count while anything is chosen,
//! opening the Sort of a section or search and what to Show. Everything is narrowed and
//! sorted on this page, so a change shows at once.

use dusk_protocol::plugin::Sort;
use leptos::prelude::*;

use super::{Popup, Shop};
use crate::ui::{Icon, IconName};

/// How many choices differ from the default: the sort and each switch.
pub fn active(shop: Shop) -> usize {
    usize::from(shop.sort.with(Option::is_some))
        + usize::from(shop.verified_only.get())
        + usize::from(shop.installed_only.get())
        + usize::from(shop.compatible_only.get())
}

pub fn clear(shop: Shop) {
    shop.sort.set(None);
    shop.verified_only.set(false);
    shop.installed_only.set(false);
    shop.compatible_only.set(false);
}

pub fn button(shop: Shop) -> impl IntoView {
    let open = move || shop.popup.with(|popup| popup == &Some(Popup::Filters));
    view! {
        <div class="pop-anchor filter-anchor">
            <button class="icon" class:active=move || { open() || active(shop) > 0 }
                title="Sort and filter" aria-label="Sort and filter" aria-haspopup="dialog"
                aria-expanded=move || open().to_string()
                data-ui="workshop.filters" on:click=move |_| shop.popup.set((!open()).then_some(Popup::Filters))>
                <Icon name=IconName::Filter />
            </button>
            {move || (active(shop) > 0).then(|| view! { <span class="count">{active(shop)}</span> })}
            {move || open().then(|| menu(shop))}
        </div>
    }
}

fn menu(shop: Shop) -> impl IntoView {
    let sorts = Sort::ALL
        .map(|sort| {
            view! {
                <label class="menu-row"><input type="radio" name="workshop-sort"
                    prop:checked=move || shop.sort.get().unwrap_or_default() == sort
                    on:change=move |_| shop.sort.set(Some(sort)) />{sort.label()}</label>
            }
        })
        .into_iter()
        .collect_view();
    let switch = |label: &'static str, on: RwSignal<bool>| {
        view! {
            <label class="menu-row"><input type="checkbox" prop:checked=move || on.get()
                on:change=move |ev| on.set(event_target_checked(&ev)) />{label}</label>
        }
    };
    view! {
        <div class="filter-menu" role="dialog" aria-label="Sort and filter"
            on:keydown=move |ev| if ev.key() == "Escape" {
                ev.stop_propagation();
                shop.popup.set(None);
            }>
            <div class="menu-list">
                <p class="menu-title">"Sort"</p>{sorts}
                <p class="menu-title">"Show"</p>
                {switch("Verified only", shop.verified_only)}
                {switch("Installed", shop.installed_only)}
                {switch("Compatible only", shop.compatible_only)}
            </div>
            <div class="menu-foot">
                <button class="ghost quiet" data-ui="workshop.clear_filters" on:click=move |_| clear(shop)>"Clear all"</button>
                <button class="ghost" data-ui="workshop.close_filters" on:click=move |_| shop.popup.set(None)>"Done"</button>
            </div>
        </div>
    }
}
