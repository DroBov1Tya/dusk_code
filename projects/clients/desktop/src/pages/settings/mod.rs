//! The settings page: the chosen category, its menu in the sidebar's place while
//! Settings is open.

pub mod about_me;
pub mod ai;
mod appearance;
mod behavior;
pub mod permissions;
mod search;
pub use behavior::LimitEdit;
pub use find::SettingsFind;
pub use marks::{setting, setting_hinted};
pub mod providers;
mod secrets;
pub use secrets::TokenBox;
mod program;
mod shortcuts;
mod workshop;

use behavior::{advanced, economy, limits};
pub use behavior::{arbiter, compaction, default_model, tiers};
use program::system;
pub use program::uninstall;
pub use search::find;
use search::marks;
pub use workshop::Repositories;

use crate::ui::{
    Reported,
    elevation::{Elevation, Level},
};
use gpui_kit::{
    component::{
        ActiveTheme, Colorize, Icon, IconName, IconNamed,
        button::{Button, ButtonVariants},
    },
    prelude::FluentBuilder,
    *,
};

use crate::{
    ui::{
        Type,
        controls::{Fit, Height},
        icons, widgets,
    },
    workspace::Workspace,
};

use dusk_protocol::config::SettingsGroup;
pub use dusk_protocol::config::SettingsPage;

/// A page's icon in the menu: one of the kit's, or one of the app's own SVGs.
#[derive(Clone)]
enum Glyph {
    Kit(IconName),
    Own(&'static str),
}

/// The pages this app has, with their icons; their order, groups and names are the
/// protocol's, so every client lists them alike.
fn glyph(page: SettingsPage) -> Option<Glyph> {
    Some(match page {
        SettingsPage::Models => Glyph::Kit(IconName::Cpu),
        SettingsPage::Chat => Glyph::Kit(IconName::Inbox),
        SettingsPage::Plugins => Glyph::Own(icons::PUZZLE),
        SettingsPage::Voice => Glyph::Own("icons/mic.svg"),
        SettingsPage::Approvals => Glyph::Own(icons::SHIELD),
        SettingsPage::Permissions => Glyph::Own(icons::SHIELD_CHECK),
        SettingsPage::WebAccess => Glyph::Kit(IconName::Globe),
        SettingsPage::Secrets => Glyph::Own(icons::KEY),
        SettingsPage::Limits => Glyph::Own(icons::GAUGE),
        SettingsPage::Memory => Glyph::Kit(IconName::MemoryStick),
        SettingsPage::AboutMe => Glyph::Kit(IconName::User),
        SettingsPage::VersionControl => Glyph::Own(icons::GIT_BRANCH),
        SettingsPage::StoreSources => Glyph::Own(icons::STORE),
        SettingsPage::Appearance => Glyph::Kit(IconName::Palette),
        SettingsPage::Notifications => Glyph::Kit(IconName::Bell),
        SettingsPage::Keyboard => Glyph::Kit(IconName::SquareTerminal),
        SettingsPage::Updates => Glyph::Kit(IconName::RefreshCw),
        SettingsPage::Usage => Glyph::Kit(IconName::ChartPie),
        SettingsPage::Advanced => Glyph::Kit(IconName::Settings2),
        // The terminal's pages; here they live in Customize.
        SettingsPage::Agents | SettingsPage::Skills | SettingsPage::Tools | SettingsPage::Mcp => {
            return None;
        }
    })
}

/// Whether the menu lists the page: this app has it, and Plugins only while a plugin adds
/// settings.
fn listed(ws: &Workspace, page: SettingsPage) -> bool {
    glyph(page).is_some() && (page != SettingsPage::Plugins || crate::plugins::any_settings(ws))
}

/// The settings' own column: the way home, the search, and the pages by group. While
/// Settings is open it stands in the sidebar's place, as the chats would.
pub fn sidebar(ws: &Workspace, width: f32, cx: &mut Context<Workspace>) -> Div {
    div()
        .w(px(width))
        .h_full()
        .bg(cx.theme().sidebar)
        .child(menu(ws, cx))
}

/// The menu: a Home button over the search, then the pages under their groups.
fn menu(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let muted = cx.theme().muted_foreground;
    let home = div()
        .px_2()
        .pt_2()
        .pb_2()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .child(
            Button::new("settings-home")
                .ghost()
                .fit_square(Height::Compact)
                .icon(Icon::default().path(icons::HOME))
                .tooltip("Back to chats")
                .on_press(
                    "settings.home",
                    cx.listener(|ws, _, _, cx| ws.leave_settings(cx)),
                ),
        )
        .child(
            div()
                .body()
                .font_weight(FontWeight::SEMIBOLD)
                .child("Settings"),
        );
    let mut list = div()
        .id("settings-menu")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap_0p5()
        .px_2()
        .pb_4();
    let (field, found) = find::field(ws, cx);
    list = list.child(field);
    let plugins = crate::plugins::any_settings(ws);
    let groups = match found {
        Some(found) => {
            list = list.child(found);
            &[][..]
        }
        None => &SettingsGroup::ALL[..],
    };
    for (index, group) in groups.iter().copied().enumerate() {
        list = list.child(
            div()
                .px_2()
                .pb_1()
                .when(index > 0, |name| name.pt_3())
                .meta()
                .text_color(muted.opacity(0.8))
                .child(group.label()),
        );
        let listed = SettingsPage::ALL
            .into_iter()
            .filter(|page| page.group() == group)
            .filter(|page| *page != SettingsPage::Plugins || plugins)
            .filter_map(|page| Some((page, glyph(page)?)));
        let tab = crate::plugins::settings_tab(ws);
        list = list.children(listed.flat_map(|(page, icon)| {
            let label = page.label();
            let shown = ws.settings_page == page;
            let path = match icon {
                Glyph::Kit(name) => name.path(),
                Glyph::Own(path) => path.into(),
            };
            let color = if shown { cx.theme().foreground } else { muted };
            let row = widgets::row(label, shown, cx)
                .h(px(36.))
                .child(widgets::icon(icons::filled(path, shown), color))
                .child(div().flex_1().child(label))
                .when(
                    page == SettingsPage::Updates && ws.status.available_update.is_some(),
                    |row| row.child(widgets::badge("new release!", cx.theme().primary)),
                )
                .on_press(
                    "settings.page",
                    cx.listener(move |ws, _, _, cx| {
                        ws.settings_page = page;
                        ws.settings_find.focus = None;
                        ws.settings_find.confirm = None;
                        ws.load_page(page, cx);
                        cx.notify();
                    }),
                );
            // Under Plugins, a tab for each plugin with settings of its own.
            let tabs = match page {
                SettingsPage::Plugins => crate::plugins::settings_tabs(ws),
                _ => Vec::new(),
            };
            let tabs = tabs.into_iter().map(|name| {
                let chosen = shown && tab.as_deref() == Some(name.as_str());
                let color = if chosen { cx.theme().foreground } else { muted };
                widgets::row(
                    SharedString::from(format!("settings-plugin-tab:{name}")),
                    chosen,
                    cx,
                )
                .h(px(32.))
                .pl(px(36.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(color)
                        .child(crate::plugins::settings_tab_label(ws, &name)),
                )
                .on_press(
                    "settings.plugin_tab",
                    cx.listener(move |ws, _, _, cx| {
                        ws.settings_page = SettingsPage::Plugins;
                        ws.plugins.tab = Some(name.clone());
                        cx.notify();
                    }),
                )
            });
            std::iter::once(row).chain(tabs.collect::<Vec<_>>())
        }));
    }
    div().size_full().flex().flex_col().child(home).child(list)
}

pub fn render(ws: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) -> Div {
    ws.token_box.settle(window, cx);
    ws.repositories.settle(window, cx);
    ws.settings_find.settle(window, cx);
    crate::plugins::settle_settings(ws, window, cx);
    // The menu lives in the sidebar; with the sidebar hidden the page draws it itself, so
    // the pages stay in reach.
    let inline = (ws.left_hidden || ws.quiet).then(|| {
        let width = if window.viewport_size().width < px(1200.) {
            176.
        } else {
            232.
        };
        div()
            .w(px(width))
            .h_full()
            .flex_none()
            .border_r_1()
            .border_color(cx.theme().border)
            .child(menu(ws, cx))
    });
    let page = ws.settings_page;
    let reset = marks::page_reset(ws, page, cx);
    let body = match page {
        SettingsPage::Models => behavior::llm(ws, cx),
        SettingsPage::Voice => {
            ws.voice_form.settle(window, cx);
            ai::voice::render(ws, cx)
        }
        SettingsPage::Appearance => appearance::render(ws, window, cx),
        SettingsPage::AboutMe => about_me::render(ws, window, cx),
        SettingsPage::Keyboard => shortcuts::page(cx),
        SettingsPage::Updates | SettingsPage::Usage => system::render(ws, page, cx),
        SettingsPage::Secrets => secrets::render(ws, cx),
        SettingsPage::Permissions => permissions::page(ws, cx),
        SettingsPage::StoreSources => workshop::render(ws, cx),
        SettingsPage::Plugins => crate::plugins::settings_page(ws, cx),
        // Auto's arbiter means nothing under another mode, so it shows only under Auto.
        SettingsPage::Approvals => {
            let auto = ws.status.approvals == dusk_protocol::config::ApprovalPolicy::Arbiter;
            let arbiter = auto.then(|| arbiter::render(ws, window, cx));
            behavior::render(ws, page, cx).children(arbiter)
        }
        page => behavior::render(ws, page, cx),
    };
    div().size_full().flex().flex_row().children(inline).child(
        div()
            .id("settings-page")
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .track_scroll(&ws.settings_find.scroll)
            .child(
                crate::ui::page_column()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_start()
                            .justify_between()
                            .gap_4()
                            .child(crate::ui::page_title(page.label(), page.about(), cx))
                            .children(reset),
                    )
                    .child(body),
            ),
    )
}

impl Workspace {
    pub fn open_settings(&mut self, cx: &mut Context<Self>) {
        self.center = crate::workspace::Center::Settings;
        self.load_settings(cx);
        if matches!(
            self.settings_page,
            SettingsPage::Models | SettingsPage::Voice | SettingsPage::Permissions
        ) {
            self.load_page(self.settings_page, cx);
        }
    }

    /// Back to the chats: the last page shown before Settings, the chats if none.
    pub fn leave_settings(&mut self, cx: &mut Context<Self>) {
        self.center = self
            .history
            .last_away_from(crate::workspace::Center::Settings)
            .unwrap_or(crate::workspace::Center::Chat);
        cx.notify();
    }
}

/// A setting: its name and what it does on the left, its control on the right. Rows
/// stand in a `list`, which draws the card and the lines between them.
pub fn line(label: &str, hint: &str, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_4()
        .min_h(px(56.))
        .px_4()
        .py_2p5()
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap_0p5()
                .child(div().body().child(label.to_owned()))
                .when_hint(hint, theme.muted_foreground),
        )
}

/// Rows of settings grouped on one card, as macOS lists them: a hairline between two
/// rows, none above the first or under the last.
pub fn list(rows: impl IntoIterator<Item = Div>, cx: &App) -> Div {
    let theme = cx.theme();
    let border = theme.border;
    div()
        .flex()
        .flex_col()
        .rounded(px(crate::ui::radius::L))
        .elevation(Level::Raised, cx)
        .overflow_hidden()
        .children(rows.into_iter().enumerate().map(move |(index, row)| {
            row.when(index > 0, |row| row.border_t_1().border_color(border))
        }))
}

/// A titled group of rows on one card, as the Advanced page lists its parts.
pub fn group(title: &str, rows: impl IntoIterator<Item = Div>, cx: &App) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(widgets::caption(title.to_owned(), cx).px_0().pt_0())
        .child(list(rows, cx))
}

/// What a page shows until the core's settings arrive, so it is never blank.
pub fn loading(cx: &App) -> Div {
    widgets::muted("Loading settings...", cx).px_0()
}

fn section(title: &str, hint: &str, cx: &App) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_3()
        .p_5()
        .rounded(px(crate::ui::radius::L))
        .elevation(Level::Raised, cx)
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .body()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title.to_owned()),
                )
                .when_hint(hint, section_hint_color(cx)),
        )
}

fn section_hint_color(cx: &App) -> Hsla {
    let theme = cx.theme();
    theme.foreground.mix_oklab(theme.muted_foreground, 0.16)
}

trait Hint {
    fn when_hint(self, hint: &str, color: Hsla) -> Self;
}

impl Hint for Div {
    fn when_hint(self, hint: &str, color: Hsla) -> Self {
        if hint.is_empty() {
            self
        } else {
            self.child(div().small().text_color(color).child(hint.to_owned()))
        }
    }
}
