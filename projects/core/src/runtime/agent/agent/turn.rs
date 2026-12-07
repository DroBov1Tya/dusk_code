//! A turn: starting it, running it, and what joins it from outside.

use super::checks::judge::Judged;
use super::recovery::wait::Waited;
use super::{Agent, Pace, StepEnd};
use crate::plugins::HookEvent;
use crate::runtime::agent::{Inbox, Keep, Stop};
use crate::runtime::{ThreadEvent, thread::Conversation};
use crate::state::{AgentPhase, Goal, GoalStatus, PendingMessage, Turn, TurnOutcome, TurnStatus};
use anyhow::Result;
use dusk_protocol::thread::{AUTO_COMPACT_OFF_HINT, TurnWait};
use serde_json::json;
use tracing::{info, warn};

/// Compactions a step that does not fit the model's context gets before the turn fails.
const MAX_SHRINKS: u32 = 2;

/// Steps taken again after a tool call written as text, so a model that keeps doing it
/// cannot spend the turn.
const MAX_STRANDED: u32 = 2;

/// Steps taken again after the model's text went round; the step after them streams
/// whole, so text read wrongly as a loop never ends the turn or loses its calls.
const MAX_CHANTED: u32 = 2;

impl Agent {
    /// Starts a turn when something is queued and the context fits the input limit.
    pub async fn start_turn(&self) -> Result<Option<Turn>> {
        if self.model.current().is_none() {
            return Ok(None);
        }
        // Nothing archived runs, whatever was queued before the chat was put away.
        if self.state.thread_archived(&self.thread_id).await? {
            return Ok(None);
        }
        let stub_results = self.config.current().limits().sends_stubs();
        let mut conversation =
            Conversation::load(&self.state, &self.thread_id, stub_results).await?;
        if !conversation.has_queued() {
            return Ok(None);
        }
        self.take_up_mode(&conversation).await;
        let config = self.config_now().await;
        // Before the size check: what it drops may be what lets the turn fit. Only over a
        // context loaded with its stubs, so no result gets a second one.
        if stub_results {
            self.drop_old_outputs(&mut conversation, &config.limits())
                .await;
        }
        let specs = self.tools.specs(&self.working_scope(), &config);
        if self
            .context_too_large(&conversation, &specs, 0, false)
            .is_some()
        {
            return Ok(None);
        }
        if self.depth == 0 {
            self.follow_mode(&conversation).await?;
        }
        let turn = self.state.start_turn(&self.thread_id).await?;
        if let Some(turn) = &turn {
            info!("thread {} turn {} starts", self.thread_id, turn.turn_id);
            self.begin_skill_check(&conversation, &turn.turn_id).await;
            *self.pace.lock() = Pace::Plan;
            self.emit(ThreadEvent::TurnStarted(turn.clone()));
            let mut started = self.model_fields();
            started["depth"] = json!(self.depth);
            self.hooks.record("turn.start", started);
            self.hook_notes(HookEvent::TurnStart, json!({})).await?;
            // A new task starts with planning; a paused one goes on.
            match self.phase().await {
                None | Some(AgentPhase::Done) => self.runtime_phase(AgentPhase::Planning).await,
                Some(AgentPhase::Paused) => self.runtime_phase(AgentPhase::Executing).await,
                Some(_) => {}
            }
        }
        Ok(turn)
    }

    /// A chat takes up the prompt of its mode when a turn starts, so a switch, or an
    /// edit of the prompt, applies from the next turn. The cached prefix changes once
    /// then, and only then.
    pub(super) async fn follow_mode(&self, conversation: &Conversation) -> Result<()> {
        let (mode, prompt) = self.mode_prompt().await?;
        if conversation.prompt() != Some(prompt.as_str()) {
            info!("thread {} takes up the {mode} prompt", self.thread_id);
            self.state
                .add_system_message(&self.thread_id, &prompt)
                .await?;
        }
        Ok(())
    }

    /// Runs the turn to its end and records it. Returns why it stopped early, if it did,
    /// and how it ended.
    pub async fn run_turn(
        &self,
        turn: &Turn,
        inbox: &mut Inbox,
    ) -> Result<(Option<Stop>, TurnStatus)> {
        self.run_turn_from(turn, inbox, None).await
    }

    /// The same, for a turn whose step already ended as `first` says.
    #[tracing::instrument(
        name = "turn",
        skip_all,
        fields(thread = %turn.thread_id, turn = %turn.turn_id, depth = self.depth)
    )]
    pub(super) async fn run_turn_from(
        &self,
        turn: &Turn,
        inbox: &mut Inbox,
        first: Option<StepEnd>,
    ) -> Result<(Option<Stop>, TurnStatus)> {
        // The context figure is told again while the turn runs, however long a step takes.
        tokio::select! {
            ended = self.turn_steps(turn, inbox, first) => ended,
            never = self.beat_tokens() => match never {},
        }
    }

    async fn turn_steps(
        &self,
        turn: &Turn,
        inbox: &mut Inbox,
        mut first: Option<StepEnd>,
    ) -> Result<(Option<Stop>, TurnStatus)> {
        // The user's stop and the context's compaction end a long run, not a step count.
        let outcome;
        let mut stop = None;
        // When the provider waits in a row began, while one is stored with the turn.
        let mut waiting_since = match turn.waiting {
            Some(TurnWait::Provider { since, .. }) => Some(since),
            _ => None,
        };
        // Compactions of a context too large for the step at hand.
        let mut shrunk = 0;
        // The context the size check after the last step read, while nothing changed it.
        let mut loaded = None;
        // Steps taken again for a call written as text, and the note for the next one.
        let mut stranded = 0;
        let mut note = None;
        // Steps taken again for text that went round.
        let mut chanted = 0;
        loop {
            // A failed step ends the turn as failed; the thread itself goes on.
            let step = match first.take() {
                Some(end) => Ok(end),
                None => {
                    let waited = waiting_since.is_some();
                    let reads_text = chanted < MAX_CHANTED;
                    let loaded = loaded.take();
                    self.step(turn, inbox, waited, loaded, note.clone(), reads_text)
                        .await
                }
            };
            let end = match step {
                Ok(end) => end,
                Err(error) => {
                    outcome = TurnOutcome::failed(format!("{error:#}"));
                    break;
                }
            };
            // The note stays for a step taken again after a compaction.
            if !matches!(end, StepEnd::TooLarge(_)) {
                note = None;
            }
            // A step that called tools had its answer, which ended the wait it followed.
            if matches!(end, StepEnd::CalledTools) {
                waiting_since = None;
                shrunk = 0;
            }
            // The same error came back too often: another step would only spend the turn.
            // A stop by the user wins, so only a step that went on to the next is checked.
            let repeated = match end {
                StepEnd::CalledTools => self.repeats.lock().take_stop(&turn.turn_id),
                _ => None,
            };
            // A re-plan came to nothing (steps with nothing new, a cycle going on): only a
            // judge may end the turn for that; otherwise its advice is the next note.
            let stalled = match end {
                StepEnd::CalledTools if repeated.is_none() => {
                    let limits = self.config.current().limits();
                    self.repeats.lock().take_stall(&turn.turn_id, &limits)
                }
                _ => None,
            };
            let repeated = match stalled {
                Some(stall) => match self.judge_stall(turn, &stall, inbox).await {
                    Judged::Stuck(why) => Some(why),
                    Judged::Redirect(advice) => {
                        note = Some(advice);
                        None
                    }
                    Judged::Goes => None,
                    Judged::Stopped(reason) => {
                        stop = Some(reason);
                        outcome = TurnOutcome::Interrupted(None);
                        break;
                    }
                },
                None => repeated,
            };
            if let Some(why) = repeated {
                outcome = TurnOutcome::Failed(dusk_protocol::thread::TurnFailure {
                    error: why,
                    provider: None,
                });
                break;
            }
            // Read at each step, so a switch in the settings reaches a running turn.
            let auto_compact = self.config.current().limits().auto_compact;
            match end {
                // Tool results are what fills the context, so it is checked after each.
                StepEnd::CalledTools => match self.compact_if_needed(Some(turn), inbox).await {
                    Ok(checked) => match self.take_agent_messages().await {
                        // A message taken in changed the context: the step loads it.
                        Ok(admitted) => {
                            loaded = checked.filter(|_| !admitted);
                            continue;
                        }
                        Err(error) => {
                            outcome = TurnOutcome::failed(format!("{error:#}"));
                            break;
                        }
                    },
                    Err(reason) => {
                        stop = Some(reason);
                        outcome = TurnOutcome::Interrupted(None);
                    }
                },
                StepEnd::Wait(error, failure) => {
                    let waited = self.wait_for_provider(turn, &error, waiting_since, inbox);
                    match waited.await {
                        Ok(Waited::Again { since }) => {
                            waiting_since = Some(since);
                            continue;
                        }
                        Ok(Waited::Stopped(reason)) => {
                            stop = Some(reason);
                            outcome = TurnOutcome::Interrupted(None);
                        }
                        Ok(Waited::Spent) => outcome = TurnOutcome::Failed(failure),
                        Err(error) => outcome = TurnOutcome::failed(format!("{error:#}")),
                    }
                }
                StepEnd::TooLarge(_) if shrunk < MAX_SHRINKS && auto_compact => {
                    shrunk += 1;
                    // A tail kept the first time may be what does not fit; the second
                    // time everything goes.
                    let keep = match shrunk {
                        1 => Keep::Tail,
                        _ => Keep::Nothing,
                    };
                    info!(
                        "thread {} turn {}: the context is too large, compaction {shrunk}",
                        self.thread_id, turn.turn_id
                    );
                    match self.compact(None, keep, Some(turn), inbox).await {
                        None => continue,
                        Some(reason) => {
                            stop = Some(reason);
                            outcome = TurnOutcome::Interrupted(None);
                        }
                    }
                }
                StepEnd::TooLarge(mut failure) => {
                    // Off, nothing compacted on its own: the user is told how to go on.
                    if !auto_compact {
                        let error = failure.error.trim_end_matches('.');
                        failure.error = format!("{error}. {AUTO_COMPACT_OFF_HINT}");
                    }
                    outcome = TurnOutcome::Failed(failure);
                }
                StepEnd::Stranded(text, _) if stranded < MAX_STRANDED => {
                    stranded += 1;
                    // The step ended the provider wait it followed.
                    waiting_since = None;
                    note = Some(text);
                    continue;
                }
                // An empty answer cannot be stored, and the call never ran.
                StepEnd::Stranded(_, answer) if answer.content.trim().is_empty() => {
                    outcome = TurnOutcome::failed(
                        "the model kept writing tool calls as text that could not run",
                    );
                }
                StepEnd::Stranded(_, answer) => outcome = TurnOutcome::Completed(answer),
                StepEnd::Chanted(text) => {
                    chanted += 1;
                    waiting_since = None;
                    note = Some(text);
                    continue;
                }
                StepEnd::Answered(answer) => outcome = answer,
                StepEnd::Stopped(reason, partial) => {
                    stop = Some(reason);
                    outcome = partial;
                }
            }
            break;
        }
        // The app closes: the turn is left running as a stopped process leaves it, so
        // the restart goes on with it or asks, rather than a stop the user never made.
        if stop == Some(Stop::Closing) {
            info!(
                "thread {} turn {} left for the restart: the app closes",
                self.thread_id, turn.turn_id
            );
            return Ok((stop, TurnStatus::Running));
        }
        if let TurnOutcome::Completed(answer) = &outcome {
            self.store_lesson(&turn.turn_id, &answer.content).await;
        }
        let failure = match &outcome {
            TurnOutcome::Failed(failure) => Some(failure.clone()),
            _ => None,
        };
        let Some(turn) = self.save_turn_end(turn, outcome).await? else {
            return Ok((stop, TurnStatus::Failed));
        };
        let took = turn.finished_at.unwrap_or(turn.started_at) - turn.started_at;
        match &turn.error_message {
            Some(error) => warn!(
                "thread {} turn {} {:?} after {took} ms: {error}",
                self.thread_id, turn.turn_id, turn.status
            ),
            None => info!(
                "thread {} turn {} {:?} after {took} ms",
                self.thread_id, turn.turn_id, turn.status
            ),
        }
        // What the turn changed is counted and its facts marked stale, in the background.
        if self.config.current().limits().project_graph {
            crate::project::graph::refresh_soon(
                std::sync::Arc::clone(&self.state),
                self.scope.cwd().to_owned(),
                crate::tools::console::skipped_folders(&self.scope),
            );
        }
        let status = turn.status;
        let ended = match status {
            TurnStatus::Completed => Some(AgentPhase::Done),
            TurnStatus::Failed | TurnStatus::Interrupted => Some(AgentPhase::Paused),
            TurnStatus::Running => None,
        };
        // An answer is the end of the task, unless the agent paused itself to wait.
        let now = self.phase().await;
        if let Some(phase) = ended
            && now.is_some_and(AgentPhase::is_open)
        {
            self.runtime_phase(phase).await;
        }
        let details = json!({ "status": format!("{status:?}").to_lowercase() });
        let mut ended = self.model_fields();
        for (field, value) in [
            ("status", details["status"].clone()),
            ("depth", json!(self.depth)),
            ("duration_ms", json!(took.max(0))),
            ("steps", json!(turn.steps)),
            ("tokens", json!(turn.tokens)),
            ("cost_micro_usd", json!(turn.cost_micro_usd)),
        ] {
            ended[field] = value;
        }
        self.hooks.record("turn.end", ended);
        // A turn whose step failed ends normally for the runner; without this the clients
        // would show it as done with no word of why there is no answer. It is the one
        // event of the failure: `Failed` stays for a thread that stops.
        if let Some(failure) = failure {
            let kind = match failure.provider {
                Some(provider) => format!("provider.{:?}", provider.kind).to_lowercase(),
                None => "turn".to_owned(),
            };
            self.hooks.record("error", json!({ "kind": kind }));
            self.emit(ThreadEvent::TurnFailed(failure));
        }
        self.emit(ThreadEvent::TurnFinished(turn));
        self.report_tokens().await;
        self.hook_notes(HookEvent::TurnEnd, details).await?;
        Ok((stop, status))
    }

    /// The model and provider the agent answers on, for a usage event.
    fn model_fields(&self) -> serde_json::Value {
        let choice = self.model.current();
        json!({
            "model": choice.as_ref().map(|choice| choice.model.id.clone()),
            "provider": choice.map(|choice| choice.provider_name),
        })
    }

    /// Only a chat has a goal, and only the user sets it.
    pub async fn active_goal(&self) -> Result<Option<Goal>> {
        if self.depth > 0 {
            return Ok(None);
        }
        let goal = self.state.goal(&self.thread_id).await?;
        Ok(goal.filter(|goal| goal.status == GoalStatus::Active))
    }

    /// Messages from other agents join the running turn, so the next step reads them,
    /// and so does the answer to the question on the user's screen. Anything else the
    /// user sent waits for the next turn. Says whether anything joined.
    pub(super) async fn take_agent_messages(&self) -> Result<bool> {
        let mut admitted = false;
        for pending in self.state.pending_messages(&self.thread_id).await? {
            if pending.from_thread_id.is_none() && pending.from_job_id.is_none() {
                if self.answers_question(&pending.content) {
                    self.take_answer(&pending).await?;
                    admitted = true;
                }
                continue;
            }
            self.admit(&pending, Admit::MID_TURN).await?;
            admitted = true;
        }
        Ok(admitted)
    }

    /// Adds a sent message to the thread, with its effect on the goal, and tells the
    /// clients. `admit` says what else taking it in does.
    pub(crate) async fn admit(&self, pending: &PendingMessage, admit: Admit) -> Result<()> {
        let admitted = self.state.admit_if_waiting(&self.thread_id, pending);
        let Some(message) = admitted.await? else {
            return Ok(());
        };
        let from_user = message.from_thread_id.is_none() && message.from_job_id.is_none();
        if admit.title && message.from_job_id.is_none() {
            self.title_from_first_message(&message).await?;
        }
        if admit.user_hook && from_user {
            let details = json!({ "text": message.content });
            self.hook_notes(HookEvent::UserMessage, details).await?;
        }
        self.emit(ThreadEvent::Queued {
            message_id: message.message_id.clone(),
        });
        self.emit(if message.from_job_id.is_some() {
            ThreadEvent::FromJob(message)
        } else if message.from_thread_id.is_some() {
            ThreadEvent::FromAgent(message)
        } else {
            ThreadEvent::UserMessage(message)
        });
        Ok(())
    }

    pub(super) fn answers_question(&self, content: &str) -> bool {
        // Several questions asked in a row are answered by one message, in any order.
        self.asking
            .lock()
            .iter()
            .any(|question| content.starts_with(&format!("QUESTION: {question}\n")))
    }

    pub(super) async fn take_answer(&self, pending: &PendingMessage) -> Result<()> {
        self.asking.lock().clear();
        self.admit(pending, Admit::MID_TURN).await
    }
}

/// What taking a message in does beyond adding it and its goal effect.
#[derive(Clone, Copy)]
pub(crate) struct Admit {
    /// Name an untitled thread after it, unless it is a job's result.
    pub title: bool,
    /// Run the `UserMessage` hook for a message the user wrote.
    pub user_hook: bool,
}

impl Admit {
    /// Between turns: the message starts the thread's work.
    pub(crate) const BETWEEN_TURNS: Self = Self {
        title: true,
        user_hook: true,
    };
    /// Into a running turn: another agent's message, or the answer to a question asked
    /// in it, which the turn's step reads next.
    pub(crate) const MID_TURN: Self = Self {
        title: false,
        user_hook: false,
    };
}
