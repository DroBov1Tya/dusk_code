//! The menu of every part and button, behind the Plugins button in the header: a search
//! on top, then a fold per plugin with its parts and buttons, each with its icon, its
//! title, where it opens or shows and a pin. Few plugins start unfolded, many folded, and a search unfolds what it finds.

use crate::ui::Reported;
use crate::ui::elevation::{Elevation, Level};
use crate::ui::press::Press;
use std::time::{Duration, Instant};

use dusk_protocol::plugin::{Button, ButtonPlace, Part, Place};
use gpui_kit::{
    component::{ActiveTheme, Icon, IconName, input::Input, tooltip::Tooltip},
    *,
};

use super::{Key, buttons, place};
use crate::{
    ui::{
        Type,
        controls::{Fit, Height},
        icons, size, widgets,
    },
    workspace::Workspace,
};

const WIDTH: f32 = 360.;
const HEIGHT: f32 = 520.;
/// Up to this many plugins every fold starts open.
const OPEN_UP_TO: usize = 6;
/// A click on the button this soon after a click outside closed the menu is that click.
const REOPEN: Duration = Duration::from_millis(250);

impl Workspace {
    pub fn toggle_plugins_menu(&mut self, cx: &mut Context<Self>) {
        let plugins = &mut self.plugins;
        let just_closed = plugins
            .menu_closed
            .is_some_and(|closed| closed.elapsed() < REOPEN);
        plugins.menu = !plugins.menu && !just_closed;
        cx.notify();
    }

    fn close_plugins_menu(&mut self, cx: &mut Context<Self>) {
        self.plugins.menu = false;
        self.plugins.menu_closed = Some(Instant::now());
        cx.notify();
    }
}

/// The menu under the header's right end, while it is open.
pub fn render(ws: &Workspace, cx: &mut Context<Workspace>) -> Option<Deferred> {
    if !ws.plugins.menu {
        return None;
    }
    let theme = cx.theme();
    let border = theme.border;
    let query = ws.plugins.search.read(cx).value().trim().to_lowercase();
    let groups = groups(ws, &query);
    let many = groups.len() > OPEN_UP_TO;
    let mut list = div()
        .id("plugins-menu-list")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .p_1()
        .flex()
        .flex_col();
    if groups.is_empty() {
        list = list.child(widgets::muted("No plugin part or button matches.", cx));
    }
    for (plugin, parts, pressed) in groups {
        let open = !query.is_empty() || (many == ws.plugins.turned.contains(plugin));
        list = list.child(fold(plugin, parts.len() + pressed.len(), open, cx));
        if open {
            for part in parts {
                list = list.child(row(ws, part, cx));
            }
            for button in pressed {
                list = list.child(button_row(ws, button, cx));
            }
        }
    }
    let panel = div()
        .id("plugins-menu")
        .absolute()
        .top(px(crate::columns::topbar::HEIGHT - 6.))
        .right(px(12.))
        .w(px(WIDTH))
        .max_h(px(HEIGHT))
        .flex()
        .flex_col()
        .rounded(px(crate::ui::radius::M))
        .elevation(Level::Floating, cx)
        .on_mouse_down_out(cx.listener(|ws, _, _, cx| ws.close_plugins_menu(cx)))
        .child(
            div()
                .p_2()
                .border_b_1()
                .border_color(border)
                .child(Input::new(&ws.plugins.search).fit(Height::Inline)),
        )
        .child(list);
    Some(widgets::on_top(widgets::appear("plugins-menu-open", panel)))
}

/// A plugin's parts and buttons in the menu.
type Group<'a> = (&'a str, Vec<&'a Part>, Vec<&'a Button>);

/// The offered parts and buttons that match the search, by plugin in the status's order.
fn groups<'a>(ws: &'a Workspace, query: &str) -> Vec<Group<'a>> {
    let mut groups: Vec<Group> = Vec::new();
    let matches = |title: &str, plugin: &str| {
        query.is_empty()
            || title.to_lowercase().contains(query)
            || plugin.to_lowercase().contains(query)
    };
    fn group<'g, 'a>(groups: &'g mut Vec<Group<'a>>, plugin: &'a str) -> &'g mut Group<'a> {
        let at = match groups.iter().position(|(name, ..)| *name == plugin) {
            Some(at) => at,
            None => {
                groups.push((plugin, Vec::new(), Vec::new()));
                groups.len() - 1
            }
        };
        &mut groups[at]
    }
    for part in place::offered(ws).filter(|part| matches(&part.title, &part.plugin)) {
        group(&mut groups, &part.plugin).1.push(part);
    }
    for button in buttons::offered(ws).filter(|b| matches(&b.title, &b.plugin)) {
        group(&mut groups, &button.plugin).2.push(button);
    }
    groups
}

/// A plugin's name over its parts; a click folds or unfolds them.
fn fold(plugin: &str, count: usize, open: bool, cx: &mut Context<Workspace>) -> Stateful<Div> {
    let muted = cx.theme().muted_foreground;
    let name = plugin.to_owned();
    widgets::menu_item(ElementId::Name(format!("plugins-fold:{plugin}").into()), cx)
        .child(widgets::icon(
            if open {
                IconName::ChevronDown
            } else {
                IconName::ChevronRight
            },
            muted,
        ))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .group_name()
                .child(plugin.to_owned()),
        )
        .child(div().meta().text_color(muted).child(count.to_string()))
        .on_press(
            "plugins.fold_plugin",
            cx.listener(move |ws, _, _, cx| {
                let turned = &mut ws.plugins.turned;
                if !turned.remove(&name) {
                    turned.insert(name.clone());
                }
                cx.notify();
            }),
        )
}

/// The pin of a row: whether what it stands for shows in its place.
fn pin_mark(
    name: String,
    pinned: bool,
    cx: &mut Context<Workspace>,
    toggle: impl Fn(&Workspace, &mut App) + 'static,
) -> Stateful<Div> {
    let theme = cx.theme();
    let (muted, accent, hover) = (theme.muted_foreground, theme.primary, theme.list_hover);
    let tip = if pinned {
        "Unpin: reach it from this menu only"
    } else {
        "Pin its icon to its place"
    };
    div()
        .id(ElementId::Name(format!("plugins-pin:{name}").into()))
        .size(px(24.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(crate::ui::radius::S))
        .cursor_pointer()
        .hover(move |pin| pin.bg(hover))
        .press(hover, cx)
        .tooltip(move |window, cx| Tooltip::new(tip).build(window, cx))
        .child(
            Icon::default()
                .path(icons::PIN)
                .size(px(14.))
                .text_color(if pinned { accent } else { muted.opacity(0.6) }),
        )
        .on_press(
            "plugins.pin",
            cx.listener(move |ws, _, _, cx| {
                cx.stop_propagation();
                toggle(ws, cx);
                cx.notify();
            }),
        )
}

/// What every row shows: an icon, a title, a quiet word at the right and its pin.
fn entry(
    name: String,
    icon: AnyElement,
    title: String,
    word: &'static str,
    pin: Option<Stateful<Div>>,
    cx: &mut Context<Workspace>,
) -> Stateful<Div> {
    let muted = cx.theme().muted_foreground;
    widgets::menu_item(ElementId::Name(name.into()), cx)
        .pl(px(size::ICON + 12.))
        .child(icon)
        .child(div().flex_1().min_w_0().truncate().body().child(title))
        .child(div().flex_none().meta().text_color(muted).child(word))
        .child(div().flex_none().w(px(24.)).children(pin))
}

/// One part: a click opens it; the pin keeps its icon in its place.
fn row(ws: &Workspace, part: &Part, cx: &mut Context<Workspace>) -> Stateful<Div> {
    let foreground = cx.theme().foreground;
    let key = Key::of(part);
    let pinned = place::is_pinned(ws, part, cx);
    let pin = (part.place != Place::Settings).then(|| {
        let part = part.clone();
        pin_mark(key.pin(), pinned, cx, move |ws, cx| {
            place::toggle_pin(ws, &part, cx)
        })
    });
    let open = key.clone();
    entry(
        format!("plugins-part:{}", key.pin()),
        place::icon(part, size::ICON, foreground),
        part.title.clone(),
        place::opens_label(part),
        pin,
        cx,
    )
    .on_press(
        "plugins.open_part",
        cx.listener(move |ws, _, _, cx| ws.open_plugin_part(open.clone(), cx)),
    )
}

/// One button: a click presses it; the pin keeps it in its place. A chat's menu shows
/// its buttons without pins.
fn button_row(ws: &Workspace, button: &Button, cx: &mut Context<Workspace>) -> Stateful<Div> {
    let foreground = cx.theme().foreground;
    let name = buttons::pin(button);
    let pinned = buttons::is_pinned(ws, button, cx);
    let pin = (button.place != ButtonPlace::ChatMenu).then(|| {
        let button = button.clone();
        pin_mark(name.clone(), pinned, cx, move |ws, cx| {
            buttons::toggle_pin(ws, &button, cx)
        })
    });
    let id = buttons::id(button);
    entry(
        format!("plugins-button:{name}"),
        buttons::icon(button, size::ICON, foreground),
        button.title.clone(),
        buttons::place_label(button.place),
        pin,
        cx,
    )
    .on_press(
        "plugins.press_button",
        cx.listener(move |ws, _, window, cx| ws.press_plugin_button(id.clone(), None, window, cx)),
    )
}
