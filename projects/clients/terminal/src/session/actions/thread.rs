//! Actions on the thread on screen: its turns, agents and access mode.

use std::env;

use dusk_core::client::Client;
use dusk_protocol::{client::Command, config::ApprovalPolicy, tools::Decision};

use crate::app::{AgentWindow, App, Panel, Transcript};
use crate::session::{
    answers::answer,
    thread::{OpenThread, close, ensure_open},
};

pub async fn approve(client: &Client, app: &mut App, thread_id: &str, id: u64, decision: Decision) {
    if !matches!(
        client.threads().approve(thread_id, id, decision).await,
        Ok(true)
    ) {
        app.flash = Some("that request is no longer waiting".into());
    }
}

/// Starts or dismisses a proposed session. A started one runs as a chat of its own,
/// which the chat list offers; this tab stays where it is.
pub async fn proposal(client: &Client, app: &mut App, proposal_id: &str, start: bool) {
    let Some(thread_id) = app.thread_id.clone() else {
        return;
    };
    let threads = client.threads();
    app.flash = Some(match start {
        true => match threads.start_proposal(&thread_id, proposal_id).await {
            Ok(started) => format!("Started the session as chat {started}"),
            Err(error) => format!("cannot start the session: {error:#}"),
        },
        false => match threads.dismiss_proposal(&thread_id, proposal_id).await {
            Ok(()) => "Dismissed the proposed session".into(),
            Err(error) => format!("cannot dismiss the session: {error:#}"),
        },
    });
}

pub async fn access(client: &Client, app: &mut App, name: Option<String>) {
    let Some(thread_id) = app.thread_id.clone() else {
        access_next(app, name);
        return;
    };
    let Some(name) = name else {
        match client.threads().approvals(&thread_id).await {
            Ok(Some(policy)) => app.flash = Some(format!("Access here: {}", policy.name())),
            Ok(None) => {
                let default = app.status.approvals.name();
                app.flash = Some(format!("Access here: {default} (the default)"));
            }
            Err(error) => app.error(format!("cannot read the access mode: {error:#}")),
        }
        return;
    };
    let Some(policy) = policy_named(app, &name) else {
        return;
    };
    match client.threads().set_approvals(&thread_id, policy).await {
        Ok(()) => {
            app.flash = Some(match policy {
                Some(policy) => format!("Access here: {}", policy.name()),
                None => "Access here: back to the default".to_owned(),
            })
        }
        Err(error) => app.error(format!("cannot set the access mode: {error:#}")),
    }
}

/// /access before the first message: the choice waits for it and starts the chat with it.
fn access_next(app: &mut App, name: Option<String>) {
    if let Some(name) = name {
        let Some(policy) = policy_named(app, &name) else {
            return;
        };
        app.access_next = policy;
    }
    app.flash = Some(match app.access_next {
        Some(policy) => format!("Access for the new chat: {}", policy.name()),
        None => {
            let default = app.status.approvals.name();
            format!("Access for the new chat: {default} (the default)")
        }
    });
}

/// The mode a name stands for, `Some(None)` for the default; none after saying the names.
fn policy_named(app: &mut App, name: &str) -> Option<Option<ApprovalPolicy>> {
    Some(match name {
        "default" => None,
        "ask" => Some(ApprovalPolicy::Ask),
        "sandbox" => Some(ApprovalPolicy::Sandbox),
        "auto" | "arbiter" => Some(ApprovalPolicy::Arbiter),
        "full" | "full access" | "full_access" => Some(ApprovalPolicy::FullAccess),
        _ => {
            app.flash = Some("Use ask, sandbox, auto, full or default".into());
            return None;
        }
    })
}

pub async fn resend(client: &Client, app: &mut App, open: &mut Option<OpenThread>, id: String) {
    if client.status.borrow().model.is_none() {
        app.flash = Some("Connect a provider and choose a model before resending".into());
        return;
    }
    if let Err(error) = ensure_open(client, app, open).await {
        app.error(format!("cannot open the thread: {error:#}"));
        return;
    }
    if let Some(thread_id) = &app.thread_id {
        match client.threads().resend_local_unsent(thread_id, &id).await {
            Ok(()) => {
                app.mark_local_sent(&id);
                app.flash = Some("Local message queued".into());
            }
            Err(error) => app.error(format!("cannot resend the local message: {error:#}")),
        }
    }
}

pub async fn cancel(client: &Client, app: &mut App, open: &Option<OpenThread>) {
    if let Some(thread) = &open
        && let Err(error) = client.threads().cancel(&thread.thread_id).await
    {
        app.error(format!("{error:#}"));
    }
}

pub async fn undo(
    client: &Client,
    app: &mut App,
    open: &mut Option<OpenThread>,
    sequence: Option<u64>,
) {
    let thread_id = app.thread_id.clone();
    let command = Command::Undo {
        thread_id,
        sequence,
    };
    answer(client, app, open, command).await;
}

pub async fn resume(client: &Client, app: &mut App, open: &mut Option<OpenThread>) {
    let cwd = env::current_dir().ok();
    answer(client, app, open, Command::Resume { cwd }).await;
}

pub async fn context(client: &Client, app: &mut App, open: &mut Option<OpenThread>) {
    let thread_id = app.thread_id.clone();
    answer(client, app, open, Command::Context { thread_id }).await;
}

pub async fn stop_agent(client: &Client, app: &mut App, thread_id: String) {
    match client.threads().stop_agent(&thread_id).await {
        Ok(()) => app.flash = Some("stopping the agent".into()),
        Err(error) => app.error(format!("cannot stop the agent: {error:#}")),
    }
}

pub async fn open_thread(
    client: &Client,
    app: &mut App,
    open: &mut Option<OpenThread>,
    thread_id: String,
) {
    close(client, open.take()).await;
    match OpenThread::resume(client, app, &thread_id).await {
        Ok(thread) => *open = Some(thread),
        Err(error) => {
            app.open(None, None, &[]);
            app.error(format!("cannot open the thread: {error:#}"));
        }
    }
}

pub async fn open_agent(client: &Client, app: &mut App, thread_id: String) {
    match client.threads().messages(&thread_id).await {
        Ok(history) => {
            let transcript = Transcript::from_history(&history);
            let card = app
                .subagents
                .iter()
                .find(|card| card.thread_id == thread_id);
            let parent = card.and_then(|card| card.parent.clone());
            let unknown = card.is_some_and(|card| card.limit == 0);
            let mut window = AgentWindow::new(thread_id.clone(), parent, transcript);
            // Where its view was left, when it was shown before.
            window.scroll = app.agent_scrolls.get(&thread_id).copied().unwrap_or(0);
            app.panel = Some(Panel::Agent(window));
            // What its steps changed is read with the next frame.
            app.changes_stale = true;
            if unknown {
                read_agent_context(client, app, thread_id).await;
            }
        }
        Err(error) => app.error(format!("cannot open the agent: {error:#}")),
    }
}

/// Sends what the user wrote in an agent's view to that agent's own thread. The core
/// stores it there: an agent at work reads it at its next step, a finished one starts a
/// turn for it. Refused, the text goes back into the box.
pub async fn write_agent(client: &Client, app: &mut App, thread_id: String, text: String) {
    match client.threads().send(&thread_id, text.clone(), false).await {
        Ok(()) => {
            let working = app
                .subagents
                .iter()
                .any(|agent| agent.thread_id == thread_id && agent.is_working());
            app.flash = Some(
                match working {
                    true => "sent; the agent reads it at its next step",
                    false => "sent; the agent starts on it",
                }
                .into(),
            );
        }
        Err(error) => {
            app.agent_draft(&thread_id).set(text);
            app.flash = Some(format!("not sent: {error:#}"));
        }
    }
}

/// Up over the empty box of an agent's view: the newest message it has not read yet
/// comes back into the box.
pub async fn unqueue_agent(client: &Client, app: &mut App, thread_id: String) {
    match client.threads().unqueue(&thread_id).await {
        Ok(Some(text)) => app.agent_draft(&thread_id).set(text),
        Ok(None) => app.flash = Some("nothing to take back: the agent has read it".into()),
        Err(error) => app.flash = Some(format!("cannot take the message back: {error:#}")),
    }
}

/// Asks the core how full the context of agent `thread_id` is: one that worked before the
/// chat was open here sent its numbers to no one. The line is an extra; without it the
/// window stands.
async fn read_agent_context(client: &Client, app: &mut App, thread_id: String) {
    use dusk_protocol::client::Answer;
    let command = Command::Context {
        thread_id: Some(thread_id.clone()),
    };
    match client.command(command).await {
        Ok(Answer::Context(report)) => {
            if let Some(card) = app
                .subagents
                .iter_mut()
                .find(|card| card.thread_id == thread_id)
            {
                card.context_report(&report);
            }
        }
        Ok(_) => {}
        Err(error) => tracing::warn!("no context for agent {thread_id}: {error:#}"),
    }
}

/// `/pins` lists the chat's pins, `/pin` pins the agent's last answer, `/unpin N` takes
/// pin N away.
/// Keeps the agents `/agents clear` put away, so a restart does not bring them back.
pub async fn clear_agents(client: &Client, app: &mut App, agents: Vec<String>) {
    let Some(thread_id) = app.thread_id.clone() else {
        return;
    };
    if let Err(error) = client.threads().clear_agents(&thread_id, agents).await {
        app.error(format!("cannot keep the agents cleared: {error:#}"));
    }
}

pub async fn pin(client: &Client, app: &mut App, ask: crate::app::PinAsk) {
    use crate::app::PinAsk;
    use dusk_protocol::thread::MessageRole;
    let Some(thread_id) = app.thread_id.clone() else {
        app.flash = Some("Send a message first; pins belong to a chat".into());
        return;
    };
    let threads = client.threads();
    let result = match ask {
        PinAsk::List => threads.pins(&thread_id).await,
        PinAsk::Last => {
            let last = threads.messages(&thread_id).await.map(|messages| {
                messages
                    .into_iter()
                    .rev()
                    .find(|message| {
                        message.role == MessageRole::Assistant && !message.content.trim().is_empty()
                    })
                    .map(|message| message.message_id)
            });
            match last {
                Ok(Some(message_id)) => threads.pin(&thread_id, &message_id, true).await,
                Ok(None) => {
                    app.flash = Some("No answer to pin yet".into());
                    return;
                }
                Err(error) => Err(error),
            }
        }
        PinAsk::Unpin(number) => match app.pins.get(number - 1) {
            Some(pin) => threads.pin(&thread_id, &pin.message_id, false).await,
            None => {
                app.flash = Some(format!("No pin {number}; /pins lists them"));
                return;
            }
        },
    };
    match result {
        Ok(pins) => {
            app.pins = pins;
            if app.pins.is_empty() {
                app.flash = Some("No pinned messages".into());
            }
            for (n, pin) in app.pins.iter().enumerate() {
                let who = match pin.role {
                    MessageRole::User => "you",
                    _ => "agent",
                };
                let folded = if pin.compacted { " (compacted)" } else { "" };
                let text = format!("pin {}  {who}: {}{folded}", n + 1, pin.excerpt);
                app.transcript.notice(text, crate::app::Tone::Info);
            }
        }
        // Such as "Unpin one first".
        Err(error) => app.flash = Some(format!("{error:#}")),
    }
}
