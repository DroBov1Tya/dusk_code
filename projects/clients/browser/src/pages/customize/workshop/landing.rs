//! The landing page: what is yours (four rows, the rest named in one muted line), the
//! featured picks, then the most used, the new, the recently updated and each category,
//! six rows each in two columns. A section that holds nothing is not drawn; one that
//! holds more than it shows has "Show all".

use dusk_protocol::plugin::{Listing, Section, StoreList, Tier};
use leptos::prelude::*;

use super::{Item, Shop, hero, nothing_matches, row};
use crate::ui::{Icon, IconName};

/// The rows of yours shown before "Show all".
const YOURS: usize = 4;
/// The rows of a section shown before "Show all": three rows of two.
const ROWS: usize = 6;

pub fn landing(shop: Shop, list: &StoreList) -> AnyView {
    let visible = shop.visible(&list.listings, None);
    let yours = shop.yours(&list.listings, &visible);
    let sections: Vec<(Section, Vec<&Listing>)> = Section::landing(&visible)
        .into_iter()
        .filter(|(section, _)| *section != Section::Yours)
        .collect();
    if yours.is_empty() && sections.is_empty() {
        return match super::filters::active(shop) {
            0 => view! { <p class="muted">"Nothing in the Workshop here yet."</p> }.into_any(),
            _ => nothing_matches(shop),
        };
    }
    let picks: Vec<Listing> = visible
        .iter()
        .filter(|listing| listing.tier == Tier::Official && listing.incompatible.is_none())
        .take(5)
        .map(|listing| (*listing).clone())
        .collect();
    let sections = sections
        .into_iter()
        .map(|(section, held)| {
            let count = held.len();
            let rows = held
                .into_iter()
                .take(ROWS)
                .map(|listing| row::tile(shop, listing.clone()))
                .collect_view();
            view! {
                <section class="shelf">
                    {head(shop, section, count > ROWS)}
                    <div class="tile-rows">{rows}</div>
                </section>
            }
        })
        .collect_view();
    view! {
        {(!yours.is_empty()).then(|| self::yours(shop, yours))}
        {(!picks.is_empty()).then(|| hero::hero(shop, picks))}
        {sections}
    }
    .into_any()
}

/// A section's title, and "Show all" when it holds more than it shows.
fn head(shop: Shop, section: Section, more: bool) -> impl IntoView {
    view! {
        <div class="shelf-head">
            <h3>{section.title(shop.tab.get_untracked())}</h3>
            <span class="grow"></span>
            {more.then(|| view! {
                <button class="ghost quiet" data-ui="workshop.show_all" on:click=move |_| shop.show(Some(section))>
                    "Show all"<Icon name=IconName::ArrowRight /></button>
            })}
        </div>
    }
}

fn yours(shop: Shop, items: Vec<Item>) -> impl IntoView {
    let rest: Vec<String> = items.iter().skip(YOURS).map(Item::name).collect();
    let rows = items
        .into_iter()
        .take(YOURS)
        .map(|item| row::yours(shop, item))
        .collect_view();
    view! {
        <section class="shelf">
            {head(shop, Section::Yours, !rest.is_empty())}
            <div class="yours-rows">{rows}</div>
            {(!rest.is_empty()).then(|| view! { <p class="more-line">{more_line(&rest)}</p> })}
        </section>
    }
}

/// "a, b, c and 4 more": the first three names of the rest, and how many are left.
fn more_line(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [first @ .., last] if names.len() <= 3 => format!("{} and {last}", first.join(", ")),
        _ => format!("{} and {} more", names[..3].join(", "), names.len() - 3),
    }
}

#[cfg(test)]
mod tests {
    use super::more_line;

    fn names(count: usize) -> Vec<String> {
        (1..=count).map(|n| format!("p{n}")).collect()
    }

    #[test]
    fn the_rest_of_yours_is_named_then_counted() {
        assert_eq!(more_line(&names(1)), "p1");
        assert_eq!(more_line(&names(3)), "p1, p2 and p3");
        assert_eq!(more_line(&names(5)), "p1, p2, p3 and 2 more");
    }
}
