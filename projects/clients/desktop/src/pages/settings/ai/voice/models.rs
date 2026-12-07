//! The models that run on this machine: what each is, where it stands, and the buttons that
//! install it, use it or take it away. The core does the work; this page asks and shows.

use crate::ui::Reported;
use std::time::Duration;

use dusk_protocol::config::{LocalState, SpeechKind, VoiceModel, VoiceModels};
use gpui_kit::{
    component::{
        ActiveTheme, Disableable,
        button::{Button, ButtonVariants},
    },
    prelude::FluentBuilder,
    *,
};

use crate::{
    pages::settings::providers::Check,
    ui::{
        Type,
        controls::{Fit, Height},
        widgets,
    },
    workspace::Workspace,
};

/// How often the core is asked while something installs.
const POLL: Duration = Duration::from_millis(1500);

const UV_PAGE: &str = "https://docs.astral.sh/uv/getting-started/installation/";

pub fn render(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let mut column = div().flex().flex_col().gap_3().child(super::super::section(
        "Local speech models",
        "Install and run a model on this machine to keep speech processing local.",
        cx,
    ));
    let Some(listed) = &ws.voice_models else {
        return column.child(crate::ui::loading("Looking for local speech models...", cx));
    };
    if !listed.uv_found {
        column = column.child(need_uv(cx));
    }
    for model in &listed.models {
        column = column.child(model_card(model, listed.uv_found, cx));
    }
    column
}

/// Says that `uv` is needed, and that everything after it is automatic.
fn need_uv(cx: &mut Context<Workspace>) -> Div {
    let (warning, muted) = (cx.theme().warning, cx.theme().muted_foreground);
    widgets::card(cx).border_color(warning.opacity(0.5)).child(
        div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .flex_basis(px(220.))
                    .min_w_0()
                    .child(
                        div()
                            .body()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Install uv to use local models"),
                    )
                    .child(
                        div()
                            .small()
                            .text_color(muted)
                            .child("uv installs Python and the packages these models need."),
                    ),
            )
            .child(
                Button::new("voice-uv-page")
                    .fit(Height::Form)
                    .outline()
                    .label("How to install uv")
                    .on_press(
                        "settings.voice_uv_page",
                        cx.listener(|_, _, _, cx| cx.open_url(UV_PAGE)),
                    ),
            ),
    )
}

fn model_card(model: &VoiceModel, uv_found: bool, cx: &mut Context<Workspace>) -> Div {
    let muted = cx.theme().muted_foreground;
    let way = match model.kind {
        SpeechKind::Recognition => "recognition",
        SpeechKind::Synthesis => "synthesis",
    };
    let id = model.id.clone();
    let installing = matches!(model.state, LocalState::Installing(_));
    let present = matches!(model.state, LocalState::Installed | LocalState::Running);
    let button = |label: &'static str, suffix: &str| {
        Button::new(SharedString::from(format!("voice-{suffix}-{}", model.id)))
            .fit(Height::Form)
            .label(label)
    };
    let mut actions = div().flex().flex_row().items_center().gap_2();
    match &model.state {
        LocalState::NotInstalled | LocalState::Failed(_) => {
            let label = if matches!(model.state, LocalState::Failed(_)) {
                "Try again"
            } else {
                "Install"
            };
            let id = id.clone();
            actions = actions.child(
                button(label, "install")
                    .primary()
                    .disabled(!uv_found)
                    .tooltip(format!("Downloads {}", model.size))
                    .on_press(
                        "settings.voice_model_install",
                        cx.listener(move |ws, _, _, cx| ws.install_voice_model(&id, cx)),
                    ),
            );
        }
        LocalState::Installed | LocalState::Running if model.in_use => {
            actions = actions.child(div().small().text_color(muted).child("In use"));
        }
        LocalState::Installed | LocalState::Running => {
            let id = id.clone();
            actions = actions.child(button("Use", "use").primary().on_press(
                "settings.voice_model_use",
                cx.listener(move |ws, _, _, cx| ws.install_voice_model(&id, cx)),
            ));
        }
        LocalState::Installing(_) => {
            let id = id.clone();
            actions = actions.child(
                button("Cancel", "cancel")
                    .outline()
                    .tooltip("Stop the install and delete what it made")
                    .on_press(
                        "settings.voice_model_cancel",
                        cx.listener(move |ws, _, _, cx| ws.cancel_voice_model(&id, cx)),
                    ),
            );
        }
    }
    let remove = id.clone();
    actions = actions.when(
        present || matches!(model.state, LocalState::Failed(_)),
        |row| {
            row.child(
                button("Remove", "remove")
                    .ghost()
                    .tooltip("Delete the model and what it downloaded")
                    .on_press(
                        "settings.voice_model_remove",
                        cx.listener(move |ws, _, _, cx| ws.remove_voice_model(&remove, cx)),
                    ),
            )
        },
    );
    widgets::card(cx)
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .flex_wrap()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex_wrap()
                        .flex()
                        .flex_row()
                        .items_baseline()
                        .gap_2()
                        .child(
                            div()
                                .body()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(model.title.clone()),
                        )
                        .child(div().meta().text_color(muted).child(way)),
                )
                .child(actions),
        )
        .child(div().small().text_color(muted).child(format!(
            "{} \u{00B7} {} \u{00B7} {}",
            model.about, model.size, model.languages
        )))
        .children(state_line(&model.state, installing, cx))
}

fn state_line(state: &LocalState, installing: bool, cx: &App) -> Option<Div> {
    match state {
        LocalState::NotInstalled => None,
        LocalState::Installing(stage) => Some(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(crate::ui::spinner(cx))
                .child(
                    div()
                        .small()
                        .text_color(cx.theme().warning)
                        .child(format!("{stage}...")),
                ),
        ),
        LocalState::Installed => Some(
            div()
                .small()
                .text_color(cx.theme().muted_foreground)
                .child("Installed, not running"),
        ),
        LocalState::Running => Some(Check::Done(Ok("running".into())).line("It is", cx)),
        LocalState::Failed(why) => {
            debug_assert!(!installing);
            Some(Check::said(why.clone()).line("", cx))
        }
    }
}

impl Workspace {
    /// Asks the core where the models are, and again while one installs.
    pub fn load_voice_models(&mut self, cx: &mut Context<Self>) {
        self.core.call(
            cx,
            |client| async move { client.voice_models().await },
            |ws, result, cx| match result {
                Ok(listed) => ws.take_voice_models(listed, cx),
                Err(error) => ws.fail(error, cx),
            },
        );
    }

    fn take_voice_models(&mut self, listed: VoiceModels, cx: &mut Context<Self>) {
        let busy = |models: &VoiceModels| {
            models
                .models
                .iter()
                .any(|model| matches!(model.state, LocalState::Installing(_)))
        };
        let was_busy = self.voice_models.as_ref().is_some_and(busy);
        let now_busy = busy(&listed);
        self.voice_models = Some(listed);
        if was_busy && !now_busy {
            // An install ended: the core pointed the speech at it, so the boxes follow.
            self.load_voice(cx);
        }
        if now_busy && !self.voice_polling {
            self.voice_polling = true;
            cx.spawn(async move |ws, cx| {
                cx.background_executor().timer(POLL).await;
                let _ = ws.update(cx, |ws, cx| {
                    ws.voice_polling = false;
                    ws.load_voice_models(cx);
                });
            })
            .detach();
        }
        cx.notify();
    }

    fn install_voice_model(&mut self, id: &str, cx: &mut Context<Self>) {
        let id = id.to_owned();
        self.core.call(
            cx,
            move |client| async move { client.install_voice_model(&id).await },
            |ws, result, cx| {
                if let Err(error) = result {
                    ws.fail(error, cx);
                }
                ws.load_voice_models(cx);
            },
        );
    }

    fn cancel_voice_model(&mut self, id: &str, cx: &mut Context<Self>) {
        let id = id.to_owned();
        self.core.call(
            cx,
            move |client| async move { client.cancel_voice_model(&id).await },
            |ws, result, cx| {
                if let Err(error) = result {
                    ws.fail(error, cx);
                }
                ws.load_voice_models(cx);
            },
        );
    }

    fn remove_voice_model(&mut self, id: &str, cx: &mut Context<Self>) {
        let id = id.to_owned();
        self.core.call(
            cx,
            move |client| async move { client.remove_voice_model(&id).await },
            |ws, result, cx| {
                if let Err(error) = result {
                    ws.fail(error, cx);
                }
                ws.load_voice_models(cx);
                ws.load_voice(cx);
            },
        );
    }
}
