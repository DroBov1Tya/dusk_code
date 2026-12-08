//! The Workshop's toolbar: the search as wide as the room left, the kind tabs as one
//! segmented control, the filters and order, and Add with what can be added from here;
//! under it the rail of categories with how many each holds, a chip opening that
//! category whole.

use crate::ui::Reported;
use crate::ui::elevation::{Elevation, Level};
use crate::ui::press::Press;
use std::time::{Duration, Instant};

use dusk_protocol::plugin::{KindTab, Section, rail as filed_rail};
use gpui_kit::{
    component::{ActiveTheme, Icon, IconName, button::Button, input::Input},
    prelude::FluentBuilder,
    *,
};

use super::filters;
use crate::{
    pages::{
        customize::{segment, segments},
        settings::SettingsPage,
    },
    ui::{
        Type,
        controls::{Fit, Height},
        size, widgets,
    },
    workspace::Workspace,
};

/// A click on a menu's button this soon after a click outside closed it is that click.
pub const REOPEN: Duration = Duration::from_millis(250);
const ADD_WIDTH: f32 = 248.;

/// Search, tabs, filters and Add on one row; the search takes what the rest leaves.
pub fn render(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let listings = ws.workshop.listings.as_deref().unwrap_or_default();
    let mut tabs = segments(cx).flex_none();
    for tab in KindTab::ALL {
        let held = listings.iter().filter(|listing| tab.holds(listing)).count();
        let chosen = ws.workshop.tab == tab;
        // A tab with nothing in it is not offered; All always is, and so is the one in view.
        if tab != KindTab::All && held == 0 && !chosen {
            continue;
        }
        tabs = tabs.child(
            segment(
                format!("workshop-tab-{}", tab.label()),
                tab.label(),
                0,
                chosen,
                cx,
            )
            .on_press(
                "workshop.tab",
                cx.listener(move |ws, _, _, cx| ws.show_tab(tab, cx)),
            ),
        );
    }
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(size::GAP_M))
        .child(
            div()
                .flex_1()
                .min_w(px(220.))
                .child(Input::new(&ws.shelf_search).fit(Height::Form)),
        )
        .child(tabs)
        .child(filters::button(ws, cx))
        .child(add(ws, cx))
}

/// "All" and a chip per category with how many it holds under the tab and filters; none
/// while the list is not read or files nothing.
pub fn rail(ws: &Workspace, cx: &mut Context<Workspace>) -> Option<Div> {
    let shop = &ws.workshop;
    let landing = shop.landing();
    let rail = filed_rail(&landing);
    if rail.is_empty() {
        return None;
    }
    let open = match shop.section {
        Some(Section::Filed(filed)) => Some(filed),
        _ => None,
    };
    let mut row = div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(size::GAP_S))
        .child(
            chip("all", "All".into(), landing.len(), open.is_none(), cx).on_press(
                "workshop.rail_all",
                cx.listener(|ws, _, _, cx| ws.open_section(None, cx)),
            ),
        );
    for (filed, count) in rail {
        row = row.child(
            chip(filed.key(), filed.label(), count, open == Some(filed), cx).on_press(
                "workshop.rail",
                cx.listener(move |ws, _, _, cx| ws.open_section(Some(Section::Filed(filed)), cx)),
            ),
        );
    }
    Some(row)
}

/// A chip of the rail: its label and count, in the accent while chosen.
fn chip(key: &str, label: String, count: usize, chosen: bool, cx: &App) -> Stateful<Div> {
    let theme = cx.theme();
    let (border, muted, hover, accent) = (
        theme.border,
        theme.muted_foreground,
        theme.list_hover,
        theme.primary,
    );
    div()
        .id(SharedString::from(format!("workshop-rail-{key}")))
        .flex()
        .flex_row()
        .items_baseline()
        .gap(px(size::GAP_XS))
        .h(px(size::GAP_XL + size::GAP_XS))
        .px(px(size::GAP_M))
        .pt(px(size::GAP_XS))
        .rounded(px(crate::ui::radius::M))
        .border_1()
        .cursor_pointer()
        .small()
        .map(|chip| {
            if chosen {
                chip.border_color(accent.opacity(0.5))
                    .bg(accent.opacity(0.16))
                    .text_color(accent)
            } else {
                chip.border_color(border).hover(move |chip| chip.bg(hover))
            }
        })
        .press(hover, cx)
        .child(label)
        .child(div().meta().text_color(muted).child(count.to_string()))
}

impl Workspace {
    fn toggle_add(&mut self, cx: &mut Context<Self>) {
        let shop = &mut self.workshop;
        let just_closed = shop
            .add_closed
            .is_some_and(|closed| closed.elapsed() < REOPEN);
        shop.add = !shop.add && !just_closed;
        cx.notify();
    }

    /// Settings, Workshop sources: where a repository is added.
    fn open_sources(&mut self, cx: &mut Context<Self>) {
        self.workshop.add = false;
        self.settings_page = SettingsPage::StoreSources;
        self.open_settings(cx);
        cx.notify();
    }

    /// The folder skills are read from: a skill's folder dropped there is one of yours.
    fn reveal_skills(&mut self, cx: &mut Context<Self>) {
        self.workshop.add = false;
        match dusk_core::app::Paths::from_home() {
            Ok(paths) => cx.reveal_path(&paths.skills_dir()),
            Err(error) => self.fail(error, cx),
        }
        cx.notify();
    }
}

/// "Add" with its caret, and its menu while open: what can be added from here, each the
/// way the app already does it.
fn add(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let button = Button::new("workshop-add")
        .outline()
        .label("Add")
        .child(Icon::new(IconName::ChevronDown).size(px(size::ICON)))
        .on_press(
            "workshop.add",
            cx.listener(|ws, _, _, cx| ws.toggle_add(cx)),
        );
    let mut wrap = div().relative().flex_none().child(button);
    if ws.workshop.add {
        let items = [
            (
                "repository",
                "Add a repository...",
                "A list of skills and plugins someone else keeps",
            ),
            (
                "skills-folder",
                "Open the skills folder",
                "A skill's folder dropped here is yours",
            ),
        ];
        let muted = cx.theme().muted_foreground;
        let mut list = div().flex().flex_col().py(px(size::GAP_XS));
        for (id, label, hint) in items {
            list = list.child(
                widgets::menu_item(SharedString::from(format!("workshop-add-{id}")), cx)
                    .h_auto()
                    .py(px(size::GAP_S))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .child(div().small().child(label))
                            .child(div().meta().text_color(muted).child(hint)),
                    )
                    .on_press(
                        "workshop.add_item",
                        cx.listener(move |ws, _, _, cx| match id {
                            "repository" => ws.open_sources(cx),
                            _ => ws.reveal_skills(cx),
                        }),
                    ),
            );
        }
        wrap = wrap.child(panel(
            "workshop-add-menu",
            ADD_WIDTH,
            list,
            |ws| {
                ws.workshop.add = false;
                ws.workshop.add_closed = Some(Instant::now());
            },
            cx,
        ));
    }
    wrap
}

/// A menu under its button at the right, closed by a click outside it with `close`.
pub fn panel(
    id: &'static str,
    width: f32,
    body: impl IntoElement,
    close: fn(&mut Workspace),
    cx: &mut Context<Workspace>,
) -> Deferred {
    let panel = div()
        .id(id)
        .absolute()
        .top(px(size::CONTROL + size::GAP_XS))
        .right_0()
        .w(px(width))
        .flex()
        .flex_col()
        .rounded(px(crate::ui::radius::L))
        .elevation(Level::Floating, cx)
        .occlude()
        .on_mouse_down_out(cx.listener(move |ws, _, _, cx| {
            close(ws);
            cx.notify();
        }))
        .child(body);
    widgets::on_top(widgets::appear(
        SharedString::from(format!("{id}-open")),
        panel,
    ))
}
