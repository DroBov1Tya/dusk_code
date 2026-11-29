//! Settings > Limits: how much runs at once, how long a model call may take, and when a
//! turn cut off by a restart goes on.

use dusk_protocol::{
    client::Switch as CoreSwitch,
    config::{
        Settings,
        bounds::{
            MAX_AGENTS_AT_WORK, MAX_ATTEMPTS, MAX_MODEL_TIMEOUT_SECONDS, MAX_RESUME_WITHIN_SECONDS,
            MAX_TEAM_AT_ONCE, MIN_AGENTS_AT_WORK, MIN_ATTEMPTS, MIN_MODEL_TIMEOUT_SECONDS,
            MIN_RESUME_WITHIN_SECONDS, MIN_TEAM_AT_ONCE,
        },
    },
};
use gpui_kit::*;

use super::behavior::{Limit, stepper, switch_line};
use super::{group, line};
use crate::workspace::Workspace;

pub(super) fn groups(ws: &Workspace, settings: &Settings, cx: &mut Context<Workspace>) -> [Div; 3] {
    let agents = settings.max_agents_at_work as u64;
    let bounds = |min: u32, max: u32| (u64::from(min), u64::from(max));
    let work = group(
        "Agents",
        [
            line(
                "Agents at work at once",
                "Subagents that may run at the same time, in all chats",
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
            switch_line(
                "Teams",
                "In TEAM mode, a plan runs as a team of agents. Off, it stays a task list",
                settings.teams,
                CoreSwitch::Teams,
                cx,
            ),
            line(
                "Team members at once",
                "Members of one team at work together, never more than the agents above",
                cx,
            )
            .child(stepper(
                ws,
                "team-at-once",
                u64::from(settings.team_at_once),
                bounds(MIN_TEAM_AT_ONCE, MAX_TEAM_AT_ONCE),
                Limit::TeamAtOnce,
                cx,
            )),
        ],
        cx,
    );
    let calls = group(
        "Model calls",
        [
            line(
                "Model timeout, seconds",
                "How long a silent model call waits before it is given up on",
                cx,
            )
            .child(stepper(
                ws,
                "timeout",
                u64::from(settings.model_timeout_seconds),
                bounds(MIN_MODEL_TIMEOUT_SECONDS, MAX_MODEL_TIMEOUT_SECONDS),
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
                u64::from(settings.max_attempts),
                bounds(MIN_ATTEMPTS, MAX_ATTEMPTS),
                Limit::Attempts,
                cx,
            )),
            switch_line(
                "Wait for the provider",
                "When a provider is busy, out of quota or out of reach, wait and go on by \
                 itself instead of failing",
                settings.wait_for_provider,
                CoreSwitch::WaitForProvider,
                cx,
            ),
        ],
        cx,
    );
    let restarts = group(
        "Restarts",
        [line(
            "Resume within, minutes",
            "A turn cut off by a restart goes on by itself if it was this recent; an older \
             one asks first",
            cx,
        )
        .child(stepper(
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
