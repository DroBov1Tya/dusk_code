//! The providers that are connected: what each answered, and what can be done with it.

use crate::ui::Reported;
use dusk_protocol::{
    client::ProviderTarget,
    model::{ProviderStatus, chats_moved_note},
};
use gpui_kit::{
    component::{
        Disableable, Sizable,
        button::{Button, ButtonVariants},
        input::Input,
        switch::Switch,
    },
    *,
};

use super::check::Check;
use crate::{
    ui::{
        Type,
        controls::{Fit, Height},
        widgets::{self, card},
    },
    workspace::Workspace,
};

pub fn render(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let current = ws.status.model.clone().unwrap_or_default();
    let mut column = div().flex().flex_col().gap_3().child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .flex_wrap()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .body()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Providers"),
            )
            .when_some((!ws.providers.is_empty()).then_some(()), |row, _| {
                row.child(
                    Button::new("provider-check-all")
                        .fit(Height::Form)
                        .outline()
                        .label("Check all")
                        .tooltip("Ask every provider whether it answers")
                        .on_press(
                            "settings.provider_check_all",
                            cx.listener(|ws, _, _, cx| ws.check_all_providers(cx)),
                        ),
                )
            }),
    );
    if ws.providers.is_empty() {
        column = column.child(if ws.models_loading {
            crate::ui::loading("Asking the providers...", cx)
        } else {
            widgets::muted("No providers connected. Connect one below.", cx).p_0()
        });
    }
    for provider in &ws.providers {
        column = column.child(provider_card(ws, provider, &current, cx));
    }
    column
}

use gpui_kit::prelude::FluentBuilder;

fn provider_card(
    ws: &Workspace,
    provider: &ProviderStatus,
    current: &str,
    cx: &mut Context<Workspace>,
) -> Div {
    let name = provider.name.clone();
    let in_use = current.starts_with(&format!("{name}/"));
    // A check made here replaces what the list was loaded with.
    let check = ws
        .providers_page
        .checks
        .get(&name)
        .cloned()
        .unwrap_or_else(|| Check::of(provider));
    let running = matches!(check, Check::Running);
    let reconnecting = ws.providers_page.reconnecting.as_deref() == Some(name.as_str());
    let (check_name, again_name, remove_name) = (name.clone(), name.clone(), name.clone());
    let (switch_name, enabled) = (name.clone(), provider.enabled);
    // The switch stands apart from the buttons: it changes state, they act once.
    let buttons = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_1()
        .child(
            Switch::new(SharedString::from(format!("provider-on-{name}")))
                .checked(enabled)
                .disabled(in_use)
                .tooltip(if in_use {
                    "It holds the chosen model; choose another first"
                } else if enabled {
                    "Turn off: keep the key, hide its models"
                } else {
                    "Turn on: ask it and offer its models"
                })
                .on_click(cx.listener(move |ws, on: &bool, _, cx| {
                    crate::ui::reported::report("settings.provider_enable", cx);
                    ws.set_provider_enabled(&switch_name, *on, cx)
                }))
                .mr_3(),
        )
        .child(
            Button::new(SharedString::from(format!("provider-check-{name}")))
                .fit(Height::Inline)
                .outline()
                .label("Check")
                .disabled(running || !enabled)
                .tooltip("Check the connection now and reload its models")
                .on_press(
                    "settings.provider_check",
                    cx.listener(move |ws, _, _, cx| ws.check_provider(&check_name, cx)),
                ),
        )
        .child(
            Button::new(SharedString::from(format!("provider-again-{name}")))
                .fit(Height::Inline)
                .ghost()
                .label("Reconnect")
                .tooltip("Connect again, with a new key if the old one stopped working")
                .on_press(
                    "settings.provider_reconnect",
                    cx.listener(move |ws, _, _, cx| ws.start_reconnect(&again_name, cx)),
                ),
        )
        .child(
            Button::new(SharedString::from(format!("provider-remove-{name}")))
                .fit(Height::Inline)
                .ghost()
                .label("Remove")
                .disabled(in_use)
                .tooltip(if in_use {
                    "It holds the chosen model; choose another first"
                } else {
                    "Forget this provider and its key"
                })
                .on_press(
                    "settings.provider_remove",
                    cx.listener(move |ws, _, _, cx| ws.remove_provider(&remove_name, cx)),
                ),
        );
    let mut card = card(cx)
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .body()
                        .font_weight(FontWeight::MEDIUM)
                        .truncate()
                        .when(!enabled, |name| name.opacity(0.5))
                        .child(name.clone()),
                )
                .child(buttons),
        )
        .child(if enabled {
            check.line("Connected", cx)
        } else {
            widgets::muted("Off: not asked, its key is kept", cx)
                .px_0()
                .opacity(0.5)
        });
    if let Some(health) = ws.status.provider_health.iter().find(|h| h.name == name) {
        card = card
            .child(widgets::muted(health.calls.text(dusk_protocol::system::now_ms()), cx).p_0());
    }
    if let Some(limits) = provider.limits.as_ref().filter(|_| enabled) {
        // The usage windows as bars; the limits per minute as words.
        let per_minute = dusk_protocol::model::RateLimits {
            plan: Vec::new(),
            ..limits.clone()
        };
        if per_minute.requests.is_some() || per_minute.tokens.is_some() {
            card = card.child(widgets::muted(format!("Limits: {}", per_minute.text()), cx).p_0());
        }
        if let Some(strip) = crate::ui::usage::strip(limits, cx) {
            card = card.child(strip);
        }
    }
    if let Some(models) = super::models::section(ws, provider, cx) {
        card = card.child(models);
    }
    if reconnecting {
        card = card
            .child(
                Input::new(&ws.providers_page.reconnect_key)
                    .fit(Height::Form)
                    .large(),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .child(
                        Button::new("provider-again-go")
                            .fit(Height::Form)
                            .primary()
                            .label("Reconnect")
                            .on_press(
                                "settings.provider_reconnect_go",
                                cx.listener(|ws, _, window, cx| ws.reconnect(window, cx)),
                            ),
                    )
                    .child(
                        Button::new("provider-again-cancel")
                            .fit(Height::Form)
                            .ghost()
                            .label("Cancel")
                            .on_press(
                                "settings.provider_reconnect_cancel",
                                cx.listener(|ws, _, _, cx| {
                                    ws.providers_page.reconnecting = None;
                                    cx.notify();
                                }),
                            ),
                    ),
            );
    }
    card
}

impl Workspace {
    /// Asks a saved provider whether it answers. What it answers replaces what the list
    /// was loaded with, so its models, balance and limits are fresh too.
    pub(super) fn check_provider(&mut self, name: &str, cx: &mut Context<Self>) {
        self.providers_page
            .checks
            .insert(name.to_owned(), Check::Running);
        let (asked, shown) = (name.to_owned(), name.to_owned());
        self.core.call(
            cx,
            move |client| async move {
                client
                    .settings()
                    .check_provider(ProviderTarget::Saved { name: asked })
                    .await
            },
            move |ws, result, cx| {
                let found = match result {
                    Ok(status) => {
                        let found = Check::of(&status);
                        if let Some(slot) = ws.providers.iter_mut().find(|p| p.name == shown) {
                            *slot = status;
                        }
                        found
                    }
                    Err(error) => Check::failed(&error),
                };
                ws.providers_page.checks.insert(shown, found);
                cx.notify();
            },
        );
        cx.notify();
    }

    pub(super) fn check_all_providers(&mut self, cx: &mut Context<Self>) {
        let names: Vec<String> = self.providers.iter().map(|p| p.name.clone()).collect();
        for name in names {
            self.check_provider(&name, cx);
        }
    }

    /// Opens the box for a new key under a provider.
    pub(super) fn start_reconnect(&mut self, name: &str, cx: &mut Context<Self>) {
        self.providers_page.reconnecting = Some(name.to_owned());
        cx.notify();
    }

    /// Connects the provider anew with the key in the box, or the saved one when it is empty,
    /// and shows what it answers.
    pub(super) fn reconnect(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = self.providers_page.reconnecting.take() else {
            return;
        };
        let box_ = self.providers_page.reconnect_key.clone();
        let key = Some(box_.read(cx).value().to_string()).filter(|key| !key.trim().is_empty());
        box_.update(cx, |input, cx| input.set_value("", window, cx));
        self.providers_page
            .checks
            .insert(name.clone(), Check::Running);
        let (asked, shown) = (name.clone(), name);
        self.core.call(
            cx,
            move |client| async move {
                client
                    .settings()
                    .reconnect_provider(&asked, key.as_deref())
                    .await
            },
            move |ws, result, cx| {
                let found = match result {
                    Ok(status) => Check::of(&status),
                    Err(error) => Check::failed(&error),
                };
                ws.providers_page.checks.insert(shown, found);
                ws.reload_models(cx);
            },
        );
        cx.notify();
    }

    /// Switches a provider on or off and loads the models that are offered now.
    pub(super) fn set_provider_enabled(&mut self, name: &str, on: bool, cx: &mut Context<Self>) {
        // What it answered before says nothing about it now.
        self.providers_page.checks.remove(name);
        let (name, switched) = (name.to_owned(), name.to_owned());
        self.core.call(
            cx,
            move |client| async move {
                // Which chats move to the last chosen model; a failure only loses the note.
                let moved = match on {
                    true => Vec::new(),
                    false => client
                        .settings()
                        .provider_chats(&name)
                        .await
                        .unwrap_or_default(),
                };
                client.settings().provider_enabled(&name, on).await?;
                anyhow::Ok(moved)
            },
            move |ws, result, cx| match result {
                Ok(moved) => {
                    if let Some(note) = chats_moved_note(&switched, &moved) {
                        ws.toast(note, cx);
                    }
                    ws.reload_models(cx)
                }
                Err(error) => ws.fail(error, cx),
            },
        );
    }

    pub(super) fn remove_provider(&mut self, name: &str, cx: &mut Context<Self>) {
        let (name, removed) = (name.to_owned(), name.to_owned());
        self.core.call(
            cx,
            move |client| async move {
                let moved = client
                    .settings()
                    .provider_chats(&name)
                    .await
                    .unwrap_or_default();
                client.settings().remove_provider(&name).await?;
                anyhow::Ok(moved)
            },
            move |ws, result, cx| match result {
                Ok(moved) => {
                    if let Some(note) = chats_moved_note(&removed, &moved) {
                        ws.toast(note, cx);
                    }
                    ws.providers.retain(|provider| provider.name != removed);
                    ws.reload_models(cx)
                }
                Err(error) => ws.fail(error, cx),
            },
        );
    }
}
