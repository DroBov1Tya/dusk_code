//! The thread the screen shows: opened when its first message is sent, picked up
//! again by /resume, and closed with the client.
//! Telling the core it was read is `seen`.

mod seen;

pub use seen::Seen;

use std::env;

use anyhow::Result;
use dusk_core::client::Client;
use dusk_protocol::thread::{ThreadEvent, TurnStatus};

use crate::app::App;

pub struct OpenThread {
    pub thread_id: String,
    /// The thread's task ended; the next message opens it again.
    pub ended: bool,
    pub active_turn: Option<String>,
    pub alerted: bool,
}

impl OpenThread {
    /// Opens the thread again with its history, tasks and unsent messages shown.
    pub async fn resume(client: &Client, app: &mut App, thread_id: &str) -> Result<Self> {
        let threads = client.threads();
        let history = threads.messages(thread_id).await?;
        let listed = threads
            .list()
            .await?
            .into_iter()
            .find(|thread| thread.id == thread_id);
        // A chat of another project, opened from every project's list, goes on in its own
        // folder, not in the one this client started in.
        let folder = listed.as_ref().and_then(|thread| thread.project.clone());
        let (title, branch, pulls) = listed.map_or((None, None, Vec::new()), |thread| {
            (thread.title, thread.branch, thread.pulls)
        });
        let cwd = folder
            .clone()
            .map_or_else(env::current_dir, |folder| Ok(folder.into()))?;
        let thread_id = threads.resume(thread_id, cwd).await?;
        app.open(Some(thread_id.clone()), title, &history);
        app.chat_dir = folder.map(Into::into);
        app.branch = branch;
        app.pulls = pulls;
        show_skill_changes(client, app, &thread_id).await;
        app.tasks = threads.tasks(&thread_id).await?;
        app.pins = threads.pins(&thread_id).await?;
        for message in threads.local_unsent(&thread_id).await? {
            app.show_local_unsent(message);
        }
        Ok(Self::new(thread_id))
    }

    pub fn new(thread_id: String) -> Self {
        Self {
            thread_id,
            ended: false,
            active_turn: None,
            alerted: false,
        }
    }

    /// Only live root events count: history, child agents and intermediate errors
    /// never ring. Consuming the terminal event first also deduplicates a fatal error
    /// and a finish for the same turn, including while notifications are muted.
    pub fn apply(&mut self, app: &mut App, event: ThreadEvent) {
        let notice = match &event {
            ThreadEvent::TurnStarted(turn) | ThreadEvent::TurnRunning(turn) => {
                self.active_turn = Some(turn.turn_id.clone());
                self.alerted = false;
                None
            }
            ThreadEvent::TurnFinished(turn)
                if self.active_turn.as_deref() == Some(turn.turn_id.as_str()) =>
            {
                self.active_turn = None;
                let body = match turn.status {
                    TurnStatus::Completed => Some("Done"),
                    TurnStatus::Failed => Some("Failed"),
                    TurnStatus::Running | TurnStatus::Interrupted => None,
                };
                let notice = body.filter(|_| !self.alerted);
                self.alerted = true;
                notice
            }
            ThreadEvent::Failed(_) => {
                self.active_turn = None;
                let notice = (!self.alerted).then_some("Failed");
                self.alerted = true;
                notice
            }
            ThreadEvent::Approval(_) => Some("Waits for your approval"),
            ThreadEvent::Question(_) => Some("Asks you a question"),
            ThreadEvent::Idle => {
                // The previous request has settled. A later standalone runner failure
                // is a new notification, even if no new model turn has started.
                self.active_turn = None;
                self.alerted = false;
                None
            }
            _ => None,
        };
        app.apply(event);
        let Some(body) = notice else {
            return;
        };
        if app.status.sound_notifications {
            crate::host::terminal::bell();
        }
        // The terminal in front shows it already.
        if app.status.notifications && app.focused != Some(true) {
            let title = app.title.as_deref().unwrap_or("duskcode");
            let title = crate::app::keys_hidden(app.status.hide_keys, title);
            dusk_core::app::notify::show(&title, body);
        }
    }
}

pub async fn send(
    client: &Client,
    app: &mut App,
    open: &mut Option<OpenThread>,
    text: String,
    now: bool,
) {
    if let Err(error) = ensure_open(client, app, open).await {
        app.unsend(text);
        app.error(format!("cannot open a thread: {error:#}"));
        return;
    }
    let Some(thread) = open else {
        return;
    };
    // Long pastes and named pictures leave the message for the thread's sources there.
    let sent = client
        .threads()
        .send(&thread.thread_id, text.clone(), now)
        .await;
    if let Err(error) = sent {
        app.unsend(text);
        app.error(format!("{error:#}"));
    }
}

/// Creates the thread on its first message, or reopens one whose task has ended.
pub async fn ensure_open(
    client: &Client,
    app: &mut App,
    open: &mut Option<OpenThread>,
) -> Result<()> {
    let cwd = env::current_dir()?;
    match open.take() {
        Some(thread) if !thread.ended => *open = Some(thread),
        Some(thread) => {
            let thread_id = client.threads().resume(&thread.thread_id, cwd).await?;
            *open = Some(OpenThread::new(thread_id));
        }
        None => {
            let threads = client.threads();
            app.temporary = std::mem::take(&mut app.temporary_next);
            let access = app.access_next.take();
            let thread_id = match app.temporary {
                true => threads.start_temporary(cwd, access).await?,
                false => threads.start_with(cwd, access).await?,
            };
            app.thread_id = Some(thread_id.clone());
            *open = Some(OpenThread::new(thread_id));
        }
    }
    Ok(())
}

/// The skill changes the thread made, one line each. A failed read is shown, not fatal:
/// the thread still opens.
pub async fn show_skill_changes(client: &Client, app: &mut App, thread_id: &str) {
    match client.threads().skill_changes(thread_id).await {
        Ok(changes) => app.transcript.add_skill_changes(&changes),
        Err(error) => app.error(format!("cannot read skill changes: {error:#}")),
    }
}

/// Stops the thread's turn and waits for its task to end, so it can be opened again.
pub async fn close(client: &Client, open: Option<OpenThread>) {
    let Some(thread) = open else {
        return;
    };
    if !thread.ended {
        let _ = client.threads().close(&thread.thread_id).await;
    }
}
