//! A kind the user signs in to: no key, the browser asks, and the plugin that brings the
//! kind runs the sign-in. The status says how it stands.

use crate::ui::Reported;
use dusk_protocol::client::{
    SignIn,
    connect::{ConnectKind, sign_in_line, sign_in_page},
};
use gpui_kit::{
    component::{
        ActiveTheme, Disableable, IconName,
        button::{Button, ButtonVariants},
    },
    prelude::FluentBuilder,
    *,
};

use crate::{
    ui::{
        Type,
        controls::{Fit, Height},
    },
    workspace::Workspace,
};

pub fn render(ws: &Workspace, kind: &ConnectKind, cx: &mut Context<Workspace>) -> Div {
    let theme = cx.theme();
    let (muted, danger, success) = (theme.muted_foreground, theme.danger, theme.success);
    let state = &kind.sign_in;
    let color = match state {
        SignIn::Failed(_) => danger,
        SignIn::SignedIn { .. } => success,
        _ => muted,
    };
    let waiting = *state == SignIn::Waiting;
    let label = match state {
        SignIn::SignedIn { .. } => "Sign in again".to_owned(),
        _ => format!("Sign in with {}", kind.title),
    };
    let id = kind.id();
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    Button::new("provider-sign-in")
                        .fit(Height::Form)
                        .primary()
                        .label(label)
                        .disabled(waiting)
                        .tooltip("Opens the sign-in page in your browser")
                        .on_press(
                            "settings.provider_sign_in",
                            cx.listener(move |ws, _, _, cx| ws.sign_in(&id, cx)),
                        ),
                )
                // While the browser is out, the page can be opened in another browser too.
                .when_some(
                    ws.providers_page.sign_in_url.clone().filter(|_| waiting),
                    |row, url| {
                        row.child(
                            Button::new("provider-sign-in-copy")
                                .fit(Height::Form)
                                .ghost()
                                .icon(IconName::Copy)
                                .label("Copy URL")
                                .tooltip("Copy the sign-in page to open it in another browser")
                                .on_press("settings.provider_copy_sign_in", move |_, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(url.clone()))
                                }),
                        )
                    },
                ),
        )
        .children(sign_in_line(state).map(|line| div().small().text_color(color).child(line)))
}

impl Workspace {
    /// The core answers with the plugin's sign-in page; the system browser opens it, and
    /// the status says how it ended.
    pub(super) fn sign_in(&mut self, kind: &str, cx: &mut Context<Self>) {
        let kind = kind.to_owned();
        self.core.call(
            cx,
            move |client| async move { client.settings().sign_in(&kind).await },
            |ws, result, cx| match result {
                Ok(url) if sign_in_page(&url) => {
                    cx.open_url(&url);
                    ws.providers_page.sign_in_url = Some(url);
                    cx.notify();
                }
                Ok(_) => ws.fail(anyhow::anyhow!("refused to open the sign-in page"), cx),
                Err(error) => ws.fail(error, cx),
            },
        );
    }
}
