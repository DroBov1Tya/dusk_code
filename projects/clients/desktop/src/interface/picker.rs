//! The list the interface is chosen from: the native window first, then every plugin
//! that brings an interface and runs here, under a search. It opens over the window from
//! Settings → Appearance and from the app menu ("Switch Interface..."), so it is reached
//! the same way whatever is on screen. Typing filters by title and author, Up and Down
//! move, Enter picks the lit row.
//!
//! Choosing a plugin saves it and starts the app again in it; "Open now" starts it beside
//! this window to try it. What a row says about a plugin beyond its title (authors, tier,
//! cover) is the store's word, read once when the list first opens.

use crate::ui::Reported;
use dusk_protocol::{
    config::PluginInfo,
    plugin::{Client, Kind, Listing, Order, Os, Scope, Tier},
};
use gpui_kit::{
    component::{
        ActiveTheme, Icon, IconName, Sizable,
        button::{Button, ButtonVariants},
        input::{Input, InputEvent, InputState},
    },
    prelude::FluentBuilder,
    *,
};

use super::{
    Choice, Preference,
    carry::{self, Left},
    launch::{self, Then},
};
use crate::{
    modal::Modal,
    pages::customize::plugins::workshop::{covers::Shown, tier},
    ui::{
        Type,
        controls::{Fit, Height},
        icons, widgets,
    },
    workspace::{Center, Workspace},
};

actions!(duskcode, [SwitchInterface, InterfaceUp, InterfaceDown]);

/// The list's own place in the key contexts, for its arrows.
const CONTEXT: &str = "InterfacePicker";
pub const WIDTH: f32 = 520.;
const ROW: f32 = 52.;
const TILE: f32 = 32.;

/// The menu's action, and the arrows over the search box: the box binds Up and Down for
/// its own lines, so the list's are bound after it, on the box inside the list.
pub fn bind(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", InterfaceUp, Some("InterfacePicker > Input")),
        KeyBinding::new("down", InterfaceDown, Some("InterfacePicker > Input")),
    ]);
    // Heard with no window too: it opens the native one on the list.
    cx.on_action(|_: &SwitchInterface, cx| launch::show_native(Then::Pick, cx));
}

pub struct Picking {
    pub search: Entity<InputState>,
    /// What the search held when the lit row was last set.
    typed: String,
    /// The lit row; the one after the last is "Get more in the Workshop".
    at: usize,
    scroll: ScrollHandle,
    /// The store's listings of interface plugins.
    listings: Vec<Listing>,
    asked: bool,
    /// The plugin whose interface runs beside this window.
    beside: Option<String>,
}

impl Picking {
    pub fn new(window: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search interfaces"));
        cx.subscribe_in(&search, window, |ws, _, event: &InputEvent, window, cx| {
            if let InputEvent::PressEnter { .. } = event {
                ws.pick_lit_interface(window, cx);
                return;
            }
            // A new search lights its first match.
            let typed = query(ws, cx);
            if typed != ws.interface.typed {
                ws.interface.typed = typed;
                ws.interface.at = 0;
            }
            cx.notify();
        })
        .detach();
        Self {
            search,
            typed: String::new(),
            at: 0,
            scroll: ScrollHandle::new(),
            listings: Vec::new(),
            asked: false,
            beside: None,
        }
    }
}

/// One row of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub choice: Choice,
    pub title: String,
    /// One line, as the store gives it; empty when it gives none.
    pub authors: String,
    pub tier: Option<Tier>,
    /// What it asks for, in a few words.
    pub asks: String,
    /// Why it cannot be chosen now.
    pub off: Option<String>,
}

/// The rows for `query` (lowercase): the native window first, then the interface plugins
/// that run here by title. A plugin that is off or broken is listed, and says so.
pub fn entries(plugins: &[PluginInfo], listings: &[Listing], query: &str) -> Vec<Entry> {
    let mut rows = vec![Entry {
        choice: Choice::Native,
        title: "Native".to_owned(),
        authors: "Duskcode".to_owned(),
        tier: None,
        asks: "The window built into the app".to_owned(),
        off: None,
    }];
    let mut brought: Vec<Entry> = plugins
        .iter()
        .filter(|plugin| runs_here(plugin))
        .filter_map(|plugin| {
            let listing = listing_of(listings, &plugin.name);
            Some(Entry {
                choice: Choice::Plugin(plugin.name.clone()),
                title: plugin.interface.clone()?,
                authors: listing.map(|l| l.author.clone()).unwrap_or_default(),
                tier: listing.map(|l| l.tier),
                asks: asks(&plugin.permissions),
                off: match (&plugin.problem, plugin.enabled) {
                    (Some(problem), _) => Some(problem.clone()),
                    (None, false) => Some("Switch it on in Plugins".to_owned()),
                    (None, true) => None,
                },
            })
        })
        .collect();
    brought.sort_by_key(|entry| entry.title.to_lowercase());
    rows.extend(brought);
    rows.retain(|entry| {
        query.is_empty()
            || entry.title.to_lowercase().contains(query)
            || entry.authors.to_lowercase().contains(query)
    });
    rows
}

/// The store's listing of an installed plugin, when the store was read and has one.
fn listing_of<'a>(listings: &'a [Listing], plugin: &str) -> Option<&'a Listing> {
    listings
        .iter()
        .find(|listing| listing.name == plugin && listing.installed.is_some())
}

/// Whether the plugin is made for this system and for the desktop app.
fn runs_here(plugin: &PluginInfo) -> bool {
    let system = plugin.platforms.is_empty()
        || Os::current().is_some_and(|os| plugin.platforms.contains(&os));
    system && (plugin.clients.is_empty() || plugin.clients.contains(&Client::Gui))
}

/// What an interface asks for, short, from the lines its user agreed to (`docs/plugins.md`,
/// "What the user agrees to"): every interface acts as the user, a need adds a word.
fn asks(permissions: &[String]) -> String {
    let mut words = vec!["Acts as you"];
    let has = |part: &str| permissions.iter().any(|line| line.contains(part));
    if has("in your own shell") {
        words.push("terminal");
    }
    if has("write files in your projects") {
        words.push("writes files");
    }
    if has("your MCP servers") {
        words.push("MCP servers");
    }
    words.join(" \u{b7} ")
}

fn query(ws: &Workspace, cx: &App) -> String {
    ws.interface.search.read(cx).value().trim().to_lowercase()
}

fn shown(ws: &Workspace, cx: &App) -> Vec<Entry> {
    entries(&ws.status.plugins, &ws.interface.listings, &query(ws, cx))
}

/// The chosen interface by its title, for the button that opens the list.
pub fn current_title(ws: &Workspace, cx: &App) -> String {
    match &cx.global::<Preference>().saved {
        Choice::Native => "Native".to_owned(),
        Choice::Plugin(name) => ws
            .status
            .plugins
            .iter()
            .find(|plugin| plugin.name == *name)
            .and_then(|plugin| plugin.interface.clone())
            .unwrap_or_else(|| name.clone()),
    }
}

/// The button of Settings → Appearance: the chosen interface, opening the list.
pub fn button(ws: &Workspace, cx: &mut Context<Workspace>) -> Button {
    Button::new("settings-interface")
        .fit(Height::Form)
        .outline()
        .label(current_title(ws, cx))
        .dropdown_caret(true)
        .tooltip("Choose the interface the app opens with")
        .on_press(
            "settings.interface",
            cx.listener(|ws, _, window, cx| ws.open_interface_picker(window, cx)),
        )
}

/// The list, as the body of its window.
pub fn render(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let saved = cx.global::<Preference>().saved.clone();
    let rows = shown(ws, cx);
    let muted = cx.theme().muted_foreground;
    let mut list = div()
        .id("interfaces")
        .track_scroll(&ws.interface.scroll)
        .max_h(px(420.))
        .overflow_y_scroll()
        // The wheel over the list moves the list, not the page under it.
        .occlude()
        .flex()
        .flex_col()
        .gap_0p5()
        .px_1();
    for (index, entry) in rows.iter().enumerate() {
        list = list.child(row(ws, index, entry, entry.choice == saved, cx));
    }
    if rows.is_empty() {
        list = list.child(widgets::muted("No interfaces match", cx));
    }
    let more = widgets::row("interface-more", ws.interface.at == rows.len(), cx)
        .role(Role::Button)
        .child(widgets::icon(Icon::default().path(icons::STORE), muted))
        .child(div().flex_1().child("Get more in the Workshop"))
        .child(widgets::icon(IconName::ChevronRight, muted))
        .on_press(
            "interface.workshop",
            cx.listener(|ws, _, window, cx| ws.interfaces_in_workshop(window, cx)),
        );
    div()
        .key_context(CONTEXT)
        .on_action(cx.listener(|ws, _: &InterfaceUp, _, cx| ws.step_interface(-1, cx)))
        .on_action(cx.listener(|ws, _: &InterfaceDown, _, cx| ws.step_interface(1, cx)))
        .flex()
        .flex_col()
        .child(
            div().p_3().child(
                Input::new(&ws.interface.search)
                    .fit(Height::Form)
                    .prefix(widgets::icon(IconName::Search, muted))
                    .aria_label("Search interfaces"),
            ),
        )
        .child(list)
        .child(
            div()
                .mt_1()
                .p_1()
                .border_t_1()
                .border_color(cx.theme().border)
                .child(more),
        )
}

fn row(
    ws: &Workspace,
    index: usize,
    entry: &Entry,
    current: bool,
    cx: &mut Context<Workspace>,
) -> Stateful<Div> {
    let theme = cx.theme();
    let (muted, accent) = (theme.muted_foreground, theme.primary);
    let mut line = Vec::new();
    if !entry.authors.is_empty() {
        line.push(format!("by {}", entry.authors));
    }
    line.push(entry.off.clone().unwrap_or_else(|| entry.asks.clone()));
    let plugin = match &entry.choice {
        Choice::Plugin(name) => Some(name.clone()),
        Choice::Native => None,
    };
    // Tried beside this window without a restart: only what can start, and not twice.
    let beside = ws.interface.beside.as_deref();
    let try_now = plugin
        .clone()
        .filter(|name| entry.off.is_none() && beside != Some(name.as_str()))
        .map(|name| {
            Button::new(("interface-open-now", index))
                .ghost()
                .small()
                .label("Open now")
                .tooltip("Open it beside this window, without a restart")
                .on_press(
                    "interface.open_now",
                    cx.listener(move |ws, _, _, cx| {
                        // The row under the button is not pressed with it.
                        cx.stop_propagation();
                        ws.open_interface_beside(name.clone(), cx);
                    }),
                )
        });
    let running = plugin.as_deref().is_some_and(|name| beside == Some(name));
    let choice = entry.choice.clone();
    let off = entry.off.clone();
    widgets::row(("interface", index), index == ws.interface.at, cx)
        .role(Role::Button)
        .aria_label(entry.title.clone())
        .when(current, |row| row.aria_description("The chosen interface"))
        .h(px(ROW))
        .flex_none()
        .child(tile(ws, entry, cx))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .when(entry.off.is_some(), |text| text.opacity(0.6))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .font_weight(FontWeight::MEDIUM)
                                .child(entry.title.clone()),
                        )
                        .children(entry.tier.map(|each| tier::mark(each, cx))),
                )
                .child(
                    div()
                        .meta()
                        .truncate()
                        .text_color(muted)
                        .child(line.join(" \u{b7} ")),
                ),
        )
        .children(try_now)
        .when(running, |row| {
            row.child(div().meta().text_color(muted).child("Open"))
        })
        .when(current, |row| {
            row.child(widgets::icon(IconName::Check, accent))
        })
        .on_press(
            "interface.choose",
            cx.listener(move |ws, _, _, cx| match &off {
                Some(reason) => ws.toast(reason.clone(), cx),
                None => ws.choose_interface(choice.clone(), cx),
            }),
        )
}

/// The cover the Workshop has shown for it this session, or an icon in its place.
fn tile(ws: &Workspace, entry: &Entry, cx: &App) -> Div {
    let theme = cx.theme();
    let tile = div()
        .size(px(TILE))
        .flex_none()
        .rounded(px(crate::ui::radius::S))
        .overflow_hidden()
        .bg(theme.list_active)
        .flex()
        .items_center()
        .justify_center();
    let cover = match &entry.choice {
        Choice::Plugin(name) => listing_of(&ws.interface.listings, name)
            .map(|listing| ws.workshop.covers.shown(listing, false)),
        Choice::Native => None,
    };
    match (cover, &entry.choice) {
        (Some(Shown::Ready(image)), _) => {
            tile.child(img(image).size_full().object_fit(ObjectFit::Cover))
        }
        (_, Choice::Native) => tile.child(widgets::icon(
            Icon::default().path(icons::HOME),
            theme.foreground,
        )),
        (_, Choice::Plugin(_)) => tile.child(widgets::icon(
            Icon::default().path(icons::KIND_PLUGIN),
            theme.muted_foreground,
        )),
    }
}

impl Workspace {
    /// Opens the list over the window, its search empty and taking the keys, the chosen
    /// interface lit.
    pub fn open_interface_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.modal = Some(Modal::Interface);
        self.interface.search.update(cx, |search, cx| {
            search.set_value("", window, cx);
            search.focus(window, cx);
        });
        self.interface.typed.clear();
        let saved = cx.global::<Preference>().saved.clone();
        let rows = entries(&self.status.plugins, &self.interface.listings, "");
        self.interface.at = rows
            .iter()
            .position(|entry| entry.choice == saved)
            .unwrap_or(0);
        self.load_interface_listings(cx);
        cx.notify();
    }

    /// Reads what the store says about the interface plugins, once; without it the rows
    /// show their titles alone.
    fn load_interface_listings(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.interface.asked, true) {
            return;
        }
        self.core.call(
            cx,
            |client| async move {
                let kinds = vec![Kind::Plugin];
                client.plugins().store(Order::Trust, None, kinds).await
            },
            |ws, result, cx| match result {
                Ok(list) => {
                    let brings = |listing: &Listing| listing.interface.is_some();
                    ws.interface.listings = list.listings.into_iter().filter(brings).collect();
                    cx.notify();
                }
                Err(error) => {
                    // Asked again the next time the list opens.
                    ws.interface.asked = false;
                    tracing::debug!("the store was not read for the interfaces: {error:#}");
                }
            },
        );
    }

    fn step_interface(&mut self, by: isize, cx: &mut Context<Self>) {
        // The Workshop row is one more.
        let count = shown(self, cx).len() + 1;
        let at = (self.interface.at.min(count - 1) as isize + by).rem_euclid(count as isize);
        self.interface.at = at as usize;
        if self.interface.at + 1 < count {
            self.interface.scroll.scroll_to_item(self.interface.at);
        }
        cx.notify();
    }

    /// Enter: the lit row is pressed.
    fn pick_lit_interface(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rows = shown(self, cx);
        match rows.get(self.interface.at) {
            Some(Entry {
                off: Some(reason), ..
            }) => self.toast(reason.clone(), cx),
            Some(entry) => self.choose_interface(entry.choice.clone(), cx),
            None if self.interface.at == rows.len() => self.interfaces_in_workshop(window, cx),
            None => {}
        }
    }

    /// Saves the choice. The native window is this one, so nothing else changes; a
    /// plugin's opens in the app's place, so the app starts again in it.
    pub fn choose_interface(&mut self, choice: Choice, cx: &mut Context<Self>) {
        let before = cx.global::<Preference>().saved.clone();
        if let Err(error) = cx.global_mut::<Preference>().save(choice.clone()) {
            self.fail(error.context("the interface was not saved"), cx);
            return;
        }
        self.close_modal(cx);
        match choice {
            Choice::Native if before != Choice::Native => {
                self.toast("Dusk Code opens with its native window".to_owned(), cx);
            }
            Choice::Native => {}
            Choice::Plugin(_) => {
                if let Err(error) = launch::relaunch(cx) {
                    // Not started again: the choice goes back with it.
                    let _ = cx.global_mut::<Preference>().save(before);
                    self.fail(error, cx);
                }
            }
        }
    }

    /// Starts a plugin's interface beside this window, to try it without a restart. It
    /// ends with the app, or when its own window is closed.
    fn open_interface_beside(&mut self, plugin: String, cx: &mut Context<Self>) {
        if self.interface.beside.is_some() {
            self.toast("Close the interface that is open first".to_owned(), cx);
            return;
        }
        self.interface.beside = Some(plugin.clone());
        self.close_modal(cx);
        let title = self
            .status
            .plugins
            .iter()
            .find(|each| each.name == plugin)
            .and_then(|each| each.interface.clone())
            .unwrap_or_else(|| plugin.clone());
        let hub = self.core.hub();
        self.core.call(
            cx,
            move |client| async move { Ok(carry::run(hub, client, plugin).await) },
            move |ws, left, cx| {
                ws.interface.beside = None;
                match left {
                    Ok(Left::Closed) => {}
                    // What it asked for is kept for the next start; this window stays.
                    Ok(Left::Use(choice)) => {
                        if let Err(error) = cx.global_mut::<Preference>().save(choice) {
                            ws.fail(error.context("the interface was not saved"), cx);
                        }
                    }
                    Ok(Left::Failed(reason)) => {
                        ws.fail(anyhow::anyhow!("{title} stopped: {reason}"), cx);
                    }
                    Err(error) => ws.fail(error, cx),
                }
                cx.notify();
            },
        );
    }

    /// The Workshop's plugins, searched for interfaces.
    fn interfaces_in_workshop(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_modal(cx);
        self.center = Center::Customize;
        self.discover(Scope::Plugins, cx);
        self.shelf_search
            .update(cx, |search, cx| search.set_value("interface", window, cx));
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    // Not `super::*`: the window toolkit's own `test` would stand in for `#[test]`.
    use dusk_protocol::{
        config::PluginInfo,
        plugin::{Client, Listing, Os, Tier},
    };

    use super::{Choice, Entry, entries};

    fn plugin(name: &str, title: Option<&str>) -> PluginInfo {
        PluginInfo {
            name: name.to_owned(),
            title: None,
            version: "1.0.0".to_owned(),
            duskcode_version: None,
            description: String::new(),
            enabled: true,
            parts: Vec::new(),
            missing_settings: Vec::new(),
            secrets: Vec::new(),
            permissions: Vec::new(),
            platforms: Vec::new(),
            clients: Vec::new(),
            choose: Vec::new(),
            interface: title.map(str::to_owned),
            problem: None,
            fields: Vec::new(),
        }
    }

    fn titles(rows: &[Entry]) -> Vec<&str> {
        rows.iter().map(|entry| entry.title.as_str()).collect()
    }

    #[test]
    fn native_is_first_and_only_interfaces_that_run_here_follow() {
        let mut off = plugin("zen", Some("Zen"));
        off.enabled = false;
        let mut terminal_only = plugin("tty", Some("Tty"));
        terminal_only.clients = vec![Client::Tui];
        let mut elsewhere = plugin("other", Some("Other"));
        elsewhere.platforms = vec![match Os::current() {
            Some(Os::Macos) => Os::Linux,
            _ => Os::Macos,
        }];
        let mut needy = plugin("compact", Some("Compact"));
        needy.permissions = every_line();
        let plugins = [
            off,
            plugin("telegram", None),
            terminal_only,
            elsewhere,
            needy,
            plugin("atlas", Some("atlas")),
        ];
        let listings = [Listing {
            name: "compact".to_owned(),
            author: "Duskcode, fuad00".to_owned(),
            tier: Tier::Official,
            installed: Some("1.0.0".to_owned()),
            interface: Some("Compact".to_owned()),
            ..Listing::default()
        }];
        let rows = entries(&plugins, &listings, "");
        assert_eq!(titles(&rows), ["Native", "atlas", "Compact", "Zen"]);
        assert_eq!(rows[0].choice, Choice::Native);
        assert_eq!(rows[2].authors, "Duskcode, fuad00");
        assert_eq!(rows[2].tier, Some(Tier::Official));
        assert_eq!(
            rows[2].asks,
            "Acts as you \u{b7} terminal \u{b7} writes files \u{b7} MCP servers"
        );
        assert_eq!(rows[1].asks, "Acts as you");
        assert_eq!(rows[3].off.as_deref(), Some("Switch it on in Plugins"));
        // The search holds a title or an author; Native is a row like the others in it.
        assert_eq!(titles(&entries(&plugins, &listings, "fuad")), ["Compact"]);
        assert_eq!(titles(&entries(&plugins, &listings, "nat")), ["Native"]);
        assert_eq!(
            titles(&entries(&plugins, &listings, "a")),
            ["Native", "atlas", "Compact"]
        );
        assert!(entries(&plugins, &listings, "nothing").is_empty());
    }

    /// The lines an interface with every need shows, as the core words them
    /// (`docs/plugins.md`, "What the user agrees to").
    fn every_line() -> Vec<String> {
        [
            "open its own window as a Dusk Code interface, where it acts as you: it reads and \
             writes your chats, settings, projects and Git",
            "reach any address on the internet from its window: the system cannot hold a web \
             view to the plugin's network rules",
            "run commands in your own shell, outside its sandbox: with this it is fully trusted",
            "write files in your projects",
            "read and change the text of your MCP servers, keys included",
        ]
        .map(str::to_owned)
        .to_vec()
    }
}
