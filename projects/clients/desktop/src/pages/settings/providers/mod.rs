//! The providers on the Model page: a card for each one connected, with what it answered and
//! buttons to check it, connect it anew or forget it, and a card that connects another one:
//! its kind first, then only the fields that kind needs, checked as they are typed. Keys
//! are typed masked and go to the core only. Over them, a notice for each plugin that saved
//! providers wait for.

mod check;
mod confirm;
mod connect;
mod kinds;
mod list;
mod missing;
mod models;
mod sign_in;
mod state;

pub use check::Check;
pub use confirm::confirm_remove_all;
pub use state::State;

use gpui_kit::{component::ActiveTheme, *};

use crate::{
    ui::{Type, widgets::card},
    workspace::Workspace,
};

/// The card that connects a provider, with its heading.
fn connect_card(ws: &Workspace, alone: bool, cx: &mut Context<Workspace>) -> Div {
    let muted = cx.theme().muted_foreground;
    card(cx)
        .child(
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .body()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Connect a provider"),
                )
                .child(div().small().text_color(muted).child(
                    "Several can be connected at once; the model menu lists the models of each.",
                )),
        )
        .child(connect::render(ws, alone, cx))
}

/// The connect form alone, with the notices: the model menu opens it in a window.
pub fn connect_window(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_3()
        .children(missing::render(ws, cx))
        .child(connect_card(ws, true, cx))
}

/// The connect form without its card, for the welcome's Model page.
pub fn connect_form(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    connect::render(ws, true, cx)
}

pub fn render(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_4()
        .children(missing::render(ws, cx))
        .child(list::render(ws, cx))
        .child(connect_card(ws, false, cx))
}
