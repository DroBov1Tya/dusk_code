//! The Workshop's sections. The landing: what is installed here as rows with their
//! menus, the featured picks, then the most used, the new, the recently updated and one
//! section per category, each its first rows in two columns with "Show all". A section
//! shown whole, a category from the rail and a search have a way back, their title and
//! count and every row, a page at a time.

pub(super) mod grid;
pub(super) mod hero;

use crate::ui::Reported;
use dusk_protocol::{
    catalog::SkillPack,
    plugin::{KindTab, Listing, Section, Sort},
};
use gpui_kit::{
    component::{
        ActiveTheme, Icon, IconName,
        button::{Button, ButtonVariants},
    },
    prelude::FluentBuilder,
    *,
};

use super::{
    Grid, PAGE, filters,
    rows::{self, Yours},
};
use crate::{
    ui::{Type, size},
    workspace::Workspace,
};

/// Rows of the installed section on the landing; the rest are named on one line.
const YOURS: usize = 4;
/// Rows of every other section on the landing: three lines of two.
const LANDING_ROWS: usize = 6;
/// Names on the line under the installed rows.
const NAMED: usize = 3;
/// The place of the rows of a section, a category or a search shown whole.
const WHOLE: &str = "whole";

pub fn render(ws: &Workspace, query: &str, grid: Grid, cx: &mut Context<Workspace>) -> Div {
    let shop = &ws.workshop;
    let page = div().flex().flex_col().gap(px(size::GAP_XXL));
    let listings = shop.listings.as_deref().unwrap_or_default();
    let packs = shop.local_packs("");
    if !listings.iter().any(|listing| shop.tab.holds(listing)) && packs.is_empty() {
        return page.child(nothing(ws, false, cx));
    }
    if !query.is_empty() {
        let mut found = shop.filter(query).visible(listings);
        shop.sort.apply(&mut found);
        let packs = shop.local_packs(query);
        let title = match shop.section {
            Some(Section::Filed(filed)) => format!("Results in {}", filed.label()),
            _ => "Results".to_owned(),
        };
        if found.is_empty() && packs.is_empty() {
            return page.child(nothing(ws, true, cx));
        }
        return page.child(whole(ws, &title, None, &found, &packs, grid, cx));
    }
    let landing = shop.landing();
    if let Some(section) = shop.section {
        let mut held = section.holds(&landing);
        if shop.sort != Sort::Trust {
            shop.sort.apply(&mut held);
        }
        let packs: Vec<&SkillPack> = match section {
            Section::Yours => packs,
            _ => Vec::new(),
        };
        let about = match section {
            Section::Filed(filed) => Some(filed.about()).filter(|about| !about.is_empty()),
            _ => None,
        };
        if held.is_empty() && packs.is_empty() {
            return page.child(nothing(ws, true, cx));
        }
        let title = section.title(shop.tab);
        return page.child(whole(ws, &title, about, &held, &packs, grid, cx));
    }
    let mut sections = Section::landing(&landing);
    if !packs.is_empty()
        && sections
            .first()
            .is_none_or(|(first, _)| *first != Section::Yours)
    {
        sections.insert(0, (Section::Yours, Vec::new()));
    }
    if sections.is_empty() {
        return page.child(nothing(ws, true, cx));
    }
    // The featured picks stand after what is yours, or first when nothing is.
    let featured = match filters::active(ws) {
        0 => hero::featured(&landing),
        _ => Vec::new(),
    };
    let mut hero = (!featured.is_empty()).then(|| hero::render(ws, &featured, grid, cx));
    let mut page = page;
    for (section, held) in sections {
        if section != Section::Yours
            && let Some(hero) = hero.take()
        {
            page = page.child(hero);
        }
        page = match section {
            Section::Yours => page.child(yours(ws, &held, &packs, grid, cx)),
            _ => page.child(landing_section(ws, section, &held, grid, cx)),
        };
    }
    page.children(hero)
}

/// A section's title, count and the one line on what it holds, and its control at the
/// right end.
fn heading(
    title: &str,
    count: usize,
    about: Option<&str>,
    control: Option<Button>,
    cx: &App,
) -> Div {
    let muted = cx.theme().muted_foreground;
    div()
        .flex()
        .flex_row()
        .items_end()
        .gap(px(size::GAP_L))
        .child(
            div()
                .flex()
                .flex_col()
                .min_w_0()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_baseline()
                        .gap(px(size::GAP_S))
                        .child(
                            div()
                                .body()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(title.to_owned()),
                        )
                        .child(div().meta().text_color(muted).child(count.to_string())),
                )
                .when_some(about, |column, about| {
                    column.child(div().meta().text_color(muted).child(about.to_owned()))
                }),
        )
        .child(div().flex_1())
        .children(control)
}

/// A section's own word, which its elements' ids carry: a listing shows in several
/// sections of the landing at once.
fn key(section: Section) -> String {
    match section {
        Section::Filed(filed) => filed.key().to_owned(),
        other => format!("{other:?}"),
    }
}

/// "Show all" with its arrow, opening `section` whole.
fn show_all(section: Section, cx: &mut Context<Workspace>) -> Button {
    Button::new(SharedString::from(format!(
        "workshop-show-all-{}",
        key(section)
    )))
    .ghost()
    .label("Show all")
    .child(Icon::new(IconName::ArrowRight).size(px(size::ICON)))
    .on_press(
        "workshop.show_all",
        cx.listener(move |ws, _, _, cx| ws.open_section(Some(section), cx)),
    )
}

/// What is installed: its first rows with their menus, the rest named on a muted line.
fn yours(
    ws: &Workspace,
    held: &[&Listing],
    packs: &[&SkillPack],
    grid: Grid,
    cx: &mut Context<Workspace>,
) -> Div {
    let items: Vec<Yours> = held
        .iter()
        .copied()
        .map(Yours::Listing)
        .chain(packs.iter().copied().map(Yours::Pack))
        .collect();
    let count = items.len();
    let more = count > YOURS;
    let title = Section::Yours.title(ws.workshop.tab);
    let mut block = div().flex().flex_col().gap(px(size::GAP_XS)).child(heading(
        &title,
        count,
        None,
        more.then(|| show_all(Section::Yours, cx)),
        cx,
    ));
    for item in items.iter().take(YOURS) {
        block = block.child(rows::yours(ws, *item, "landing-yours", grid.width, cx));
    }
    if more {
        let rest: Vec<&str> = items[YOURS..].iter().map(|item| item.name()).collect();
        let named = rest
            .iter()
            .take(NAMED)
            .copied()
            .collect::<Vec<_>>()
            .join(", ");
        let line = match rest.len().saturating_sub(NAMED) {
            0 => named,
            others => format!("{named} and {others} more"),
        };
        block = block.child(
            div()
                .pt(px(size::GAP_S))
                .pl(px(40. + size::GAP_M + size::GAP_XS))
                .small()
                .text_color(cx.theme().muted_foreground)
                .truncate()
                .child(line),
        );
    }
    block
}

/// A section of the landing: its first rows in two columns, "Show all" when it holds
/// more.
fn landing_section(
    ws: &Workspace,
    section: Section,
    held: &[&Listing],
    grid: Grid,
    cx: &mut Context<Workspace>,
) -> Div {
    let width = rows::column(grid.width);
    let about = match section {
        Section::Filed(filed) => Some(filed.about()).filter(|about| !about.is_empty()),
        _ => None,
    };
    let more = held.len() > LANDING_ROWS;
    let place = format!("landing-{}", key(section));
    div()
        .flex()
        .flex_col()
        .gap(px(size::GAP_XS))
        .child(heading(
            &section.title(ws.workshop.tab),
            held.len(),
            about,
            more.then(|| show_all(section, cx)),
            cx,
        ))
        .child(rows::columns(
            held.iter()
                .take(LANDING_ROWS)
                .map(|listing| rows::catalog(ws, listing, &place, width, cx))
                .collect::<Vec<_>>(),
        ))
}

/// A section, a category or a search whole: the way back, its title and count, every
/// row a page at a time; installed packs after the listings, as rows of their own.
fn whole(
    ws: &Workspace,
    title: &str,
    about: Option<&str>,
    held: &[&Listing],
    packs: &[&SkillPack],
    grid: Grid,
    cx: &mut Context<Workspace>,
) -> Div {
    let shown = ws.workshop.shown.max(PAGE);
    let count = held.len() + packs.len();
    let back = Button::new("workshop-back")
        .ghost()
        .icon(Icon::new(IconName::ArrowLeft))
        .label("Workshop")
        .tooltip("Back to the Workshop (Esc)")
        .on_press(
            "workshop.back",
            cx.listener(|ws, _, window, cx| {
                ws.workshop_back(window, cx);
            }),
        );
    let yours = ws.workshop.section == Some(Section::Yours);
    let width = if yours {
        grid.width
    } else {
        rows::column(grid.width)
    };
    let mut rows_shown: Vec<Stateful<Div>> = Vec::new();
    for listing in held.iter().take(shown) {
        rows_shown.push(match yours {
            true => rows::yours(ws, Yours::Listing(listing), WHOLE, width, cx),
            false => rows::catalog(ws, listing, WHOLE, width, cx),
        });
    }
    for pack in packs.iter().take(shown.saturating_sub(held.len())) {
        rows_shown.push(rows::yours(ws, Yours::Pack(pack), WHOLE, width, cx));
    }
    let more = count > shown;
    div()
        .flex()
        .flex_col()
        .gap(px(size::GAP_M))
        .child(div().flex().child(back))
        .child(heading(title, count, about, None, cx))
        .child(rows::columns(rows_shown))
        .when(more, |block| {
            block.child(div().flex().justify_center().child(
                crate::ui::action("workshop-show-more", "Show more").on_press(
                    "workshop.show_more",
                    cx.listener(move |ws, _, _, cx| {
                        ws.workshop.shown = shown + PAGE;
                        cx.notify();
                    }),
                ),
            ))
        })
}

/// Nothing to show: the store offers nothing under this tab, or nothing matches the
/// search, the category and the filters.
fn nothing(ws: &Workspace, narrowed: bool, cx: &mut Context<Workspace>) -> Div {
    let shop = &ws.workshop;
    let again = |cx: &mut Context<Workspace>| {
        crate::ui::action("workshop-empty-again", "Read the store again").on_press(
            "workshop.refresh",
            cx.listener(|ws, _, _, cx| ws.load_store(cx)),
        )
    };
    let noun = match shop.tab {
        KindTab::All => "anything".to_owned(),
        tab => tab.label().to_lowercase(),
    };
    let (line, action) = match narrowed {
        false if !shop.failed_sources.is_empty() => (
            "No source of the store could be read.".to_owned(),
            again(cx),
        ),
        false => (format!("The store offers no {noun} yet."), again(cx)),
        true => (
            "Nothing matches that word and those filters.".to_owned(),
            crate::ui::action("workshop-empty-clear", "Clear the search and filters").on_press(
                "workshop.clear_search",
                cx.listener(|ws, _, window, cx| {
                    ws.shelf_search
                        .update(cx, |search, cx| search.set_value("", window, cx));
                    filters::clear(ws, cx);
                    ws.open_section(None, cx);
                }),
            ),
        ),
    };
    crate::ui::empty(IconName::Inbox, &line, Some(action), cx)
}
