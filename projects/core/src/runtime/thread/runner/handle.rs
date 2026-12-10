//! What a client holds of a running thread: the input that feeds it and the output that tells it.

use crate::message::commands;
use crate::runtime::ThreadEvent;
use crate::runtime::agent::{Decision, Input};
use crate::runtime::goal::{STOPPED, command::GoalAction};
use crate::runtime::model_choice::ModelChoice;
use crate::{
    config::live::LiveConfig,
    state::{GoalStatus, State},
};
use anyhow::{Result, ensure};
use dusk_protocol::client::Command;
use dusk_protocol::tools::Question;
use parking_lot::Mutex;
use std::sync::Arc;
use tokio::sync::mpsc;

/// The client's side for sending. Dropping every clone ends the thread once the queue is done.
#[derive(Clone)]
pub struct ThreadInput {
    pub(super) state: Arc<State>,
    pub(super) config: Arc<LiveConfig>,
    pub(super) model: Arc<ModelChoice>,
    /// Weak, so the client's output ends when the runner does and the client can tell.
    pub(super) events: mpsc::WeakUnboundedSender<ThreadEvent>,
    pub(super) thread_id: String,
    pub(super) inputs: mpsc::UnboundedSender<Input>,
    /// The question a restart asked, while the runner waits for its answer.
    pub(super) deciding: Arc<Mutex<Option<Question>>>,
}

/// The client's side for receiving.
pub struct ThreadOutput {
    pub(super) events: mpsc::UnboundedReceiver<ThreadEvent>,
}

impl ThreadInput {
    /// Queues a message; it is answered after the running turn, together with other
    /// queued ones. Once this returns, the message is stored. A `/goal clear` stops the
    /// running turn instead, as `send_now` does: that turn works toward the goal it ends.
    pub async fn send(&self, text: impl Into<String>) -> Result<()> {
        let text = text.into();
        let input = match clears_goal(&text) {
            true => Input::SentNow,
            false => Input::Sent,
        };
        self.deliver(text, input).await
    }

    /// Queues a message and stops the running turn, so the agent starts on it at once.
    pub async fn send_now(&self, text: impl Into<String>) -> Result<()> {
        self.deliver(text.into(), Input::SentNow).await
    }

    /// Stops the running turn; queued messages wait for the next one.
    pub async fn cancel(&self) -> Result<()> {
        // Paused before the runner hears it, so a judgment under way starts no other turn.
        self.state
            .set_goal_status(&self.thread_id, GoalStatus::Paused, Some(STOPPED))
            .await?;
        ensure!(self.inputs.send(Input::Cancel).is_ok(), "thread has ended");
        Ok(())
    }

    /// The app closes: the running turn stops where it stands and is left for the
    /// restart, which goes on with it or asks, as after a stopped process. Nothing is
    /// paused or marked as stopped by the user.
    pub fn close(&self) -> Result<()> {
        ensure!(self.inputs.send(Input::Close).is_ok(), "thread has ended");
        Ok(())
    }

    /// Whether the thread's runner is gone, as after an error that ended it: nothing sent
    /// here would be answered until the thread is picked up again.
    pub fn has_ended(&self) -> bool {
        self.inputs.is_closed()
    }

    async fn deliver(&self, text: String, input: Input) -> Result<()> {
        ensure!(!self.inputs.is_closed(), "thread has ended");
        // Every way a message reaches a chat ends here: a client, the timetable, a
        // platform plugin. Nothing archived runs, so nothing is queued for it.
        self.state.ensure_not_archived(&self.thread_id).await?;
        self.model.ensure_fits(&text, &self.config.current())?;
        // The answer to a restart's question needs no model: "Stop" must work without one.
        if self.model.current().is_none() && !self.decides(&text) {
            let message = self.state.add_local_unsent(&self.thread_id, &text).await?;
            if let Some(events) = self.events.upgrade() {
                let _ = events.send(ThreadEvent::LocalUnsent(message));
                let _ = events.send(ThreadEvent::NoModel);
            }
            return Ok(());
        }
        self.state.add_user_pending(&self.thread_id, &text).await?;
        // Stored either way: a thread that has just ended takes it in on its next start.
        let _ = self.inputs.send(input);
        Ok(())
    }

    /// Whether `text` answers the question a restart asked, with one of its options.
    fn decides(&self, text: &str) -> bool {
        let deciding = self.deciding.lock();
        deciding
            .as_ref()
            .is_some_and(|question| Decision::of(question, text).is_some())
    }
}

/// Whether `text` is the user's `/goal clear`, or one of its other words.
fn clears_goal(text: &str) -> bool {
    matches!(
        commands::parse(text),
        Some(Ok(Command::Goal { argument }))
            if GoalAction::from_command(argument.as_deref()).is_ok_and(|a| a == GoalAction::Clear)
    )
}

impl ThreadOutput {
    /// `None` once the thread has ended.
    pub async fn next_event(&mut self) -> Option<ThreadEvent> {
        self.events.recv().await
    }
}
