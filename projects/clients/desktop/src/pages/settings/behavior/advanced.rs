//! Settings > Advanced: logs, traces, what a chat records and the editor files open in,
//! in titled groups.

use dusk_protocol::{
    client::Switch as CoreSwitch,
    config::{SettingRow, Settings},
};
use gpui_kit::{
    component::{
        button::Button,
        input::Input,
        menu::{DropdownMenu, PopupMenuItem},
    },
    *,
};

use super::super::behavior::switch_line;
use super::super::{group, setting, setting_hinted};
use crate::ui::controls::{Fit, Height};
use crate::workspace::Workspace;

pub(in crate::pages::settings) fn groups(
    ws: &Workspace,
    settings: &Settings,
    cx: &mut Context<Workspace>,
) -> [Div; 4] {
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
    let files = group("Files", [editor_line(ws, cx)], cx);
    [logging, telemetry, record, files]
}

/// What the system opens a file with, or one of the editors found on this machine; the
/// list is looked for when it opens, so an editor installed meanwhile shows.
fn editor_line(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    use crate::platform::editors;
    const SYSTEM: &str = "System default";
    let chosen = ws.status.open_files_with.clone();
    let label = match chosen.as_deref() {
        None => SYSTEM.to_owned(),
        Some(id) => {
            editors::known(id).map_or_else(|| id.to_owned(), |editor| editor.name.to_owned())
        }
    };
    let workspace = cx.weak_entity();
    let picker = Button::new("open-files-with")
        .fit(Height::Form)
        .outline()
        .label(label)
        .dropdown_caret(true)
        .tooltip("Where Cmd+click opens a file")
        .dropdown_menu(move |mut menu, _, _| {
            let found = editors::found()
                .into_iter()
                .map(|(editor, _)| (Some(editor.id), editor.name));
            for (id, name) in std::iter::once((None, SYSTEM)).chain(found) {
                let workspace = workspace.clone();
                menu = menu.item(
                    PopupMenuItem::new(name)
                        .checked(id == chosen.as_deref())
                        .on_click(move |_, _, cx| {
                            let _ = workspace.update(cx, |ws, cx| ws.open_files_with(id, cx));
                        }),
                );
            }
            menu
        });
    setting(ws, SettingRow::OpenFilesWith, cx).child(picker)
}

impl Workspace {
    /// Keeps the editor files open in, by its id, in the core's config; `None` is the
    /// system's opener.
    fn open_files_with(&mut self, id: Option<&'static str>, cx: &mut Context<Self>) {
        let value = id.map_or_else(|| "null".to_owned(), |id| format!("\"{id}\""));
        self.set_config("open_files_with", value, cx);
    }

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
