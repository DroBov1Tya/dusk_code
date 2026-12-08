//! One section shown whole, or a search: "<- Workshop", the title with its count and a
//! category's line about it, then the rows in the order chosen (a section's own by
//! default, the core's for a search), thirty at a time. A search spans every category of
//! the tab; a category shown whole narrows it.

use dusk_protocol::plugin::{Listing, Section, StoreList};
use leptos::prelude::*;

use super::{Item, PAGE, Shop, nothing_matches, row};
use crate::ui::{Icon, IconName};

pub fn whole(shop: Shop, list: &StoreList) -> AnyView {
    let searching = shop.query.with(|query| !query.trim().is_empty());
    let section = shop.section.get();
    let category = shop.category();
    let visible = shop.visible(&list.listings, category);
    let sort = shop.sort.get();
    let (title, about, items) = match (searching, section) {
        (true, _) | (false, None) => {
            let title = match section {
                Some(Section::Filed(filed)) => format!("Results in {}", filed.label()),
                _ => "Results".to_owned(),
            };
            let mut found = visible.clone();
            sort.unwrap_or_default().apply(&mut found);
            let items = listings(found)
                .chain(
                    shop.local_packs(&list.listings, category)
                        .into_iter()
                        .map(Item::Pack),
                )
                .collect();
            (title, "", items)
        }
        (false, Some(Section::Yours)) => {
            let mut items = shop.yours(&list.listings, &visible);
            if let Some(sort) = sort {
                let mut held = ordered(&visible, &Section::Yours.holds(&visible));
                sort.apply(&mut held);
                let packs = items
                    .into_iter()
                    .filter(|item| matches!(item, Item::Pack(_)));
                items = listings(held).chain(packs).collect();
            }
            (Section::Yours.title(shop.tab.get()), "", items)
        }
        (false, Some(section)) => {
            let held = section.holds(&visible);
            let held = match sort {
                Some(sort) => {
                    let mut held = ordered(&visible, &held);
                    sort.apply(&mut held);
                    held
                }
                None => held,
            };
            let about = match section {
                Section::Filed(filed) => filed.about(),
                _ => "",
            };
            (
                section.title(shop.tab.get()),
                about,
                listings(held).collect(),
            )
        }
    };
    let count = items.len();
    let yours = !searching && section == Some(Section::Yours);
    let limit = shop.limit.get();
    let rows = items
        .into_iter()
        .take(limit)
        .map(|item| match yours {
            true => row::yours(shop, item),
            false => row::item(shop, item),
        })
        .collect_view();
    let body = match count {
        0 => nothing_matches(shop),
        _ if yours => view! { <div class="yours-rows">{rows}</div> }.into_any(),
        _ => view! { <div class="tile-rows">{rows}</div> }.into_any(),
    };
    view! {
        <section class="shelf">
            <div><button class="ghost quiet" data-ui="workshop.back" on:click=move |_| shop.back()>
                <Icon name=IconName::ArrowLeft />"Workshop"</button></div>
            <div class="shelf-head"><h3>{title}</h3><span class="muted">{count}</span></div>
            {(!about.is_empty()).then(|| view! { <p class="about muted">{about}</p> })}
            {body}
            {(count > limit).then(|| view! {
                <div><button class="ghost" data-ui="workshop.show_more"
                    on:click=move |_| shop.limit.update(|limit| *limit += PAGE)>"Show more"</button></div>
            })}
        </section>
    }
    .into_any()
}

fn listings<'a>(held: Vec<&'a Listing>) -> impl Iterator<Item = Item> + 'a {
    held.into_iter()
        .map(|listing| Item::Listing(Box::new(listing.clone())))
}

/// What `held` holds of `visible`, back in the core's order, for a sort chosen in the
/// menu to start from.
fn ordered<'a>(visible: &[&'a Listing], held: &[&Listing]) -> Vec<&'a Listing> {
    visible
        .iter()
        .copied()
        .filter(|listing| held.iter().any(|each| std::ptr::eq(*each, *listing)))
        .collect()
}
