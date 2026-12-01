//! The settings page: a menu of categories on the left, the chosen one on the right.

pub mod about_me;
mod advanced;
pub mod ai;
mod appearance;
pub mod arbiter;
mod behavior;
pub mod compaction;
mod default_model;
mod economy;
pub mod find;
pub use behavior::LimitEdit;
pub use find::SettingsFind;
mod marks;
pub use marks::{setting, setting_hinted};
mod limits;
pub mod providers;
mod secrets;
pub use secrets::TokenBox;
mod shortcuts;
mod system;
mod tiers;
pub mod uninstall;
mod workshop;
pub use workshop::Repositories;

use crate::ui::elevation::{Elevation, Level};
use gpui_kit::{
    component::{ActiveTheme, Colorize, Icon, IconName},
    prelude::FluentBuilder,
    *,
};

use crate::{
    ui::{Type, icons, widgets},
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

pub fn render(ws: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) -> Div {
    ws.token_box.settle(window, cx);
    ws.repositories.settle(window, cx);
    ws.settings_find.settle(window, cx);
    let theme = cx.theme();
    let (border, muted) = (theme.border, theme.muted_foreground);
    let menu_width = if window.viewport_size().width < px(1200.) {
        176.
    } else {
        232.
    };
    let mut menu = div()
        .w(px(menu_width))
        .h_full()
        .flex()
        .flex_col()
        .gap_0p5()
        .p_2()
        .pt_4()
        .border_r_1()
        .border_color(border);
    let (field, found) = find::field(ws, cx);
    menu = menu.child(field);
    let plugins = crate::plugins::any_settings(ws);
    let groups = match found {
        Some(found) => {
            menu = menu.child(found);
            &[][..]
        }
        None => &SettingsGroup::ALL[..],
    };
    for (index, group) in groups.iter().copied().enumerate() {
        menu = menu.child(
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
        menu = menu.children(listed.map(|(page, icon)| {
            let label = page.label();
            widgets::row(label, ws.settings_page == page, cx)
                .h(px(36.))
                .child(match icon {
                    Glyph::Kit(name) => widgets::icon(name, muted),
                    Glyph::Own(path) => Icon::default()
                        .path(path)
                        .size(px(crate::ui::size::ICON))
                        .text_color(muted),
                })
                .child(div().flex_1().child(label))
                .when(
                    page == SettingsPage::Updates && ws.status.available_update.is_some(),
                    |row| row.child(widgets::badge("new release!", cx.theme().primary)),
                )
                .on_click(cx.listener(move |ws, _, _, cx| {
                    ws.settings_page = page;
                    ws.settings_find.focus = None;
                    ws.settings_find.confirm = None;
                    ws.load_page(page, cx);
                    cx.notify();
                }))
        }));
    }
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
    div().size_full().flex().flex_row().child(menu).child(
        div()
            .id("settings-page")
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .track_scroll(&ws.settings_find.scroll)
            .child(
                // A reading width in the middle of the page, not a strip along its left.
                div()
                    .max_w(px(880.))
                    .mx_auto()
                    .px_8()
                    .py_8()
                    .flex()
                    .flex_col()
                    .gap_4()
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
            SettingsPage::Models | SettingsPage::Voice
        ) {
            self.load_page(self.settings_page, cx);
        }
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
        .rounded_xl()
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
        .rounded_xl()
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
