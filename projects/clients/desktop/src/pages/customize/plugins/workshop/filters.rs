//! The filters and order: one button beside the search, with a count while any is on,
//! opening a menu of the order of a section or a search and three switches: Verified
//! only, Installed, Compatible only. All of it narrows and orders what the page read;
//! nothing is asked of the core again.

use crate::ui::Reported;
use std::time::Instant;

use dusk_protocol::plugin::Sort;
use gpui_kit::{
    component::{
        ActiveTheme, Icon,
        button::{Button, ButtonVariants},
    },
    prelude::FluentBuilder,
    *,
};

use super::toolbar::{REOPEN, panel};
use crate::{
    ui::{
        Type,
        controls::{Mark, choice, mark},
        icons, size, widgets,
    },
    workspace::Workspace,
};

const MENU_WIDTH: f32 = 240.;

/// A switch of the menu.
#[derive(Clone, Copy)]
enum Switch {
    Verified,
    Installed,
    Compatible,
}

impl Switch {
    const ALL: [Switch; 3] = [Self::Verified, Self::Installed, Self::Compatible];

    fn label(self) -> &'static str {
        match self {
            Self::Verified => "Verified only",
            Self::Installed => "Installed",
            Self::Compatible => "Compatible only",
        }
    }

    fn on(self, ws: &Workspace) -> bool {
        let shop = &ws.workshop;
        match self {
            Self::Verified => shop.verified_only,
            Self::Installed => shop.installed_only,
            Self::Compatible => shop.compatible_only,
        }
    }

    fn flip(self, ws: &mut Workspace) {
        let shop = &mut ws.workshop;
        let on = match self {
            Self::Verified => &mut shop.verified_only,
            Self::Installed => &mut shop.installed_only,
            Self::Compatible => &mut shop.compatible_only,
        };
        *on = !*on;
    }
}

impl Workspace {
    fn toggle_filters(&mut self, cx: &mut Context<Self>) {
        let shop = &mut self.workshop;
        let just_closed = shop
            .filters_closed
            .is_some_and(|closed| closed.elapsed() < REOPEN);
        shop.filters = !shop.filters && !just_closed;
        cx.notify();
    }
}

/// How many filters are on, the order counted when it is not the default.
pub fn active(ws: &Workspace) -> usize {
    usize::from(ws.workshop.sort != Sort::Trust)
        + Switch::ALL.iter().filter(|switch| switch.on(ws)).count()
}

/// The button with its count, and its menu under it while open.
pub fn button(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let on = active(ws);
    let theme = cx.theme();
    let (accent, on_accent) = (theme.primary, theme.primary_foreground);
    let button = choice(
        Button::new("workshop-filters"),
        ws.workshop.filters || on > 0,
        cx,
    )
    .icon(Icon::default().path(icons::FILTER))
    .tooltip("Filters and order")
    .on_press(
        "workshop.filters",
        cx.listener(|ws, _, _, cx| ws.toggle_filters(cx)),
    );
    div()
        .relative()
        .flex_none()
        .child(button)
        .when(on > 0, |wrap| {
            wrap.child(
                div()
                    .absolute()
                    .top(px(-size::GAP_XS))
                    .right(px(-size::GAP_XS))
                    .min_w(px(size::ICON))
                    .h(px(size::ICON))
                    .px(px(size::GAP_XS))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(accent)
                    .text_color(on_accent)
                    .meta()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(on.to_string()),
            )
        })
        .when(ws.workshop.filters, |wrap| wrap.child(menu(ws, cx)))
}

fn menu(ws: &Workspace, cx: &mut Context<Workspace>) -> Deferred {
    let border = cx.theme().border;
    let mut list = div()
        .flex()
        .flex_col()
        .p(px(size::GAP_XS))
        .child(section("Sort", cx));
    for sort in Sort::ALL {
        list = list.child(
            row(
                format!("sort-{}", sort.label()),
                mark(Mark::Radio, ws.workshop.sort == sort, cx),
                cx,
            )
            .child(sort.label())
            .on_press(
                "workshop.sort",
                cx.listener(move |ws, _, _, cx| {
                    ws.workshop.sort = sort;
                    cx.notify();
                }),
            ),
        );
    }
    list = list.child(section("Show", cx));
    for switch in Switch::ALL {
        list = list.child(
            row(
                format!("switch-{}", switch.label()),
                mark(Mark::Check, switch.on(ws), cx),
                cx,
            )
            .child(switch.label())
            .on_press(
                "workshop.filter_switch",
                cx.listener(move |ws, _, _, cx| {
                    switch.flip(ws);
                    cx.notify();
                }),
            ),
        );
    }
    let body = div().flex().flex_col().child(list).child(
        div()
            .flex()
            .flex_row()
            .justify_end()
            .p(px(size::GAP_S))
            .border_t_1()
            .border_color(border)
            .child(
                Button::new("workshop-filters-clear")
                    .ghost()
                    .label("Clear all")
                    .on_press(
                        "workshop.clear_filters",
                        cx.listener(|ws, _, _, cx| clear(ws, cx)),
                    ),
            ),
    );
    panel(
        "workshop-filters-panel",
        MENU_WIDTH,
        body,
        |ws| {
            ws.workshop.filters = false;
            ws.workshop.filters_closed = Some(Instant::now());
        },
        cx,
    )
}

/// Back to the core's order with every switch off.
pub fn clear(ws: &mut Workspace, cx: &mut Context<Workspace>) {
    let shop = &mut ws.workshop;
    shop.sort = Sort::Trust;
    shop.verified_only = false;
    shop.installed_only = false;
    shop.compatible_only = false;
    cx.notify();
}

fn section(title: &'static str, cx: &App) -> Div {
    div()
        .flex_none()
        .px(px(size::GAP_M))
        .pt(px(size::GAP_M))
        .pb(px(size::GAP_XS))
        .group_name()
        .text_color(cx.theme().muted_foreground)
        .child(title)
}

/// A menu row: its mark in a fixed column, then what it names.
fn row(id: String, mark: Div, cx: &App) -> Stateful<Div> {
    widgets::menu_item(SharedString::from(format!("workshop-filter-{id}")), cx)
        .flex_none()
        .gap(px(size::GAP_S))
        .small()
        .child(mark)
}
