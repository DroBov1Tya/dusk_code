//! The Model page: the connect form of the Model settings page, the kinds first; once a
//! provider is connected, here or anywhere else, the page says which, and Next takes its
//! place.

use gpui_kit::{
    component::{ActiveTheme, Icon, IconName},
    *,
};

use crate::{ui::Type, workspace::Workspace};

/// The provider the welcome can name as connected: the one connected here, else any
/// the core has.
pub fn connected(ws: &Workspace) -> Option<String> {
    let joined = ws.welcome.joined.as_ref().map(|(name, _)| name.clone());
    joined.or_else(|| ws.providers.first().map(|provider| provider.name.clone()))
}

pub fn render(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let heading = div()
        .flex()
        .flex_col()
        .gap_1()
        .child(div().title().child("Connect a model"))
        .child(div().body().text_color(cx.theme().muted_foreground).child(
            "A provider with a key, an account to sign in to, or a server on this machine.",
        ));
    let page = div().flex().flex_col().gap_5().child(heading);
    match connected(ws) {
        Some(name) => page.child(joined(ws, name, cx)),
        None => page.child(crate::pages::settings::providers::connect_form(ws, cx)),
    }
}

/// The provider connected, and the model new chats start with when it is known.
fn joined(ws: &Workspace, name: String, cx: &mut Context<Workspace>) -> Div {
    let theme = cx.theme();
    let (success, muted) = (theme.success, theme.muted_foreground);
    let model = ws
        .welcome
        .joined
        .as_ref()
        .and_then(|(_, model)| model.clone());
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .px_4()
        .py_4()
        .rounded(px(crate::ui::radius::L))
        .border_1()
        .border_color(theme.border)
        .child(
            Icon::new(IconName::CircleCheck)
                .text_color(success)
                .flex_none(),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .min_w_0()
                .child(div().body().child(format!("Connected to {name}")))
                .children(model.map(|model| {
                    div()
                        .small()
                        .text_color(muted)
                        .truncate()
                        .child(format!("New chats use {model}"))
                })),
        )
}
