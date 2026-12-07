//! What the agent tells about itself: its phase, its effort, its tokens, its turn's
//! progress, its events.

use super::Agent;
use crate::runtime::thread::Conversation;
use crate::runtime::{ThreadEvent, thread::ContextSource};
use crate::{
    config::{Config, Effort},
    state::AgentPhase,
};
use dusk_protocol::thread::ThreadTokens;
use std::{convert::Infallible, sync::Arc, time::Duration};
use tracing::warn;

/// How often a running turn tells its context figure again (`beat_tokens`).
const BEAT: Duration = Duration::from_secs(5);

impl Agent {
    /// A subagent's phase; a chat has none.
    pub(super) async fn phase(&self) -> Option<AgentPhase> {
        if self.depth == 0 {
            return None;
        }
        match self.state.agent_phase(&self.thread_id).await {
            Ok(phase) => phase,
            Err(error) => {
                warn!("thread {}: {error:#}", self.thread_id);
                None
            }
        }
    }

    /// The runtime's own move of a subagent's phase. A failure to record it is logged:
    /// the phase is for people to follow and must not stop the work.
    pub(super) async fn runtime_phase(&self, phase: AgentPhase) {
        if self.depth == 0 {
            return;
        }
        if let Err(error) = self.state.set_agent_phase(&self.thread_id, phase, "").await {
            warn!("thread {}: {error:#}", self.thread_id);
            return;
        }
        self.emit(ThreadEvent::AgentPhase {
            phase,
            note: String::new(),
        });
    }

    /// The chat keeps its own level; a subagent thinks at what its asker chose, from its
    /// chat's level.
    pub(super) async fn effort(&self, config: &Config) -> Option<Effort> {
        let chat = self.model.effort_in(config);
        if self.depth == 0 {
            return chat;
        }
        let asked = match self.state.agent_effort(&self.thread_id).await {
            Ok(asked) => asked,
            Err(error) => {
                warn!("thread {}: {error:#}", self.thread_id);
                None
            }
        };
        Effort::for_subagent(chat, asked)
    }

    /// Tells the clients how full the context is, counted where every `Tokens` event is
    /// (`ContextSource::count`). Called whenever that can change: the thread's start, each
    /// model call, each group of tool results, a compaction, the turn's end and `/undo`.
    /// Counting is for the client to see; a failure here does not touch the thread.
    pub async fn report_tokens(&self) {
        let counted = self
            .context_source()
            .count(&self.state, &self.thread_id)
            .await;
        self.tell_counted(counted);
    }

    /// `report_tokens` for the request a step is about to send, from the conversation it
    /// loaded: the ring moves when the user's message goes out, not when the model's
    /// answer comes back.
    pub(super) async fn report_request(&self, conversation: &Conversation) {
        let counted = self
            .context_source()
            .count_loaded(&self.state, &self.thread_id, conversation)
            .await;
        self.tell_counted(counted);
    }

    fn tell_counted(&self, counted: anyhow::Result<(ThreadTokens, u64)>) {
        match counted {
            Ok((tokens, limit)) => {
                *self.reported_tokens.lock() = Some(tokens);
                self.tell(tokens, limit);
            }
            Err(error) => warn!("cannot count thread tokens: {error:#}"),
        }
    }

    fn tell(&self, tokens: ThreadTokens, limit: u64) {
        *self.told_tokens.lock() = Some(tokens);
        self.emit(ThreadEvent::Tokens { tokens, limit });
    }

    /// The counts last counted, with what the running call streamed so far added as an
    /// estimate, so the ring and a subagent's card grow during a long call and not only
    /// once it ends. Written text and tool arguments go into the context, which the next
    /// request carries; thinking is never sent back, so it adds to what was spent only.
    /// The provider's count replaces the estimate after the call; a call that ends
    /// without one tells the counts as they were (`reasoning` and `written` 0).
    pub(super) fn report_streamed(&self, reasoning: u64, written: u64) {
        let Some(mut tokens) = *self.reported_tokens.lock() else {
            return;
        };
        // The limit as it is now: a model switched since the count tells its own.
        let limit = self.input_limit();
        tokens.context = tokens.context.saturating_add(written);
        let spent = &mut tokens.spent;
        spent.reasoning_tokens = spent.reasoning_tokens.saturating_add(reasoning);
        spent.completion_tokens = spent
            .completion_tokens
            .saturating_add(reasoning)
            .saturating_add(written);
        self.tell(tokens, limit);
    }

    /// Tells the figure last told again every `BEAT` while a turn runs, so a client that
    /// joined late or lost an event converges during a long tool run or a wait, when
    /// nothing else is counted. It counts nothing: everything that changes the context
    /// already tells its own count. Ends only when the turn does and drops it.
    pub(super) async fn beat_tokens(&self) -> Infallible {
        every(BEAT, || {
            let told = *self.told_tokens.lock();
            if let Some(tokens) = told {
                let limit = self.input_limit();
                self.emit(ThreadEvent::Tokens { tokens, limit });
            }
        })
        .await
    }

    /// The turn's totals after one of its model calls, counted here so no client sums
    /// usage. Like the token count, a failure is logged and the turn goes on.
    pub(super) async fn report_progress(&self, turn_id: &str) {
        match self.state.turn_spend(turn_id).await {
            Ok(spend) => self.emit(ThreadEvent::TurnProgress {
                turn_id: turn_id.to_owned(),
                steps: spend.steps,
                tokens: spend.tokens,
                cost_micro_usd: spend.cost_micro_usd,
            }),
            Err(error) => warn!("thread {}: {error:#}", self.thread_id),
        }
    }

    pub fn emit(&self, event: ThreadEvent) {
        // A client that stopped listening does not stop the thread.
        let _ = self.events.send(event);
    }

    /// What this thread's context is counted with; its mailbox shares the same.
    pub fn context_source(&self) -> ContextSource {
        ContextSource {
            tools: Arc::clone(&self.tools),
            scope: self.working_scope(),
            model: Arc::clone(&self.model),
            config: Arc::clone(&self.config),
        }
    }

    pub fn input_limit(&self) -> u64 {
        self.context_source().limit()
    }
}

/// Calls `tell` every `period`, the first time one period from now, until dropped.
async fn every(period: Duration, mut tell: impl FnMut()) -> Infallible {
    let mut beat = tokio::time::interval_at(tokio::time::Instant::now() + period, period);
    beat.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        beat.tick().await;
        tell();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A turn that runs twelve seconds without a count, as a long tool run, hears the
    /// figure twice.
    #[tokio::test(start_paused = true)]
    async fn a_long_turn_hears_the_count_every_beat() {
        let told = std::cell::Cell::new(0);
        let turn = tokio::time::sleep(Duration::from_secs(12));
        tokio::select! {
            () = turn => {}
            never = every(BEAT, || told.set(told.get() + 1)) => match never {},
        }
        assert_eq!(told.get(), 2);
    }
}
