//! Settings > Advanced: logs and what a chat records, in titled groups.

use dusk_protocol::{
    client::Switch as CoreSwitch,
    config::{SettingRow, Settings},
};
use gpui_kit::*;

use super::super::behavior::switch_line;
use super::super::group;
use crate::workspace::Workspace;

pub(in crate::pages::settings) fn groups(
    ws: &Workspace,
    settings: &Settings,
    cx: &mut Context<Workspace>,
) -> [Div; 2] {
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
    [logging, record]
}
