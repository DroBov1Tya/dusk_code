//! The model call with its retries, the tool calls and the hooks around them.

use super::recovery::retry::{Bound, MAX_RETRY_DELAY, retry_delay};
use super::recovery::wait::waits_out;
use super::{Agent, Pace, StepEnd};
use crate::plugins::{HookEvent, hooks::Outcome};
use crate::runtime::agent::{Inbox, Stop, model_call::generation, model_call::thinking, repeats};
use crate::runtime::{ThreadEvent, model_choice::Choice};
use crate::state::{AgentPhase, estimate_bytes, estimate_tokens};
use crate::{
    catalog::{
        history::{Baseline, MAX_REASON_CHARS, counts, plain_line},
        skills::{BUILTIN_PACK, SkillSave, pack_of},
    },
    config::{Config, Effort, Limits},
    providers::{
        ChatRequest, ModelEvent, ModelOutput, ProviderError, ToolCall, is_refused_effort,
        is_unsupported_effort, provider_error,
    },
    state::{KIND_MCP_TOOL, KIND_SKILL, NewSkillChange, Turn, TurnOutcome},
    tools::{Progress, ToolKind, ToolResult},
};
use anyhow::{Context, Result, anyhow};
use dusk_protocol::catalog::{SAVE_MARKER, SkillChange};
use futures::{FutureExt, StreamExt, future::BoxFuture, stream};
use parking_lot::Mutex;
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, Ordering};
use std::{sync::Arc, time::Instant};
use tracing::{info, warn};

/// What the calls after a stop by the user get.
const USER_STOPPED: &str = "not run: the user interrupted the turn";

/// What the calls after a stop by the failure ladder get.
const LADDER_STOPPED: &str = "not run: the turn stopped because the same error kept coming back";

/// Read-only calls of one step that run at once.
const TOGETHER: usize = 8;

/// What a call came to, before its result is stored.
struct Ran {
    content: String,
    outcome: &'static str,
    /// The tool's own result; `None` when the call did not run or was stopped.
    finished: Option<ToolResult>,
    /// The skill changes the call made, told to clients after its result.
    skills: Vec<SkillChange>,
}

impl Ran {
    fn of(result: ToolResult, skills: Vec<SkillChange>) -> Self {
        Self {
            skills,
            content: result.content.clone(),
            outcome: if result.is_error {
                "failed"
            } else {
                "succeeded"
            },
            finished: Some(result),
        }
    }

    fn cancelled(content: &str) -> Self {
        Self {
            content: content.to_owned(),
            outcome: "cancelled",
            finished: None,
            skills: Vec::new(),
        }
    }

    fn failed(content: String) -> Self {
        Self {
            content,
            outcome: "failed",
            finished: None,
            skills: Vec::new(),
        }
    }
}

/// How far a call of a group came.
#[derive(Default)]
enum Slot {
    /// Not started, or not run at all.
    #[default]
    Idle,
    /// Cut off by a stop while it ran.
    Started(Vec<SkillChange>),
    Done(ToolResult, Vec<SkillChange>),
}

/// What a model call came to after its attempts.
pub struct Called {
    pub output: ModelOutput,
    /// The outer `Err` means the user stopped it while it streamed.
    pub generated: Result<Result<Vec<ToolCall>>, Stop>,
    /// How many times the request was sent, the first included.
    pub attempts: u32,
    /// The text went round and the stream was cut: the characters of it to keep.
    pub chanted: Option<usize>,
}

/// What a running call streamed, told as a token estimate at most every `TELL_EVERY`.
#[derive(Default)]
struct Streamed {
    reasoning: usize,
    written: usize,
    told: Option<tokio::time::Instant>,
}

/// How often the clients hear what a running call streamed: often enough that the
/// context ring moves with a long answer, far less often than the deltas come.
const TELL_EVERY: std::time::Duration = std::time::Duration::from_secs(1);

impl Streamed {
    /// Notes `event`; the estimated reasoning and other written tokens, when due.
    fn observe(&mut self, event: &ModelEvent, now: tokio::time::Instant) -> Option<(u64, u64)> {
        match event {
            ModelEvent::Reasoning(text) => self.reasoning += text.len(),
            ModelEvent::Text(text) => self.written += text.len(),
            ModelEvent::ToolArguments { fragment, .. } => self.written += fragment.len(),
            _ => return None,
        }
        if self
            .told
            .is_some_and(|told| now.duration_since(told) < TELL_EVERY)
        {
            return None;
        }
        self.told = Some(now);
        Some((estimate_bytes(self.reasoning), estimate_bytes(self.written)))
    }
}

impl Agent {
    /// Stores a chat's effort the model's refusal put back, and shows it.
    async fn keep_restored_effort(&self, effort: Option<Effort>) -> anyhow::Result<()> {
        if self.depth > 0 {
            return Ok(());
        }
        self.state.set_chat_effort(&self.thread_id, effort).await?;
        if let Some(choice) = self.model.current() {
            self.emit(ThreadEvent::ModelSelected {
                name: choice.name(),
                input_limit: choice.input_limit(&self.config.current()),
                effort,
            });
        }
        Ok(())
    }

    /// The provider named a window below the one taken for `choice`: the model is taken
    /// at it from now on, so compaction makes the context fit, and a chat shows it.
    pub(super) fn learn_window(&self, choice: &Choice, window: u64) {
        let Some(learned) = self.model.learn_window(choice, window) else {
            return;
        };
        let config = self.config.current();
        info!(
            "thread {}: {} refused the request as past a window of {window} tokens",
            self.thread_id,
            learned.name()
        );
        if self.depth == 0 {
            self.emit(ThreadEvent::ModelSelected {
                name: learned.name(),
                input_limit: learned.input_limit(&config),
                effort: self.model.effort_in(&config),
            });
        }
    }

    /// A subagent's model that already refused the reasoning effort is asked without it.
    /// A chat keeps the level the user set, and its failure says why.
    fn drops_effort(&self, model: &str) -> bool {
        self.depth > 0 && self.effort_refused.lock().as_deref() == Some(model)
    }

    /// Streams the model's response, trying again when the call fails in a way that may
    /// pass and nothing reached the user yet. The `Err` means the user stopped it during
    /// a pause between attempts. The last failure comes back as it was.
    /// With `chant`, the answer's text is read as it streams and cut once one piece of
    /// it came back that many times (`repeats::Chant`).
    pub async fn call_model(
        &self,
        choice: &Choice,
        mut request: ChatRequest<'_>,
        requested_config: &Config,
        chant: Option<u32>,
        inbox: &mut Inbox,
    ) -> Result<Called, Stop> {
        if self.drops_effort(request.model) {
            request.effort = None;
        }
        let limits = self.config.current().limits();
        let idle = std::time::Duration::from_secs(limits.model_timeout_seconds.into());
        // Reasoning that goes round is read as text is, whether or not this step reads
        // the text: a call that thinks in a loop never gets to an answer.
        let reasoning_repeats = limits.text_loops.then_some(limits.text_loop_repeats);
        let started = tokio::time::Instant::now();
        let mut attempt = 1;
        let mut rethought = false;
        // What attempts that ended without the provider's count streamed, as estimated
        // reasoning and written tokens: a call cut while it thought still thought.
        let mut unreported = (0u64, 0u64);
        loop {
            let mut output = ModelOutput::default();
            let events = self.events.clone();
            let mut meter = crate::runtime::agent::model_call::rate::RateMeter::default();
            let mut chant = chant.map(repeats::Chant::new);
            // Wakes the call below once the text went round, which ends the stream.
            let went_round = tokio::sync::Notify::new();
            let mut streamed_out = Streamed::default();
            let streamed = async {
                let generating = generation::generate_reading(
                    &*choice.provider,
                    request,
                    &mut output,
                    idle,
                    reasoning_repeats,
                    |event| {
                        if let Some(tokens_per_sec) = meter.observe(event, Instant::now()) {
                            self.emit(ThreadEvent::OutputRate {
                                tokens_per_sec,
                                window_ms: crate::runtime::agent::model_call::rate::WINDOW
                                    .as_millis() as u64,
                            });
                        }
                        let _ = events.send(ThreadEvent::Model(event.clone()));
                        if let Some((reasoning, written)) =
                            streamed_out.observe(event, tokio::time::Instant::now())
                        {
                            self.report_streamed(reasoning, written);
                        }
                        if let (Some(chant), ModelEvent::Text(text)) = (chant.as_mut(), event)
                            && chant.push(text)
                        {
                            went_round.notify_one();
                        }
                    },
                );
                tokio::select! {
                    generated = generating => generated,
                    () = went_round.notified() => Err(anyhow!("the model's text went round")),
                }
            };
            let mut generated = inbox.race(streamed).await;
            let chanted = chant.as_ref().and_then(repeats::Chant::cut);
            if let Some(tokens_per_sec) = meter.current(Instant::now()) {
                self.emit(ThreadEvent::OutputRate {
                    tokens_per_sec,
                    window_ms: crate::runtime::agent::model_call::rate::WINDOW.as_millis() as u64,
                });
            }
            // The estimate goes once the call ends; the provider's count replaces it.
            if streamed_out.told.is_some() && output.usage.is_none() {
                self.report_streamed(0, 0);
            }
            self.note_health(&choice.provider_name, &output, &generated);
            if output.usage.is_none() {
                let reasoning = estimate_tokens(&output.reasoning);
                unreported.0 = unreported.0.saturating_add(reasoning);
                unreported.1 = unreported
                    .1
                    .saturating_add(reasoning)
                    .saturating_add(estimate_tokens(&output.text));
            }
            let cut = match &generated {
                Ok(Err(error)) if !output.answered() => thinking::overthought(error).copied(),
                _ => None,
            };
            if let Some(cut) = cut {
                warn!(
                    model = request.model,
                    attempt,
                    cause = ?cut.cause,
                    elapsed_ms = u64::try_from(cut.elapsed.as_millis()).unwrap_or(u64::MAX),
                    reasoning_chars = cut.chars,
                    effort = request.effort.map(Effort::name),
                    "thread {}: model call cut while it thought",
                    self.thread_id
                );
            }
            // Thinking without end is tried again once, a level lower where an effort
            // was asked for: the same request often thinks its way out the second time.
            if let Some(cut) = cut
                && !rethought
                && limits.max_attempts > 1
            {
                rethought = true;
                request.effort = request.effort.map(thinking::lower);
                self.emit(ThreadEvent::Retrying {
                    attempt,
                    error: cut.to_string(),
                    kind: crate::providers::ProviderErrorKind::TimedOut,
                    wait_ms: 0,
                    max_attempts: Some(attempt + 1),
                });
                attempt += 1;
                continue;
            }
            if request.effort == Some(Effort::Off)
                && let Ok(Err(error)) = &mut generated
                && is_unsupported_effort(error)
            {
                let mut restored = false;
                let saved = self.config.update(|config| {
                    restored = config.restore_unsupported_effort(requested_config);
                });
                // A chat's own `off` goes back too, or every call would be refused again.
                let own = match self.model.restore_unsupported_effort() {
                    Some(effort) => Some(self.keep_restored_effort(effort).await.map(|()| effort)),
                    None => None,
                };
                let detail = match (own, saved) {
                    (Some(Ok(effort)), _) => format!(
                        "previous reasoning effort restored to {}",
                        effort.map_or("default", Effort::name)
                    ),
                    (Some(Err(save_error)), _) | (None, Err(save_error)) => {
                        format!("cannot restore previous reasoning effort: {save_error:#}")
                    }
                    (None, Ok(config)) if restored => format!(
                        "previous reasoning effort restored to {}",
                        config.effort().map_or("default", Effort::name)
                    ),
                    (None, Ok(_)) => {
                        "reasoning effort changed meanwhile; current setting kept".to_owned()
                    }
                };
                let rejected = std::mem::replace(error, anyhow!("reasoning effort rejected"));
                *error = rejected.context(detail);
            }
            // A subagent's level comes from its asker, not from what its model takes: a
            // model that refuses it is asked once more without one, and from then on.
            let effort_refused = matches!(&generated, Ok(Err(error)) if is_refused_effort(error));
            if effort_refused && self.depth > 0 && request.effort.is_some() && !output.answered() {
                warn!(
                    "thread {}: model {} refused the reasoning effort; asking without it",
                    self.thread_id, request.model
                );
                *self.effort_refused.lock() = Some(request.model.to_owned());
                request.effort = None;
                continue;
            }
            let retry = match &generated {
                Ok(Err(error)) if !output.answered() => provider_error(error)
                    .filter(|failure| failure.kind.is_retryable())
                    .filter(|failure| !self.stores_pause(failure, &limits))
                    .and_then(|failure| {
                        let pause = failure.retry_after.unwrap_or_else(|| retry_delay(attempt));
                        let bound = Bound::of(failure.kind, &limits);
                        bound
                            .allows(attempt, started.elapsed(), pause)
                            .then(|| (format!("{error:#}"), failure, pause, bound))
                    }),
                _ => None,
            };
            let Some((error, failure, pause, bound)) = retry else {
                // Recorded with the call that has a count; one with none records nothing.
                if let Some(usage) = output.usage.as_mut() {
                    usage.reasoning_tokens = usage.reasoning_tokens.saturating_add(unreported.0);
                    usage.completion_tokens = usage.completion_tokens.saturating_add(unreported.1);
                }
                return Ok(Called {
                    output,
                    generated,
                    attempts: attempt,
                    chanted,
                });
            };
            let kind = failure.kind;
            warn!(
                kind = ?kind,
                status = failure.status,
                cause = failure.cause.as_deref(),
                "thread {} model call failed, retry {attempt}: {error}",
                self.thread_id
            );
            self.emit(ThreadEvent::Retrying {
                attempt,
                error,
                kind,
                wait_ms: u64::try_from(pause.as_millis()).unwrap_or(u64::MAX),
                max_attempts: bound.max_attempts(),
            });
            inbox.race(tokio::time::sleep(pause)).await?;
            attempt += 1;
        }
    }

    /// A turn that may wait for its provider stores a pause longer than the loop sleeps,
    /// so a restart does not cut it short: the call ends here and the turn waits.
    fn stores_pause(&self, failure: &ProviderError, limits: &Limits) -> bool {
        limits.wait_for_provider
            && waits_out(failure.kind)
            && failure
                .retry_after
                .is_some_and(|after| after > MAX_RETRY_DELAY)
    }

    /// What a call says of its provider's health: a failure that is the provider's, or
    /// an answer. A stop says nothing.
    fn note_health(
        &self,
        provider: &str,
        output: &ModelOutput,
        generated: &Result<Result<Vec<ToolCall>>, Stop>,
    ) {
        let now = dusk_protocol::system::now_ms();
        let failure = match generated {
            Ok(Err(error)) => provider_error(error).map(|failure| failure.kind),
            Ok(Ok(_)) | Err(_) => None,
        };
        // A refused request was still answered; so was a call that wrote something.
        let answered = matches!(generated, Ok(Ok(_))) || failure.is_some() || output.answered();
        let fault = failure.filter(|kind| kind.is_providers_fault());
        let changed = match fault {
            Some(kind) => self.health.failed(provider, kind, now),
            None if answered => self.health.answered(provider, now),
            None => false,
        };
        match fault {
            Some(kind) if changed => info!("provider {provider} fails: {kind:?}"),
            None if changed => info!("provider {provider} answers"),
            _ => {}
        }
    }

    /// Runs the calls of a step and says how the step ended.
    pub(super) async fn run_calls(
        &self,
        turn: &Turn,
        calls: &[ToolCall],
        config: &Arc<Config>,
        inbox: &mut Inbox,
    ) -> StepEnd {
        match self.call_tools(turn, calls, config, inbox).await {
            Err(error) => StepEnd::Answered(TurnOutcome::failed(format!("{error:#}"))),
            Ok(Some(stop)) => StepEnd::Stopped(stop, TurnOutcome::Interrupted(None)),
            Ok(None) => StepEnd::CalledTools,
        }
    }

    /// Calls run in order, each result stored as soon as it is known, except that a run
    /// of read-only calls runs together and has its results stored in call order once
    /// all are in. After a stop, by the user or by the same error coming back too often,
    /// the rest are not run, but each still gets a result, because the model expects one
    /// per call. An error means a result could not be stored.
    pub(super) async fn call_tools(
        &self,
        turn: &Turn,
        calls: &[ToolCall],
        config: &Arc<Config>,
        inbox: &mut Inbox,
    ) -> Result<Option<Stop>> {
        let together = config.limits().parallel_reads;
        self.repeats.lock().step(&turn.turn_id);
        let mut stop = None;
        let mut surprised = false;
        let mut rest = calls;
        while !rest.is_empty() {
            let size = if together {
                self.reads_at_start(rest)
            } else {
                1
            };
            let (group, after) = rest.split_at(size);
            rest = after;
            let mut refused = Vec::new();
            for call in group {
                refused.push(self.refusal(turn, call, stop.is_some()).await?);
            }
            let running: Vec<usize> = (0..group.len())
                .filter(|&index| refused[index].is_none())
                .collect();
            let (mut slots, stopped) = self.run_group(group, &running, config, inbox).await;
            // The app closes: the group's results are not stored, as a stopped process
            // would not have, so the restart finds its calls open and decides on them.
            if stopped == Some(Stop::Closing) {
                return Ok(stopped);
            }
            stop = stop.or(stopped);
            for (index, call) in group.iter().enumerate() {
                let ran = match refused[index].take() {
                    Some(ran) => ran,
                    None => match std::mem::take(&mut slots[index]) {
                        // A call that ran keeps its result unless an earlier one of its
                        // group stopped the turn on repeated errors: as when run one by
                        // one, it would not have run.
                        Slot::Done(result, skills)
                            if !self.repeats.lock().stopping(&turn.turn_id) =>
                        {
                            Ran::of(result, skills)
                        }
                        Slot::Done(_, skills) => Ran {
                            skills,
                            ..Ran::cancelled(LADDER_STOPPED)
                        },
                        Slot::Started(skills) => Ran {
                            skills,
                            ..Ran::cancelled("stopped: the user interrupted the turn")
                        },
                        Slot::Idle => Ran::cancelled(USER_STOPPED),
                    },
                };
                surprised |= self.settle(turn, call, config, ran).await?;
            }
            // The group's results are in the context now; it is counted once for them.
            self.report_tokens().await;
        }
        let planned = std::mem::replace(
            &mut *self.pace.lock(),
            if surprised {
                Pace::Rethink
            } else {
                Pace::Follow
            },
        ) == Pace::Plan;
        // The turn's first calls end its planning, as they end the planning pace. A
        // subagent that keeps its own phase moved it itself; one that does not, as most
        // reviewers, would show planning to the end.
        let keeps_own = calls.iter().any(|call| call.name == "agent_state");
        if planned && !keeps_own && self.phase().await == Some(AgentPhase::Planning) {
            self.runtime_phase(AgentPhase::Executing).await;
        }
        Ok(stop)
    }

    /// How many calls at the start of `calls` run together: the read-only ones, else one.
    fn reads_at_start(&self, calls: &[ToolCall]) -> usize {
        let reads = calls
            .iter()
            .take_while(|call| self.tools.read_only(&call.name, &call.arguments))
            .count();
        reads.max(1)
    }

    /// Why a call does not run, as the result it gets instead; `None` when it runs.
    /// Each call gets a result, so the model learns why the rest did not run.
    async fn refusal(&self, turn: &Turn, call: &ToolCall, stopped: bool) -> Result<Option<Ran>> {
        if stopped {
            return Ok(Some(Ran::cancelled(USER_STOPPED)));
        }
        if self.repeats.lock().stopping(&turn.turn_id) {
            return Ok(Some(Ran::cancelled(LADDER_STOPPED)));
        }
        let denied = match self.hooks.is_empty() {
            true => None,
            false => {
                let within = self.tools.calls_within(&call.name, &call.arguments);
                let base = json!({ "thread": self.thread_id, "depth": self.depth });
                let checked = self
                    .hooks
                    .before_tool(&call.name, &call.arguments, &within, &base);
                checked.await
            }
        };
        Ok(denied.map(|denied| Ran::failed(format!("error: {denied}"))))
    }

    /// Runs `group[i]` for each `i` in `running`, at most `TOGETHER` at once, until all are
    /// done or the user stops them. Each slot says how far its call came, so a stop keeps
    /// the results of the calls that finished.
    async fn run_group(
        &self,
        group: &[ToolCall],
        running: &[usize],
        config: &Arc<Config>,
        inbox: &mut Inbox,
    ) -> (Vec<Slot>, Option<Stop>) {
        let mut slots: Vec<Slot> = group.iter().map(|_| Slot::Idle).collect();
        let started: Vec<AtomicBool> = group.iter().map(|_| AtomicBool::new(false)).collect();
        let baselines: Vec<Mutex<Option<Baseline>>> =
            group.iter().map(|_| Mutex::new(None)).collect();
        let stopped = {
            let slots = &mut slots;
            let started = &started;
            let baselines = &baselines;
            let work = async move {
                // Boxed, or the compiler cannot show the spawned turn is `Send`.
                let calls: Vec<BoxFuture<'_, (usize, ToolResult)>> = running
                    .iter()
                    .map(|&index| {
                        async move {
                            started[index].store(true, Ordering::Relaxed);
                            (
                                index,
                                self.run_call(&group[index], config, &baselines[index])
                                    .await,
                            )
                        }
                        .boxed()
                    })
                    .collect();
                let mut calls = stream::iter(calls).buffer_unordered(TOGETHER);
                while let Some((index, result)) = calls.next().await {
                    slots[index] = Slot::Done(result, Vec::new());
                }
            };
            inbox.race(work).await.err()
        };
        // Recorded after the race, so a stop cannot lose a change.
        for (index, slot) in slots.iter_mut().enumerate() {
            let before = baselines[index].lock().take();
            let mut told = Vec::new();
            let mut notices = Vec::new();
            if let Some(before) = before {
                for (info, line) in self.record_skills(&group[index], before).await {
                    notices.push(line);
                    told.push(info);
                }
            }
            match slot {
                Slot::Done(result, skills) => {
                    // One line for each skill changed, at the end of the result.
                    for line in notices {
                        result.content.push_str(&format!("\n{line}"));
                    }
                    *skills = told;
                }
                Slot::Idle if started[index].load(Ordering::Relaxed) => {
                    *slot = Slot::Started(told);
                }
                _ => {}
            }
        }
        (slots, stopped)
    }

    /// Runs one call. A call that may write leaves its skill baseline in `baseline`,
    /// outside this future, so the changes are recorded after the call whether it ended
    /// or was stopped (see `run_group`).
    async fn run_call(
        &self,
        call: &ToolCall,
        config: &Arc<Config>,
        baseline: &Mutex<Option<Baseline>>,
    ) -> ToolResult {
        self.emit(ThreadEvent::ToolStarted(call.clone()));
        let progress = Progress {
            call_id: call.id.clone(),
            events: self.events.clone(),
        };
        // An MCP tool's read-only claim comes from its server, so it is watched anyway.
        if !self.tools.read_only(&call.name, &call.arguments)
            || self.tools.kind_of(&call.name) == Some(ToolKind::Mcp)
        {
            let start = self.skill_watch.before().await;
            *baseline.lock() = start;
        }
        let scope = self.working_scope();
        let began = Instant::now();
        let mut result = self.tools.call(call, &scope, config, progress).await;
        self.hooks.record(
            "tool.call",
            json!({
                "tool": call.name,
                "duration_ms": began.elapsed().as_millis() as u64,
                "ok": !result.is_error,
            }),
        );
        // The notice is the core's alone: a marker a tool printed is not believed.
        if result
            .content
            .lines()
            .any(|line| line.starts_with(SAVE_MARKER))
        {
            let kept: Vec<_> = result
                .content
                .lines()
                .filter(|line| !line.starts_with(SAVE_MARKER))
                .collect();
            result.content = kept.join("\n");
        }
        result
    }

    /// Records what the call changed in skills, in the main state, and gives each row as
    /// clients see it with the notice line for the result.
    async fn record_skills(&self, call: &ToolCall, before: Baseline) -> Vec<(SkillChange, String)> {
        let mut told = Vec::new();
        for change in self.skill_watch.changed(before).await {
            self.skill_changed(&change.skill);
            let (added, removed) = counts(change.before.as_deref().unwrap_or(""), &change.after);
            let line = format!("+{added} -{removed} lines");
            let described = match (call.name.as_str(), call.arguments["description"].as_str()) {
                ("run_command", Some(text)) => {
                    plain_line(without_skill_name(text, &change.skill), MAX_REASON_CHARS)
                }
                _ => String::new(),
            };
            let mut reason = if described.is_empty() {
                line
            } else {
                described
            };
            if pack_of(&change.skill).as_deref() == Some(BUILTIN_PACK) {
                reason = plain_line(&format!("built-in skill: {reason}"), MAX_REASON_CHARS);
            }
            let notice = SkillSave {
                name: change.skill.clone(),
                action: change.action,
            };
            let recorded = self
                .skill_state
                .record_skill_change(NewSkillChange {
                    skill: change.skill,
                    thread_id: self.thread_id.clone(),
                    call_id: call.id.clone(),
                    action: change.action,
                    reason,
                    before: change.before,
                    after: change.after,
                })
                .await;
            let stored = match recorded {
                Ok(id) => self.skill_state.skill_change(id).await,
                Err(error) => Err(error),
            };
            match stored {
                Ok(Some(row)) => told.push((row.info(), notice.stored())),
                Ok(None) => {}
                Err(error) => warn!("cannot record the skill change: {error:#}"),
            }
        }
        told
    }

    /// Everything after a call is known: hooks, counts, the note on a repeat, the stored
    /// result and the events. Says whether the call did not succeed.
    async fn settle(
        &self,
        turn: &Turn,
        call: &ToolCall,
        config: &Arc<Config>,
        ran: Ran,
    ) -> Result<bool> {
        let Ran {
            mut content,
            outcome,
            finished,
            skills,
        } = ran;
        let shaped = finished
            .as_ref()
            .filter(|_| config.limits().shape_output)
            .and_then(|result| self.tools.shape(&call.name, &call.arguments, result));
        if finished.is_some() && !self.hooks.is_empty() {
            let details =
                json!({ "tool": call.name, "arguments": call.arguments, "result": content });
            let notes = self.run_hooks(HookEvent::AfterTool, Some(&call.name), details);
            for note in notes.await.context {
                content.push_str(&format!("\n\n{note}"));
            }
        }
        let rerun = finished
            .as_ref()
            .filter(|_| config.limits().rerun_hint)
            .and_then(|result| self.tools.rerun(&call.name, &call.arguments, result));
        if let Some(line) = rerun {
            content.push_str(&format!("\n\n{line}"));
        }
        // Durable usage counts: skills loaded and MCP tools called, when the call
        // ran and did not fail.
        if finished.is_some() && outcome != "failed" {
            if let Some(skill) = self.tools.loaded_skill(&call.name, &call.arguments) {
                self.skill_loaded(&skill);
                if let Err(error) = self
                    .state
                    .record_item_use(Some(&self.thread_id), KIND_SKILL, &skill)
                    .await
                {
                    warn!("cannot count the skill use: {error:#}");
                }
            } else if self.tools.kind_of(&call.name) == Some(ToolKind::Mcp)
                && let Err(error) = self
                    .state
                    .record_item_use(Some(&self.thread_id), KIND_MCP_TOOL, call.name.as_str())
                    .await
            {
                warn!("cannot count the MCP tool use: {error:#}");
            }
        }
        let notice = match &finished {
            Some(result) => {
                let limits = config.limits();
                let read_only = self.tools.read_only(&call.name, &call.arguments);
                let unwatched = call.name == "run_command"
                    && self.state.take_unwatched(&self.thread_id, &call.id);
                let facts = repeats::Facts {
                    read_only,
                    writes_project: self.tools.writes_project(&call.name, &call.arguments),
                    unwatched,
                    ledger: self.ledger_count(call, &limits).await,
                    edits: self.call_edits(call, read_only, &limits).await,
                    outside: matches!(
                        self.tools.kind_of(&call.name),
                        Some(crate::tools::ToolKind::Computer | crate::tools::ToolKind::Mcp)
                    ),
                };
                let mut repeats = self.repeats.lock();
                repeats.note(&turn.turn_id, call, result, &content, &facts, &limits)
            }
            None => None,
        };
        if let Some(notice) = &notice {
            content.push_str(&format!("\n\n{}", notice.note));
        }
        // A pass that ended a loop is written down before the result is stored, so the
        // lesson note is decided once, with the result, as the other notes are.
        let limits = config.limits();
        let solved = finished
            .as_ref()
            .filter(|_| limits.episodes)
            .and_then(|result| self.repeats.lock().solved(&turn.turn_id, call, result));
        if let Some(solved) = &solved {
            self.notice_repeat(&turn.turn_id, solved.count).await;
        }
        if let Some(solved) = solved
            && self.record_fixed(&turn.turn_id, call, &solved).await
            && limits.episode_lesson
        {
            content.push_str(&format!("\n\n{}", repeats::lesson_note(solved.count)));
            self.repeats.lock().ask_lesson(&turn.turn_id);
        }
        // What hooks and the repeat note added goes to the model shaped or not.
        let shaped = shaped.zip(finished.as_ref()).and_then(|(shaped, result)| {
            let notes = content.strip_prefix(result.content.as_str())?;
            Some((shaped, notes.to_owned()))
        });
        let (artifacts, exit_code) = finished
            .as_ref()
            .map_or((Vec::new(), None), |r| (r.artifacts.clone(), r.exit_code));
        let stored = self.state.record_tool_result_with_outcome(
            &turn.turn_id,
            &call.id,
            content,
            artifacts,
            outcome,
            exit_code,
        );
        let stored = stored.await.context("cannot store the tool result")?;
        if let Some((shaped, notes)) = shaped {
            self.send_shaped(&stored, shaped, &notes).await;
        }
        if call.name == "ask_user"
            && let Some(result) = &finished
            && !result.is_error
            && let Some(question) = call.arguments["question"].as_str()
        {
            self.asking.lock().push(question.to_owned());
        }
        // A visible result must already be available when the thread is reopened.
        if let Some(result) = finished {
            self.emit(ThreadEvent::ToolFinished {
                call_id: call.id.clone(),
                result,
            });
        }
        for change in skills {
            self.emit(ThreadEvent::SkillChanged(change));
        }
        // A re-plan needs no pace of its own: its call failed, so the next step
        // already runs at the effort set (`Pace::Rethink`).
        if let Some(notice) = notice {
            self.emit(ThreadEvent::RepeatNotice {
                rung: notice.rung,
                count: notice.count,
            });
        }
        Ok(outcome != "succeeded")
    }

    /// The change ledger's count for the thread, for a test run when the test re-run
    /// rule reads it; None otherwise or when it cannot be read.
    async fn ledger_count(&self, call: &ToolCall, limits: &Limits) -> Option<u64> {
        if !(limits.test_reruns && limits.record_changes && repeats::is_test_run(call)) {
            return None;
        }
        match self.state.change_count(&self.thread_id).await {
            Ok(count) => Some(count),
            Err(error) => {
                warn!("cannot count the thread's changes: {error:#}");
                None
            }
        }
    }

    /// What the call changed in the project by the change ledger, when the no-progress
    /// rule reads it; None otherwise or when it cannot be read.
    async fn call_edits(
        &self,
        call: &ToolCall,
        read_only: bool,
        limits: &Limits,
    ) -> Option<Vec<(String, String)>> {
        if read_only || !(limits.no_progress && limits.record_changes) {
            return None;
        }
        match self.state.call_changes(&self.thread_id, &call.id).await {
            Ok(edits) => Some(edits),
            Err(error) => {
                warn!("cannot read what a call changed: {error:#}");
                None
            }
        }
    }

    /// Runs the plugins' hooks of `event` with what every hook is told about the thread.
    pub async fn run_hooks(
        &self,
        event: HookEvent,
        tool: Option<&str>,
        mut details: Value,
    ) -> Outcome {
        details["thread"] = json!(self.thread_id);
        details["depth"] = json!(self.depth);
        self.hooks.run(event, tool, details).await
    }

    /// Runs the hooks of `event` and keeps the notes they give for the model to read.
    pub async fn hook_notes(&self, event: HookEvent, details: Value) -> Result<()> {
        if self.hooks.is_empty() {
            return Ok(());
        }
        for note in self.run_hooks(event, None, details).await.context {
            self.state
                .add_system_message(&self.thread_id, &note)
                .await?;
        }
        Ok(())
    }
}

/// The description without a leading `skill <name>:`, which the row says already.
fn without_skill_name<'a>(text: &'a str, skill: &str) -> &'a str {
    let start = text.trim_start();
    let named = start
        .get(..5)
        .filter(|word| word.eq_ignore_ascii_case("skill"))
        .map(|_| start[5..].trim_start())
        .and_then(|rest| {
            rest.get(..skill.len())
                .filter(|name| name.eq_ignore_ascii_case(skill))
                .map(|_| rest[skill.len()..].trim_start())
        })
        .and_then(|rest| rest.strip_prefix(':'));
    named.map_or(text, str::trim_start)
}

#[cfg(test)]
mod streamed_tests {
    use super::*;

    /// Forty deltas over four seconds are told four times: the first at once, then one
    /// a second, each with all that streamed so far.
    #[tokio::test(start_paused = true)]
    async fn a_long_stream_is_told_about_once_a_second() {
        let start = tokio::time::Instant::now();
        let mut streamed = Streamed::default();
        let told: Vec<(u64, u64)> = (0..40u64)
            .filter_map(|at| {
                let now = start + std::time::Duration::from_millis(at * 100);
                let delta = ModelEvent::Text("four".into());
                streamed.observe(&delta, now)
            })
            .collect();
        assert_eq!(told, [(0, 1), (0, 11), (0, 21), (0, 31)]);
        let thought = streamed.observe(
            &ModelEvent::Reasoning("four".into()),
            start + TELL_EVERY * 4,
        );
        assert_eq!(thought, Some((1, 40)));
    }
}
