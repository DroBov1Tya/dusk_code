//! `away=leave|finish|running|back`: the shown chat left for Settings, a turn that thinks,
//! works and answers (or only starts) while it is away, and the chat shown again, so the
//! "New" line can be looked at. Made-up data only.

use dusk_protocol::{
    model::{ModelEvent, ToolCall},
    system::now_ms,
    thread::{ThreadEvent, Turn, TurnStatus},
    tools::ToolResult,
};
use gpui_kit::*;

use crate::{
    pages::chat::away,
    workspace::{Center, Workspace},
};

pub fn step(ws: &mut Workspace, value: &str, cx: &mut Context<Workspace>) {
    match value {
        "leave" => {
            // The first run's welcome would stand in the chat's place.
            ws.welcome.page = None;
            away::settle(ws);
            ws.center = Center::Settings;
            away::settle(ws);
        }
        "back" => {
            ws.center = Center::Chat;
            away::settle(ws);
        }
        "finish" | "running" => turn(ws, value == "finish"),
        other => eprintln!("no such away step: {other}"),
    }
    cx.notify();
}

/// A message and a turn of the shown chat: a thought, a step and words on the way, then a
/// final answer and its end when `finish`.
fn turn(ws: &mut Workspace, finish: bool) {
    let shown = ws.shown.clone().unwrap_or_default();
    let Some(chat) = ws.chats.get_mut(&shown) else {
        return;
    };
    let turn = |status| Turn {
        turn_id: "away".into(),
        thread_id: shown.clone(),
        last_sequence: 90,
        response_message_id: None,
        status,
        started_at: now_ms() - 95_000,
        finished_at: None,
        error_message: None,
        waiting: None,
        steps: 1,
        tokens: 9_400,
        cost_micro_usd: 0,
    };
    chat.add_user(
        "Now make the sweep interval configurable.".into(),
        Some(90),
        now_ms(),
    );
    let mut events = vec![
        ThreadEvent::TurnStarted(turn(TurnStatus::Running)),
        ThreadEvent::Model(ModelEvent::Reasoning(
            "The interval is a constant in `sweep.rs`; it belongs in `Config`.".into(),
        )),
        ThreadEvent::Model(ModelEvent::Text(
            "Moving the interval into the config.".into(),
        )),
        ThreadEvent::ToolStarted(ToolCall {
            id: "away-edit".into(),
            name: "edit_file".into(),
            arguments: serde_json::json!({"path": "src/sweep.rs"}),
        }),
        ThreadEvent::ToolFinished {
            call_id: "away-edit".into(),
            result: ToolResult::text("ok".into()),
        },
    ];
    if finish {
        events.extend([
            ThreadEvent::Model(ModelEvent::Text(
                "The sweep interval is now `cache.sweep_every` in the config, 30 s by \
                 default. Tests pass."
                    .into(),
            )),
            ThreadEvent::TurnFinished(turn(TurnStatus::Completed)),
        ]);
    }
    for event in events {
        chat.apply(event);
    }
}
