//! Presses of the window's controls, told to the core by a stable id such as
//! `composer.send` (`dusk_protocol::client::is_control`), for the plugins that observe
//! usage. Only the id goes: never what the control holds or acts on. Nothing is sent while
//! no such plugin is on (`Status::ui_events`).
//!
//! A control takes its id where its click is set: `on_press(id, handler)` in place of
//! `on_click(handler)`, on a button or a clickable row alike.

use gpui_kit::{component::button::Button, *};

use crate::{core::Core, ui::press::Pulsed};

/// The core the presses go to; set once the window's core runs.
struct Presses(Core);

impl Global for Presses {}

pub fn install(core: Core, cx: &mut App) {
    cx.set_global(Presses(core));
}

/// Tells the core that `control` was used, when a plugin observes usage.
pub fn report(control: &'static str, cx: &App) {
    debug_assert!(dusk_protocol::client::is_control(control), "{control}");
    let Some(Presses(core)) = cx.try_global::<Presses>() else {
        return;
    };
    let client = core.client();
    if !client.status.borrow().ui_events {
        return;
    }
    core.spawn(async move {
        if let Err(error) = client.pressed(control).await {
            tracing::debug!("a press was not told: {error:#}");
        }
    });
}

/// `on_click` that also reports the press under `control`, and shows the press as every
/// control does (`press::Pulsed`).
pub trait Reported: Sized {
    fn on_press(
        self,
        control: &'static str,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self;
}

impl Reported for Button {
    fn on_press(
        self,
        control: &'static str,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.pulsed_button(control)
            .on_click(move |event, window, cx| {
                report(control, cx);
                handler(event, window, cx);
            })
    }
}

impl Reported for Stateful<Div> {
    fn on_press(
        self,
        control: &'static str,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.pulsed(control).on_click(move |event, window, cx| {
            report(control, cx);
            handler(event, window, cx);
        })
    }
}
