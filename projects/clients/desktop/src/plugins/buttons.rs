//! The buttons plugins add to the header, the rail, the message box and a chat's menu.
//! The core lists them in the status and does what a press says; this module draws them
//! with the window's own squares, shows one as pressed while its program runs and
//! carries out what only the window can: opening a part, sending a prompt, opening a link,
//! starting a window of the plugin's own.
//!
//! Like parts, a place shows at most `place::SHOWN` pinned buttons; when a place has
//! more, a "…" beside them opens the Plugins menu, which lists every button.

use crate::ui::Reported;
use dusk_protocol::plugin::{Button, ButtonPlace, Client, PressContext, Pressed};
use gpui_kit::{
    component::{ActiveTheme, Icon, IconName, tooltip::Tooltip},
    prelude::FluentBuilder,
    *,
};

use super::{Key, place};
use crate::{
    interface::carry::{self, Left},
    ui::{press::Press, widgets::Focusable},
    workspace::Workspace,
};

/// A button: its plugin and its id there.
pub type Id = (String, String);

pub fn id(button: &Button) -> Id {
    (button.plugin.clone(), button.id.clone())
}

/// The name its pin is kept under; a part's id has no `/`, so the two never meet.
pub fn pin(button: &Button) -> String {
    format!("{}/button/{}", button.plugin, button.id)
}

/// The buttons the window can show, in the status's order.
pub fn offered(ws: &Workspace) -> impl Iterator<Item = &Button> {
    ws.status
        .plugin_buttons
        .iter()
        .filter(|button| button.shown_in(Client::Gui))
}

/// The offered buttons of a place, by plugin name and then the plugin's own order.
pub fn ranked(ws: &Workspace, place: ButtonPlace) -> Vec<&Button> {
    let mut buttons: Vec<&Button> = offered(ws).filter(|b| b.place == place).collect();
    buttons.sort_by(|a, b| a.plugin.cmp(&b.plugin));
    buttons
}

pub fn is_pinned(ws: &Workspace, button: &Button, cx: &App) -> bool {
    let rank = ranked(ws, button.place)
        .iter()
        .position(|other| *other == button)
        .unwrap_or(usize::MAX);
    place::pinned_at(&pin(button), rank, cx)
}

pub fn toggle_pin(ws: &Workspace, button: &Button, cx: &mut App) {
    let pinned = is_pinned(ws, button, cx);
    let pin = pin(button);
    crate::ui::theme::change(cx, |prefs| {
        prefs.plugin_pins.insert(pin, !pinned);
    });
}

/// The pinned buttons a place shows, at most `place::SHOWN`, and whether the place has
/// more that only the menu reaches.
pub fn pinned<'a>(ws: &'a Workspace, at: ButtonPlace, cx: &App) -> (Vec<&'a Button>, bool) {
    let all = ranked(ws, at);
    let shown: Vec<&Button> = all
        .iter()
        .enumerate()
        .filter(|(rank, button)| place::pinned_at(&pin(button), *rank, cx))
        .map(|(_, button)| *button)
        .take(place::SHOWN)
        .collect();
    let more = shown.len() < all.len();
    (shown, more)
}

/// The button's icon in `color`: its own SVG, which the core checked, or a plain mark.
pub fn icon(button: &Button, side: f32, color: Hsla) -> AnyElement {
    match &button.icon {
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

/// Where a button shows, said in the menu.
pub fn place_label(place: ButtonPlace) -> &'static str {
    match place {
        ButtonPlace::Header => "Header",
        ButtonPlace::Rail => "Rail",
        ButtonPlace::Composer => "Message box",
        ButtonPlace::ChatMenu => "Chat menu",
    }
}

fn frame(name: String, side: f32, tip: SharedString, cx: &mut Context<Workspace>) -> Stateful<Div> {
    let theme = cx.theme();
    let (hover, selected) = (theme.list_hover, theme.list_active);
    div()
        .id(ElementId::Name(name.into()))
        .size(px(side))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(crate::ui::radius::M))
        .cursor_pointer()
        .hover(move |square| square.bg(hover))
        .press(selected, cx)
        .focusable_row(cx)
        .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
}

/// A square that presses the button, `side` wide with an icon `glyph` wide; it reads as
/// pressed while the button's program runs.
pub fn square(
    ws: &Workspace,
    button: &Button,
    prefix: &str,
    side: f32,
    glyph: f32,
    cx: &mut Context<Workspace>,
) -> Stateful<Div> {
    let theme = cx.theme();
    let id = id(button);
    let running = ws.plugins.pressing.contains(&id);
    let selected = theme.list_active;
    let color = if running {
        theme.foreground
    } else {
        theme.muted_foreground
    };
    let tip = match running {
        true => format!("{}: running", button.title),
        false => button.tip().to_owned(),
    };
    frame(format!("{prefix}:{}", pin(button)), side, tip.into(), cx)
        .when(running, |square| square.bg(selected))
        .child(icon(button, glyph, color))
        .on_press(
            "header.plugin_button",
            cx.listener(move |ws, _, window, cx| {
                ws.press_plugin_button(id.clone(), None, window, cx)
            }),
        )
}

/// The "…" after a place's buttons when it has more: it opens the menu of all of them.
pub fn more(prefix: &str, side: f32, glyph: f32, cx: &mut Context<Workspace>) -> Stateful<Div> {
    let muted = cx.theme().muted_foreground;
    frame(
        format!("{prefix}:more"),
        side,
        "More plugin buttons".into(),
        cx,
    )
    .child(
        Icon::new(IconName::Ellipsis)
            .size(px(glyph))
            .text_color(muted),
    )
    .on_press(
        "header.more_plugin_buttons",
        cx.listener(|ws, _, _, cx| ws.toggle_plugins_menu(cx)),
    )
}

impl Workspace {
    /// Presses a plugin's button: the core does what its manifest says and the window
    /// what is left for it. `thread` is the chat the press is about, the shown one when
    /// none is named. A button whose program still runs is not pressed again.
    pub fn press_plugin_button(
        &mut self,
        id: Id,
        thread: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.plugins.menu = false;
        cx.notify();
        if !self.plugins.pressing.insert(id.clone()) {
            return;
        }
        let thread = thread.or_else(|| self.shown.clone());
        let context = PressContext {
            project: self
                .selected_project()
                .map(|project| project.dir.display().to_string()),
            thread: thread.clone(),
            file: None,
        };
        let (asked, sent) = (id.clone(), context.clone());
        self.core.call_in(
            window,
            cx,
            move |client| async move { client.plugins().press(&asked.0, &asked.1, sent).await },
            move |ws, result, window, cx| {
                // A window's button stays pressed until its program ends.
                if matches!(result, Ok(Pressed::Window)) {
                    return ws.carry_plugin_window(id, context, cx);
                }
                ws.plugins.pressing.remove(&id);
                cx.notify();
                let (plugin, _) = id;
                match result {
                    Ok(Pressed::Ran { notice: Some(text) }) => ws.plugin_notice(&plugin, &text, cx),
                    Ok(Pressed::Ran { notice: None }) => {}
                    Ok(Pressed::Open { part }) => ws.open_plugin_part(Key { plugin, part }, cx),
                    Ok(Pressed::Prompt { text }) => ws.send_as_typed(thread, &text, window, cx),
                    // The core checked it; a link that is not the web's is still not opened.
                    Ok(Pressed::Link { url }) => {
                        if url.starts_with("https://") || url.starts_with("http://") {
                            cx.open_url(&url);
                        }
                    }
                    // Carried above.
                    Ok(Pressed::Window) => {}
                    Err(error) => ws.fail(error, cx),
                }
            },
        );
    }

    /// Starts the window a pressed button opens and answers its host lines until its
    /// program ends; the button reads as pressed for as long.
    fn carry_plugin_window(&mut self, id: Id, context: PressContext, cx: &mut Context<Self>) {
        let hub = self.core.hub();
        let (plugin, button) = id.clone();
        self.core.call(
            cx,
            move |client| async move {
                Ok(carry::run_window(hub, client, plugin, button, context).await)
            },
            move |ws, left, cx| {
                ws.plugins.pressing.remove(&id);
                match left {
                    Ok(Left::Closed | Left::Use(_)) => {}
                    Ok(Left::Failed(reason)) => ws.plugin_notice(&id.0, &reason, cx),
                    Err(error) => ws.fail(error, cx),
                }
                cx.notify();
            },
        );
    }
}
