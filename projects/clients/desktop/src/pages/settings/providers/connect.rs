//! The form that connects a provider: the kind first, as tiles; then only what that kind
//! needs, checked as it is typed, with a line that says whether the server answers; once
//! connected, the provider's models with a switch each.

use crate::ui::Reported;
use dusk_protocol::{
    client::{
        ProviderTarget, Secret,
        connect::{ConnectKind, LOCAL_SERVERS, Needs, check_address},
    },
    config::is_reserved_name,
};
use gpui_kit::{
    component::{
        ActiveTheme, Disableable, Icon, IconName, Sizable,
        button::{Button, ButtonVariants},
        input::Input,
    },
    prelude::FluentBuilder,
    *,
};

use super::check::Check;
use crate::{
    ui::{
        Type,
        controls::{Fit, Height},
        widgets::{labeled, reserved_name},
    },
    workspace::Workspace,
};

/// The kind chosen in the form, as the form offers it now.
fn chosen(ws: &Workspace) -> Option<ConnectKind> {
    let kind = ws.providers_page.kind.as_ref()?;
    ConnectKind::find(&ws.status.plugin_kinds, kind)
}

/// The form without its card. `alone`: it stands without the list of providers, over the
/// chat or in the welcome, so it lists the models of the provider it connected itself.
pub fn render(ws: &Workspace, alone: bool, cx: &mut Context<Workspace>) -> Div {
    if let Some(name) = ws.providers_page.connected.clone() {
        return connected(ws, name, alone, cx);
    }
    match chosen(ws) {
        Some(kind) => fields(ws, kind, cx),
        None => super::kinds::render(ws, cx),
    }
}

/// The chosen kind's mark and words, with the way back to the tiles.
fn header(kind: &ConnectKind, cx: &mut Context<Workspace>) -> Div {
    let theme = cx.theme();
    let (muted, foreground) = (theme.muted_foreground, theme.foreground);
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .child(
            Button::new("provider-kind-back")
                .ghost()
                .small()
                .icon(IconName::ArrowLeft)
                .tooltip("All kinds of provider")
                .on_press(
                    "settings.provider_kinds",
                    cx.listener(|ws, _, window, cx| ws.pick_provider_kind(None, window, cx)),
                ),
        )
        .child(
            super::kinds::mark(kind)
                .size(px(20.))
                .text_color(foreground)
                .flex_none(),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .min_w_0()
                .child(
                    div()
                        .body()
                        .font_weight(FontWeight::MEDIUM)
                        .child(kind.title.clone()),
                )
                .when(!kind.about.is_empty(), |words| {
                    words.child(div().meta().text_color(muted).child(kind.about.clone()))
                }),
        )
}

fn fields(ws: &Workspace, kind: ConnectKind, cx: &mut Context<Workspace>) -> Div {
    let page = &ws.providers_page;
    let column = div().flex().flex_col().gap_4().child(header(&kind, cx));
    if kind.needs == Needs::SignIn {
        return column.child(super::sign_in::render(ws, &kind, cx));
    }
    let (address, key) = (
        page.url.read(cx).value().to_string(),
        page.key.read(cx).value().to_string(),
    );
    let reserved = is_reserved_name(page.name.read(cx).value().trim());
    let ready = kind.ready(&address, &key) && !reserved && !page.connecting;
    let danger = cx.theme().danger;
    let mut column = column;
    if kind.needs == Needs::Address {
        // Said as typed; nothing while the box is empty.
        let wrong = match address.trim().is_empty() {
            true => None,
            false => check_address(&address).err(),
        };
        let mut presets = div().flex().flex_row().flex_wrap().items_center().gap_1();
        for (index, (title, url)) in LOCAL_SERVERS.into_iter().enumerate() {
            presets = presets.child(
                Button::new(("provider-preset", index))
                    .outline()
                    .xsmall()
                    .label(title)
                    .tooltip(url)
                    .on_press(
                        "settings.provider_preset",
                        cx.listener(move |ws, _, window, cx| {
                            ws.providers_page
                                .url
                                .update(cx, |field, cx| field.set_value(url, window, cx));
                            ws.check_form(cx);
                        }),
                    ),
            );
        }
        column = column.child(
            labeled("Address", "where the server is", cx)
                .child(Input::new(&page.url).fit(Height::Form).large())
                .children(wrong.map(|wrong| div().small().text_color(danger).child(wrong)))
                .child(presets),
        );
    }
    let key_hint = match kind.needs {
        Needs::Address => "empty for a local server; kept in the system keychain",
        _ => "kept in the system keychain",
    };
    column = column.child(
        labeled("API key", key_hint, cx)
            .child(
                Input::new(&page.key)
                    .fit(Height::Form)
                    .large()
                    .mask_toggle(),
            )
            .when_some(kind.key_url.clone(), |field, url| {
                field.child(
                    div().flex().flex_row().child(
                        Button::new("provider-key-url")
                            .ghost()
                            .xsmall()
                            .icon(IconName::ExternalLink)
                            .label("Get a key")
                            .tooltip(url.clone())
                            .on_press("settings.provider_key_page", move |_, _, cx| {
                                cx.open_url(&url)
                            }),
                    ),
                )
            }),
    );
    column = column.child(
        labeled("Name", "optional; how the model menu calls it", cx)
            .child(Input::new(&page.name).fit(Height::Form).large())
            .children(reserved_name(reserved, cx)),
    );
    let check = page.form_check.as_ref().map(|check| {
        div()
            .flex()
            .flex_row()
            .items_start()
            .gap_2()
            .child(div().flex_1().min_w_0().child(check.line("Reachable", cx)))
            .when(matches!(check, Check::Done(_)), |row| {
                row.child(
                    Button::new("provider-check-again")
                        .ghost()
                        .xsmall()
                        .label("Check again")
                        .on_press(
                            "settings.provider_check_again",
                            cx.listener(|ws, _, _, cx| ws.check_form_again(cx)),
                        ),
                )
            })
    });
    column.children(check).child(
        div().flex().flex_row().justify_end().child(
            Button::new("provider-connect")
                .fit(Height::Form)
                .primary()
                .large()
                .label(if page.connecting {
                    "Connecting..."
                } else {
                    "Connect"
                })
                .disabled(!ready)
                .on_press(
                    "settings.provider_connect",
                    cx.listener(|ws, _, window, cx| ws.connect_provider(window, cx)),
                ),
        ),
    )
}

/// After a connection: the provider's models, each with its switch, once they are read.
fn connected(ws: &Workspace, name: String, alone: bool, cx: &mut Context<Workspace>) -> Div {
    let theme = cx.theme();
    let success = theme.success;
    let provider = ws.providers.iter().find(|provider| provider.name == name);
    let models = match (alone, provider) {
        (false, _) => Some(crate::ui::widgets::muted("Its models are listed above.", cx).p_0()),
        (true, Some(provider)) => super::models::section(ws, provider, cx),
        (true, None) => Some(crate::ui::loading("Asking for its models...", cx)),
    };
    let in_modal = matches!(ws.modal, Some(crate::modal::Modal::ConnectProvider));
    div()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(Icon::new(IconName::CircleCheck).text_color(success))
                .child(div().body().child(format!("Connected {name}"))),
        )
        .children(models)
        .child(
            div()
                .flex()
                .flex_row()
                .justify_end()
                .gap_2()
                .child(
                    Button::new("provider-connect-another")
                        .fit(Height::Form)
                        .outline()
                        .label("Connect another")
                        .on_press(
                            "settings.provider_connect_another",
                            cx.listener(|ws, _, window, cx| {
                                ws.pick_provider_kind(None, window, cx)
                            }),
                        ),
                )
                .when(in_modal, |row| {
                    row.child(
                        Button::new("provider-connect-done")
                            .fit(Height::Form)
                            .primary()
                            .label("Done")
                            .on_press(
                                "settings.provider_connect_done",
                                cx.listener(|ws, _, _, cx| ws.close_modal(cx)),
                            ),
                    )
                }),
        )
}

impl Workspace {
    /// Asks the server of the form for its models once what is typed could connect, and
    /// not again for the same edit.
    pub(super) fn check_form(&mut self, cx: &mut Context<Self>) {
        self.check_form_now(false, cx);
    }

    fn check_form_again(&mut self, cx: &mut Context<Self>) {
        self.check_form_now(true, cx);
    }

    fn check_form_now(&mut self, again: bool, cx: &mut Context<Self>) {
        let Some(kind) = chosen(self) else {
            return;
        };
        let page = &mut self.providers_page;
        let address = page.url.read(cx).value().to_string();
        let key = page.key.read(cx).value().to_string();
        if !kind.ready(&address, &key) {
            page.form_check = None;
            cx.notify();
            return;
        }
        if !again && page.checked == Some(page.typed) {
            return;
        }
        let typed = page.typed;
        page.checked = Some(typed);
        page.form_check = Some(Check::Running);
        let target = ProviderTarget::New {
            kind: kind.kind.clone(),
            base_url: kind.base_url(&address),
            api_key: Some(key).filter(|key| !key.is_empty()).map(Secret),
        };
        self.core.call(
            cx,
            move |client| async move { client.settings().check_provider(target).await },
            move |ws, result, cx| {
                let page = &mut ws.providers_page;
                // Typed on since: a newer check is coming.
                if page.typed != typed {
                    return;
                }
                page.first_model = result
                    .as_ref()
                    .ok()
                    .and_then(|status| status.models.as_ref().ok())
                    .and_then(|models| models.first())
                    .map(|model| model.id.clone());
                page.form_check = Some(match result {
                    Ok(status) => Check::of(&status),
                    Err(error) => Check::failed(&error),
                });
                cx.notify();
            },
        );
        cx.notify();
    }

    pub(super) fn connect_provider(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(kind) = chosen(self) else {
            return;
        };
        let taken: Vec<String> = self.providers.iter().map(|p| p.name.clone()).collect();
        let page = &mut self.providers_page;
        let address = page.url.read(cx).value().to_string();
        let key = page.key.read(cx).value().to_string();
        let typed = page.name.read(cx).value().trim().to_owned();
        // The form says why under the box; what was typed stays to be changed.
        if page.connecting || !kind.ready(&address, &key) || is_reserved_name(&typed) {
            return;
        }
        let taken: Vec<&str> = taken.iter().map(String::as_str).collect();
        let name = Some(typed)
            .filter(|name| !name.is_empty())
            .or_else(|| kind.default_name(&address, &taken));
        let base_url = kind.base_url(&address);
        let key = Some(key).filter(|key| !key.is_empty());
        page.key
            .update(cx, |field, cx| field.set_value("", window, cx));
        page.connecting = true;
        let first_model = page.first_model.clone();
        let provider_kind = kind.kind.clone();
        self.core.call(
            cx,
            move |client| async move {
                client
                    .settings()
                    .connect(provider_kind, name, base_url, key)
                    .await
            },
            move |ws, result, cx| {
                ws.providers_page.connecting = false;
                match result {
                    Ok(name) => ws.provider_connected(name, first_model, cx),
                    Err(error) => ws.fail(error, cx),
                }
                cx.notify();
            },
        );
        cx.notify();
    }

    /// The form shows the provider it connected, with its models unfolded; the welcome
    /// starts new chats on its first model.
    fn provider_connected(&mut self, name: String, first: Option<String>, cx: &mut Context<Self>) {
        let page = &mut self.providers_page;
        page.kind = None;
        page.form_check = None;
        page.first_model = None;
        page.checked = None;
        page.models_open = Some(name.clone());
        page.connected = Some(name.clone());
        if crate::pages::welcome::shown(self) {
            self.welcome_connected(name, first, cx);
        }
        self.reload_models(cx);
    }
}

#[cfg(feature = "screenshot")]
impl Workspace {
    /// For pictures: `kind` chosen in the form, the address as if typed, and its check.
    pub fn fill_connect_form(
        &mut self,
        kind: dusk_protocol::config::ProviderType,
        address: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.pick_provider_kind(Some(kind), window, cx);
        let address = address.to_owned();
        self.providers_page
            .url
            .update(cx, |field, cx| field.set_value(address, window, cx));
        self.providers_page.typed += 1;
        self.check_form(cx);
        cx.notify();
    }
}
