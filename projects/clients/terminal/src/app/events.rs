//! How the core's events change the client state.

use dusk_protocol::{
    model::ModelEvent,
    thread::{RetryRow, ThreadEvent, TurnStatus, retry_row, turn_spend},
};

use std::time::Instant;

use super::{Activity, App, Entry, Focus, Tone};

impl App {
    pub fn apply(&mut self, event: ThreadEvent) {
        self.suggestion.hear(&event);
        // The chat folds the event as every client's does, and says the same lines. This
        // client shows its own message as it sends it, and a goal's note its own way.
        if !matches!(
            event,
            ThreadEvent::UserMessage(_) | ThreadEvent::Goal { .. }
        ) {
            self.transcript.apply(event.clone());
        }
        // The chat did not take the user's message in: it is told that no question waits.
        if matches!(event, ThreadEvent::UserMessage(_)) {
            self.transcript.answered();
        }
        // The retry row is the footer's activity: one state, replaced in place. Events
        // that end it hand over to the arms below, which name the next activity.
        match retry_row(&event) {
            Some(RetryRow::Show(retry)) => {
                self.activity = Activity::Retrying(retry, Instant::now())
            }
            Some(RetryRow::Clear) if matches!(self.activity, Activity::Retrying(..)) => {
                self.activity = Activity::Thinking;
            }
            _ => {}
        }
        // A team's delivery or a turn's commits change what the status bar's git line says.
        if matches!(
            event,
            ThreadEvent::Team(_) | ThreadEvent::Branch(_) | ThreadEvent::TurnFinished(_)
        ) {
            self.git_stale = true;
        }
        if let Some(spend) = turn_spend(&event) {
            self.turn_spend = spend;
        }
        match event {
            // Crash recovery may admit a pending request already in the snapshot.
            ThreadEvent::UserMessage(message)
                if self.thread_id.as_deref() == Some(message.thread_id.as_str())
                    && self.sent_ids.insert(message.message_id.clone()) =>
            {
                // Recalled, a message that starts with `!` must not come back as a command.
                let content = match message.content.starts_with('!') {
                    true => format!("\\{}", message.content),
                    false => message.content,
                };
                self.sent.push(content);
            }
            ThreadEvent::UserMessage(_) => {}
            ThreadEvent::ModelSelected {
                name,
                input_limit,
                effort,
            } => {
                self.model = name.clone();
                self.provider_available = true;
                self.limit = input_limit;
                self.effort = effort;
                self.own_model = Some(super::OwnModel {
                    name,
                    limit: input_limit,
                    effort,
                });
            }
            ThreadEvent::LocalUnsent(message) => {
                if self.local_unsent.iter().any(|item| item.id == message.id) {
                    return;
                }
                // Another key may have arrived before this persistence event.
                if let Some(index) = self.transcript.entries.iter().rposition(
                    |entry| matches!(entry, Entry::User { text, .. } if *text == message.content),
                ) {
                    self.transcript.remove(index);
                    self.focus = Focus::Input;
                }
                self.show_local_unsent(message);
            }
            ThreadEvent::NoModel => {
                self.provider_available = false;
                self.transcript.notice(
                    "You can go on reading this chat; /connect or /model chooses a provider.",
                    Tone::Info,
                );
            }
            ThreadEvent::TurnStarted(turn) => {
                self.turn_running = true;
                self.activity = Activity::Thinking;
                self.turn_started_at = Some(turn.started_at);
                self.last_turn_duration_ms = None;
                self.last_turn_spend = None;
                self.output_samples.clear();
            }
            ThreadEvent::Model(ModelEvent::Reasoning(text)) => {
                self.provider_available = true;
                self.record_output(&text);
                if !self.compacting {
                    self.activity = Activity::Thinking;
                }
            }
            ThreadEvent::Model(ModelEvent::Text(text)) if self.compacting => {
                self.provider_available = true;
                self.record_output(&text);
            }
            ThreadEvent::Model(ModelEvent::Text(text)) => {
                self.provider_available = true;
                self.record_output(&text);
                self.activity = Activity::Writing;
            }
            ThreadEvent::ToolStarted(call) => {
                self.activity = Activity::Tool(call.name.clone());
            }
            ThreadEvent::ToolFinished { .. } => {
                self.jobs_stale = true;
                self.changes_stale = true;
                self.activity = Activity::Thinking;
            }
            ThreadEvent::TurnFinished(turn) => {
                self.overview_stale = true;
                self.changes_stale = true;
                self.turn_to_sum = Some(turn.turn_id.clone());
                self.turn_running = false;
                self.last_turn_duration_ms = turn
                    .finished_at
                    .map(|finished| finished.saturating_sub(turn.started_at).max(0));
                self.last_turn_spend = Some(dusk_protocol::thread::TurnSpend::of(&turn));
                self.turn_started_at = None;
                self.output_samples.clear();
                match turn.status {
                    TurnStatus::Interrupted => self.transcript.notice("stopped", Tone::Info),
                    // `TurnFailed` came just before and said why.
                    TurnStatus::Failed => {}
                    _ => {
                        if let Some(ms) = self.last_turn_duration_ms {
                            let took = dusk_protocol::thread::duration_words(ms);
                            self.transcript
                                .notice(format!("Worked for {took}"), Tone::Info);
                        }
                    }
                }
            }
            ThreadEvent::TurnFailed(failure) => tracing::warn!("{}", failure.text()),
            ThreadEvent::TitleChanged { title } => self.title = Some(title),
            ThreadEvent::Pins(pins) => self.pins = pins,
            ThreadEvent::AgentsCleared(agents) => self.agents_cleared(agents),
            ThreadEvent::Branch(branch) => self.branch = branch,
            ThreadEvent::Pulls(pulls) => self.pulls = pulls,
            ThreadEvent::CompactionStarted => {
                self.compacting = true;
                self.activity = Activity::Compacting;
            }
            ThreadEvent::CompactionFinished(_) | ThreadEvent::CompactionFailed { .. } => {
                self.compacting = false;
                self.after_compaction();
            }
            ThreadEvent::Tokens { tokens, limit } => {
                self.tokens = tokens;
                self.limit = limit;
            }
            ThreadEvent::ContextTooLarge { .. } => self
                .transcript
                .notice("/compact makes it smaller.", Tone::Info),
            ThreadEvent::Forked { summary } => self.forked = Some(summary),
            ThreadEvent::Undone { text } => self.undone = Some(text),
            ThreadEvent::Failed(error) => {
                tracing::warn!("thread stopped: {error}");
                self.stop_work();
            }
            ThreadEvent::SubagentStarted {
                thread_id,
                agent,
                task,
                effort,
                model,
                task_id,
                ..
            } => {
                let parent = self.thread_id.clone();
                self.start_subagent(thread_id, agent, task, (effort, model), parent, task_id);
            }
            ThreadEvent::Subagent { thread_id, event } => self.apply_subagent(&thread_id, *event),
            ThreadEvent::FromJob(_) => self.jobs_stale = true,
            ThreadEvent::Tasks(tasks) => self.tasks = tasks,
            // A task of the plan moved: the member rows and the task's lines follow it.
            ThreadEvent::TaskChanged(task) => {
                match self
                    .tasks
                    .iter_mut()
                    .find(|known| known.task_id == task.task_id)
                {
                    Some(known) => *known = *task,
                    None => self.tasks.push(*task),
                }
                self.overview_stale = true;
            }
            ThreadEvent::Team(team) => {
                self.team_heard(team, false);
                self.overview_stale = true;
            }
            ThreadEvent::Goal {
                goal,
                note,
                started,
            } => self.goal_changed(goal, note, started),
            ThreadEvent::Question(question) => self.ask_question(question),
            ThreadEvent::Approval(request) => self.ask_approval(request, None),
            ThreadEvent::ApprovalClosed { id } => self.close_approval(id),
            ThreadEvent::ArbiterDecided {
                what,
                allow,
                reason,
            } => self.arbiter_decided(what, allow, reason, false),
            ThreadEvent::Idle => {
                self.turn_running = false;
                self.activity = Activity::Idle;
                self.turn_started_at = None;
                self.output_samples.clear();
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::app::tabs::tests::app;
    use dusk_protocol::thread::{ThreadEvent, Turn, TurnStatus};

    fn turn(id: &str, status: TurnStatus, steps: u32) -> Turn {
        Turn {
            turn_id: id.into(),
            thread_id: "t".into(),
            last_sequence: 1,
            response_message_id: None,
            status,
            started_at: 1_000,
            finished_at: (status != TurnStatus::Running).then_some(2_000),
            error_message: None,
            waiting: None,
            steps,
            tokens: 0,
            cost_micro_usd: 0,
        }
    }

    /// The sidebar's "last turn" counted the thread's calls, so it grew turn after turn;
    /// it now counts those of the turn its time is of.
    #[test]
    fn the_last_turn_counts_its_own_calls() {
        let mut app = app();
        app.thread_id = Some("t".into());
        for (id, steps) in [("a", 3), ("b", 1)] {
            app.apply(ThreadEvent::TurnStarted(turn(id, TurnStatus::Running, 0)));
            app.apply(ThreadEvent::TurnProgress {
                turn_id: id.into(),
                steps,
                tokens: 10,
                cost_micro_usd: 0,
            });
            assert_eq!(app.shown_turn_spend().map(|spend| spend.steps), Some(steps));
            app.apply(ThreadEvent::TurnFinished(turn(
                id,
                TurnStatus::Completed,
                steps,
            )));
            app.apply(ThreadEvent::Idle);
            assert_eq!(app.shown_turn_spend().map(|spend| spend.steps), Some(steps));
        }
    }

    /// A member's card froze at its first turn's time: a new turn on its thread, such
    /// as a rework, makes it work again with a timer that runs for that turn.
    #[test]
    fn a_new_turn_on_an_agent_thread_works_again() {
        let mut app = app();
        app.start_subagent(
            "m".into(),
            "general".into(),
            "work".into(),
            (None, None),
            None,
            None,
        );
        app.apply_subagent(
            "m",
            ThreadEvent::TurnFinished(turn("a", TurnStatus::Completed, 1)),
        );
        app.apply_subagent("m", ThreadEvent::Idle);
        assert!(!app.agents_at_work());
        let card = &mut app.subagents[0];
        // The first turn ended a minute ago.
        card.started_at -= 60_000;
        card.finished_at = card.finished_at.map(|at| at - 30_000);
        app.apply_subagent(
            "m",
            ThreadEvent::TurnStarted(turn("b", TurnStatus::Running, 0)),
        );
        assert!(app.agents_at_work());
        let card = &app.subagents[0];
        assert!(card.is_working() && card.finished_at.is_none());
        assert!(
            card.elapsed_ms() < 30_000,
            "times the new turn: {}",
            card.elapsed_ms()
        );
        app.apply_subagent(
            "m",
            ThreadEvent::TurnFinished(turn("b", TurnStatus::Completed, 1)),
        );
        assert!(!app.subagents[0].is_working());
    }
}
