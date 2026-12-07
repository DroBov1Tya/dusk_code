//! Settings > Limits: how much runs at once, how long a model call may take, and when a
//! turn cut off by a restart goes on. A change here waits for Apply, which saves them all
//! at once, or Discard. Leaving the page keeps it waiting.

use crate::ui::Reported;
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
use gpui_kit::{
    component::{
        Disableable,
        button::{Button, ButtonVariants},
        switch::Switch,
    },
    *,
};

use super::super::behavior::{Limit, save_limit, stepper};
use super::super::{group, setting};
use crate::{
    ui::controls::{Fit, Height},
    workspace::Workspace,
};

/// The changes made on the page and not yet applied: numbers and switches, each against
/// the value saved when it was changed. One set back to that value waits no more.
#[derive(Default)]
pub struct Pending {
    limits: Vec<(Limit, u64)>,
    switches: Vec<(CoreSwitch, bool)>,
}

impl Pending {
    pub(super) fn set_limit(&mut self, limit: Limit, value: u64, saved: u64) {
        self.limits.retain(|(waiting, _)| *waiting != limit);
        if value != saved {
            self.limits.push((limit, value));
        }
    }

    pub(super) fn limit(&self, limit: Limit) -> Option<u64> {
        self.limits
            .iter()
            .find_map(|(waiting, value)| (*waiting == limit).then_some(*value))
    }

    fn set_switch(&mut self, switch: CoreSwitch, on: bool, saved: bool) {
        self.switches.retain(|(waiting, _)| *waiting != switch);
        if on != saved {
            self.switches.push((switch, on));
        }
    }

    fn switch(&self, switch: &CoreSwitch) -> Option<bool> {
        self.switches
            .iter()
            .find_map(|(waiting, on)| (waiting == switch).then_some(*on))
    }

    fn is_empty(&self) -> bool {
        self.limits.is_empty() && self.switches.is_empty()
    }
}

impl super::LimitEdit {
    /// The number waiting for Apply, if this limit has one.
    pub(super) fn pending_limit(&self, limit: Limit) -> Option<u64> {
        self.pending.limit(limit)
    }
}

pub(in crate::pages::settings) fn groups(
    ws: &Workspace,
    settings: &Settings,
    cx: &mut Context<Workspace>,
) -> [Div; 4] {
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
    [work, calls, restarts, apply_bar(ws, cx)]
}

/// A switch of the page: it shows what waits for Apply, and a flip waits too.
fn switch_line(
    ws: &Workspace,
    row: SettingRow,
    saved: bool,
    switch: CoreSwitch,
    cx: &mut Context<Workspace>,
) -> Div {
    let on = ws.limit_edit.pending.switch(&switch).unwrap_or(saved);
    setting(ws, row, cx).child(Switch::new(row.label()).checked(on).on_click(cx.listener(
        move |ws, on: &bool, _, cx| {
            crate::ui::reported::report("settings.limit_switch", cx);
            ws.limit_edit.pending.set_switch(switch.clone(), *on, saved);
            cx.notify();
        },
    )))
}

/// Discard and Apply, at the foot of the page; both wait for a change.
fn apply_bar(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let idle = ws.limit_edit.pending.is_empty();
    div()
        .flex()
        .flex_row()
        .justify_end()
        .gap_2()
        .child(
            Button::new("limits-discard")
                .fit(Height::Form)
                .outline()
                .label("Discard")
                .disabled(idle)
                .on_press(
                    "settings.limits_discard",
                    cx.listener(|ws, _, _, cx| ws.discard_limits(cx)),
                ),
        )
        .child(
            Button::new("limits-apply")
                .fit(Height::Form)
                .primary()
                .label("Apply")
                .disabled(idle)
                .on_press(
                    "settings.limits_apply",
                    cx.listener(|ws, _, _, cx| ws.apply_limits(cx)),
                ),
        )
}

impl Workspace {
    /// Saves every change of the page, one after another. What was saved waits no more;
    /// a change made meanwhile, or one after a refused one, still does.
    fn apply_limits(&mut self, cx: &mut Context<Self>) {
        let pending = &self.limit_edit.pending;
        let (limits, switches) = (pending.limits.clone(), pending.switches.clone());
        self.core.call(
            cx,
            move |client| async move {
                let mut saved = Pending::default();
                for (limit, value) in limits {
                    if let Err(error) = save_limit(&client, limit, value).await {
                        return Ok((saved, Some(error)));
                    }
                    saved.limits.push((limit, value));
                }
                for (switch, on) in switches {
                    if let Err(error) = client.settings().switch(switch.clone(), on).await {
                        return Ok((saved, Some(error)));
                    }
                    saved.switches.push((switch, on));
                }
                anyhow::Ok((saved, None))
            },
            |ws, result, cx| {
                let pending = &mut ws.limit_edit.pending;
                if let Ok((saved, _)) = &result {
                    pending
                        .limits
                        .retain(|change| !saved.limits.contains(change));
                    pending
                        .switches
                        .retain(|change| !saved.switches.contains(change));
                }
                match result {
                    Ok((_, Some(error))) | Err(error) => ws.fail(error, cx),
                    Ok((_, None)) => {}
                }
                ws.load_settings(cx);
            },
        );
    }

    fn discard_limits(&mut self, cx: &mut Context<Self>) {
        self.limit_edit.pending = Pending::default();
        cx.notify();
    }
}
