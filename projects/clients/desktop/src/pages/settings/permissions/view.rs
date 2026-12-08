//! The list drawn: a row a permission, with its icon, its name and what it is for, a
//! pill that says where it stands, and the buttons that move it. What a test showed
//! stands under its row.

use crate::ui::Reported;
use dusk_protocol::system::{Permission, PermissionKind, PermissionStatus};
use gpui_kit::{
    component::{
        ActiveTheme, Disableable, Icon, IconName,
        button::{Button, ButtonVariants},
    },
    prelude::FluentBuilder,
    *,
};

use super::Tested;
use crate::{
    pages::settings::{line, list},
    ui::{
        Type,
        controls::{Fit, Height},
        icons, widgets,
    },
    workspace::Workspace,
};

/// The widest a test's picture of the screen is drawn.
const THUMBNAIL: f32 = 240.;

/// The Permissions page of the settings: the list, and the way back into the setup.
pub fn page(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let again = line(
        "Setup assistant",
        "Walk through the model, how much freedom the agent has, what it may use and \
         these permissions again.",
        cx,
    )
    .child(
        Button::new("run-setup-again")
            .outline()
            .fit(Height::Form)
            .label("Run setup again")
            .on_press(
                "settings.run_setup_again",
                cx.listener(|ws, _, _, cx| ws.welcome_again(cx)),
            ),
    );
    div()
        .flex()
        .flex_col()
        .gap_5()
        .child(checklist(ws, cx))
        .child(list([again], cx))
}

/// The list itself with the line that sums it up, as both places show it.
pub fn checklist(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let muted = cx.theme().muted_foreground;
    let Some(report) = &ws.permissions.report else {
        return div().child(widgets::muted("Checking...", cx).px_0());
    };
    let waiting = report.waiting();
    let summary = match waiting {
        0 => "Nothing you switched on is waiting for a permission.".to_owned(),
        n => format!(
            "{} for a permission. Grant it now or later; nothing here stops you.",
            match n {
                1 => "1 thing you switched on waits".to_owned(),
                n => format!("{n} things you switched on wait"),
            }
        ),
    };
    let rows: Vec<Div> = report
        .permissions
        .iter()
        .map(|permission| row(ws, permission, cx))
        .collect();
    div().flex().flex_col().gap_3().child(list(rows, cx)).child(
        div().small().text_color(muted).child(format!(
            "{summary} This list checks itself while it is open."
        )),
    )
}

fn glyph(kind: PermissionKind, color: Hsla) -> Icon {
    let size = px(crate::ui::size::ICON);
    let own = |path: &'static str| Icon::default().path(path).size(size).text_color(color);
    match kind {
        PermissionKind::ScreenRecording => own(icons::MONITOR),
        PermissionKind::Accessibility => own(icons::POINTER),
        PermissionKind::Microphone => own("icons/mic.svg"),
        PermissionKind::Notifications => widgets::icon(IconName::Bell, color),
        PermissionKind::Files => widgets::icon(IconName::Folder, color),
    }
}

/// The pill: green when granted, amber when something switched on waits for it, quiet
/// when nothing needs it or the system cannot tell.
fn pill(status: PermissionStatus, cx: &App) -> Div {
    let theme = cx.theme();
    let color = match status {
        PermissionStatus::Granted => theme.success,
        PermissionStatus::Denied | PermissionStatus::NotDetermined => theme.warning,
        PermissionStatus::NotNeeded | PermissionStatus::Unknown => theme.muted_foreground,
    };
    widgets::badge(status.label(), color)
}

/// Whether the row has a test: the core's for the screen, the app's own for the
/// microphone and the notices.
fn testable(permission: &Permission) -> bool {
    match permission.kind {
        PermissionKind::ScreenRecording => permission.can_test,
        PermissionKind::Microphone | PermissionKind::Notifications => true,
        PermissionKind::Accessibility | PermissionKind::Files => false,
    }
}

fn row(ws: &Workspace, permission: &Permission, cx: &mut Context<Workspace>) -> Div {
    let theme = cx.theme();
    let (muted, foreground, danger) = (theme.muted_foreground, theme.foreground, theme.danger);
    let kind = permission.kind;
    let name = format!("{kind:?}");
    let asked = ws.permissions.asked.contains(&kind);
    let granted = permission.status == PermissionStatus::Granted;
    // What else there is to say under the reason: the program to install, the folder
    // that is closed, and that the system reads this permission only as the app starts.
    let mut notes: Vec<String> = permission.detail.iter().cloned().collect();
    if permission.restart_may_be_needed {
        notes.push(match asked {
            true => "Switched it on? macOS applies it when duskcode starts again.".into(),
            false => "macOS applies this one when duskcode starts again.".into(),
        });
    }
    let text = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .gap_0p5()
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_x_2()
                .gap_y_1()
                .child(div().body().child(kind.title()))
                .child(pill(permission.status, cx)),
        )
        .child(
            div()
                .small()
                .text_color(muted)
                .child(permission.needed_for.clone()),
        )
        .children(
            notes
                .into_iter()
                .map(|note| div().small().text_color(muted).child(note)),
        );
    let mut buttons = div().flex().flex_row().flex_none().items_center().gap_2();
    if testable(permission) {
        let busy = ws.permissions.testing == Some(kind);
        buttons = buttons.child(
            Button::new(SharedString::from(format!("permission-test-{name}")))
                .ghost()
                .fit(Height::Form)
                .label("Test")
                .loading(busy)
                .disabled(ws.permissions.testing.is_some())
                .on_press(
                    "settings.permission_test",
                    cx.listener(move |ws, _, _, cx| ws.test_permission(kind, cx)),
                ),
        );
    }
    if permission.restart_may_be_needed && asked {
        buttons = buttons.child(
            Button::new(SharedString::from(format!("permission-relaunch-{name}")))
                .outline()
                .fit(Height::Form)
                .label("Relaunch")
                .on_press(
                    "settings.permission_relaunch",
                    cx.listener(|_, _, _, cx| cx.restart()),
                ),
        );
    }
    if permission.can_request {
        // The system's prompt shows once; after it the switch is in its settings.
        let prompts = !asked && permission.status != PermissionStatus::Denied;
        let label = match prompts || !permission.has_settings {
            true => "Allow...",
            false => "Open Settings",
        };
        let needed = matches!(
            permission.status,
            PermissionStatus::Denied | PermissionStatus::NotDetermined
        );
        buttons = buttons.child(
            Button::new(SharedString::from(format!("permission-ask-{name}")))
                .fit(Height::Form)
                .label(label)
                .when(needed, |button| button.primary())
                .when(!needed, |button| button.outline())
                .on_press(
                    "settings.permission_ask",
                    cx.listener(move |ws, _, _, cx| ws.request_permission(kind, cx)),
                ),
        );
    } else if granted {
        buttons = buttons.child(widgets::icon(IconName::CircleCheck, cx.theme().success));
    }
    let head = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .child(div().flex_none().child(glyph(kind, foreground)))
        .child(text)
        .child(buttons);
    let shown = ws.permissions.tested(kind).map(|tested| {
        let words = |text: String, color: Hsla| div().small().text_color(color).child(text);
        let body = match tested {
            Tested::Screen(picture, taken) => {
                let shot = div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        img(picture.clone())
                            .max_w(px(THUMBNAIL))
                            .rounded(px(crate::ui::radius::S))
                            .object_fit(ObjectFit::Contain),
                    )
                    .child(words(
                        "This is what a screenshot shows. If it is only your wallpaper, the \
                         permission is still off."
                            .into(),
                        muted,
                    ));
                // Its time up, it fades where it stands, then the page lets it go.
                if taken.elapsed() < super::SCREEN_SHOWN {
                    shot.into_any_element()
                } else {
                    shot.with_animation(
                        SharedString::from(format!("screen-test-fade-{taken:?}")),
                        crate::ui::motion::once(super::SCREEN_FADE, crate::ui::motion::ease_away),
                        |shot, t| shot.opacity(1. - t),
                    )
                    .into_any_element()
                }
            }
            Tested::Level(level) => div()
                .flex()
                .flex_col()
                .gap_1()
                .child(meter(*level, cx))
                .child(words(
                    match *level > 0.01 {
                        true => "The microphone hears you.".into(),
                        false => "Only silence arrived. Speak while it listens; if it stays \
                                  silent, the permission is off or another input is chosen."
                            .into(),
                    },
                    muted,
                ))
                .into_any_element(),
            Tested::Notified => words(
                "A notice was posted. If none showed, notices are off for duskcode or a \
                 Focus is on."
                    .into(),
                muted,
            )
            .into_any_element(),
            Tested::Failed(error) => words(error.clone(), danger).into_any_element(),
        };
        // Under the words of the row, clear of its icon.
        div().pl(px(crate::ui::size::ICON + 12.)).child(body)
    });
    div()
        .flex()
        .flex_col()
        .gap_2()
        .min_h(px(56.))
        .px_4()
        .py_2p5()
        .justify_center()
        .child(head)
        .children(shown)
}

/// The loudest sample of the second as a bar: how much of the width it reached.
fn meter(level: f32, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .w(px(THUMBNAIL))
        .h(px(6.))
        .rounded_full()
        .bg(theme.border)
        .child(
            div()
                .h_full()
                .w(relative(level.clamp(0.02, 1.)))
                .rounded_full()
                .bg(theme.success),
        )
}
