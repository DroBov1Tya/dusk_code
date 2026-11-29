//! Settings > Advanced: logs, traces and what a chat records, in titled groups.

use dusk_protocol::{client::Switch as CoreSwitch, config::Settings};
use gpui_kit::{
    component::{button::Button, input::Input},
    *,
};

use super::behavior::switch_line;
use super::{group, line};
use crate::workspace::Workspace;

pub(super) fn groups(ws: &Workspace, settings: &Settings, cx: &mut Context<Workspace>) -> [Div; 3] {
    let logging = group(
        "Logging",
        [switch_line(
            "Log files",
            "Written on this machine only. Off, no traces are sent either",
            settings.logging,
            CoreSwitch::Logging,
            cx,
        )],
        cx,
    );
    let sent = match &settings.traces_endpoint {
        Some(endpoint) => format!("Now: {endpoint}. Used from the next start"),
        None => "An OpenTelemetry collector to send traces to; none now".to_owned(),
    };
    let telemetry = group(
        "Telemetry",
        [line("Traces", &sent, cx)
            .child(div().w(px(240.)).child(Input::new(&ws.traces_input)))
            .child(
                Button::new("traces-save")
                    .outline()
                    .label("Save")
                    .tooltip("Empty stops sending traces")
                    .on_click(cx.listener(|ws, _, _, cx| ws.save_traces(cx))),
            )],
        cx,
    );
    let record = group(
        "Thread record",
        [
            switch_line(
                "Keep reasoning",
                "Chats keep the model's reasoning and tool calls. Off, only its answers",
                settings.record_reasoning,
                CoreSwitch::RecordReasoning,
                cx,
            ),
            switch_line(
                "Record file changes",
                "Files a command changes are noted with their diffs, for the changes list",
                settings.record_changes,
                CoreSwitch::RecordChanges,
                cx,
            ),
        ],
        cx,
    );
    [logging, telemetry, record]
}

impl Workspace {
    /// Saves the collector typed in the box; empty stops sending traces.
    pub fn save_traces(&mut self, cx: &mut Context<Self>) {
        let typed = self.traces_input.read(cx).value().trim().to_owned();
        let endpoint = (!typed.is_empty()).then_some(typed);
        self.core.call(
            cx,
            move |client| async move { client.settings().traces_endpoint(endpoint.as_deref()).await },
            |ws, result, cx| match result {
                Ok(()) => {
                    ws.toast("Saved; traces follow it from the next start".to_owned(), cx);
                    ws.load_settings(cx);
                }
                Err(error) => ws.fail(error, cx),
            },
        );
    }
}
