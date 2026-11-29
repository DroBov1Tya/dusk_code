//! What the core lets the user change, page by page: the model, the chat, approvals,
//! web access, limits, memory and the advanced switches.

use dusk_protocol::{
    client::Switch as CoreSwitch,
    config::{
        ContextPolicy, ContextPreset,
        bounds::{
            MAX_AGENTS_AT_WORK, MAX_ATTEMPTS, MAX_MODEL_TIMEOUT_SECONDS, MIN_AGENTS_AT_WORK,
            MIN_ATTEMPTS, MIN_MODEL_TIMEOUT_SECONDS,
        },
    },
};
use gpui_kit::{
    component::{
        ActiveTheme, Disableable, IconName,
        button::Button,
        input::{Input, InputState},
        switch::Switch,
    },
    *,
};

use super::{SettingsPage, group, line, list};
use crate::{
    ui::{Type, controls, widgets},
    workspace::Workspace,
};

pub fn render(ws: &mut Workspace, page: SettingsPage, cx: &mut Context<Workspace>) -> Div {
    let body = div().flex().flex_col().gap_6();
    match page {
        SettingsPage::Chat => {
            let compaction = ws
                .settings
                .clone()
                .map(|settings| super::compaction::render(ws, &settings, cx));
            let body = body.child(list(
                [
                    line("Mode", "What the chat may do and how it is told", cx).child(
                        div()
                            .relative()
                            .child(
                                Button::new("settings-mode")
                                    .outline()
                                    .label(ws.status.mode.to_lowercase())
                                    .dropdown_caret(true)
                                    .tooltip("Pick a mode")
                                    .on_click(cx.listener(|ws, _, _, cx| {
                                        ws.toggle_picker(crate::workspace::Picker::Mode, cx)
                                    })),
                            )
                            .children(
                                matches!(ws.picker, Some(crate::workspace::Picker::Mode)).then(
                                    || {
                                        widgets::on_top(widgets::appear(
                                            "settings-mode-open",
                                            crate::pages::chat::mode_menu::render(ws, true, cx),
                                        ))
                                    },
                                ),
                            ),
                    ),
                ],
                cx,
            ));
            match compaction {
                Some((rows, warning)) => body.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(list(rows, cx))
                        .children(warning),
                ),
                None => body,
            }
        }
        // The switches are part of the status, which the core sends again when they change.
        SettingsPage::Notifications => {
            let (notifications, sound) = (ws.status.notifications, ws.status.sound_notifications);
            body.child(list(
                [
                    switch_line(
                        "Notifications",
                        "Tell when a turn ends or a question waits, while the window is away",
                        notifications,
                        CoreSwitch::Notifications,
                        cx,
                    ),
                    switch_line(
                        "Sound",
                        "A short sound with each notification",
                        sound,
                        CoreSwitch::SoundNotifications,
                        cx,
                    ),
                ],
                cx,
            ))
        }
        SettingsPage::VersionControl => match ws.settings.clone() {
            Some(settings) => {
                let prefix = settings.version_control.branch_prefix.clone();
                let current = if prefix.is_empty() {
                    "Branches the agents make have no prefix".to_owned()
                } else {
                    format!("Now: {prefix}")
                };
                body.child(list(
                    [line("Branch prefix", &current, cx)
                        .child(div().w(px(200.)).child(Input::new(&ws.branch_input)))
                        .child(
                            Button::new("branch-prefix-save")
                                .outline()
                                .label("Save")
                                .on_click(cx.listener(|ws, _, _, cx| ws.save_branch_prefix(cx))),
                        )],
                    cx,
                ))
            }
            None => body,
        },
        // One mode at a time, so a radio list; Auto's own settings follow under it.
        SettingsPage::Approvals => body.child(list(
            crate::pages::welcome::access::choices(
                ws,
                crate::pages::welcome::access::Place::Settings,
                cx,
            ),
            cx,
        )),
        SettingsPage::Memory => match ws.settings.clone() {
            Some(settings) => body.child(list(
                [
                    switch_line(
                        "Memory",
                        "What the agents remember between chats",
                        settings.memory.enabled,
                        CoreSwitch::Memory,
                        cx,
                    ),
                    size_line(
                        "Memory size",
                        "Characters kept; every request carries them",
                        settings.memory.max_chars,
                        true,
                        cx,
                    ),
                    switch_line(
                        "Work history",
                        "A summary of past work in each project",
                        settings.work_history.enabled,
                        CoreSwitch::WorkHistory,
                        cx,
                    ),
                    size_line(
                        "Work history size",
                        "Characters kept for each project",
                        settings.work_history.max_chars,
                        false,
                        cx,
                    ),
                ],
                cx,
            )),
            None => body,
        },
        SettingsPage::WebAccess => {
            let mut web = vec![web_line(ws, cx), web_global_line(ws, cx)];
            web.extend(web_address(ws, cx));
            body.child(list(web, cx))
        }
        SettingsPage::Limits => match ws.settings.clone() {
            Some(settings) => {
                let agents = settings.max_agents_at_work as u64;
                let timeout = u64::from(settings.model_timeout_seconds);
                let attempts = u64::from(settings.max_attempts);
                body.child(list(
                    [
                        line(
                            "Agents at work at once",
                            "Subagents that may run at the same time",
                            cx,
                        )
                        .child(stepper(
                            ws,
                            "agents",
                            agents,
                            (MIN_AGENTS_AT_WORK as u64, MAX_AGENTS_AT_WORK as u64),
                            Limit::Agents,
                            cx,
                        )),
                        line(
                            "Model timeout, seconds",
                            "How long a silent model call waits before it is given up on",
                            cx,
                        )
                        .child(stepper(
                            ws,
                            "timeout",
                            timeout,
                            (
                                u64::from(MIN_MODEL_TIMEOUT_SECONDS),
                                u64::from(MAX_MODEL_TIMEOUT_SECONDS),
                            ),
                            Limit::Timeout,
                            cx,
                        )),
                        line(
                            "Tries per call",
                            "Tries of one model call that wrote nothing, the first included",
                            cx,
                        )
                        .child(stepper(
                            ws,
                            "attempts",
                            attempts,
                            (u64::from(MIN_ATTEMPTS), u64::from(MAX_ATTEMPTS)),
                            Limit::Attempts,
                            cx,
                        )),
                    ],
                    cx,
                ))
            }
            None => body,
        },
        // Traces and the thread record are set in config.yml for now; the rows say where.
        SettingsPage::Advanced => {
            let body = match ws.settings.clone() {
                Some(settings) => body.child(group(
                    "Logging",
                    [switch_line(
                        "Log files",
                        "Written on this machine only. Off, no traces are sent either",
                        settings.logging,
                        CoreSwitch::Logging,
                        cx,
                    )],
                    cx,
                )),
                None => body,
            };
            body.child(group(
                "Telemetry",
                [line(
                    "Traces",
                    "Sent to an OpenTelemetry collector only when logging.traces in \
                     config.yml names one",
                    cx,
                )],
                cx,
            ))
            .child(group(
                "Thread record",
                [line(
                    "What a chat keeps",
                    "thread.record in config.yml: full keeps reasoning and tool calls, \
                     answer keeps the answer only",
                    cx,
                )],
                cx,
            ))
            .child(super::uninstall::danger_zone(cx))
        }
        SettingsPage::Models
        | SettingsPage::Voice
        | SettingsPage::Agents
        | SettingsPage::Skills
        | SettingsPage::Tools
        | SettingsPage::Mcp
        | SettingsPage::Appearance
        | SettingsPage::AboutMe
        | SettingsPage::Keyboard
        | SettingsPage::Updates
        | SettingsPage::Usage
        | SettingsPage::Secrets
        | SettingsPage::StoreSources
        | SettingsPage::Plugins => body,
    }
}

pub(super) fn llm(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_5()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(super::ai::section(
                    "Language models",
                    "What new chats start with. Each chat keeps its own model and effort; \
                     change them for one chat from its message box.",
                    cx,
                ))
                .child(list(
                    [
                        model_line(
                            "Model for new chats",
                            "",
                            super::default_model::picker(ws, cx),
                            cx,
                        ),
                        model_line(
                            "Effort",
                            "How hard the model thinks",
                            super::default_model::effort(ws, cx),
                            cx,
                        ),
                        context_line(ws, cx),
                        model_line(
                            "Use a model by name",
                            "For providers that don't list their models.",
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(div().flex_1().min_w_0().child(Input::new(&ws.model_input)))
                                .child(
                                    Button::new("model-use").outline().label("Use").on_click(
                                        cx.listener(|ws, _, _, cx| ws.use_typed_model(cx)),
                                    ),
                                ),
                            cx,
                        ),
                    ],
                    cx,
                )),
        )
        .child(super::tiers::render(ws, cx))
        .child(super::providers::render(ws, cx))
}

fn model_line(label: &str, hint: &str, control: Div, cx: &App) -> Div {
    let names = div()
        .flex_1()
        .flex_basis(px(140.))
        .min_w_0()
        .child(div().body().child(label.to_owned()));
    let names = if hint.is_empty() {
        names
    } else {
        names.child(
            div()
                .small()
                .text_color(cx.theme().muted_foreground)
                .child(hint.to_owned()),
        )
    };
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x_4()
        .gap_y_2()
        .px_4()
        .py_3()
        .child(names)
        .child(control.flex_1().flex_basis(px(260.)).min_w_0())
}

/// How much of the model's window a request may fill: the model's own, or a fixed size.
fn context_line(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let current = ws.status.context_policy.unwrap_or_default();
    let choices = std::iter::once(("Auto", ContextPolicy::Auto)).chain(
        ContextPreset::ALL
            .into_iter()
            .map(|preset| (preset.name(), ContextPolicy::Fixed(preset))),
    );
    let mut row = div().flex().flex_wrap().gap_1();
    for (label, policy) in choices {
        let button = Button::new(SharedString::from(format!("context-{label}")))
            .compact()
            .label(label)
            .on_click(cx.listener(move |ws, _, _, cx| ws.set_context_policy(policy, cx)));
        row = row.child(controls::choice(button, policy == current, cx));
    }
    let limit = match ws.status.input_limit {
        limit if limit % 1000 == 0 && limit < 1_000_000 => format!("{}k", limit / 1000),
        limit => widgets::short(limit),
    };
    let hint = format!("{limit} tokens per request");
    model_line("Context window", &hint, row, cx)
}

/// A size in characters as a few steps; one the config holds beside them shows as it is.
fn size_line(
    label: &'static str,
    hint: &str,
    current: usize,
    memory: bool,
    cx: &mut Context<Workspace>,
) -> Div {
    let mut sizes = vec![1000, 2000, 4000, 8000];
    if !sizes.contains(&current) {
        sizes.push(current);
        sizes.sort_unstable();
    }
    let mut row = div().flex().flex_row().gap_1();
    for size in sizes {
        let button = Button::new(SharedString::from(format!("{label}-{size}")))
            .compact()
            // Whole thousands read as 2k, not 2.0k.
            .label(match size % 1000 {
                0 => format!("{}k", size / 1000),
                _ => widgets::short(size as u64),
            })
            .on_click(cx.listener(move |ws, _, _, cx| ws.set_chars(memory, size, cx)));
        row = row.child(controls::choice(button, size == current, cx));
    }
    line(label, hint, cx).child(row)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Limit {
    Agents,
    Timeout,
    Attempts,
}

/// A limit's number with a minus and a plus, kept inside its bounds.
fn stepper(
    ws: &Workspace,
    id: &'static str,
    value: u64,
    (min, max): (u64, u64),
    limit: Limit,
    cx: &mut Context<Workspace>,
) -> Div {
    let less =
        cx.listener(move |ws, _, _, cx| ws.set_limit(limit, value.saturating_sub(1).max(min), cx));
    let more = cx.listener(move |ws, _, _, cx| ws.set_limit(limit, (value + 1).min(max), cx));
    let middle = if ws.limit_edit.limit == Some((limit, (min, max))) {
        div()
            .w(px(64.))
            // Escape leaves the number as it was; the input itself only lets it pass.
            .capture_key_down(cx.listener(|ws, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    ws.limit_edit.limit = None;
                    cx.notify();
                }
            }))
            .child(Input::new(&ws.limit_edit.input).appearance(false))
            .into_any_element()
    } else {
        div()
            .id(SharedString::from(format!("{id}-value")))
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .cursor_text()
            .child(value.to_string())
            .on_click(cx.listener(move |ws, _, window, cx| {
                ws.limit_edit.limit = Some((limit, (min, max)));
                ws.limit_edit.input.update(cx, |input, cx| {
                    input.set_value(value.to_string(), window, cx);
                    input.focus(window, cx);
                });
                cx.notify();
            }))
            .into_any_element()
    };
    controls::stepper(id, value, (min, max), middle, less, more, cx)
}

/// The limit whose number is being typed, with its bounds, and the box it is typed in.
pub struct LimitEdit {
    pub limit: Option<(Limit, (u64, u64))>,
    pub input: Entity<InputState>,
}

impl LimitEdit {
    pub fn new(window: &mut Window, cx: &mut App) -> Self {
        Self {
            limit: None,
            input: cx.new(|cx| InputState::new(window, cx)),
        }
    }
}

/// The typed number held to the bounds the minus and plus keep; none for what is not a
/// number.
fn typed_limit(text: &str, (min, max): (u64, u64)) -> Option<u64> {
    text.trim()
        .parse::<u64>()
        .ok()
        .map(|value| value.clamp(min, max))
}

/// The switch that serves this core to browsers on this machine, with its port.
fn web_line(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    line(
        "Serve the chats",
        "Opens the chats in a browser on this machine, beside this window",
        cx,
    )
    .child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(
                div()
                    .meta()
                    .text_color(cx.theme().muted_foreground)
                    .child("Port"),
            )
            .child(div().w(px(84.)).child(Input::new(&ws.web_port))),
    )
    .child(
        Switch::new("web-access")
            .checked(ws.web.is_some())
            .disabled(ws.web_busy)
            .on_click(cx.listener(|ws, on: &bool, _, cx| ws.set_web(*on, cx))),
    )
}

/// Whether the server listens for other devices too. Set before it starts; the hint
/// says what that opens, since nothing on the wire is encrypted.
fn web_global_line(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let hint = match ws.web_global {
        true => {
            "Anyone on your network who holds the address can use your agents and files; \
             the traffic is not encrypted"
        }
        false => "Off: only this machine. On: phones and computers on your network too",
    };
    line("Other devices", hint, cx).child(
        Switch::new("web-global")
            .checked(ws.web_global)
            .disabled(ws.web_busy || ws.web.is_some())
            .tooltip("Stop web access to change this")
            .on_click(cx.listener(|ws, on: &bool, _, cx| {
                ws.web_global = *on;
                cx.notify();
            })),
    )
}

/// While the server runs: the address to open once, with the token of this run in it.
/// It takes the row's whole width under its name, so a long token never pushes the
/// buttons out of the card.
fn web_address(ws: &Workspace, cx: &mut Context<Workspace>) -> Option<Div> {
    let url = ws.web.as_ref()?.sign_in_url();
    let opened = url.clone();
    let muted = cx.theme().muted_foreground;
    Some(
        div()
            .flex()
            .flex_col()
            .gap_2p5()
            .px_4()
            .py_3()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(div().body().child("Address"))
                    .child(div().small().text_color(muted).child(
                        "Open it once; the part after # signs in this browser for this run",
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().min_w_0().child(controls::copy_field(
                        "web-copy",
                        url.into(),
                        cx,
                    )))
                    .child(
                        Button::new("web-open")
                            .outline()
                            .icon(IconName::ExternalLink)
                            .label("Open")
                            .tooltip("Open it in the default browser")
                            .on_click(cx.listener(move |_, _, _, cx| cx.open_url(&opened))),
                    ),
            ),
    )
}

fn switch_line(
    label: &'static str,
    hint: &str,
    on: bool,
    switch: CoreSwitch,
    cx: &mut Context<Workspace>,
) -> Div {
    line(label, hint, cx).child(
        Switch::new(label)
            .checked(on)
            .on_click(cx.listener(move |ws, on: &bool, _, cx| ws.switch(switch.clone(), *on, cx))),
    )
}

impl Workspace {
    /// Starts or stops the web server of this core. It listens on this machine only
    /// unless the user opened it to other devices.
    fn set_web(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.web_busy {
            return;
        }
        let typed = self.web_port.read(cx).value().trim().to_owned();
        let port = match typed.as_str() {
            "" => dusk_server::DEFAULT_PORT,
            text => match text.parse::<u16>() {
                Ok(port) if port > 0 => port,
                _ => {
                    self.fail(anyhow::anyhow!("{text:?} is not a port number"), cx);
                    return;
                }
            },
        };
        self.web_busy = true;
        let address = match self.web_global {
            true => [0, 0, 0, 0],
            false => [127, 0, 0, 1],
        };
        if on {
            self.core.call_hub(
                cx,
                move |hub| async move {
                    let config = dusk_server::Config {
                        bind: (address, port).into(),
                        ..dusk_server::Config::default()
                    };
                    dusk_server::start(hub, config).await
                },
                |ws, result, cx| {
                    ws.web_busy = false;
                    match result {
                        Ok(server) => ws.web = Some(server),
                        Err(error) => ws.fail(error, cx),
                    }
                    cx.notify();
                },
            );
        } else if let Some(server) = self.web.take() {
            self.core.call_hub(
                cx,
                |_| async move {
                    server.stop().await;
                    anyhow::Ok(())
                },
                |ws, _, cx| {
                    ws.web_busy = false;
                    cx.notify();
                },
            );
        } else {
            self.web_busy = false;
        }
    }

    pub fn next_mode(&mut self, cx: &mut Context<Self>) {
        self.core.call(
            cx,
            |client| async move { client.settings().next_mode().await },
            |ws, result, cx| {
                if let Err(error) = result {
                    ws.fail(error, cx);
                }
            },
        );
    }

    fn set_context_policy(&mut self, policy: ContextPolicy, cx: &mut Context<Self>) {
        self.core.call(
            cx,
            move |client| async move { client.settings().context_policy(policy).await },
            move |ws, result, cx| match result {
                // The core answers with the limit the policy gives; the ring shows it.
                Ok(limit) => {
                    ws.status.context_policy = Some(policy);
                    ws.status.input_limit = limit;
                    cx.notify();
                }
                Err(error) => ws.fail(error, cx),
            },
        );
    }

    fn set_chars(&mut self, memory: bool, chars: usize, cx: &mut Context<Self>) {
        self.core.call(
            cx,
            move |client| async move {
                match memory {
                    true => client.settings().memory_chars(chars).await,
                    false => client
                        .settings()
                        .work_history_chars(chars)
                        .await
                        .map(|_| ()),
                }
            },
            |ws, result, cx| match result {
                Ok(()) => ws.load_settings(cx),
                Err(error) => ws.fail(error, cx),
            },
        );
    }

    /// Enter or leaving the box sets the typed number; text that is no number changes
    /// nothing.
    pub fn commit_limit(&mut self, cx: &mut Context<Self>) {
        let Some((limit, bounds)) = self.limit_edit.limit.take() else {
            return;
        };
        cx.notify();
        if let Some(value) = typed_limit(self.limit_edit.input.read(cx).value().as_ref(), bounds) {
            self.set_limit(limit, value, cx);
        }
    }

    fn set_limit(&mut self, limit: Limit, value: u64, cx: &mut Context<Self>) {
        self.core.call(
            cx,
            move |client| async move {
                match limit {
                    Limit::Agents => client.settings().max_agents_at_work(value as usize).await,
                    Limit::Timeout => client.settings().model_timeout(value as u32).await,
                    Limit::Attempts => client.settings().max_attempts(value as u32).await,
                }
            },
            |ws, result, cx| match result {
                Ok(()) => ws.load_settings(cx),
                Err(error) => ws.fail(error, cx),
            },
        );
    }

    pub fn save_branch_prefix(&mut self, cx: &mut Context<Self>) {
        let prefix = self.branch_input.read(cx).value().trim().to_owned();
        self.core.call(
            cx,
            move |client| async move { client.settings().branch_prefix(&prefix).await },
            |ws, result, cx| match result {
                Ok(()) => ws.load_settings(cx),
                Err(error) => ws.fail(error, cx),
            },
        );
    }

    /// A model the provider does not list, typed as provider/model.
    pub fn use_typed_model(&mut self, cx: &mut Context<Self>) {
        let name = self.model_input.read(cx).value().trim().to_owned();
        if name
            .split_once('/')
            .is_none_or(|(p, m)| p.is_empty() || m.is_empty())
        {
            self.fail(anyhow::anyhow!("write the model as provider/model"), cx);
            return;
        }
        self.choose_model(name, cx);
    }
}
