//! Settings > Advanced: logs, traces and what a chat records, in titled groups.

use dusk_protocol::{
    client::Switch as CoreSwitch,
    config::{SettingRow, Settings},
};
use gpui_kit::{
    component::{button::Button, input::Input},
    *,
};

use super::super::behavior::switch_line;
use super::super::{group, setting_hinted};
use crate::ui::controls::{Fit, Height};
use crate::workspace::Workspace;

pub(in crate::pages::settings) fn groups(
    ws: &Workspace,
    settings: &Settings,
    cx: &mut Context<Workspace>,
) -> [Div; 3] {
    let logging = group(
        "Logging",
        [switch_line(
            ws,
            SettingRow::LogFiles,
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
        [setting_hinted(ws, SettingRow::Traces, &sent, cx)
            .child(
                div()
                    .w(px(240.))
                    .child(Input::new(&ws.traces_input).fit(Height::Form)),
            )
            .child(
                Button::new("traces-save")
                    .fit(Height::Form)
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
                ws,
                SettingRow::KeepReasoning,
                settings.record_reasoning,
                CoreSwitch::RecordReasoning,
                cx,
            ),
            switch_line(
                ws,
                SettingRow::RecordChanges,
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
