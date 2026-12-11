//! The Workshop in the browser, laid out as every client lays it out (`KindTab`,
//! `Section`, `Sort` and `Filed` of dusk_protocol): a toolbar of the search, the kind tabs,
//! the filter menu and Add; a rail of the categories; then the landing page (what is yours
//! as rows with their menus, the featured picks, then each section in two columns of
//! rows), or one section or a search shown whole. The store is read once, every kind in
//! the core's order, and narrowed and sorted here, so a change shows at once. A listing's
//! window has its gallery, a pack's page its switches. A browser may look and switch,
//! never install: the server refuses it, so no install button is drawn.

pub mod card;
mod detail;
mod filters;
mod hero;
mod landing;
mod pack;
mod placeholder;
mod row;
mod section;
mod suggested;
mod toolbar;

pub use suggested::SuggestedCard;

use std::collections::HashMap;

use dusk_protocol::{
    catalog::SkillPack,
    plugin::{Client, KindTab, Listing, Order, Scope, Section, Sort, StoreFilter, StoreList},
};
use leptos::{html, prelude::*};
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::ResizeObserver;

use crate::{api, ui::run};
use placeholder::Picture;

/// Under this width the hero's cover goes on top of its text.
const NARROW: i32 = 744;
/// Under this width a section's rows are one column, not two.
const ONE_COLUMN: i32 = 640;
/// The rows a section or a search shows at first, and how many more "Show more" adds.
const PAGE: usize = 30;

/// The menu open over the page; one at a time.
#[derive(Clone, PartialEq, Eq)]
enum Popup {
    Filters,
    Add,
    /// A row's "..." menu, by `row::key`.
    Row(String),
}

/// What a section lists: a listing of the store, or a pack here that no listing names.
#[derive(Clone)]
enum Item {
    Listing(Box<Listing>),
    Pack(SkillPack),
}

impl Item {
    fn name(&self) -> String {
        match self {
            Self::Listing(listing) => listing.name.clone(),
            Self::Pack(pack) => row::pack_title(pack),
        }
    }
}

/// The page's state; every field is a signal, so the struct is copied into handlers.
#[derive(Clone, Copy)]
pub struct Shop {
    tab: RwSignal<KindTab>,
    list: RwSignal<Option<StoreList>>,
    packs: RwSignal<Vec<SkillPack>>,
    query: RwSignal<String>,
    /// The order of a section or a search; none is its own.
    sort: RwSignal<Option<Sort>>,
    verified_only: RwSignal<bool>,
    installed_only: RwSignal<bool>,
    compatible_only: RwSignal<bool>,
    /// The section shown whole, after "Show all" or a chip of the rail.
    section: RwSignal<Option<Section>>,
    /// How many rows the section or search shows.
    limit: RwSignal<usize>,
    popup: RwSignal<Option<Popup>>,
    /// A new connector's text while Add's form is open.
    adding: RwSignal<Option<String>>,
    /// Where the landing page was scrolled to when a section or search took its place.
    scrolled: RwSignal<i32>,
    hero: RwSignal<usize>,
    /// The pack whose page is open.
    open: RwSignal<Option<String>>,
    /// The listing whose window is open, by source and name, and its picture in view.
    window: RwSignal<Option<(String, String)>>,
    gallery: RwSignal<usize>,
    /// Covers by SHA-256, from asked for to shown or missing.
    covers: RwSignal<HashMap<String, Picture>>,
    /// Screenshots by `source/name@version`, each empty while asked for or when not shown.
    shots: RwSignal<HashMap<String, Vec<String>>>,
    /// The page's measured width in CSS pixels, and what follows from it.
    width: RwSignal<i32>,
    narrow: Memo<bool>,
    one_column: Memo<bool>,
}

impl Shop {
    /// Reads the whole store in the core's order; the page narrows and sorts it.
    fn load(self) {
        run(api::store(Order::Trust, None, Vec::new()), move |list| {
            self.load_covers(&list.listings);
            self.list.set(Some(list));
        });
        self.load_packs();
    }

    pub fn load_packs(self) {
        run(api::skill_packs(), move |packs| self.packs.set(packs));
    }

    /// Asks once per cover, and again on a later read for one that failed. A failure
    /// draws the placeholder (offline when this browser has no network); its reason goes
    /// to the console, not to the row.
    fn load_covers(self, listings: &[Listing]) {
        for listing in listings {
            let Some(cover) = &listing.cover else {
                continue;
            };
            let asked = self.covers.with_untracked(|covers| {
                matches!(
                    covers.get(&cover.sha256),
                    Some(Picture::Loading | Picture::Shown(_))
                )
            });
            if asked {
                continue;
            }
            let sha = cover.sha256.clone();
            self.covers.update(|covers| {
                covers.insert(sha.clone(), Picture::Loading);
            });
            let (source, name) = (listing.source.clone(), listing.name.clone());
            leptos::task::spawn_local(async move {
                let picture = match api::cover(source, name.clone()).await {
                    Ok(url) => Picture::Shown(url),
                    Err(error) => {
                        web_sys::console::warn_1(&format!("cover of {name}: {error}").into());
                        if offline() {
                            Picture::Offline
                        } else {
                            Picture::Missing
                        }
                    }
                };
                self.covers.update(|covers| {
                    covers.insert(sha, picture);
                });
            });
        }
    }

    /// Asks once per version for a listing's screenshots, when its window opens.
    fn load_shots(self, listing: &Listing) {
        let key = shots_key(listing);
        let count = listing.screenshots.len();
        if count == 0 || self.shots.with_untracked(|shots| shots.contains_key(&key)) {
            return;
        }
        self.shots.update(|shots| {
            shots.insert(key.clone(), vec![String::new(); count]);
        });
        for index in 0..count {
            let (source, name, key) = (listing.source.clone(), listing.name.clone(), key.clone());
            leptos::task::spawn_local(async move {
                if let Ok(url) = api::screenshot(source, name, index as u32).await {
                    self.shots.update(|shots| {
                        if let Some(slot) = shots.get_mut(&key).and_then(|all| all.get_mut(index)) {
                            *slot = url;
                        }
                    });
                }
            });
        }
    }

    /// A cover by its SHA-256; a listing without one has none to wait for.
    pub fn picture(self, sha: Option<&str>) -> Picture {
        let Some(sha) = sha else {
            return Picture::Missing;
        };
        self.covers
            .with(|covers| covers.get(sha).cloned().unwrap_or(Picture::Loading))
    }

    fn open_listing(self, listing: &Listing) {
        self.popup.set(None);
        self.gallery.set(0);
        self.load_shots(listing);
        self.window
            .set(Some((listing.source.clone(), listing.name.clone())));
    }

    fn find(self, source: &str, name: &str) -> Option<Listing> {
        self.list.with(|list| {
            list.as_ref()?
                .listings
                .iter()
                .find(|listing| listing.source == source && listing.name == name)
                .cloned()
        })
    }

    /// The landing page is in view: no section shown whole and no search.
    fn landing(self) -> bool {
        self.section.with(Option::is_none) && self.query.with(|query| query.trim().is_empty())
    }

    /// The category the page is narrowed to: the one shown whole.
    fn category(self) -> Option<&'static str> {
        match self.section.get() {
            Some(Section::Filed(filed)) => Some(filed.key()),
            _ => None,
        }
    }

    /// Looks at the store through the tab, the switches, the search and `category`.
    fn filtered<R>(self, category: Option<&str>, look: impl FnOnce(&StoreFilter) -> R) -> R {
        let query = self.query.get();
        let filter = StoreFilter::new(None, &query, &[], &[], category)
            .client(Client::Web)
            .tab(self.tab.get())
            .switches(
                self.verified_only.get(),
                self.installed_only.get(),
                self.compatible_only.get(),
            );
        look(&filter)
    }

    /// The listings left under the tab, the switches, the search and `category`, in the
    /// core's order.
    fn visible<'l>(self, listings: &'l [Listing], category: Option<&str>) -> Vec<&'l Listing> {
        self.filtered(category, |filter| filter.visible(listings))
    }

    /// The packs here that no listing names, unless the tab or a filter leaves them out.
    fn local_packs(self, listings: &[Listing], category: Option<&str>) -> Vec<SkillPack> {
        self.packs.with(|packs| {
            self.filtered(category, |filter| {
                filter
                    .local_packs(packs, listings)
                    .into_iter()
                    .cloned()
                    .collect()
            })
        })
    }

    /// What is yours under the tab: the listings installed here, then the local packs.
    fn yours(self, listings: &[Listing], visible: &[&Listing]) -> Vec<Item> {
        Section::Yours
            .holds(visible)
            .into_iter()
            .map(|listing| Item::Listing(Box::new(listing.clone())))
            .chain(self.local_packs(listings, None).into_iter().map(Item::Pack))
            .collect()
    }

    /// Shows `section` whole, or the landing page for none. Leaving the landing page
    /// keeps where it was scrolled; coming back puts it there again.
    fn show(self, section: Option<Section>) {
        let from_landing = self.landing();
        self.popup.set(None);
        self.section.set(section);
        self.limit.set(PAGE);
        self.moved(from_landing);
    }

    /// The search as typed, with the same scroll keeping as `show`.
    fn search(self, query: String) {
        let from_landing = self.landing();
        self.query.set(query);
        self.limit.set(PAGE);
        self.moved(from_landing);
    }

    /// Back to the landing page: no search, no section.
    fn back(self) {
        let from_landing = self.landing();
        self.popup.set(None);
        self.query.set(String::new());
        self.section.set(None);
        self.limit.set(PAGE);
        self.moved(from_landing);
    }

    fn moved(self, from_landing: bool) {
        let to_landing = self.landing().then(|| self.scrolled.get_untracked());
        match (from_landing, to_landing) {
            (true, None) => {
                self.scrolled
                    .set(scroller().map_or(0, |main| main.scroll_top()));
                scroll_to(0);
            }
            (false, Some(top)) => request_animation_frame(move || scroll_to(top)),
            (false, None) => scroll_to(0),
            (true, Some(_)) => {}
        }
    }
}

fn offline() -> bool {
    web_sys::window().is_some_and(|window| !window.navigator().on_line())
}

/// The workspace's scrolling column the page is drawn in.
fn scroller() -> Option<web_sys::Element> {
    web_sys::window()?
        .document()?
        .query_selector("main.main")
        .ok()
        .flatten()
}

fn scroll_to(top: i32) {
    if let Some(main) = scroller() {
        main.set_scroll_top(top);
    }
}

/// Keeps `width` at the element's width while it is shown, so the rows follow the room
/// they have (a panel opening beside them, too), not the window's.
fn watch_width(node: NodeRef<html::Div>, width: RwSignal<i32>) {
    let watcher = StoredValue::new_local(None::<(ResizeObserver, Closure<dyn FnMut()>)>);
    Effect::new(move || {
        let Some(element) = node.get() else {
            return;
        };
        if watcher.with_value(Option::is_some) {
            return;
        }
        width.set(element.client_width());
        let measured = element.clone();
        let resized = Closure::<dyn FnMut()>::new(move || width.set(measured.client_width()));
        match ResizeObserver::new(resized.as_ref().unchecked_ref()) {
            Ok(observer) => {
                observer.observe(&element);
                watcher.set_value(Some((observer, resized)));
            }
            Err(error) => web_sys::console::warn_1(&error),
        }
    });
    on_cleanup(move || {
        if let Some((observer, _)) = watcher.try_update_value(Option::take).flatten() {
            observer.disconnect();
        }
    });
}

fn shots_key(listing: &Listing) -> String {
    format!("{}/{}@{}", listing.source, listing.name, listing.version)
}

/// Whether a click landed outside every menu and its button.
fn outside_menus(ev: &web_sys::MouseEvent) -> bool {
    ev.target()
        .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
        .is_none_or(|element| element.closest(".pop-anchor").ok().flatten().is_none())
}

/// "Workshop  Discover | Installed" of a tab of Customize.
#[component]
pub fn ViewSwitch(discover: RwSignal<Option<bool>>, discovering: Signal<bool>) -> impl IntoView {
    view! {
        <div class="shelf-head" role="group" aria-label="Workshop">
            <h3>"Workshop"</h3>
            <button class="tab" class:active=move || discovering.get()
                data-ui="workshop.discover" on:click=move |_| discover.set(Some(true))>"Discover"</button>
            <button class="tab" class:active=move || !discovering.get()
                data-ui="workshop.installed" on:click=move |_| discover.set(Some(false))>"Installed"</button>
        </div>
    }
}

/// An empty Installed list, with the way to the tab's Discover.
pub fn nothing_installed(scope: Scope, discover: RwSignal<Option<bool>>) -> impl IntoView {
    view! {
        <div class="row-actions">
            <p class="muted">{format!("Nothing installed yet. Discover {} in the Workshop.", scope.noun())}</p>
            <button class="ghost" data-ui="workshop.discover" on:click=move |_| discover.set(Some(true))>"Discover"</button>
        </div>
    }
}

/// The Workshop, opened on the kind tab of the shelf of Customize it is on.
#[component]
pub fn Workshop(scope: Scope) -> impl IntoView {
    let width = RwSignal::new(0);
    let shop = Shop {
        tab: RwSignal::new(KindTab::of(scope)),
        list: RwSignal::new(None),
        packs: RwSignal::new(Vec::new()),
        query: RwSignal::new(
            crate::state::state()
                .workshop_query
                .try_update(Option::take)
                .flatten()
                .unwrap_or_default(),
        ),
        sort: RwSignal::new(None),
        verified_only: RwSignal::new(false),
        installed_only: RwSignal::new(false),
        compatible_only: RwSignal::new(false),
        section: RwSignal::new(None),
        limit: RwSignal::new(PAGE),
        popup: RwSignal::new(None),
        adding: RwSignal::new(None),
        scrolled: RwSignal::new(0),
        hero: RwSignal::new(0),
        open: RwSignal::new(None),
        window: RwSignal::new(None),
        gallery: RwSignal::new(0),
        covers: RwSignal::new(HashMap::new()),
        shots: RwSignal::new(HashMap::new()),
        width,
        narrow: Memo::new(move |_| width.get() < NARROW),
        one_column: Memo::new(move |_| width.get() < ONE_COLUMN),
    };
    shop.load();
    let node = NodeRef::<html::Div>::new();
    watch_width(node, shop.width);
    // Escape closes a menu or a window first (they keep it), then a section or search,
    // wherever the focus is on the page.
    let keys = window_event_listener(leptos::ev::keydown, move |ev| {
        if ev.key() == "Escape" && shop.open.get_untracked().is_none() && !shop.landing() {
            shop.back();
        }
    });
    on_cleanup(move || keys.remove());
    let clicked = move |ev: web_sys::MouseEvent| {
        if shop.popup.with_untracked(Option::is_some) && outside_menus(&ev) {
            shop.popup.set(None);
        }
    };
    view! {
        <div node_ref=node on:click=clicked class=move || {
            let narrow = if shop.narrow.get() { " narrow" } else { "" };
            let one = if shop.one_column.get() { " one-column" } else { "" };
            format!("workshop{narrow}{one}")
        }>
            <p class="note">"Look and switch packs here. Installing and updating happen in the \
                desktop app or the terminal: a plugin runs programs on this machine."</p>
            {toolbar::bar(shop)}
            {move || toolbar::adding(shop)}
            {move || match shop.open.get() {
                Some(name) => pack::page(shop, name).into_any(),
                None => body(shop),
            }}
            {move || shop.window.get().map(|(source, name)| detail::window(shop, source, name))}
        </div>
    }
}

/// The rail and the landing page, or a section or search whole; the store's failures
/// above them.
fn body(shop: Shop) -> AnyView {
    shop.list.with(|list| {
        let Some(list) = list else {
            return view! { <p class="muted">"Reading the store..."</p> }.into_any();
        };
        let failed = list
            .failed
            .iter()
            .map(|failure| {
                view! { <p class="note">{format!("{} could not be read: {}", failure.source, failure.error)}</p> }
            })
            .collect_view();
        let rail = toolbar::rail(shop, &shop.visible(&list.listings, None));
        let page = match shop.landing() {
            true => landing::landing(shop, list),
            false => section::whole(shop, list),
        };
        view! { {failed} {rail} {page} }.into_any()
    })
}

/// A search or the filters left nothing: say so, with the way back.
fn nothing_matches(shop: Shop) -> AnyView {
    view! {
        <div class="nothing">
            <p class="muted">"Nothing matches"</p>
            <button class="ghost" data-ui="workshop.clear_search" on:click=move |_| {
                filters::clear(shop);
                shop.back();
            }>"Clear the search and filters"</button>
        </div>
    }
    .into_any()
}
