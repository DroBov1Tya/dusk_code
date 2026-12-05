//! The Economy group on the Chat page: the switches that keep what a chat sends the model
//! small, each with what it costs.

use dusk_protocol::{
    client::{Saver, Switch as CoreSwitch},
    config::{
        SettingRow, Settings,
        bounds::{MAX_DROP_KEEP_TURNS, MIN_DROP_KEEP_TURNS},
    },
};
use gpui_kit::*;

use super::super::behavior::{Limit, stepper, switch_line};
use super::super::{group, setting_hinted};
use crate::workspace::Workspace;

pub(in crate::pages::settings) fn render(
    ws: &Workspace,
    settings: &Settings,
    cx: &mut Context<Workspace>,
) -> Div {
    let saver = |ws: &Workspace, row, on, saver, cx: &mut Context<Workspace>| {
        switch_line(ws, row, on, CoreSwitch::Saver(saver), cx)
    };
    let kept = match settings.drop_old_outputs {
        true => SettingRow::DropKeepTurns.hint().to_owned(),
        false => format!(
            "{}. Used while old tool outputs are dropped",
            SettingRow::DropKeepTurns.hint()
        ),
    };
    group(
        "Economy",
        [
            saver(
                ws,
                SettingRow::DropOldOutputs,
                settings.drop_old_outputs,
                Saver::DropOldOutputs,
                cx,
            ),
            setting_hinted(ws, SettingRow::DropKeepTurns, &kept, cx).child(stepper(
                ws,
                "drop-keep-turns",
                u64::from(settings.drop_keep_turns),
                (
                    u64::from(MIN_DROP_KEEP_TURNS),
                    u64::from(MAX_DROP_KEEP_TURNS),
                ),
                Limit::DropKeepTurns,
                cx,
            )),
            saver(
                ws,
                SettingRow::StubResults,
                settings.stub_results,
                Saver::StubResults,
                cx,
            ),
            saver(
                ws,
                SettingRow::ShapeOutput,
                settings.shape_output,
                Saver::ShapeOutput,
                cx,
            ),
            saver(
                ws,
                SettingRow::CompactEarly,
                settings.compact_early,
                Saver::CompactEarly,
                cx,
            ),
            saver(
                ws,
                SettingRow::StablePrefix,
                settings.stable_prefix,
                Saver::StablePrefix,
                cx,
            ),
        ],
        cx,
    )
}
