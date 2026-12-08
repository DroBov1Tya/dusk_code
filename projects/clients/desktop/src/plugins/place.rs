//! Which parts this machine is offered and which of them are pinned, and their icons in
//! the header, the rail and beside the message box.
//!
//! A part is pinned by hand from the menu, or by default when it is one of the first
//! `PINNED_FIRST` of its place, ranked by plugin name and then the plugin's own order:
//! one plugin's icons show without a step, a hundred do not crowd the window, and
//! switching another plugin on moves a default pin only when its name ranks first. A
//! place shows at most `SHOWN` pinned icons; the rest are reached from the menu.

use crate::ui::Reported;
use crate::ui::press::Press;
use dusk_protocol::plugin::{ButtonPlace, Client, Opens, Part, Place};
use gpui_kit::{
    component::{
        ActiveTheme, Icon, IconName,
        button::{Button, ButtonVariants},
        tooltip::Tooltip,
    },
    prelude::FluentBuilder,
    *,
};

use super::{Key, buttons};
use crate::{
    ui::{icons, size, widgets::Focusable},
    workspace::Workspace,
};

/// The most pinned icons a place shows.
pub const SHOWN: usize = 3;
/// How many parts of a place are pinned until the user says otherwise.
const PINNED_FIRST: usize = 2;

/// The parts the window can draw, in the status's order; the core sends only those
/// offered on this system.
pub fn offered(ws: &Workspace) -> impl Iterator<Item = &Part> {
    ws.status
        .plugin_parts
        .iter()
        .filter(|part| part.shown_in(Client::Gui))
}

/// The offered parts of a place, by plugin name and then the plugin's own order, so a
/// default pin does not move with the order plugins happen to start in.
fn ranked(ws: &Workspace, place: Place) -> Vec<&Part> {
    let mut parts: Vec<&Part> = offered(ws).filter(|part| part.place == place).collect();
    // Stable: the parts of one plugin keep the order of its manifest.
    parts.sort_by(|a, b| a.plugin.cmp(&b.plugin));
    parts
}

/// Whether what is kept under `pin` is pinned, given its rank among the offered of its
/// place.
pub(super) fn pinned_at(pin: &str, rank: usize, cx: &App) -> bool {
    let pins = &crate::ui::theme::prefs(cx).plugin_pins;
    pins.get(pin).copied().unwrap_or(rank < PINNED_FIRST)
}

/// Whether the part is pinned now.
pub fn is_pinned(ws: &Workspace, part: &Part, cx: &App) -> bool {
    let rank = ranked(ws, part.place)
        .iter()
        .position(|other| *other == part)
        .unwrap_or(usize::MAX);
    pinned_at(&Key::of(part).pin(), rank, cx)
}

/// The pinned parts a place shows, at most `SHOWN`, in their rank.
pub fn pinned<'a>(ws: &'a Workspace, place: Place, cx: &App) -> Vec<&'a Part> {
    ranked(ws, place)
        .into_iter()
        .enumerate()
        .filter(|(rank, part)| pinned_at(&Key::of(part).pin(), *rank, cx))
        .map(|(_, part)| part)
        .take(SHOWN)
        .collect()
}

pub fn toggle_pin(ws: &Workspace, part: &Part, cx: &mut App) {
    let pinned = is_pinned(ws, part, cx);
    let pin = Key::of(part).pin();
    crate::ui::theme::change(cx, |prefs| {
        prefs.plugin_pins.insert(pin, !pinned);
    });
}

/// The part's icon in `color`: its own SVG, which the core checked, or a plain frame (the
/// puzzle is the Plugins button's own).
pub fn icon(part: &Part, side: f32, color: Hsla) -> AnyElement {
    match &part.icon {
        Some(svg_text) => svg()
            .data(svg_text.as_bytes())
            .flex_none()
            .size(px(side))
            .text_color(color)
            .into_any_element(),
        None => Icon::new(IconName::Frame)
            .size(px(side))
            .text_color(color)
            .into_any_element(),
    }
}

/// Whether the part shows now, so its icon reads as pressed.
fn is_shown(ws: &Workspace, key: &Key) -> bool {
    let active = |dock: &super::Dock| !dock.collapsed && dock.tabs.get(dock.active) == Some(key);
    active(&ws.plugins.right)
        || active(&ws.plugins.bottom)
        || matches!(&ws.modal, Some(crate::modal::Modal::Plugin(shown)) if shown == key)
}

/// A square that opens the part, `side` wide with an icon `glyph` wide.
fn square(
    ws: &Workspace,
    part: &Part,
    prefix: &str,
    side: f32,
    glyph: f32,
    cx: &mut Context<Workspace>,
) -> Stateful<Div> {
    let theme = cx.theme();
    let key = Key::of(part);
    let shown = is_shown(ws, &key);
    let (hover, selected) = (theme.list_hover, theme.list_active);
    let color = if shown {
        theme.foreground
    } else {
        theme.muted_foreground
    };
    let tip = SharedString::from(part.title.clone());
    div()
        .id(ElementId::Name(format!("{prefix}:{}", key.pin()).into()))
        .size(px(side))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(crate::ui::radius::M))
        .cursor_pointer()
        .when(shown, |square| square.bg(selected))
        .hover(move |square| square.bg(hover))
        .press(selected, cx)
        .focusable_row(cx)
        .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
        .child(icon(part, glyph, color))
        .on_press(
            "plugins.open_part",
            cx.listener(move |ws, _, _, cx| ws.open_plugin_part(key.clone(), cx)),
        )
}

/// The header's pinned icons and buttons, then the button of the menu of all of them.
/// Nothing while no plugin adds a part or a button.
pub fn header(ws: &Workspace, cx: &mut Context<Workspace>) -> Option<AnyElement> {
    if offered(ws).next().is_none() && buttons::offered(ws).next().is_none() {
        return None;
    }
    let mut icons: Vec<_> = pinned(ws, Place::Header, cx)
        .into_iter()
        .map(|part| square(ws, part, "top-plugin", size::CONTROL, size::ICON, cx))
        .collect();
    // The Plugins button beside them is this place's way to the rest.
    let (pressed, _) = buttons::pinned(ws, ButtonPlace::Header, cx);
    for button in pressed {
        let prefix = "top-plugin-button";
        icons.push(buttons::square(
            ws,
            button,
            prefix,
            size::CONTROL,
            size::ICON,
            cx,
        ));
    }
    let button = Button::new("top-plugins")
        .ghost()
        .icon(icons::filled(icons::PUZZLE, ws.plugins.menu))
        .tooltip("Plugins")
        .when(ws.plugins.menu, |button| {
            use gpui_kit::component::Selectable;
            button.selected(true)
        })
        .on_press(
            "header.plugins",
            cx.listener(|ws, _, _, cx| ws.toggle_plugins_menu(cx)),
        );
    Some(
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_1()
            .children(icons)
            .child(button)
            .into_any_element(),
    )
}

/// The rail's pinned icons and buttons, as large as its own places.
pub fn rail(ws: &Workspace, cx: &mut Context<Workspace>) -> Option<AnyElement> {
    let parts = pinned(ws, Place::Rail, cx);
    let (pressed, more) = buttons::pinned(ws, ButtonPlace::Rail, cx);
    if parts.is_empty() && pressed.is_empty() && !more {
        return None;
    }
    let (side, glyph) = (size::CONTROL + 8., size::ICON_LARGE);
    let mut icons: Vec<_> = parts
        .into_iter()
        .map(|part| square(ws, part, "rail-plugin", side, glyph, cx))
        .collect();
    for button in pressed {
        icons.push(buttons::square(
            ws,
            button,
            "rail-plugin-button",
            side,
            glyph,
            cx,
        ));
    }
    if more {
        icons.push(buttons::more("rail-plugin-button", side, glyph, cx));
    }
    Some(
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap_1p5()
            .children(icons)
            .into_any_element(),
    )
}

/// The icons and buttons beside the message box.
pub fn composer(ws: &Workspace, cx: &mut Context<Workspace>) -> Option<AnyElement> {
    let parts = pinned(ws, Place::Composer, cx);
    let (pressed, more) = buttons::pinned(ws, ButtonPlace::Composer, cx);
    if parts.is_empty() && pressed.is_empty() && !more {
        return None;
    }
    let (side, glyph) = (size::CONTROL, size::ICON);
    let mut icons: Vec<_> = parts
        .into_iter()
        .map(|part| square(ws, part, "box-plugin", side, glyph, cx))
        .collect();
    for button in pressed {
        icons.push(buttons::square(
            ws,
            button,
            "box-plugin-button",
            side,
            glyph,
            cx,
        ));
    }
    if more {
        icons.push(buttons::more("box-plugin-button", side, glyph, cx));
    }
    Some(
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap_2()
            .children(icons)
            .into_any_element(),
    )
}

/// Where a part opens, said in the menu.
pub fn opens_label(part: &Part) -> &'static str {
    match (part.place, part.opens) {
        (Place::Settings, _) => "Settings",
        (_, Opens::RightPanel) => "Side dock",
        (_, Opens::BottomPanel) => "Bottom dock",
        (_, Opens::Window) => "Window",
    }
}
