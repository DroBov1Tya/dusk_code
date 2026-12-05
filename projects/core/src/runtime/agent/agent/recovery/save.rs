//! Saving how a turn ended while another app holds the database: tried again for a
//! bounded time, then kept in memory and saved before the thread's next turn. A busy
//! database never ends a chat and never loses its answer.

use std::time::Duration;

use anyhow::Result;
use dusk_protocol::thread::TurnFailure;
use tracing::{info, warn};

use crate::runtime::ThreadEvent;
use crate::runtime::agent::agent::Agent;
use crate::state::{Turn, TurnOutcome, TurnStatus, is_busy, timestamp_ms};

/// Times the end of a turn is written before it is kept in memory instead. Each try
/// already waits the database's own busy timeout.
const TRIES: u32 = 3;

/// The pause between two tries.
const BETWEEN: Duration = Duration::from_millis(300);

/// What the user reads when the end of a turn could not be written.
const NOT_SAVED: &str = "Could not save the turn: the session database was busy. \
     Your message is kept \u{2014} press Send again.";

impl Agent {
    /// Writes how `turn` ended. `None` when the database stayed busy: the end is kept
    /// for `save_kept_turn`, the clients are told the turn failed, and the thread goes on.
    pub(in crate::runtime::agent::agent) async fn save_turn_end(
        &self,
        turn: &Turn,
        outcome: TurnOutcome,
    ) -> Result<Option<Turn>> {
        let mut tries = 0;
        let error = loop {
            tries += 1;
            match self.state.finish_turn(&turn.turn_id, outcome.clone()).await {
                Ok(turn) => return Ok(Some(turn)),
                Err(error) if is_busy(&error) && tries < TRIES => {
                    warn!(
                        "thread {} turn {}: the database is busy, try {tries}: {error:#}",
                        self.thread_id, turn.turn_id
                    );
                    tokio::time::sleep(BETWEEN).await;
                }
                Err(error) if is_busy(&error) => break error,
                Err(error) => return Err(error),
            }
        };
        warn!(
            "thread {} turn {}: its end is kept in memory, the database stayed busy: {error:#}",
            self.thread_id, turn.turn_id
        );
        *self.unsaved.lock() = Some((turn.turn_id.clone(), outcome));
        self.emit(ThreadEvent::TurnFailed(TurnFailure {
            error: NOT_SAVED.into(),
            provider: None,
        }));
        // The clients stop showing the turn at work; the row above says why.
        self.emit(ThreadEvent::TurnFinished(Turn {
            status: TurnStatus::Failed,
            error_message: Some(NOT_SAVED.into()),
            finished_at: timestamp_ms().ok(),
            waiting: None,
            ..turn.clone()
        }));
        Ok(None)
    }

    /// Whether the end of a turn waits in memory to be written.
    pub fn keeps_turn(&self) -> bool {
        self.unsaved.lock().is_some()
    }

    /// Writes the end of a turn the busy database refused, before the next turn starts:
    /// its answer joins the history the next turn reads. Still busy, it is kept and the
    /// error ends the thread, which the next message sent to it starts again.
    pub async fn save_kept_turn(&self) -> Result<()> {
        let Some((turn_id, outcome)) = self.unsaved.lock().take() else {
            return Ok(());
        };
        match self.state.finish_turn(&turn_id, outcome.clone()).await {
            Ok(_) => info!("thread {} turn {turn_id}: its end is saved", self.thread_id),
            Err(error) if is_busy(&error) => {
                *self.unsaved.lock() = Some((turn_id, outcome));
                return Err(error.context("save the turn the busy database refused"));
            }
            // Settled another way meanwhile, as by a stop: nothing is left to write.
            Err(error) => warn!(
                "thread {} turn {turn_id}: its kept end is dropped: {error:#}",
                self.thread_id
            ),
        }
        Ok(())
    }
}
