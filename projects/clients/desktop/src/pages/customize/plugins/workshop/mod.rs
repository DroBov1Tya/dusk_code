//! The Workshop: what the store's sources offer, read through the core once for every
//! kind, as one page. A toolbar (search, kind tabs, filters and order, Add), the rail of
//! categories, then the landing's sections: what is installed here, the featured picks,
//! the most used, the new, the recently updated and one per category, each opening whole
//! with "Show all"; a search or a category shows its rows the same way. A row opens the
//! listing's window, a pack also has a page of its skills and their switches. The core
//! checks the lists and sorts them; the page narrows and orders what it read with the
//! protocol's `StoreFilter`, `Sort` and `Section`, and asks before anything changes.

mod capsule;
pub mod covers;
pub mod detail;
pub mod filters;
mod listing;
mod pack;
mod rows;
mod sections;
pub mod suggested;
mod toolbar;

use crate::ui::Reported;
use covers::placeholder;
pub use detail::{connectors, contents};
pub use listing::tier;
use listing::{actions, byline};
use sections::{grid, hero};

use std::{collections::HashMap, time::Instant};

use dusk_protocol::{
    catalog::SkillPack,
    client::Switch as CoreSwitch,
    plugin::{
        Client, Kind, KindTab, Listing, Order, Section, Sort, SourceFailure, StoreFilter, Tier,
        UpdateReport,
    },
};
use gpui_kit::{
    component::{
        ActiveTheme, Icon, IconName,
        button::{Button, ButtonVariants},
    },
    *,
};

use super::Confirm;
use crate::{
    modal::{Modal, detail::Detail},
    ui::{Type, controls, size, widgets},
    workspace::Workspace,
};

pub use capsule::clip;
pub use dusk_protocol::plugin::Scope;
pub use grid::Grid;

/// "Discover | Installed" of a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Discover,
    Installed,
}

#[derive(Default)]
pub struct Workshop {
    /// What each shelf shows, once the user chose; until then Discover when nothing is
    /// installed there, Installed otherwise.
    pub views: HashMap<Scope, View>,
    /// The shelf of Customize the Workshop was opened from.
    pub scope: Scope,
    /// The kind tab in view; it starts on the shelf's.
    pub tab: KindTab,
    /// The store's listings of every kind, once read; kept while it is read again.
    pub listings: Option<Vec<Listing>>,
    /// The sources the last read could not reach; the others are listed all the same.
    pub failed_sources: Vec<SourceFailure>,
    pub loading: bool,
    /// Why the store could not be asked at all.
    pub error: Option<String>,
    /// Listings being installed or removed, by name, with what the card says meanwhile.
    pub busy: HashMap<String, &'static str>,
    /// Why the last install or removal of a listing failed, by name.
    pub failed: HashMap<String, String>,
    /// The order of a section shown whole and of a search.
    pub sort: Sort,
    /// The filter menu's switches.
    pub verified_only: bool,
    pub installed_only: bool,
    pub compatible_only: bool,
    /// The filter menu is open; when it last closed, so the click that closed it does
    /// not open it again.
    pub filters: bool,
    pub filters_closed: Option<Instant>,
    /// The Add menu, the same way.
    pub add: bool,
    pub add_closed: Option<Instant>,
    /// The row whose "..." menu is open, by its key, and when one last closed.
    pub row_menu: Option<String>,
    pub row_menu_closed: Option<Instant>,
    /// The featured pick in view.
    pub hero: usize,
    /// The section shown whole after "Show all" or a category; the landing when none.
    pub section: Option<Section>,
    /// How many rows a section or a search shows, grown by "Show more".
    pub shown: usize,
    /// Where the landing was scrolled to when a section opened, so Back returns there.
    pub landing_scroll: Option<Point<Pixels>>,
    /// The skill packs here, with their switches.
    pub packs: Option<Vec<SkillPack>>,
    /// The Skills shelf asked for the packs once, so a failed read is not asked again
    /// on every frame.
    pub packs_asked: bool,
    /// The pack whose page is open, by name.
    pub pack: Option<String>,
    pub covers: covers::Covers,
    pub shots: covers::Shots,
    /// The open listing's window: its tab in view, the picture in view and its strip.
    pub detail_tab: detail::Tab,
    /// The files of the listing last shown on its Contents tab.
    pub contents: Option<contents::Opened>,
    pub gallery: usize,
    pub strip: ScrollHandle,
    /// What an install of the Unverified listing being confirmed would write, read by the
    /// core before the yes is offered.
    pub review: Option<Reviewed>,
    /// What the last "Update all" did, until it is closed.
    pub report: Option<UpdateReport>,
    pub updating: bool,
    /// The page's width as last drawn, which the grid's columns come from.
    pub measured: grid::Measured,
    /// Every listing of every kind, read for the cards the agent put in a chat: what
    /// their rows say of being installed, and what their Add installs.
    pub suggested: suggested::Read,
}

/// The review of an Unverified listing: being read, read, or why it could not be.
pub enum Reviewed {
    Reading,
    Read(Box<dusk_protocol::plugin::Review>),
    Failed(String),
}

impl Workshop {
    /// The kind tab, the search `query`, the section's category and the switches chosen,
    /// as one filter.
    pub fn filter(&self, query: &str) -> StoreFilter<'_> {
        let category = match self.section {
            Some(Section::Filed(filed)) => Some(filed.key()),
            _ => None,
        };
        StoreFilter::new(None, query, &[], &[], category)
            .client(Client::Gui)
            .tab(self.tab)
            .switches(
                self.verified_only,
                self.installed_only,
                self.compatible_only,
            )
    }

    /// The landing's listings: the tab and the switches, no search and no category.
    pub fn landing(&self) -> Vec<&Listing> {
        let filter = StoreFilter::new(None, "", &[], &[], None)
            .client(Client::Gui)
            .tab(self.tab)
            .switches(
                self.verified_only,
                self.installed_only,
                self.compatible_only,
            );
        filter.visible(self.listings.as_deref().unwrap_or_default())
    }

    /// The packs here that no listing names, under the filters of `query`.
    pub fn local_packs(&self, query: &str) -> Vec<&SkillPack> {
        let packs = self.packs.as_deref().unwrap_or_default();
        let listings = self.listings.as_deref().unwrap_or_default();
        self.filter(query).local_packs(packs, listings)
    }
}

/// How many rows a section or a search shows at first, and adds with "Show more".
pub const PAGE: usize = 30;

pub fn render(ws: &Workspace, query: &str, window: &Window, cx: &mut Context<Workspace>) -> Div {
    let shop = &ws.workshop;
    let grid = Grid::of(ws, window, cx);
    // The page fills the column so its width can be measured; the page stays inside it.
    let measured = div()
        .relative()
        .w_full()
        .child(grid::measure(&shop.measured));
    if let Some(name) = &shop.pack
        && shop.listings.is_some()
    {
        return measured.child(pack::render(ws, name, grid, cx));
    }
    let mut page = div()
        .flex()
        .flex_col()
        .gap(px(size::GAP_XL))
        .w(px(grid.width))
        .child(toolbar::render(ws, cx));
    let Some(listings) = &shop.listings else {
        let state = match &shop.error {
            Some(error) if !shop.loading => unreachable_store(error, cx),
            _ => crate::ui::loading("Reading the Workshop...", cx),
        };
        return measured.child(page.child(state));
    };
    if let Some(rail) = toolbar::rail(ws, cx) {
        page = page.child(rail);
    }
    let mut notes = div().flex().flex_col().gap(px(size::GAP_M));
    if let Some(error) = shop.error.as_ref().filter(|_| !shop.loading) {
        notes = notes.child(widgets::muted(
            format!("The store could not be read again: {error}"),
            cx,
        ));
    }
    if let Some(report) = &shop.report {
        notes = notes.child(update_report(report, cx));
    }
    if !shop.failed_sources.is_empty() {
        notes = notes.child(failed_sources(&shop.failed_sources, cx));
    }
    let _ = listings;
    measured.child(
        page.child(notes)
            .child(sections::render(ws, query, grid, cx)),
    )
}

/// The listing a window or a page is about, by its source and name.
pub fn find<'a>(ws: &'a Workspace, source: &str, name: &str) -> Option<&'a Listing> {
    let shop = &ws.workshop;
    shop.listings
        .iter()
        .flatten()
        .chain(shop.suggested.listings.iter().flatten())
        .find(|listing| listing.source == source && listing.name == name)
}

/// A calm line for each source that could not be read.
fn failed_sources(failures: &[SourceFailure], cx: &App) -> Div {
    let muted = cx.theme().muted_foreground;
    div()
        .flex()
        .flex_col()
        .gap_1()
        .children(failures.iter().map(|failure| {
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .meta()
                .text_color(muted)
                .child(widgets::icon(IconName::CircleAlert, muted))
                .child(format!(
                    "{} could not be read: {}",
                    failure.source, failure.error
                ))
        }))
}

/// What "Update all" updated, and what it left for the user with why.
fn update_report(report: &UpdateReport, cx: &mut Context<Workspace>) -> Div {
    let theme = cx.theme();
    let (muted, success, warning) = (theme.muted_foreground, theme.success, theme.warning);
    let headline = match report.updated.len() {
        0 => "Nothing was updated".to_owned(),
        n => format!("Updated {}", widgets::count(n, "listing")),
    };
    let mut body = div().flex().flex_col().gap_1().flex_1().min_w_0().child(
        div()
            .body()
            .font_weight(FontWeight::SEMIBOLD)
            .child(headline),
    );
    for line in &report.updated {
        body = body.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .small()
                .child(widgets::icon(IconName::Check, success))
                .child(line.clone()),
        );
    }
    for (name, why) in &report.skipped {
        body = body.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .small()
                .child(widgets::icon(IconName::CircleAlert, warning))
                .child(format!("{name} left for you: {why}")),
        );
    }
    if report.updated.is_empty() && report.skipped.is_empty() {
        body = body.child(
            div()
                .small()
                .text_color(muted)
                .child("Everything installed from the store is current."),
        );
    }
    widgets::card(cx)
        .flex_row()
        .items_start()
        .child(body)
        .child(
            Button::new("workshop-report-close")
                .ghost()
                .icon(Icon::new(IconName::Close))
                .tooltip("Close")
                .on_press(
                    "workshop.close_report",
                    cx.listener(|ws, _, _, cx| {
                        ws.workshop.report = None;
                        cx.notify();
                    }),
                ),
        )
}

/// The store did not answer: what went wrong and a way to ask again.
fn unreachable_store(error: &str, cx: &mut Context<Workspace>) -> Div {
    crate::ui::empty(
        IconName::Inbox,
        &format!("The store could not be read: {error}"),
        Some(crate::ui::action("workshop-retry", "Retry").on_press(
            "workshop.retry",
            cx.listener(|ws, _, _, cx| ws.load_store(cx)),
        )),
        cx,
    )
}

/// "Workshop  Discover | Installed" of a shelf, and while the listings are shown "Update
/// all" and a refresh. There is no auto-update switch: the core has no such setting, and
/// a client keeps no timers of its own.
pub fn switch(ws: &Workspace, scope: Scope, cx: &mut Context<Workspace>) -> Div {
    let open = ws.view(scope) == View::Discover;
    let view = |id: &'static str, label: &'static str, this: View| {
        let id = SharedString::from(format!("{}-{id}", scope.noun()));
        controls::text_choice(id, label, ws.view(scope) == this, cx).on_press(
            "workshop.view",
            cx.listener(move |ws, _, _, cx| ws.show_view(scope, this, cx)),
        )
    };
    let mut row = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .child(div().title().pr_2().child("Workshop"))
        .child(view("workshop", "Discover", View::Discover))
        .child(controls::pipe(cx))
        .child(view("installed", "Installed", View::Installed));
    if open {
        row = row
            .child(div().flex_1())
            .child(
                Button::new("workshop-update-all")
                    .outline()
                    .label("Update all")
                    .loading(ws.workshop.updating)
                    .tooltip("Update everything whose update asks for nothing more")
                    .on_press(
                        "workshop.update_all",
                        cx.listener(|ws, _, _, cx| ws.update_all(cx)),
                    ),
            )
            .child(
                Button::new("workshop-refresh")
                    .ghost()
                    .icon(Icon::default().path(crate::ui::icons::REFRESH))
                    .loading(ws.workshop.loading)
                    .tooltip("Read the store again")
                    .on_press(
                        "workshop.refresh",
                        cx.listener(|ws, _, _, cx| ws.load_store(cx)),
                    ),
            );
    }
    row
}

impl Workspace {
    /// What `scope`'s shelf shows: the user's choice, or Discover while nothing is
    /// installed there. The agents' graph always holds the built-in ones.
    pub fn view(&self, scope: Scope) -> View {
        let settings = self.settings.as_ref();
        let empty = match scope {
            Scope::Connectors => settings.is_some_and(|settings| settings.mcp.is_empty()),
            Scope::Skills => settings.is_some_and(|settings| settings.skills.is_empty()),
            Scope::Plugins => !self
                .status
                .plugins
                .iter()
                .any(|plugin| plugin.supports(Client::Gui)),
            Scope::Agents => false,
        };
        self.workshop
            .views
            .get(&scope)
            .copied()
            .unwrap_or(if empty {
                View::Discover
            } else {
                View::Installed
            })
    }

    /// Shows `scope`'s shelf on `view`, reading the store when it is Discover.
    pub fn show_view(&mut self, scope: Scope, view: View, cx: &mut Context<Self>) {
        self.workshop.views.insert(scope, view);
        if view == View::Discover {
            let shop = &mut self.workshop;
            shop.scope = scope;
            shop.tab = KindTab::of(scope);
            shop.section = None;
            shop.pack = None;
        }
        self.ensure_store(cx);
        cx.notify();
    }

    /// Opens `scope`'s shelf on its Discover.
    pub fn discover(&mut self, scope: Scope, cx: &mut Context<Self>) {
        self.shelf = crate::pages::customize::Shelf::of(scope);
        self.show_view(scope, View::Discover, cx);
    }

    /// The shelf whose Workshop is in view, if one is.
    pub fn discovering(&self) -> Option<Scope> {
        self.shelf
            .scope()
            .filter(|scope| self.view(*scope) == View::Discover)
    }

    /// Reads the store for the Workshop in view when it has not been read yet; a read that
    /// failed waits for Retry. Opened from another shelf, it starts on that shelf's tab.
    pub fn ensure_store(&mut self, cx: &mut Context<Self>) {
        let Some(scope) = self.discovering() else {
            return;
        };
        let shop = &mut self.workshop;
        if shop.scope != scope {
            shop.scope = scope;
            shop.tab = KindTab::of(scope);
            shop.section = None;
            shop.pack = None;
        }
        if shop.loading {
            return;
        }
        if shop.listings.is_none() && shop.error.is_none() {
            self.load_store(cx);
        }
    }

    /// Reads every listing of every kind in the core's order, and the skill packs here;
    /// the page narrows and orders them itself.
    pub fn load_store(&mut self, cx: &mut Context<Self>) {
        if self.workshop.loading {
            return;
        }
        self.workshop.loading = true;
        self.core.call(
            cx,
            move |client| async move {
                client
                    .plugins()
                    .store(Order::Trust, None, Vec::new())
                    .await
            },
            move |ws, result, cx| {
                let shop = &mut ws.workshop;
                shop.loading = false;
                match result {
                    Ok(list) => {
                        shop.listings = Some(list.listings);
                        shop.failed_sources = list.failed;
                        shop.error = None;
                        ws.load_covers(cx);
                    }
                    Err(error) => shop.error = Some(format!("{error:#}")),
                }
                cx.notify();
            },
        );
        self.load_packs(cx);
        cx.notify();
    }

    /// Opens `section` whole, or the landing when none, keeping the landing's scroll to
    /// come back to.
    pub fn open_section(&mut self, section: Option<Section>, cx: &mut Context<Self>) {
        let shop = &mut self.workshop;
        if shop.section == section {
            return;
        }
        match section {
            Some(_) => {
                if shop.section.is_none() {
                    shop.landing_scroll = Some(self.shelf_scroll.offset());
                }
                self.shelf_scroll.set_offset(Point::default());
            }
            None => {
                let back = shop.landing_scroll.take().unwrap_or_default();
                self.shelf_scroll.set_offset(back);
            }
        }
        let shop = &mut self.workshop;
        shop.section = section;
        shop.shown = PAGE;
        shop.pack = None;
        cx.notify();
    }

    /// Shows the kind tab `tab`; a tab of a shelf makes that shelf the one Installed
    /// goes back to.
    pub fn show_tab(&mut self, tab: KindTab, cx: &mut Context<Self>) {
        if let Some(scope) = tab.scope() {
            self.workshop.scope = scope;
            self.workshop.views.insert(scope, View::Discover);
            self.shelf = crate::pages::customize::Shelf::of(scope);
        }
        self.workshop.tab = tab;
        // A category may hold nothing under another tab; the landing always holds what
        // there is.
        if matches!(self.workshop.section, Some(Section::Filed(_))) {
            self.open_section(None, cx);
        }
        self.workshop.shown = PAGE;
        cx.notify();
    }

    /// Back from a section, a search or a pack's page to the landing: what Escape does on
    /// the Workshop. False when there is nowhere to go back to.
    pub fn workshop_back(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.discovering().is_none() {
            return false;
        }
        if self.workshop.pack.take().is_some() {
            cx.notify();
            return true;
        }
        let searching = !self.shelf_search.read(cx).value().trim().is_empty();
        if searching {
            self.shelf_search
                .update(cx, |search, cx| search.set_value("", window, cx));
            cx.notify();
            return true;
        }
        if self.workshop.section.is_some() {
            self.open_section(None, cx);
            return true;
        }
        false
    }

    pub fn load_packs(&mut self, cx: &mut Context<Self>) {
        self.core.call(
            cx,
            |client| async move { client.catalog().skill_packs().await },
            |ws, result, cx| match result {
                Ok(packs) => {
                    ws.workshop.packs = Some(packs);
                    cx.notify();
                }
                Err(error) => ws.fail(error, cx),
            },
        );
    }

    /// Switches a pack or a skill of one, then reads the packs and settings again.
    pub fn pack_switch(&mut self, switch: CoreSwitch, on: bool, cx: &mut Context<Self>) {
        self.core.call(
            cx,
            move |client| async move { client.settings().switch(switch, on).await },
            |ws, result, cx| match result {
                Ok(()) => {
                    ws.load_packs(cx);
                    ws.load_settings(cx);
                }
                Err(error) => ws.fail(error, cx),
            },
        );
    }

    /// Updates what asks for nothing more, then shows what was done and left.
    pub fn update_all(&mut self, cx: &mut Context<Self>) {
        if self.workshop.updating {
            return;
        }
        self.workshop.updating = true;
        self.core.call(
            cx,
            |client| async move { client.plugins().update_all().await },
            |ws, result, cx| {
                ws.workshop.updating = false;
                match result {
                    Ok(report) => {
                        ws.workshop.report = Some(report);
                        ws.load_store(cx);
                    }
                    Err(error) => ws.fail(error, cx),
                }
                cx.notify();
            },
        );
        cx.notify();
    }

    /// Opens a listing's window at its cover, with the keys for its gallery.
    pub fn open_listing(&mut self, listing: &Listing, window: &mut Window, cx: &mut Context<Self>) {
        self.workshop.detail_tab = detail::Tab::Overview;
        self.workshop.gallery = 0;
        self.workshop.filters = false;
        self.workshop.add = false;
        self.workshop.row_menu = None;
        self.workshop.strip = ScrollHandle::new();
        self.load_screenshots(listing, cx);
        self.modal = Some(Modal::Listing {
            source: listing.source.clone(),
            name: listing.name.clone(),
        });
        self.modal_focus.focus(window, cx);
        cx.notify();
    }

    /// Asks before installing or removing; nothing happens until the yes. The keyboard
    /// starts on Cancel, so Enter alone never installs or removes.
    pub fn confirm_store(&mut self, confirm: Confirm, window: &mut Window, cx: &mut Context<Self>) {
        self.workshop.review = None;
        if let Confirm::Install(listing) = &confirm
            && reviewed_first(listing)
        {
            // Nobody signed its list: the files are shown before the yes, and the install
            // names the ones shown.
            self.workshop.review = Some(Reviewed::Reading);
            let (source, name) = (listing.source.clone(), listing.name.clone());
            self.core.call(
                cx,
                move |client| async move { client.plugins().review(&source, &name).await },
                |ws, result, cx| {
                    ws.workshop.review = Some(match result {
                        Ok(review) => Reviewed::Read(Box::new(review)),
                        Err(error) => Reviewed::Failed(format!("{error:#}")),
                    });
                    cx.notify();
                },
            );
        }
        self.modal = Some(Modal::Workshop(confirm));
        self.confirm_focus.focus(window, cx);
        cx.notify();
    }

    /// The yes of the confirmation window.
    pub fn store_confirmed(&mut self, cx: &mut Context<Self>) {
        let Some(Modal::Workshop(confirm)) = self.modal.take() else {
            return;
        };
        cx.notify();
        match confirm {
            Confirm::Install(listing) => {
                let sha256 = match self.workshop.review.take() {
                    Some(Reviewed::Read(review)) if review.refused.is_none() => {
                        Some(review.package_sha256)
                    }
                    _ => None,
                };
                if reviewed_first(&listing) && sha256.is_none() {
                    return;
                }
                self.store_work(
                    listing.name.clone(),
                    "Installing...",
                    None,
                    cx,
                    move |client| async move {
                        client.plugins().install(&listing, sha256.as_deref()).await
                    },
                );
            }
            Confirm::Remove(name, kind) => {
                let back = match kind {
                    Kind::Plugin => Detail::Plugin(name.clone()),
                    Kind::Skill => Detail::Skill {
                        name: name.clone(),
                        file: None,
                    },
                    _ => Detail::Mcp(name.clone()),
                };
                let removed = name.clone();
                self.store_work(
                    name,
                    "Removing...",
                    Some(back),
                    cx,
                    move |client| async move { client.plugins().remove(&removed).await },
                );
            }
            Confirm::RemoveServer(name) => {
                self.workshop.failed.remove(&name);
                let removed = name.clone();
                self.core.call(
                    cx,
                    move |client| async move {
                        client.catalog().save_mcp_server(Some(&removed), "").await
                    },
                    move |ws, result, cx| match result {
                        Ok(_) => ws.load_settings(cx),
                        Err(error) => ws.removal_failed(name.clone(), Detail::Mcp(name), error, cx),
                    },
                );
            }
        }
    }

    /// Runs one install or removal, shows it on the card, then reads the store again.
    /// `back` is the detail window a removal started from, which shows a failure when no
    /// card does.
    fn store_work<F, Fut>(
        &mut self,
        name: String,
        doing: &'static str,
        back: Option<Detail>,
        cx: &mut Context<Self>,
        work: F,
    ) where
        F: FnOnce(std::sync::Arc<dusk_core::client::Client>) -> Fut + Send + 'static,
        Fut: std::future::Future<Output = anyhow::Result<()>> + Send + 'static,
    {
        self.workshop.failed.remove(&name);
        self.workshop.busy.insert(name.clone(), doing);
        self.core.call(cx, work, move |ws, result, cx| {
            ws.workshop.busy.remove(&name);
            if let Err(error) = result {
                let carded =
                    (ws.workshop.listings.iter().flatten()).any(|listing| listing.name == name);
                match back {
                    Some(back) if !carded => ws.removal_failed(name, back, error, cx),
                    _ => {
                        ws.workshop.failed.insert(name, format!("{error:#}"));
                    }
                }
            }
            ws.load_store(cx);
            ws.reload_suggested(cx);
            // A skill installed or removed shows on the Skills page at once.
            ws.load_settings(cx);
        });
    }

    /// A removal the core refused, shown in the detail window it started from: the yes
    /// closed that window, and only a Workshop card or that window shows `failed`.
    fn removal_failed(
        &mut self,
        name: String,
        back: Detail,
        error: anyhow::Error,
        cx: &mut Context<Self>,
    ) {
        self.workshop.failed.insert(name, format!("{error:#}"));
        if self.modal.is_none() {
            self.open_detail(back, cx);
        } else {
            self.fail(error, cx);
        }
    }
}

/// Whether the files of `listing` are shown before the yes: an Unverified one's, since
/// nobody signed its list. A connector has no files; its address is in the yes itself.
pub fn reviewed_first(listing: &Listing) -> bool {
    listing.tier == Tier::Unverified && listing.kind != Kind::Connector
}

/// What a listing is, in a word.
pub fn kind_word(kind: Kind) -> &'static str {
    match kind {
        Kind::Plugin => "Plugin",
        Kind::Skill => "Skill",
        Kind::Pack => "Pack",
        Kind::Agent => "Agent",
        Kind::Connector => "Connector",
    }
}

/// An empty Installed list of a shelf, with the way to its Discover.
pub fn nothing_installed(scope: Scope, cx: &mut Context<Workspace>) -> Div {
    let id = SharedString::from(format!("{}-empty-discover", scope.noun()));
    crate::ui::empty(
        IconName::Inbox,
        &format!(
            "Nothing installed yet. Discover {} in the Workshop.",
            scope.noun()
        ),
        Some(crate::ui::action(id, "Discover").on_press(
            "workshop.discover",
            cx.listener(move |ws, _, _, cx| ws.discover(scope, cx)),
        )),
        cx,
    )
}
