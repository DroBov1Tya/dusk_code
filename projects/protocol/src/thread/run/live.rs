//! What a thread is doing right now, for the one indicator every client shows while it
//! works. `LiveTurn` keeps the few signals the events carry; `activity` turns them into a
//! kind and its words. The clients draw the kinds each in their own way, and none of them
//! chooses the kind itself.

use crate::model::ModelEvent;
use crate::thread::{Retry, RetryRow, ThreadEvent, TurnWait, retry_row};
use crate::tools::{
    DESCRIPTION, call_description, is_agent_tool, is_edit_tool, phrase, reasoning_title,
    streamed_path, streamed_string, tidy_description,
};

/// After this long without a word from the core, a thinking turn counts as stalled.
pub const STALLED_AFTER_MS: i64 = 30_000;

/// The tool that writes the plan.
const PLAN_TOOL: &str = "tasks";
/// How much of a streaming edit call is kept to find its path: the path comes first.
const DRAFT_BYTES: usize = 2048;
/// The end of a path the row names; a longer one keeps its file's name.
const PATH_CHARS: usize = 48;
/// How much of a reasoning line is kept to find a title in; a title is short.
const THOUGHT_LINE_BYTES: usize = 512;

/// A call of an edit tool the model is still writing: its place among the step's calls,
/// its arguments so far, and the file they name and what it does once those are known.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Draft {
    index: u32,
    arguments: String,
    path: Option<String>,
    description: Option<String>,
}

/// A tool call that runs: its ID, its tool, and what it does in the model's words.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Running {
    id: String,
    name: String,
    description: Option<String>,
}

/// The kinds of work a client tells apart. Each has a look of its own; `Writing` and
/// `WaitingForUser` are drawn without motion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkKind {
    /// Before anything shows, while the model reasons, and between steps.
    Thinking,
    /// The answer's text is streaming: the text arriving is the signal.
    Writing,
    /// The plan is being written or changed.
    Planning,
    /// Tools run: the step list is the indicator.
    Steps,
    /// Agents below the thread work while it waits for them. `started` counts the agents
    /// of this burst, those done among them.
    Agents { working: u32, started: u32 },
    /// An approval, a question or a decision is open.
    WaitingForUser,
    /// The context is being summarized.
    Compacting,
    /// The provider makes the turn wait, or a model call is tried again.
    Held,
}

/// What the indicator shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Work {
    pub kind: WorkKind,
    /// The words beside the mark, such as "Thinking" or "Running a command".
    pub label: String,
    /// Nothing came for `STALLED_AFTER_MS` while the model was to speak.
    pub stalled: bool,
    /// What the work is concretely, in the model's words: the running call's
    /// `description` ("Find where sessions are created"), or while it thinks the title of
    /// its latest reasoning section. One masked line; `None` when the model said nothing,
    /// and then `label` alone says it.
    pub description: Option<String>,
}

/// What the model streamed last, since the last step.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Stream {
    #[default]
    Nothing,
    Reasoning,
    Text,
    /// A tool call is being written; true when it is the plan's.
    Call(bool),
}

/// The live signals of one thread. Feed it every event of the thread with `apply`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LiveTurn {
    running: bool,
    waiting: Option<TurnWait>,
    compacting: bool,
    /// The model call being tried again and when its event came.
    retry: Option<(Retry, i64)>,
    /// The tools that run, oldest first.
    tools: Vec<Running>,
    stream: Stream,
    /// The reasoning line streaming now, to find a section title in.
    thought_line: String,
    /// The title of the latest reasoning section since the model last did anything else.
    thought: Option<String>,
    /// The file edit the model is writing the call of, until the call starts.
    draft: Option<Draft>,
    approvals: Vec<u64>,
    questions: u32,
    /// The agents of this burst by thread, and whether each is at work.
    agents: Vec<(String, bool)>,
    agents_on: bool,
    /// When the last event came.
    heard: i64,
}

impl LiveTurn {
    /// Request `id` was answered here; the core's close may come later or not at all.
    pub fn close_approval(&mut self, id: u64) {
        self.approvals.retain(|open| *open != id);
    }

    /// Takes the open requests `later`, followed live, knows of.
    pub fn merge_approvals(&mut self, later: &LiveTurn) {
        for id in &later.approvals {
            if !self.approvals.contains(id) {
                self.approvals.push(*id);
            }
        }
    }

    /// Takes in `event`, which came at `now` (Unix milliseconds, the client's clock).
    pub fn apply(&mut self, event: &ThreadEvent, now: i64) {
        self.heard = now;
        match retry_row(event) {
            Some(RetryRow::Show(retry)) => self.retry = Some((retry, now)),
            Some(RetryRow::Clear) => self.retry = None,
            None => {}
        }
        // An agent's request at any depth waits on the user as the chat's own does.
        match event.deepest().1 {
            ThreadEvent::Approval(request) if !self.approvals.contains(&request.id) => {
                self.approvals.push(request.id)
            }
            ThreadEvent::ApprovalClosed { id } => self.approvals.retain(|open| open != id),
            _ => {}
        }
        match event {
            ThreadEvent::TurnStarted(turn) => {
                self.running = true;
                self.waiting = turn.waiting;
                self.tools.clear();
                self.stream = Stream::Nothing;
                self.forget_thought();
                self.draft = None;
                self.questions = 0;
            }
            ThreadEvent::TurnRunning(turn) | ThreadEvent::TurnWaiting(turn) => {
                self.running = true;
                self.waiting = turn.waiting;
            }
            ThreadEvent::TurnFinished(_) | ThreadEvent::Idle | ThreadEvent::Failed(_) => {
                self.running = false;
                self.waiting = None;
                self.compacting = false;
                self.retry = None;
                self.tools.clear();
                self.stream = Stream::Nothing;
                self.forget_thought();
                self.draft = None;
            }
            ThreadEvent::Model(ModelEvent::Reasoning(delta)) => {
                self.stream = Stream::Reasoning;
                self.think(delta);
            }
            ThreadEvent::Model(ModelEvent::Text(_)) => {
                self.stream = Stream::Text;
                self.forget_thought();
            }
            ThreadEvent::Model(ModelEvent::ToolCall { index, name, .. }) => {
                self.stream = Stream::Call(name == PLAN_TOOL);
                self.forget_thought();
                self.draft = is_edit_tool(name).then(|| Draft {
                    index: *index,
                    ..Draft::default()
                });
            }
            ThreadEvent::Model(ModelEvent::ToolArguments { index, fragment }) => {
                if let Some(draft) = &mut self.draft
                    && draft.index == *index
                    && (draft.path.is_none() || draft.description.is_none())
                    && draft.arguments.len() < DRAFT_BYTES
                {
                    draft.arguments.push_str(fragment);
                    if draft.path.is_none() {
                        draft.path = streamed_path(&draft.arguments);
                    }
                    if draft.description.is_none() {
                        draft.description = streamed_string(&draft.arguments, DESCRIPTION)
                            .and_then(|text| tidy_description(&text));
                    }
                }
            }
            ThreadEvent::ToolStarted(call) => {
                self.tools.push(Running {
                    id: call.id.clone(),
                    name: call.name.clone(),
                    description: call_description(&call.arguments),
                });
                self.stream = Stream::Nothing;
                self.forget_thought();
                self.draft = None;
            }
            ThreadEvent::ToolFinished { call_id, .. } => {
                self.tools.retain(|running| running.id != *call_id);
                self.stream = Stream::Nothing;
            }
            ThreadEvent::CompactionStarted => self.compacting = true,
            ThreadEvent::CompactionFinished(_) | ThreadEvent::CompactionFailed { .. } => {
                self.compacting = false;
            }
            ThreadEvent::Question(_) => self.questions += 1,
            ThreadEvent::UserMessage(_) => self.questions = 0,
            ThreadEvent::SubagentStarted { thread_id, .. } => {
                self.agents.retain(|(id, _)| id != thread_id);
                self.agents.push((thread_id.clone(), true));
            }
            ThreadEvent::Subagent { thread_id, event } => {
                let working = match **event {
                    ThreadEvent::TurnStarted(_) => true,
                    ThreadEvent::Idle | ThreadEvent::Failed(_) | ThreadEvent::TurnFailed(_) => {
                        false
                    }
                    _ => return,
                };
                if let Some(agent) = self.agents.iter_mut().find(|(id, _)| id == thread_id) {
                    agent.1 = working;
                }
            }
            ThreadEvent::AgentsWorking(on) => {
                self.agents_on = *on;
                // The burst is over: the next agent starts a new count.
                if !on {
                    self.agents.clear();
                }
            }
            _ => {}
        }
    }

    /// The agent of `thread_id` stopped without an event of its own, as a team's end
    /// stops a member that never ran: the working row stops counting it.
    pub fn agent_stopped(&mut self, thread_id: &str) {
        if let Some(agent) = self.agents.iter_mut().find(|(id, _)| id == thread_id) {
            agent.1 = false;
        }
    }

    /// Follows the reasoning: a line that starts bold is the title of a new section.
    fn think(&mut self, delta: &str) {
        for c in delta.chars() {
            if c == '\n' {
                self.take_title();
                self.thought_line.clear();
            } else if self.thought_line.len() < THOUGHT_LINE_BYTES {
                self.thought_line.push(c);
            }
        }
        self.take_title();
    }

    fn take_title(&mut self) {
        if let Some(title) = reasoning_title(&self.thought_line) {
            self.thought = Some(title);
        }
    }

    /// The model moved on from its reasoning: the next thought starts without a title.
    fn forget_thought(&mut self) {
        self.thought_line.clear();
        self.thought = None;
    }

    /// The user answered every question on the client's side; the message is on its way.
    pub fn answered(&mut self) {
        self.questions = 0;
    }

    /// A model call is being tried again.
    pub fn retrying(&self) -> bool {
        self.retry.is_some()
    }

    /// The turn of this thread runs, whatever the agents below it do.
    pub fn running(&self) -> bool {
        self.running
    }

    fn agents(&self) -> Option<(u32, u32)> {
        let working = self.agents.iter().filter(|(_, working)| *working).count() as u32;
        let started = self.agents.len() as u32;
        if working > 0 {
            Some((working, started))
        } else {
            // The core says agents work that this client never saw start.
            self.agents_on.then_some((1, started.max(1)))
        }
    }
}

/// What the thread does at `now` (Unix milliseconds), or none when nothing runs: then no
/// indicator shows and nothing moves.
pub fn activity(live: &LiveTurn, now: i64) -> Option<Work> {
    let agents = live.agents();
    // A call tried again is work, whether or not this client saw its turn start.
    if !live.running && !live.compacting && live.retry.is_none() && agents.is_none() {
        return None;
    }
    let described = |kind, label: &str, description: Option<&String>| {
        Some(Work {
            kind,
            label: label.to_owned(),
            stalled: false,
            description: description.cloned(),
        })
    };
    let work = |kind, label: &str| described(kind, label, None);
    // An agent's request waits while the chat's own turn has ended, as a team's does.
    if !live.approvals.is_empty() {
        return work(WorkKind::WaitingForUser, "Waiting for your approval");
    }
    if live.running && live.questions > 0 {
        return work(WorkKind::WaitingForUser, "Waiting for your answer");
    }
    match live.waiting {
        Some(wait @ TurnWait::Decision { .. }) => {
            return work(WorkKind::WaitingForUser, &wait.text(None));
        }
        Some(wait @ TurnWait::Provider { .. }) => {
            return work(WorkKind::Held, &wait.text(Some(now)));
        }
        None => {}
    }
    if let Some((retry, arrived)) = &live.retry {
        let waited = u64::try_from(now.saturating_sub(*arrived)).unwrap_or(0);
        return work(WorkKind::Held, &retry.line(waited));
    }
    if live.compacting {
        return work(WorkKind::Compacting, "Compacting the context");
    }
    let agents_kind = |(working, started): (u32, u32)| {
        let label = match working {
            1 => "1 agent working".to_owned(),
            count => format!("{count} agents working"),
        };
        work(WorkKind::Agents { working, started }, &label)
    };
    if !live.running {
        return agents.and_then(agents_kind);
    }
    if let Some(running) = live.tools.last() {
        // The thread only waits for its agents: they are the work.
        if let Some(agents) = agents
            && live
                .tools
                .iter()
                .all(|running| is_agent_tool(&running.name))
        {
            return agents_kind(agents);
        }
        let description = running.description.as_ref();
        if running.name == PLAN_TOOL {
            return described(WorkKind::Planning, "Updating the plan", description);
        }
        let label = phrase(&running.name, &running.id);
        return described(WorkKind::Steps, label, description);
    }
    if let (Stream::Call(false), Some(draft)) = (live.stream, &live.draft) {
        let label = writing(draft.path.as_deref());
        return described(WorkKind::Steps, &label, draft.description.as_ref());
    }
    match live.stream {
        Stream::Text => work(WorkKind::Writing, "Writing"),
        Stream::Call(true) => work(WorkKind::Planning, "Updating the plan"),
        Stream::Nothing | Stream::Reasoning | Stream::Call(false) => Some(Work {
            kind: WorkKind::Thinking,
            label: "Thinking".to_owned(),
            stalled: now.saturating_sub(live.heard) >= STALLED_AFTER_MS,
            description: live.thought.clone(),
        }),
    }
}

/// The words for a file edit whose call is still streaming: "Writing src/main.rs".
/// The path is the model's text: control characters are left out and a long one keeps
/// its end.
fn writing(path: Option<&str>) -> String {
    let Some(path) = path else {
        return "Writing a file".to_owned();
    };
    let plain: Vec<char> = path.chars().filter(|c| !c.is_control()).collect();
    let skip = plain.len().saturating_sub(PATH_CHARS);
    let shown: String = plain[skip..].iter().collect();
    match skip {
        0 => format!("Writing {shown}"),
        _ => format!("Writing \u{2026}{shown}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ProviderErrorKind, ToolCall};
    use crate::thread::{Turn, TurnStatus};
    use crate::tools::{ApprovalRequest, Question, Request, ToolResult};

    fn turn(waiting: Option<TurnWait>) -> Turn {
        Turn {
            turn_id: "turn".into(),
            thread_id: "thread".into(),
            last_sequence: 1,
            response_message_id: None,
            status: TurnStatus::Running,
            started_at: 0,
            finished_at: None,
            error_message: None,
            waiting,
            steps: 0,
            tokens: 0,
            cost_micro_usd: 0,
        }
    }

    fn started(id: &str, name: &str) -> ThreadEvent {
        ThreadEvent::ToolStarted(ToolCall {
            id: id.into(),
            name: name.into(),
            arguments: serde_json::json!({}),
        })
    }

    fn finished(id: &str) -> ThreadEvent {
        ThreadEvent::ToolFinished {
            call_id: id.into(),
            result: ToolResult::text("ok".into()),
        }
    }

    fn text() -> ThreadEvent {
        ThreadEvent::Model(ModelEvent::Text("word".into()))
    }

    fn agent(thread: &str) -> ThreadEvent {
        ThreadEvent::SubagentStarted {
            call_id: format!("call-{thread}"),
            thread_id: thread.into(),
            agent: "general".into(),
            task: "look".into(),
            effort: None,
            model: None,
            task_id: None,
        }
    }

    fn of_agent(thread: &str, event: ThreadEvent) -> ThreadEvent {
        ThreadEvent::Subagent {
            thread_id: thread.into(),
            event: Box::new(event),
        }
    }

    /// A turn under way, fed `events` one after another at time zero.
    fn live(events: &[ThreadEvent]) -> LiveTurn {
        let mut live = LiveTurn::default();
        live.apply(&ThreadEvent::TurnStarted(turn(None)), 0);
        for event in events {
            live.apply(event, 0);
        }
        live
    }

    fn kind(live: &LiveTurn) -> Option<WorkKind> {
        activity(live, 0).map(|work| work.kind)
    }

    #[test]
    fn nothing_shows_before_a_turn_and_after_it() {
        let mut live = LiveTurn::default();
        assert_eq!(activity(&live, 0), None);
        live.apply(&ThreadEvent::TurnStarted(turn(None)), 0);
        assert!(live.running());
        live.apply(&started("a", "read_file"), 0);
        for end in [
            ThreadEvent::Idle,
            ThreadEvent::TurnFinished(turn(None)),
            ThreadEvent::Failed("gone".into()),
        ] {
            let mut ended = live.clone();
            ended.apply(&end, 0);
            assert_eq!(activity(&ended, 0), None, "{end:?}");
            assert!(!ended.running());
        }
    }

    #[test]
    fn a_turn_thinks_until_something_shows_and_while_it_reasons() {
        let fresh = live(&[]);
        assert_eq!(
            activity(&fresh, 0),
            Some(Work {
                kind: WorkKind::Thinking,
                label: "Thinking".into(),
                stalled: false,
                description: None,
            })
        );
        let reasoning = live(&[ThreadEvent::Model(ModelEvent::Reasoning("hm".into()))]);
        assert_eq!(kind(&reasoning), Some(WorkKind::Thinking));
        // A client that joined a turn under way knows no more than that it runs.
        let mut joined = LiveTurn::default();
        joined.apply(&ThreadEvent::TurnRunning(turn(None)), 0);
        assert_eq!(kind(&joined), Some(WorkKind::Thinking));
    }

    #[test]
    fn thinking_stalls_after_a_long_silence_and_wakes_with_the_next_event() {
        let mut live = live(&[]);
        assert!(!activity(&live, STALLED_AFTER_MS - 1).unwrap().stalled);
        assert!(activity(&live, STALLED_AFTER_MS).unwrap().stalled);
        live.apply(
            &ThreadEvent::Model(ModelEvent::Reasoning("so".into())),
            40_000,
        );
        assert!(!activity(&live, 41_000).unwrap().stalled);
        // A command may run long: that is not a stall.
        live.apply(&started("a", "run_command"), 41_000);
        let running = activity(&live, 400_000).unwrap();
        assert_eq!((running.kind, running.stalled), (WorkKind::Steps, false));
    }

    #[test]
    fn streaming_text_is_writing() {
        let writing = live(&[text()]);
        assert_eq!(
            activity(&writing, 0),
            Some(Work {
                kind: WorkKind::Writing,
                label: "Writing".into(),
                stalled: false,
                description: None,
            })
        );
        // Silence while writing is not flagged: the text itself shows it stopped.
        assert!(!activity(&writing, 90_000).unwrap().stalled);
    }

    #[test]
    fn a_running_tool_is_a_step_named_as_a_person_would() {
        let step = live(&[started("a", "run_command")]);
        let work = activity(&step, 0).unwrap();
        assert_eq!(work.kind, WorkKind::Steps);
        assert_eq!(work.label, phrase("run_command", "a"));
        // Of several at once, the newest names the row; the others still count.
        let mut two = live(&[started("a", "run_command"), started("b", "read_file")]);
        assert_eq!(activity(&two, 0).unwrap().label, phrase("read_file", "b"));
        two.apply(&finished("b"), 0);
        assert_eq!(activity(&two, 0).unwrap().label, phrase("run_command", "a"));
    }

    #[test]
    fn the_plan_is_planning_from_its_first_streamed_piece() {
        let drafting = live(&[ThreadEvent::Model(ModelEvent::ToolCall {
            index: 0,
            id: "p".into(),
            name: "tasks".into(),
        })]);
        assert_eq!(
            activity(&drafting, 0),
            Some(Work {
                kind: WorkKind::Planning,
                label: "Updating the plan".into(),
                stalled: false,
                description: None,
            })
        );
        let running = live(&[started("p", "tasks")]);
        assert_eq!(kind(&running), Some(WorkKind::Planning));
        // Another tool's call being written is still thinking.
        let other = live(&[
            text(),
            ThreadEvent::Model(ModelEvent::ToolCall {
                index: 0,
                id: "r".into(),
                name: "read_file".into(),
            }),
        ]);
        assert_eq!(kind(&other), Some(WorkKind::Thinking));
    }

    #[test]
    fn a_file_edit_names_its_file_while_its_call_streams() {
        let call = ThreadEvent::Model(ModelEvent::ToolCall {
            index: 0,
            id: "e".into(),
            name: "edit_file".into(),
        });
        let piece = |fragment: &str| {
            ThreadEvent::Model(ModelEvent::ToolArguments {
                index: 0,
                fragment: fragment.into(),
            })
        };
        let mut drafting = live(&[call, piece("{\"path\": \"src/")]);
        let work = activity(&drafting, 0).unwrap();
        assert_eq!(
            (work.kind, work.label.as_str()),
            (WorkKind::Steps, "Writing a file")
        );
        drafting.apply(&piece("main.rs\", \"old\": \"fn"), 0);
        assert_eq!(activity(&drafting, 0).unwrap().label, "Writing src/main.rs");
        // The call starts: the step's own phrase takes over.
        drafting.apply(&started("e", "edit_file"), 0);
        assert_eq!(
            activity(&drafting, 0).unwrap().label,
            phrase("edit_file", "e")
        );
    }

    #[test]
    fn agents_are_counted_while_the_thread_only_waits_for_them() {
        let mut live = live(&[
            started("call-a", "ask_agent"),
            agent("a"),
            started("call-b", "ask_agent"),
            agent("b"),
            ThreadEvent::AgentsWorking(true),
        ]);
        assert_eq!(
            activity(&live, 0),
            Some(Work {
                kind: WorkKind::Agents {
                    working: 2,
                    started: 2
                },
                label: "2 agents working".into(),
                stalled: false,
                description: None,
            })
        );
        live.apply(&of_agent("a", ThreadEvent::Idle), 0);
        let one = activity(&live, 0).unwrap();
        assert_eq!(
            (one.kind, one.label.as_str()),
            (
                WorkKind::Agents {
                    working: 1,
                    started: 2
                },
                "1 agent working"
            )
        );
        // The thread does something of its own beside them: that shows.
        live.apply(&started("c", "read_file"), 0);
        assert_eq!(kind(&live), Some(WorkKind::Steps));
        live.apply(&finished("c"), 0);
        // Its turn ends and the agent works on: the indicator stays for the agent.
        live.apply(&ThreadEvent::Idle, 0);
        assert_eq!(
            kind(&live),
            Some(WorkKind::Agents {
                working: 1,
                started: 2
            })
        );
        live.apply(&ThreadEvent::AgentsWorking(false), 0);
        assert_eq!(activity(&live, 0), None);
        // The next burst counts from one.
        live.apply(&agent("c"), 0);
        assert_eq!(
            kind(&live),
            Some(WorkKind::Agents {
                working: 1,
                started: 1
            })
        );
    }

    #[test]
    fn agents_the_client_never_saw_start_still_show() {
        let mut live = LiveTurn::default();
        live.apply(&ThreadEvent::AgentsWorking(true), 0);
        assert_eq!(activity(&live, 0).unwrap().label, "1 agent working");
    }

    #[test]
    fn whatever_waits_for_the_user_comes_first_and_stands_still() {
        let approval = ApprovalRequest {
            id: 7,
            request: Request::Command {
                command: "cargo publish".into(),
            },
            session: None,
            steps: Vec::new(),
            diff: None,
        };
        let mut live = live(&[started("a", "run_command"), ThreadEvent::Approval(approval)]);
        let work = activity(&live, 0).unwrap();
        assert_eq!(
            (work.kind, work.label.as_str()),
            (WorkKind::WaitingForUser, "Waiting for your approval")
        );
        live.apply(&ThreadEvent::ApprovalClosed { id: 7 }, 0);
        assert_eq!(kind(&live), Some(WorkKind::Steps));

        live.apply(
            &ThreadEvent::Question(Question {
                question: "Which?".into(),
                options: vec!["a".into(), "b".into()],
                multiple: false,
            }),
            0,
        );
        assert_eq!(activity(&live, 0).unwrap().label, "Waiting for your answer");
        live.answered();
        assert_eq!(kind(&live), Some(WorkKind::Steps));

        let decision = TurnWait::Decision { since: 0 };
        live.apply(&ThreadEvent::TurnWaiting(turn(Some(decision))), 0);
        let work = activity(&live, 0).unwrap();
        assert_eq!(
            (work.kind, work.label.as_str()),
            (WorkKind::WaitingForUser, "Waiting for your decision")
        );
        live.apply(&ThreadEvent::TurnRunning(turn(None)), 0);
        assert_eq!(kind(&live), Some(WorkKind::Steps));
    }

    #[test]
    fn compacting_has_its_own_kind_with_or_without_a_turn() {
        let mut alone = LiveTurn::default();
        alone.apply(&ThreadEvent::CompactionStarted, 0);
        assert_eq!(
            activity(&alone, 0),
            Some(Work {
                kind: WorkKind::Compacting,
                label: "Compacting the context".into(),
                stalled: false,
                description: None,
            })
        );
        // The summary streams as text; it is still compacting.
        alone.apply(&text(), 0);
        assert_eq!(kind(&alone), Some(WorkKind::Compacting));
        alone.apply(&ThreadEvent::CompactionFailed { error: "no".into() }, 0);
        assert_eq!(activity(&alone, 0), None);

        let mut within = live(&[ThreadEvent::CompactionStarted]);
        assert_eq!(kind(&within), Some(WorkKind::Compacting));
        within.apply(&ThreadEvent::Idle, 0);
        assert_eq!(activity(&within, 0), None);
    }

    #[test]
    fn a_provider_wait_and_a_retry_hold_the_turn_with_their_countdown() {
        let wait = TurnWait::provider(ProviderErrorKind::RateLimited, 0, 60_000).unwrap();
        let mut live = live(&[ThreadEvent::TurnWaiting(turn(Some(wait)))]);
        let work = activity(&live, 48_000).unwrap();
        assert_eq!(work.kind, WorkKind::Held);
        assert_eq!(work.label, wait.text(Some(48_000)));
        live.apply(&ThreadEvent::TurnRunning(turn(None)), 60_000);
        assert_eq!(kind(&live), Some(WorkKind::Thinking));

        live.apply(
            &ThreadEvent::Retrying {
                attempt: 1,
                error: "timeout".into(),
                kind: ProviderErrorKind::Overloaded,
                wait_ms: 8_000,
                max_attempts: Some(3),
            },
            60_000,
        );
        let work = activity(&live, 63_000).unwrap();
        assert_eq!(work.kind, WorkKind::Held);
        assert!(work.label.ends_with("next in 5 s"), "{}", work.label);
        // The call answers: the first model event ends the hold.
        live.apply(&text(), 70_000);
        assert_eq!(kind(&live), Some(WorkKind::Writing));

        // A client that never saw the turn start still shows the retry.
        let mut joined = LiveTurn::default();
        joined.apply(
            &ThreadEvent::Retrying {
                attempt: 2,
                error: "timeout".into(),
                kind: ProviderErrorKind::Overloaded,
                wait_ms: 1_000,
                max_attempts: None,
            },
            0,
        );
        assert_eq!(kind(&joined), Some(WorkKind::Held));
    }

    #[test]
    fn the_kind_follows_the_turn_from_step_to_text_and_back() {
        let mut live = live(&[]);
        let mut seen = vec![kind(&live).unwrap()];
        for event in [
            ThreadEvent::Model(ModelEvent::Reasoning("plan".into())),
            started("a", "read_file"),
            finished("a"),
            text(),
            started("b", "tasks"),
            finished("b"),
            text(),
        ] {
            live.apply(&event, 0);
            seen.push(kind(&live).unwrap());
        }
        use WorkKind::*;
        assert_eq!(
            seen,
            [
                Thinking, Thinking, Steps, Thinking, Writing, Planning, Thinking, Writing
            ]
        );
        // A tool finished while text resumes: writing, whatever ran before.
        live.apply(&started("c", "run_command"), 0);
        live.apply(&finished("c"), 0);
        live.apply(&text(), 0);
        assert_eq!(kind(&live), Some(Writing));
    }

    #[test]
    fn a_new_turn_forgets_the_steps_and_questions_of_the_last() {
        let mut live = live(&[
            started("a", "run_command"),
            ThreadEvent::Question(Question {
                question: "Which?".into(),
                options: vec!["a".into(), "b".into()],
                multiple: false,
            }),
        ]);
        live.apply(&ThreadEvent::TurnStarted(turn(None)), 0);
        assert_eq!(kind(&live), Some(WorkKind::Thinking));
    }

    fn described(id: &str, name: &str, arguments: serde_json::Value) -> ThreadEvent {
        ThreadEvent::ToolStarted(ToolCall {
            id: id.into(),
            name: name.into(),
            arguments,
        })
    }

    fn description(live: &LiveTurn) -> Option<String> {
        activity(live, 0).and_then(|work| work.description)
    }

    #[test]
    fn a_running_call_shows_what_it_does_in_one_masked_line() {
        let call = described(
            "a",
            "run_command",
            serde_json::json!({
                "command": "make",
                "description": "  Build with\n sk-ant-api03-abcdefghijklmnopqrstuvwxyz0123456789 ",
            }),
        );
        let live = live(&[call]);
        let work = activity(&live, 0).unwrap();
        assert_eq!(work.label, phrase("run_command", "a"));
        let shown = work.description.unwrap();
        assert!(shown.starts_with("Build with sk-ant-"), "{shown}");
        assert!(!shown.contains("abcdefghijklmnop"), "{shown}");
        assert!(!shown.ends_with(' '));
    }

    #[test]
    fn a_call_without_a_description_has_only_its_phrase() {
        let mut live = live(&[
            described(
                "a",
                "run_command",
                serde_json::json!({"description": "List"}),
            ),
            described("b", "read_file", serde_json::json!({"path": "a.rs"})),
        ]);
        let work = activity(&live, 0).unwrap();
        assert_eq!(work.label, phrase("read_file", "b"));
        assert_eq!(work.description, None);
        // The newest call ended: the one still running speaks again.
        live.apply(&finished("b"), 0);
        assert_eq!(description(&live).as_deref(), Some("List"));
        live.apply(&finished("a"), 0);
        assert_eq!(description(&live), None);
    }

    #[test]
    fn thinking_shows_the_title_of_its_latest_section() {
        let thought = |text: &str| ThreadEvent::Model(ModelEvent::Reasoning(text.into()));
        let mut live = live(&[thought("**Reading the")]);
        assert_eq!(description(&live), None);
        live.apply(&thought(" store**\n\nThe store keeps"), 0);
        assert_eq!(description(&live).as_deref(), Some("Reading the store"));
        live.apply(
            &thought(" **all** of it.\n\n**Planning the fix**\n\nThen"),
            0,
        );
        assert_eq!(description(&live).as_deref(), Some("Planning the fix"));
        // The model moved on: thinking after the step starts without a title.
        live.apply(&started("a", "read_file"), 0);
        live.apply(&finished("a"), 0);
        assert_eq!(kind(&live), Some(WorkKind::Thinking));
        assert_eq!(description(&live), None);
    }

    #[test]
    fn a_streaming_edit_shows_its_description_once_whole() {
        let piece = |fragment: &str| {
            ThreadEvent::Model(ModelEvent::ToolArguments {
                index: 0,
                fragment: fragment.into(),
            })
        };
        let call = ThreadEvent::Model(ModelEvent::ToolCall {
            index: 0,
            id: "w".into(),
            name: "write_file".into(),
        });
        let mut live = live(&[
            call,
            piece("{\"path\": \"a.rs\", \"description\": \"Add the"),
        ]);
        assert_eq!(activity(&live, 0).unwrap().label, "Writing a.rs");
        assert_eq!(description(&live), None);
        live.apply(&piece(" parser\", \"content\": \"fn"), 0);
        assert_eq!(description(&live).as_deref(), Some("Add the parser"));
    }
}
