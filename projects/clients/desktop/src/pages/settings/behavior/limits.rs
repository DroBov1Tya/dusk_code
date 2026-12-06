//! Settings > Limits: how much runs at once, how long a model call may take, and when a
//! turn cut off by a restart goes on.

use dusk_protocol::{
    client::Switch as CoreSwitch,
    config::{
        SettingRow, Settings,
        bounds::{
            MAX_AGENTS_AT_WORK, MAX_ATTEMPTS, MAX_MODEL_TIMEOUT_SECONDS, MAX_PLAN_TEXT_CHARS,
            MAX_RESUME_WITHIN_SECONDS, MAX_TEAM_AT_ONCE, MIN_AGENTS_AT_WORK, MIN_ATTEMPTS,
            MIN_MODEL_TIMEOUT_SECONDS, MIN_PLAN_TEXT_CHARS, MIN_RESUME_WITHIN_SECONDS,
            MIN_TEAM_AT_ONCE,
        },
    },
};
use gpui_kit::*;

use super::super::behavior::{Limit, stepper, switch_line};
use super::super::{group, setting};
use crate::workspace::Workspace;

pub(in crate::pages::settings) fn groups(
    ws: &Workspace,
    settings: &Settings,
    cx: &mut Context<Workspace>,
) -> [Div; 3] {
    let agents = settings.max_agents_at_work as u64;
    let bounds = |min: u32, max: u32| (u64::from(min), u64::from(max));
    let work = group(
        "Agents",
        [
            setting(ws, SettingRow::AgentsAtOnce, cx).child(stepper(
                ws,
                "agents",
                agents,
                (MIN_AGENTS_AT_WORK as u64, MAX_AGENTS_AT_WORK as u64),
                Limit::Agents,
                cx,
            )),
            switch_line(ws, SettingRow::Teams, settings.teams, CoreSwitch::Teams, cx),
            setting(ws, SettingRow::TeamAtOnce, cx).child(stepper(
                ws,
                "team-at-once",
                u64::from(settings.team_at_once),
                bounds(MIN_TEAM_AT_ONCE, MAX_TEAM_AT_ONCE),
                Limit::TeamAtOnce,
                cx,
            )),
            setting(ws, SettingRow::PlanText, cx).child(stepper(
                ws,
                "plan-text",
                u64::from(settings.plan_text_chars),
                bounds(MIN_PLAN_TEXT_CHARS, MAX_PLAN_TEXT_CHARS),
                Limit::PlanText,
                cx,
            )),
        ],
        cx,
    );
    let calls = group(
        "Model calls",
        [
            setting(ws, SettingRow::ModelTimeout, cx).child(stepper(
                ws,
                "timeout",
                u64::from(settings.model_timeout_seconds),
                bounds(MIN_MODEL_TIMEOUT_SECONDS, MAX_MODEL_TIMEOUT_SECONDS),
                Limit::Timeout,
                cx,
            )),
            setting(ws, SettingRow::Attempts, cx).child(stepper(
                ws,
                "attempts",
                u64::from(settings.max_attempts),
                bounds(MIN_ATTEMPTS, MAX_ATTEMPTS),
                Limit::Attempts,
                cx,
            )),
            switch_line(
                ws,
                SettingRow::WaitForProvider,
                settings.wait_for_provider,
                CoreSwitch::WaitForProvider,
                cx,
            ),
        ],
        cx,
    );
    let restarts = group(
        "Restarts",
        [setting(ws, SettingRow::ResumeWithin, cx).child(stepper(
            ws,
            "resume",
            u64::from(settings.resume_within_seconds / 60),
            bounds(
                MIN_RESUME_WITHIN_SECONDS / 60,
                MAX_RESUME_WITHIN_SECONDS / 60,
            ),
            Limit::ResumeMinutes,
            cx,
        ))],
        cx,
    );
    [work, calls, restarts]
}
