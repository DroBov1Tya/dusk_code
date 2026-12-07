//! The approval modes one by one: a row per mode, what the agent does in it without
//! asking and what it still asks for. A pick is saved at once as the default for new
//! chats. The welcome's freedom page lists them under Customize, the settings as they are.

use crate::ui::Reported;
use dusk_protocol::{
    client::Switch as CoreSwitch,
    config::{ApprovalPolicy, NO_SANDBOX},
};
use gpui_kit::{component::ActiveTheme, prelude::FluentBuilder, *};

use crate::{
    ui::{
        Type,
        controls::{Mark, mark},
        widgets::{self, Focusable},
    },
    workspace::Workspace,
};

/// Where the modes are picked: the welcome names Full access as the one for whoever does
/// not want to be asked, the settings mark it.
#[derive(Clone, Copy, PartialEq)]
pub enum Place {
    Welcome,
    Settings,
}

/// One row per approval mode, the chosen one marked; a click saves it as the default for
/// new chats.
pub fn choices(ws: &Workspace, place: Place, cx: &mut Context<Workspace>) -> Vec<Div> {
    // Sandbox needs a plugin that confines commands; unknown until the settings come.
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
                row.on_press(
                    "welcome.access",
                    cx.listener(move |ws, _, _, cx| {
                        ws.switch(CoreSwitch::Approvals(policy), true, cx);
                    }),
                )
            })
    } else {
        row.opacity(0.5)
    };
    div().child(row)
}
