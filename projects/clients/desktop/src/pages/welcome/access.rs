//! The Access page: one row per approval mode, what the agent does in it without asking
//! and what it still asks for. A pick is saved at once as the default for new chats, the
//! setting Safety shows; nothing is picked for the user, so Next alone keeps the default.

use dusk_protocol::{
    client::Switch as CoreSwitch,
    config::{ApprovalPolicy, NO_SANDBOX},
};
use gpui_kit::{component::ActiveTheme, prelude::FluentBuilder, *};

use crate::{
    pages::settings::list,
    ui::{
        Type,
        controls::{Mark, mark},
        widgets::{self, Focusable},
    },
    workspace::Workspace,
};

pub fn render(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let muted = cx.theme().muted_foreground;
    let heading = div()
        .flex()
        .flex_col()
        .gap_1()
        .child(div().title().child("How much may the agent do on its own?"))
        .child(
            div()
                .body()
                .text_color(muted)
                .child("This is the default for new chats."),
        );
    div()
        .flex()
        .flex_col()
        .gap_4()
        .child(heading)
        .child(list(choices(ws, Place::Welcome, cx), cx))
        .child(div().small().text_color(muted).child(
            "Change it any time in Settings, under Safety, or for one chat with the \
             access button in the message box.",
        ))
}

/// Where the modes are picked: the welcome recommends Full access to whoever does not
/// want to be asked, the settings only warn of it.
#[derive(Clone, Copy, PartialEq)]
pub enum Place {
    Welcome,
    Settings,
}

/// One row per approval mode, the chosen one marked; a click saves it as the default for
/// new chats.
pub fn choices(ws: &Workspace, place: Place, cx: &mut Context<Workspace>) -> Vec<Div> {
    // Sandbox needs the system's confinement; unknown until the settings come.
    let sandbox = ws.settings.as_ref().is_none_or(|settings| settings.sandbox);
    let chosen = ws.status.approvals;
    ApprovalPolicy::ALL
        .into_iter()
        .map(|policy| {
            let usable = policy != ApprovalPolicy::Sandbox || sandbox;
            let about = if usable { policy.about() } else { NO_SANDBOX };
            row(policy, about, chosen == policy, usable, place, cx)
        })
        .collect()
}

/// A mode to pick: the ring, its name (with the recommendation or the warning on Full
/// access) and what it lets the agent do.
fn row(
    policy: ApprovalPolicy,
    about: &'static str,
    on: bool,
    usable: bool,
    place: Place,
    cx: &mut Context<Workspace>,
) -> Div {
    let theme = cx.theme();
    let (muted, hover, accent, warning) = (
        theme.muted_foreground,
        theme.list_hover,
        theme.primary,
        theme.warning,
    );
    let full = policy == ApprovalPolicy::FullAccess;
    let title = div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap_x_2()
        .gap_y_1()
        .child(
            div()
                .body()
                .when(full && place == Place::Settings, |name| {
                    name.text_color(warning)
                })
                .child(policy.title()),
        )
        .when(full && place == Place::Welcome, |title| {
            title.child(widgets::badge(
                "Recommended if you don't want to be asked",
                accent,
            ))
        });
    let text = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .gap_0p5()
        .child(title)
        .child(div().small().text_color(muted).child(about));
    let row = div()
        .id(SharedString::from(format!(
            "{}-access-{}",
            match place {
                Place::Welcome => "welcome",
                Place::Settings => "settings",
            },
            policy.name()
        )))
        .flex()
        .flex_row()
        .items_start()
        .gap_3()
        .px_4()
        .py_3()
        .child(div().pt_0p5().child(mark(Mark::Radio, on, cx)))
        .child(text);
    let row = if usable {
        row.cursor_pointer()
            .hover(move |row| row.bg(hover))
            .focusable_row(cx)
            .when(!on, |row| {
                row.on_click(cx.listener(move |ws, _, _, cx| {
                    ws.switch(CoreSwitch::Approvals(policy), true, cx);
                }))
            })
    } else {
        row.opacity(0.5)
    };
    div().child(row)
}
