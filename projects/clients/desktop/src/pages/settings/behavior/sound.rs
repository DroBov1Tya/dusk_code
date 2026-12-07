//! Settings > Notifications: which of the system's sounds a notification plays, with a
//! button that plays it. The list is read when it opens, so a sound added meanwhile shows.

use crate::ui::Reported;
use dusk_protocol::config::SettingRow;
use gpui_kit::{
    component::{
        Disableable, IconName,
        button::{Button, ButtonVariants},
        menu::{DropdownMenu, PopupMenuItem},
    },
    *,
};

use super::super::setting;
use crate::{
    ui::controls::{Fit, Height},
    workspace::Workspace,
};

/// The name the default sound is listed under.
const DEFAULT: &str = "Default";

pub(in crate::pages::settings) fn line(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let current = ws.status.notification_sound.clone();
    // Silent, the choice means nothing.
    let silent = !(ws.status.notifications && ws.status.sound_notifications);
    let workspace = cx.weak_entity();
    let chosen = current.clone();
    let picker = Button::new("notification-sound")
        .fit(Height::Form)
        .outline()
        .label(current.clone().unwrap_or_else(|| DEFAULT.to_owned()))
        .dropdown_caret(true)
        .disabled(silent)
        .tooltip("The sound a notification plays")
        .dropdown_menu(move |mut menu, _, _| {
            let names = dusk_core::app::notify::sounds();
            for name in std::iter::once(None).chain(names.into_iter().map(Some)) {
                let workspace = workspace.clone();
                let label = name.clone().unwrap_or_else(|| DEFAULT.to_owned());
                menu = menu.item(PopupMenuItem::new(label).checked(name == chosen).on_click(
                    move |_, _, cx| {
                        crate::ui::reported::report("notifications.sound_pick", cx);
                        let name = name.clone();
                        let _ = workspace.update(cx, |ws, cx| ws.choose_sound(name, cx));
                    },
                ));
            }
            menu
        });
    let play = Button::new("notification-sound-play")
        .fit_square(Height::Form)
        .ghost()
        .icon(IconName::Play)
        .disabled(silent)
        .tooltip("Play it")
        .on_press("notifications.sound_play", move |_, _, _| {
            dusk_core::app::notify::sound(current.as_deref())
        });
    setting(ws, SettingRow::NotificationSound, cx).child(
        div()
            .flex()
            .flex_row()
            .flex_none()
            .items_center()
            .gap_1()
            .child(play)
            .child(picker),
    )
}

impl Workspace {
    /// Keeps the sound in the core's config and plays it, so the choice is heard.
    fn choose_sound(&mut self, name: Option<String>, cx: &mut Context<Self>) {
        dusk_core::app::notify::sound(name.as_deref());
        let value = match &name {
            Some(name) => serde_json::Value::from(name.as_str()).to_string(),
            None => "null".to_owned(),
        };
        self.set_config("notification_sound", value, cx);
    }
}
