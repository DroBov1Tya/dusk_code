//! What the core lets the user change, page by page: the model, the chat, approvals,
//! web access, limits, memory and the advanced switches.

pub(super) mod advanced;
pub mod arbiter;
pub mod compaction;
pub mod default_model;
pub(super) mod economy;
pub(super) mod limits;
mod sound;
pub mod tiers;

use crate::ui::Reported;
use dusk_protocol::{
    client::Switch as CoreSwitch,
    config::{ContextPolicy, ContextPreset, SettingRow},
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

use super::{SettingsPage, list, loading, marks, setting, setting_hinted};
use crate::{
    ui::{
        Type, controls,
        controls::{Fit, Height},
        widgets,
    },
    workspace::Workspace,
};

pub fn render(ws: &mut Workspace, page: SettingsPage, cx: &mut Context<Workspace>) -> Div {
    let body = div().flex().flex_col().gap_6();
    match page {
        SettingsPage::Chat => {
            let compaction = ws.settings.clone().map(|settings| {
                let economy = super::economy::render(ws, &settings, cx);
                (super::compaction::render(ws, &settings, cx), economy)
            });
            let body = body.child(list(
                [setting(ws, SettingRow::Mode, cx).child(
                    div()
                        .relative()
                        .child(
                            Button::new("settings-mode")
                                .fit(Height::Form)
                                .outline()
                                .label(ws.status.mode.to_lowercase())
                                .dropdown_caret(true)
                                .tooltip("Pick a mode")
                                .on_press(
                                    "settings.mode",
                                    cx.listener(|ws, _, _, cx| {
                                        ws.toggle_picker(crate::workspace::Picker::Mode, cx)
                                    }),
                                ),
                        )
                        .children(
                            matches!(ws.picker, Some(crate::workspace::Picker::Mode)).then(|| {
                                widgets::on_top(widgets::appear(
                                    "settings-mode-open",
                                    crate::pages::chat::mode_menu::render(ws, true, cx),
                                ))
                            }),
                        ),
                )],
                cx,
            ));
            match compaction {
                Some(((rows, warning), economy)) => body
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(list(rows, cx))
                            .children(warning),
                    )
                    .child(economy),
                None => body.child(loading(cx)),
            }
        }
        // The switches are part of the status, which the core sends again when they change.
        SettingsPage::Notifications => {
            let (notifications, sound) = (ws.status.notifications, ws.status.sound_notifications);
            body.child(list(
                [
                    switch_line(
                        ws,
                        SettingRow::Notifications,
                        notifications,
                        CoreSwitch::Notifications,
                        cx,
                    ),
                    switch_line(
                        ws,
                        SettingRow::Sound,
                        sound,
                        CoreSwitch::SoundNotifications,
                        cx,
                    ),
                    sound::line(ws, cx),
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
                    [setting_hinted(ws, SettingRow::BranchPrefix, &current, cx)
                        .child(
                            div()
                                .w(px(200.))
                                .child(Input::new(&ws.branch_input).fit(Height::Form)),
                        )
                        .child(
                            Button::new("branch-prefix-save")
                                .fit(Height::Form)
                                .outline()
                                .label("Save")
                                .on_press(
                                    "settings.branch_prefix_save",
                                    cx.listener(|ws, _, _, cx| ws.save_branch_prefix(cx)),
                                ),
                        )],
                    cx,
                ))
            }
            None => body.child(loading(cx)),
        },
        // One mode at a time, so a radio list; Auto's own settings follow under it.
        SettingsPage::Approvals => {
            let choices = list(
                crate::pages::welcome::access::choices(
                    ws,
                    crate::pages::welcome::access::Place::Settings,
                    cx,
                ),
                cx,
            );
            body.child(marks::mark(ws, SettingRow::Approvals, choices, cx))
        }
        SettingsPage::Memory => match ws.settings.clone() {
            Some(settings) => body.child(list(
                [
                    switch_line(
                        ws,
                        SettingRow::Memory,
                        settings.memory.enabled,
                        CoreSwitch::Memory,
                        cx,
                    ),
                    size_line(
                        ws,
                        SettingRow::MemorySize,
                        settings.memory.max_chars,
                        (true, settings.memory.enabled),
                        cx,
                    ),
                    switch_line(
                        ws,
                        SettingRow::WorkHistory,
                        settings.work_history.enabled,
                        CoreSwitch::WorkHistory,
                        cx,
                    ),
                    size_line(
                        ws,
                        SettingRow::WorkHistorySize,
                        settings.work_history.max_chars,
                        (false, settings.work_history.enabled),
                        cx,
                    ),
                    switch_line(
                        ws,
                        SettingRow::SkillNudges,
                        settings.skill_nudges,
                        CoreSwitch::SkillNudges,
                        cx,
                    ),
                ],
                cx,
            )),
            None => body.child(loading(cx)),
        },
        SettingsPage::WebAccess => {
            let mut web = vec![web_line(ws, cx), web_global_line(ws, cx)];
            web.extend(web_address(ws, cx));
            body.child(list(web, cx))
        }
        SettingsPage::Limits => match ws.settings.clone() {
            Some(settings) => body.children(super::limits::groups(ws, &settings, cx)),
            None => body.child(loading(cx)),
        },
        SettingsPage::Advanced => {
            let body = match ws.settings.clone() {
                Some(settings) => body.children(super::advanced::groups(ws, &settings, cx)),
                None => body.child(loading(cx)),
            };
            body.child(super::uninstall::danger_zone(cx))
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
        | SettingsPage::Permissions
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
                            ws,
                            SettingRow::Model,
                            "",
                            super::default_model::picker(ws, cx),
                            cx,
                        ),
                        model_line(
                            ws,
                            SettingRow::Effort,
                            SettingRow::Effort.hint(),
                            super::default_model::effort(ws, cx),
                            cx,
                        ),
                        context_line(ws, cx),
                        model_line(
                            ws,
                            SettingRow::ModelByName,
                            SettingRow::ModelByName.hint(),
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div().flex_1().min_w_0().child(
                                                Input::new(&ws.model_input).fit(Height::Form),
                                            ),
                                        )
                                        .child(
                                            Button::new("model-use")
                                                .fit(Height::Form)
                                                .outline()
                                                .label("Use")
                                                .on_press(
                                                    "settings.model_use",
                                                    cx.listener(|ws, _, _, cx| {
                                                        ws.use_typed_model(cx)
                                                    }),
                                                ),
                                        ),
                                )
                                .children(widgets::reserved_name(
                                    ws.typed_reserved(ws.model_input.read(cx).value().trim()),
                                    cx,
                                )),
                            cx,
                        ),
                    ],
                    cx,
                )),
        )
        .child(super::tiers::render(ws, cx))
        .child(super::providers::render(ws, cx))
}

fn model_line(
    ws: &Workspace,
    row: SettingRow,
    hint: &str,
    control: Div,
    cx: &mut Context<Workspace>,
) -> Div {
    let names = marks::names(ws, row, hint, cx)
        .flex_1()
        .flex_basis(px(140.));
    let line = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x_4()
        .gap_y_2()
        .px_4()
        .py_3()
        .child(names)
        .children(marks::reset(ws, row, cx))
        .child(control.flex_1().flex_basis(px(260.)).min_w_0());
    marks::mark(ws, row, line, cx)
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
            .on_press(
                "settings.context_policy",
                cx.listener(move |ws, _, _, cx| ws.set_context_policy(policy, cx)),
            );
        row = row.child(controls::choice(button, policy == current, cx));
    }
    let limit = match ws.status.input_limit {
        limit if limit % 1000 == 0 && limit < 1_000_000 => format!("{}k", limit / 1000),
        limit => widgets::short(limit),
    };
    let hint = format!("{limit} tokens per request");
    model_line(ws, SettingRow::ContextWindow, &hint, row, cx)
}

/// A size in characters as a few steps; one the config holds beside them shows as it is.
/// Off while its feature is off, since the size then means nothing.
fn size_line(
    ws: &Workspace,
    row: SettingRow,
    current: usize,
    (memory, enabled): (bool, bool),
    cx: &mut Context<Workspace>,
) -> Div {
    let mut sizes = vec![1000, 2000, 4000, 8000];
    if !sizes.contains(&current) {
        sizes.push(current);
        sizes.sort_unstable();
    }
    let mut choices = div().flex().flex_row().gap_1();
    for size in sizes {
        let button = Button::new(SharedString::from(format!("{row:?}-{size}")))
            .compact()
            // Whole thousands read as 2k, not 2.0k.
            .label(match size % 1000 {
                0 => format!("{}k", size / 1000),
                _ => widgets::short(size as u64),
            })
            .on_press(
                "settings.memory_chars",
                cx.listener(move |ws, _, _, cx| ws.set_chars(memory, size, cx)),
            );
        choices = choices.child(controls::choice(button, size == current, cx).disabled(!enabled));
    }
    let hint = match enabled {
        true => row.hint().to_owned(),
        false => format!("{}. Switch it on to change the size", row.hint()),
    };
    setting_hinted(ws, row, &hint, cx).child(choices)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Limit {
    Agents,
    Timeout,
    Attempts,
    TeamAtOnce,
    PlanText,
    /// Kept in seconds, shown and typed in minutes.
    ResumeMinutes,
    IdleMinutes,
    DropKeepTurns,
}

impl Limit {
    /// What the limit is called where a typed number is refused.
    fn name(self) -> &'static str {
        match self {
            Self::Agents => "Agents at work at once",
            Self::Timeout => "The model timeout",
            Self::Attempts => "Tries per call",
            Self::TeamAtOnce => "Team members at once",
            Self::PlanText => "The plan text limit",
            Self::ResumeMinutes => "Resume within",
            Self::IdleMinutes => "The mist",
            Self::DropKeepTurns => "Turns kept whole",
        }
    }

    /// The number saved now, for a limit of the Limits page, whose changes wait for
    /// Apply; `None` for one saved at once, or before the settings have come.
    fn saved(self, settings: Option<&dusk_protocol::config::Settings>) -> Option<u64> {
        let settings = settings?;
        Some(match self {
            Self::Agents => settings.max_agents_at_work as u64,
            Self::Timeout => settings.model_timeout_seconds.into(),
            Self::Attempts => settings.max_attempts.into(),
            Self::TeamAtOnce => settings.team_at_once.into(),
            Self::PlanText => settings.plan_text_chars.into(),
            Self::ResumeMinutes => (settings.resume_within_seconds / 60).into(),
            Self::IdleMinutes | Self::DropKeepTurns => return None,
        })
    }

    /// What the minus and the plus change the number by.
    fn step(self) -> u64 {
        match self {
            Self::PlanText => 1_000,
            _ => 1,
        }
    }
}

/// A limit's number with a minus and a plus, kept inside its bounds.
pub(super) fn stepper(
    ws: &Workspace,
    id: &'static str,
    value: u64,
    (min, max): (u64, u64),
    limit: Limit,
    cx: &mut Context<Workspace>,
) -> Div {
    let step = limit.step();
    // A limit of the Limits page shows the number waiting for Apply.
    let value = ws.limit_edit.pending_limit(limit).unwrap_or(value);
    let less = cx.listener(move |ws, _, _, cx| {
        crate::ui::reported::report("settings.limit_less", cx);
        ws.edit_limit(limit, value.saturating_sub(step).max(min), cx)
    });
    let more = cx.listener(move |ws, _, _, cx| {
        crate::ui::reported::report("settings.limit_more", cx);
        ws.edit_limit(limit, (value + step).min(max), cx)
    });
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
            .child(
                Input::new(&ws.limit_edit.input)
                    .fit(Height::Form)
                    .appearance(false),
            )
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
            .on_press(
                "settings.limit_type",
                cx.listener(move |ws, _, window, cx| {
                    ws.limit_edit.limit = Some((limit, (min, max)));
                    ws.limit_edit.input.update(cx, |input, cx| {
                        input.set_value(value.to_string(), window, cx);
                        input.focus(window, cx);
                    });
                    cx.notify();
                }),
            )
            .into_any_element()
    };
    controls::stepper(id, value, (min, max), middle, less, more, cx)
}

/// The limit whose number is being typed, with its bounds, and the box it is typed in;
/// and the changes on the Limits page that wait for Apply.
pub struct LimitEdit {
    pub limit: Option<(Limit, (u64, u64))>,
    pub input: Entity<InputState>,
    pub(super) pending: super::limits::Pending,
}

impl LimitEdit {
    pub fn new(window: &mut Window, cx: &mut App) -> Self {
        Self {
            limit: None,
            input: cx.new(|cx| InputState::new(window, cx)),
            pending: Default::default(),
        }
    }
}

/// Saves one limit through the core.
pub(super) async fn save_limit(
    client: &dusk_core::client::Client,
    limit: Limit,
    value: u64,
) -> anyhow::Result<()> {
    let settings = client.settings();
    match limit {
        Limit::Agents => settings.max_agents_at_work(value as usize).await,
        Limit::Timeout => settings.model_timeout(value as u32).await,
        Limit::Attempts => settings.max_attempts(value as u32).await,
        Limit::TeamAtOnce => settings.team_at_once(value as u32).await.map(drop),
        Limit::PlanText => settings.plan_text_chars(value as u32).await.map(drop),
        Limit::ResumeMinutes => settings
            .resume_within_seconds(value as u32 * 60)
            .await
            .map(drop),
        Limit::DropKeepTurns => settings.drop_keep_turns(value as u32).await.map(drop),
        // The status carries the minutes back.
        Limit::IdleMinutes => settings.idle_screen_minutes(value as u32).await.map(drop),
    }
}

/// The typed number, or why it is refused: it is no whole number, or it is outside the
/// bounds the minus and plus keep.
fn typed_limit(text: &str, (min, max): (u64, u64), name: &str) -> Result<u64, String> {
    let text = text.trim();
    let value = text
        .parse::<u64>()
        .map_err(|_| format!("{text:?} is not a whole number; {name} takes {min} to {max}"))?;
    match (min..=max).contains(&value) {
        true => Ok(value),
        false => Err(format!("{name} takes {min} to {max}, not {value}")),
    }
}

/// The switch that serves this core to browsers on this machine, with its port.
fn web_line(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    setting(ws, SettingRow::ServeChats, cx)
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
                .child(
                    div()
                        .w(px(84.))
                        .child(Input::new(&ws.web_port).fit(Height::Form)),
                ),
        )
        .child(
            Switch::new("web-access")
                .checked(ws.web.is_some())
                .disabled(ws.web_busy)
                .on_click(cx.listener(|ws, on: &bool, _, cx| {
                    crate::ui::reported::report("settings.web_access", cx);
                    ws.set_web(*on, cx)
                })),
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
        false => SettingRow::OtherDevices.hint(),
    };
    setting_hinted(ws, SettingRow::OtherDevices, hint, cx).child(
        Switch::new("web-global")
            .checked(ws.web_global)
            .disabled(ws.web_busy || ws.web.is_some())
            .tooltip("Stop web access to change this")
            .on_click(cx.listener(|ws, on: &bool, _, cx| {
                crate::ui::reported::report("settings.web_other_devices", cx);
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
                        "settings.copy_web_address",
                        url.into(),
                        cx,
                    )))
                    .child(
                        Button::new("web-open")
                            .fit(Height::Form)
                            .outline()
                            .icon(IconName::ExternalLink)
                            .label("Open")
                            .tooltip("Open it in the default browser")
                            .on_press(
                                "settings.web_open",
                                cx.listener(move |_, _, _, cx| cx.open_url(&opened)),
                            ),
                    ),
            ),
    )
}

pub(super) fn switch_line(
    ws: &Workspace,
    row: SettingRow,
    on: bool,
    switch: CoreSwitch,
    cx: &mut Context<Workspace>,
) -> Div {
    setting(ws, row, cx).child(Switch::new(row.label()).checked(on).on_click(cx.listener(
        move |ws, on: &bool, _, cx| {
            crate::ui::reported::report("settings.switch", cx);
            ws.switch(switch.clone(), *on, cx)
        },
    )))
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

    /// The choice shows as made at once; the core answers with the limit it gives, which
    /// the hint and the ring show, or with a refusal that puts the one before back.
    fn set_context_policy(&mut self, policy: ContextPolicy, cx: &mut Context<Self>) {
        let before = self.status.context_policy.replace(policy);
        cx.notify();
        self.core.call(
            cx,
            move |client| async move { client.settings().context_policy(policy).await },
            move |ws, result, cx| match result {
                Ok(limit) => {
                    ws.status.input_limit = limit;
                    cx.notify();
                }
                Err(error) => {
                    if ws.status.context_policy == Some(policy) {
                        ws.status.context_policy = before;
                    }
                    ws.fail(error, cx);
                    cx.notify();
                }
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

    /// Enter or leaving the box sets the typed number; one outside the bounds, or text
    /// that is no number, changes nothing and says why.
    pub fn commit_limit(&mut self, cx: &mut Context<Self>) {
        let Some((limit, bounds)) = self.limit_edit.limit.take() else {
            return;
        };
        cx.notify();
        let typed = self.limit_edit.input.read(cx).value();
        match typed_limit(typed.as_ref(), bounds, limit.name()) {
            Ok(value) => self.edit_limit(limit, value, cx),
            Err(reason) => self.fail(anyhow::anyhow!(reason), cx),
        }
    }

    /// A limit of the Limits page waits for Apply; any other is saved at once.
    fn edit_limit(&mut self, limit: Limit, value: u64, cx: &mut Context<Self>) {
        match limit.saved(self.settings.as_ref()) {
            Some(saved) => {
                self.limit_edit.pending.set_limit(limit, value, saved);
                cx.notify();
            }
            None => self.set_limit(limit, value, cx),
        }
    }

    fn set_limit(&mut self, limit: Limit, value: u64, cx: &mut Context<Self>) {
        self.core.call(
            cx,
            move |client| async move { save_limit(&client, limit, value).await },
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
        if self.typed_reserved(&name) {
            self.fail(
                anyhow::anyhow!(dusk_protocol::config::RESERVED_NAME_WARNING),
                cx,
            );
            return;
        }
        self.choose_model(name, cx);
    }
}
