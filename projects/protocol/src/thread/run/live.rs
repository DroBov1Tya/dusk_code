//! What a thread is doing right now, for the one indicator every client shows while it
//! works. `LiveTurn` keeps the few signals the events carry; `activity` turns them into a
//! kind and its words. The clients draw the kinds each in their own way, and none of them
//! chooses the kind itself.
//!
//! The words and the look come from what the model opened last and that still runs: a
//! thought, the answer's text, a tool call by its tool's name. `LIVE_KINDS` is the one
//! table of them. A call also carries what it does in the model's words, its
//! `description` (`Work::description`): a client says that over the kind's words while
//! the call is written and runs. Nothing else the model wrote is shown there: not a
//! call's other arguments, not a line of its reasoning.

use crate::model::ModelEvent;
use crate::thread::{Retry, RetryRow, ThreadEvent, TurnWait, retry_row};
use crate::tools::{
    DESCRIPTION, call_description, is_agent_tool, mcp_call, streamed_string, tidy_description,
};

/// After this long without a word from the core, a thinking turn counts as stalled.
pub const STALLED_AFTER_MS: i64 = 30_000;

/// The tool that writes the plan.
const PLAN_TOOL: &str = "tasks";
/// How much of a streaming call is kept to find its description in: it comes early.
const DRAFT_BYTES: usize = 2048;

/// A call the model is still writing: its place among the step's calls, its arguments
/// so far, and what it does once that is known.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Draft {
    index: u32,
    arguments: String,
    description: Option<String>,
    /// The MCP server whose tool it calls.
    server: Option<String>,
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

/// What the model opened last and that still runs, and the states a turn stands in
/// around it. Each has one line in `LIVE_KINDS`: its words and its look.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveKind {
    /// Reasoning, or nothing yet.
    Thinking,
    /// The answer's text is streaming.
    Answering,
    /// A file, the history, a skill or the memory is read.
    Reading,
    /// A file is written or edited.
    Editing,
    /// The project or the Workshop is searched.
    Searching,
    /// A command runs in the shell.
    Command,
    /// A page is fetched or the web is searched.
    Web,
    /// The screen is looked at or worked: a screenshot, a click, typing.
    Screen,
    /// Another agent is asked or told.
    Agent,
    /// The plan is written or changed.
    Planning,
    /// Any other tool, a connector's among them, and one this client does not know.
    Tool,
    /// A request for approval is open.
    Approval,
    /// A question to the user is open.
    Question,
    /// The context is being summarized.
    Compacting,
}

/// The one table of the live line: each kind's words and the look it is drawn in. A
/// client draws a look in its own way (`WorkKind`) and writes the words as they are.
/// The counted lines (agents at work, a provider's wait, a call tried again, a decision
/// of a set time) are made by the program from numbers and are not kinds of a step.
pub const LIVE_KINDS: [(LiveKind, &str, WorkKind); 14] = [
    (LiveKind::Thinking, "Thinking", WorkKind::Thinking),
    (LiveKind::Answering, "Answering", WorkKind::Writing),
    (LiveKind::Reading, "Reading", WorkKind::Steps),
    (LiveKind::Editing, "Editing", WorkKind::Steps),
    (LiveKind::Searching, "Searching", WorkKind::Steps),
    (LiveKind::Command, "Running a command", WorkKind::Steps),
    (LiveKind::Web, "Browsing the web", WorkKind::Steps),
    (LiveKind::Screen, "Using the screen", WorkKind::Steps),
    (LiveKind::Agent, "Working with agents", WorkKind::Steps),
    (LiveKind::Planning, "Updating the plan", WorkKind::Planning),
    (LiveKind::Tool, "Working", WorkKind::Steps),
    (
        LiveKind::Approval,
        "Waiting for your approval",
        WorkKind::WaitingForUser,
    ),
    (
        LiveKind::Question,
        "Waiting for your answer",
        WorkKind::WaitingForUser,
    ),
    (
        LiveKind::Compacting,
        "Compacting the context",
        WorkKind::Compacting,
    ),
];

impl LiveKind {
    /// The kind of a call of `tool`, by the tool's name alone. A connector's tool
    /// (`server__tool`) and a name not listed here are `Tool`: nothing is guessed from
    /// a name someone else chose.
    pub fn of_tool(tool: &str) -> LiveKind {
        if is_agent_tool(tool) {
            return Self::Agent;
        }
        match tool {
            PLAN_TOOL => Self::Planning,
            "read_file" | "read_history" | "load_skill" | "recall" => Self::Reading,
            "edit_file" | "write_file" | "plan_edit" => Self::Editing,
            "search_files" | "search_workshop" => Self::Searching,
            "run_command" | "terminal" | "jobs" => Self::Command,
            "fetch" | "web_fetch" | "web_search" | "navigate" | "browse" => Self::Web,
            "screenshot" | "screen" | "click" | "type_text" | "press_keys" | "scroll"
            | "window_session" | "computer_actions" => Self::Screen,
            _ => Self::Tool,
        }
    }

    fn line(self) -> (&'static str, WorkKind) {
        LIVE_KINDS
            .iter()
            .find(|(kind, ..)| *kind == self)
            .map_or(("Working", WorkKind::Steps), |(_, label, look)| {
                (*label, *look)
            })
    }

    /// The words of the kind on the live line.
    pub fn label(self) -> &'static str {
        self.line().0
    }

    /// The look the kind is drawn in.
    pub fn look(self) -> WorkKind {
        self.line().1
    }

    fn work(self) -> Option<Work> {
        let (label, kind) = self.line();
        Some(Work {
            kind,
            label: label.to_owned(),
            stalled: false,
            description: None,
            server: None,
        })
    }

    /// The kind's work, saying what its call does when the model said so and the MCP
    /// server whose tool it calls.
    fn described(self, description: Option<&String>, server: Option<&String>) -> Option<Work> {
        Some(Work {
            description: description.cloned(),
            server: server.cloned(),
            ..self.work()?
        })
    }
}

/// What the indicator shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Work {
    pub kind: WorkKind,
    /// The kind's words, such as "Thinking" or "Running a command": a kind's own from
    /// `LIVE_KINDS`, or a counted line the program made. Never the model's.
    pub label: String,
    /// Nothing came for `STALLED_AFTER_MS` while the model was to speak.
    pub stalled: bool,
    /// What the step under way does, in the model's words: the `description` of the
    /// call that runs or is being written ("Run the cache tests"), the same line its
    /// step's row shows. A client says it in place of `label`, the kind still told by
    /// its mark. `None` for any other work, thinking among it, and for a call that gave
    /// none: then `label` alone says it.
    pub description: Option<String>,
    /// The MCP server whose tool the step under way calls (`tools::mcp_call`), for a
    /// client to name beside the kind's mark; `None` for any other work.
    pub server: Option<String>,
}

impl Work {
    /// The words the live line says: the step's description, else the kind's words.
    pub fn said(&self) -> &str {
        self.description.as_deref().unwrap_or(&self.label)
    }
}

/// What the model streamed last, since the last step.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Stream {
    #[default]
    Nothing,
    Reasoning,
    Text,
    /// A tool call is being written: its kind, by its tool's name.
    Call(LiveKind),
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
    /// The call the model is writing, until it starts.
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
                self.draft = None;
            }
            ThreadEvent::Model(ModelEvent::Reasoning(_)) => self.stream = Stream::Reasoning,
            ThreadEvent::Model(ModelEvent::Text(_)) => self.stream = Stream::Text,
            ThreadEvent::Model(ModelEvent::ToolCall { index, name, .. }) => {
                self.stream = Stream::Call(LiveKind::of_tool(name));
                self.draft = Some(Draft {
                    index: *index,
                    server: mcp_call(name).map(|(server, _)| server.to_owned()),
                    ..Draft::default()
                });
            }
            ThreadEvent::Model(ModelEvent::ToolArguments { index, fragment }) => {
                if let Some(draft) = &mut self.draft
                    && draft.index == *index
                    && draft.description.is_none()
                    && draft.arguments.len() < DRAFT_BYTES
                {
                    draft.arguments.push_str(fragment);
                    draft.description = streamed_string(&draft.arguments, DESCRIPTION)
                        .and_then(|text| tidy_description(&text));
                }
            }
            ThreadEvent::ToolStarted(call) => {
                self.tools.push(Running {
                    id: call.id.clone(),
                    name: call.name.clone(),
                    description: call_description(&call.arguments),
                });
                self.stream = Stream::Nothing;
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
    let work = |kind, label: &str| {
        Some(Work {
            kind,
            label: label.to_owned(),
            stalled: false,
            description: None,
            server: None,
        })
    };
    // An agent's request waits while the chat's own turn has ended, as a team's does.
    if !live.approvals.is_empty() {
        return LiveKind::Approval.work();
    }
    if live.running && live.questions > 0 {
        return LiveKind::Question.work();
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
        return LiveKind::Compacting.work();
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
    // The call that started last and still runs says what the turn does.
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
        let server = mcp_call(&running.name).map(|(server, _)| server.to_owned());
        return LiveKind::of_tool(&running.name)
            .described(running.description.as_ref(), server.as_ref());
    }
    // Nothing runs: what the model streams now, a call it is still writing among it.
    match live.stream {
        Stream::Text => LiveKind::Answering.work(),
        Stream::Call(kind) => {
            let draft = live.draft.as_ref();
            kind.described(
                draft.and_then(|draft| draft.description.as_ref()),
                draft.and_then(|draft| draft.server.as_ref()),
            )
        }
        Stream::Nothing | Stream::Reasoning => Some(Work {
            stalled: now.saturating_sub(live.heard) >= STALLED_AFTER_MS,
            ..LiveKind::Thinking.work()?
        }),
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
                server: None,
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
                label: "Answering".into(),
                stalled: false,
                description: None,
                server: None,
            })
        );
        // Silence while writing is not flagged: the text itself shows it stopped.
        assert!(!activity(&writing, 90_000).unwrap().stalled);
    }

    #[test]
    fn a_running_tool_is_named_by_its_kind() {
        let step = live(&[started("a", "run_command")]);
        let work = activity(&step, 0).unwrap();
        assert_eq!(work.kind, WorkKind::Steps);
        assert_eq!(work.label, "Running a command");
        // Of several at once, the newest names the row; the others still count.
        let mut two = live(&[started("a", "run_command"), started("b", "read_file")]);
        assert_eq!(activity(&two, 0).unwrap().label, "Reading");
        two.apply(&finished("b"), 0);
        assert_eq!(activity(&two, 0).unwrap().label, "Running a command");
    }

    #[test]
    fn an_mcp_call_names_its_server_while_written_and_while_it_runs() {
        let server = |live: &LiveTurn| activity(live, 0).unwrap().server;
        let drafted = live(&[ThreadEvent::Model(ModelEvent::ToolCall {
            index: 0,
            id: "a".into(),
            name: "pentacore__remember".into(),
        })]);
        assert_eq!(server(&drafted).as_deref(), Some("pentacore"));
        let running = live(&[started("a", "pentacore__remember")]);
        assert_eq!(server(&running).as_deref(), Some("pentacore"));
        assert_eq!(server(&live(&[started("a", "run_command")])), None);
    }

    #[test]
    fn every_kind_has_one_line_of_fixed_words_and_a_look() {
        use LiveKind::*;
        let all = [
            Thinking, Answering, Reading, Editing, Searching, Command, Web, Screen, Agent,
            Planning, Tool, Approval, Question, Compacting,
        ];
        assert_eq!(all.len(), LIVE_KINDS.len());
        for kind in all {
            let lines: Vec<_> = LIVE_KINDS.iter().filter(|line| line.0 == kind).collect();
            assert_eq!(lines.len(), 1, "{kind:?}");
            assert_eq!((kind.label(), kind.look()), (lines[0].1, lines[0].2));
            assert!(!kind.label().is_empty());
        }
        let shown = |kind: LiveKind| (kind.label(), kind.look());
        assert_eq!(shown(Thinking), ("Thinking", WorkKind::Thinking));
        assert_eq!(shown(Answering), ("Answering", WorkKind::Writing));
        assert_eq!(shown(Reading), ("Reading", WorkKind::Steps));
        assert_eq!(shown(Editing), ("Editing", WorkKind::Steps));
        assert_eq!(shown(Searching), ("Searching", WorkKind::Steps));
        assert_eq!(shown(Command), ("Running a command", WorkKind::Steps));
        assert_eq!(shown(Web), ("Browsing the web", WorkKind::Steps));
        assert_eq!(shown(Screen), ("Using the screen", WorkKind::Steps));
        assert_eq!(shown(Agent), ("Working with agents", WorkKind::Steps));
        assert_eq!(shown(Planning), ("Updating the plan", WorkKind::Planning));
        assert_eq!(shown(Tool), ("Working", WorkKind::Steps));
    }

    #[test]
    fn a_tool_is_told_by_its_name_and_an_unknown_one_is_working() {
        use LiveKind::*;
        for (tool, kind) in [
            ("read_file", Reading),
            ("load_skill", Reading),
            ("edit_file", Editing),
            ("write_file", Editing),
            ("plan_edit", Editing),
            ("search_files", Searching),
            ("run_command", Command),
            ("fetch", Web),
            ("screenshot", Screen),
            ("ask_agent", Agent),
            ("tasks", Planning),
            ("github__search_code", Tool),
            ("a_tool_of_next_year", Tool),
            ("", Tool),
        ] {
            assert_eq!(LiveKind::of_tool(tool), kind, "{tool}");
        }
        let unknown = live(&[started("a", "a_tool_of_next_year")]);
        let work = activity(&unknown, 0).unwrap();
        assert_eq!(
            (work.kind, work.label.as_str()),
            (WorkKind::Steps, "Working")
        );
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
                server: None,
            })
        );
        let running = live(&[started("p", "tasks")]);
        assert_eq!(kind(&running), Some(WorkKind::Planning));
        // Another tool's call being written is that tool's kind already.
        let other = live(&[
            text(),
            ThreadEvent::Model(ModelEvent::ToolCall {
                index: 0,
                id: "r".into(),
                name: "read_file".into(),
            }),
        ]);
        assert_eq!(activity(&other, 0).unwrap().label, "Reading");
    }

    #[test]
    fn a_call_being_written_says_its_description_once_it_is_whole() {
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
        let mut drafting = live(&[call, piece("{\"path\": \"src/main.rs\", \"descr")]);
        let editing = |description: Option<&str>| {
            Some(Work {
                kind: WorkKind::Steps,
                label: "Editing".into(),
                stalled: false,
                description: description.map(str::to_owned),
                server: None,
            })
        };
        assert_eq!(activity(&drafting, 0), editing(None));
        drafting.apply(&piece("iption\": \"Say hello\", \"old\": \"fn"), 0);
        assert_eq!(activity(&drafting, 0), editing(Some("Say hello")));
        // The call starts: the same kind, the same words, from the whole call now.
        drafting.apply(
            &ThreadEvent::ToolStarted(ToolCall {
                id: "e".into(),
                name: "edit_file".into(),
                arguments: serde_json::json!({ "path": "src/main.rs", "description": "Say hello" }),
            }),
            0,
        );
        assert_eq!(activity(&drafting, 0), editing(Some("Say hello")));
        assert_eq!(activity(&drafting, 0).unwrap().said(), "Say hello");
        // Without a description the kind's words say it.
        let bare = live(&[started("r", "read_file")]);
        assert_eq!(activity(&bare, 0).unwrap().said(), "Reading");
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
                server: None,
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
                server: None,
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

    /// A step says what its call does in the model's words; nothing else the model
    /// wrote (a call's other arguments, a reasoning section's title) is on the line, and
    /// thinking says Thinking.
    #[test]
    fn a_step_says_its_description_and_thinking_says_thinking() {
        let thought = |text: &str| ThreadEvent::Model(ModelEvent::Reasoning(text.into()));
        let call = |id: &str, name: &str, arguments: serde_json::Value| {
            ThreadEvent::ToolStarted(ToolCall {
                id: id.into(),
                name: name.into(),
                arguments,
            })
        };
        let mut live = live(&[]);
        let mut said = Vec::new();
        for event in [
            thought("**Checking the store**\n\nThe store keeps"),
            call(
                "a",
                "run_command",
                serde_json::json!({ "command": "make", "description": "Build it" }),
            ),
            call(
                "b",
                "read_file",
                serde_json::json!({ "path": "a.rs", "description": "Read the store" }),
            ),
            finished("b"),
            finished("a"),
            call("c", "search_files", serde_json::json!({ "query": "store" })),
            finished("c"),
            thought("**Checking the store**"),
            text(),
        ] {
            live.apply(&event, 0);
            let work = activity(&live, 0).unwrap();
            assert!(!work.label.contains("Build it"), "{}", work.label);
            said.push(work.said().to_owned());
        }
        assert_eq!(
            said,
            [
                "Thinking",
                "Build it",
                "Read the store",
                "Build it",
                "Thinking",
                "Searching",
                "Thinking",
                "Thinking",
                "Answering"
            ]
        );
    }
}
