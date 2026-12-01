//! The client state itself: its fields, how it opens a thread, and its timers.

use std::{
    collections::{HashMap, HashSet, VecDeque},
    time::Instant,
};

use dusk_protocol::client::Status;
use dusk_protocol::system::now_ms;
use dusk_protocol::{
    config::McpStatus,
    model::Effort,
    thread::{Goal, JobInfo, LocalUnsent, Message, MessageRole, Task, ThreadTokens},
};
use ratatui::layout::Rect;

use super::{
    Activity, ApprovalHit, Asked, ButtonHit, ChipHit, EditorHit, Entry, Focus, GoalHit, Input,
    InputRow, Layout, Panel, PathPopup, PluginRow, Poll, Pressed, QueueHit, Selection,
    ShownPreview, SubagentView, Tab, TabHit, Tone, Transcript, TranscriptHit, panels::agents,
};

/// What a chat said it answers on: its own model, not the one new chats start with.
#[derive(Debug, Clone, PartialEq)]
pub struct OwnModel {
    pub name: String,
    pub limit: u64,
    pub effort: Option<Effort>,
}

pub struct App {
    pub model: String,
    /// The open chat's own model, once it told it; with none the status's is shown,
    /// which a new chat starts with.
    pub own_model: Option<OwnModel>,
    /// The chat's mode: its prompt and tools.
    pub mode: String,
    /// The reasoning effort; `None` leaves it to the provider.
    pub effort: Option<Effort>,
    pub provider_available: bool,
    pub local_unsent: Vec<LocalUnsent>,
    pub plugins: Vec<PluginRow>,
    pub thread_id: Option<String>,
    /// The chat about to start is a temporary one; and whether the open one is.
    pub temporary_next: bool,
    pub temporary: bool,
    /// The access mode set by /access for the chat about to start; none keeps the
    /// default. It goes to the core with the first message.
    pub access_next: Option<dusk_protocol::config::ApprovalPolicy>,
    pub title: Option<String>,
    /// The open chat's pins, as the core last listed them.
    pub pins: Vec<dusk_protocol::thread::Pin>,
    pub transcript: Transcript,
    pub input: Input,
    /// What was typed and not sent in the threads that are not shown; `None` is a new one.
    pub drafts: HashMap<Option<String>, Input>,
    /// Every tab in strip order; the shown one's thread is in the fields here and its
    /// slot holds what they held before.
    pub tabs: Vec<Tab>,
    /// The shown tab, by index into `tabs`.
    pub tab: usize,
    pub tab_hits: Vec<TabHit>,
    /// The pull request mark on the top line on the last frame; a click lists them.
    pub pulls_mark: Option<ratatui::layout::Rect>,
    /// The tab, by place on the strip, whose close waits for `y` as its chat works.
    pub closing: Option<usize>,
    /// The chat whose running team an Esc asked to stop; it stops on `y`.
    pub stopping_team: Option<String>,
    pub focus: Focus,
    pub panel: Option<Panel>,
    pub activity: Activity,
    pub tokens: ThreadTokens,
    /// The largest request, until the core reports its own.
    pub limit: u64,
    /// Lines scrolled up from the bottom; near 0 it follows new output.
    pub scroll: usize,
    /// Largest transcript offset on the last drawn frame.
    pub max_scroll: usize,
    /// The transcript's line count and width on the last frame, to tell new output.
    pub drawn_size: (usize, usize),
    /// Height of the transcript on the last frame, for paging.
    pub viewport: usize,
    pub transcript_area: Option<Rect>,
    /// Advances while the agent works, for the spinner.
    pub frame: usize,
    /// The idle screen, while it plays.
    pub screensaver: Option<crate::screensaver::Playing>,
    /// When this run last asked for the newest release, for the updates settings.
    pub update_checked: Option<std::time::Instant>,
    pub pressed: Option<Pressed>,
    /// The folder duskcode runs in, by name, for the status bar.
    pub folder: String,
    /// The folder the shown chat was started in, when the core named one; the status bar
    /// and its git line follow it rather than the folder duskcode runs in.
    pub chat_dir: Option<std::path::PathBuf>,
    /// Something changed the repository, such as a team's delivery: its line is read again
    /// at once rather than at the next tick.
    pub git_stale: bool,
    /// Hidden by F2 when there is room.
    pub sidebar_visible: bool,
    pub sidebar_overlay_open: bool,
    /// The rail has no columns of its own at this size; F2 lays it over the thread.
    pub compact_layout: bool,
    /// `--compact`: the layout of a small screen whatever the size, for a terminal an
    /// editor embeds.
    pub compact: bool,
    /// F1 over a panel: every key of it, one a line, until the next key.
    pub keys_open: bool,
    /// The help's top line in view.
    pub help_row: usize,
    pub sidebar_overlay: Option<Rect>,
    pub sidebar_area: Option<Rect>,
    pub agent_area: Option<Rect>,
    pub mcp_area: Option<Rect>,
    /// The connectors section shows each MCP server; folded, a summary.
    pub connectors_open: bool,
    /// Each open task's block on the last drawn frame, to unfold it with a click.
    pub task_hits: Vec<(Rect, String)>,
    /// Tasks unfolded to show their steps.
    pub unfolded_tasks: Vec<String>,
    pub agent_scroll: usize,
    pub mcp_scroll: usize,
    pub agent_max_scroll: usize,
    pub mcp_max_scroll: usize,
    pub transcript_hits: Vec<TranscriptHit>,
    pub button_hits: Vec<ButtonHit>,
    pub input_chips: Vec<ChipHit>,
    pub input_rows: Vec<InputRow>,
    pub input_area: Option<Rect>,
    /// A drag that started in the message box selects there.
    pub input_dragging: bool,
    pub editor_hits: Vec<EditorHit>,
    /// The tasks section on the last frame, and how far it is scrolled.
    pub task_area: Option<Rect>,
    pub task_scroll: usize,
    pub task_max_scroll: usize,
    /// Messages written while the agent works, oldest first.
    pub queued: Vec<String>,
    pub queue_hits: Vec<QueueHit>,
    /// A /fork summary waiting for its new thread.
    pub forked: Option<String>,
    /// /undo took the thread back to this message: the history is read again and the
    /// text goes back into the box.
    pub undone: Option<String>,
    /// The question shown, until it is answered or declined: the card's own state.
    pub poll: Option<Poll>,
    /// The user's likely next message, as the model proposed it, greyed in the empty box.
    pub suggestion: dusk_protocol::thread::Suggestion,
    /// Every question asked and not answered, and the answers given so far: they go to
    /// the agent together, after the last one.
    pub questions: dusk_protocol::tools::QuestionQueue,
    /// Tools waiting for the user's yes, the oldest first; only the first is shown.
    pub approvals: Vec<Asked>,
    pub approval_hits: Vec<ApprovalHit>,
    /// The entry under the mouse, which shows its buttons.
    pub hover: Option<usize>,
    pub selection: Option<Selection>,
    /// The transcript lines of the earlier entries, kept between frames.
    pub layout: Option<Layout>,
    /// The lines of the last entry on the last frame, as plain text.
    pub tail_text: Vec<String>,
    /// The first transcript line on screen on the last frame.
    pub drawn_top: usize,
    /// The lines each entry took on the last frame, from and to.
    pub entry_lines: Vec<(usize, usize)>,
    /// A short word for the status rule, such as "copied", until the next input.
    pub flash: Option<String>,
    /// What `/settings <text>` looks for, until the settings arrive.
    pub settings_query: Option<String>,
    /// Whether the terminal is in front, when it says; none until it does.
    pub focused: Option<bool>,
    /// The repository the client runs in, for the line under the box: the worktree's
    /// while the thread works on a branch of its own.
    pub git: Option<dusk_protocol::project::GitSummary>,
    /// The branch the open thread works on in a worktree, when it branched off.
    pub branch: Option<dusk_protocol::project::ThreadBranch>,
    /// The open chat's own pull requests, the first linked first (`ThreadEvent::Pulls`).
    pub pulls: Vec<dusk_protocol::project::ThreadPull>,
    /// When Ctrl+C last cleared the box; another soon after quits.
    pub quit_armed: Option<Instant>,
    /// Esc over the empty box while the agents strip shows: the next Tab switches the
    /// mode rather than opening an agent.
    pub mode_armed: bool,
    pub command_popup: Option<Rect>,
    /// The open thread's background jobs as last read; the rail shows the running ones.
    pub jobs: Vec<JobInfo>,
    /// Read the jobs again at once: a tool ended, a result arrived, a thread opened.
    pub jobs_stale: bool,
    pub jobs_read: Instant,
    /// The open thread's plan by status and its team, for the rail and /overview.
    pub plan: Option<dusk_protocol::thread::PlanCounts>,
    pub team: Option<dusk_protocol::thread::Team>,
    /// Read the plan and team again, and the open Overview: a turn ended, the plan or
    /// team changed, a thread opened. At most once every `OVERVIEW_PERIOD`.
    pub overview_stale: bool,
    pub overview_read: Instant,
    /// Image previews on screen in the last frame, and the pictures drawn over them
    /// where the terminal can.
    pub previews: Vec<ShownPreview>,
    pub pictures: crate::host::graphics::Pictures,
    /// What the folder of a path being typed holds.
    pub paths: Option<PathPopup>,
    pub subagents: Vec<SubagentView>,
    /// A step or a turn ended: the thread's file changes are read again.
    pub changes_stale: bool,
    /// The turn that just ended, whose changes are summed up once they are read.
    pub turn_to_sum: Option<String>,
    /// What is being written to each agent, by its thread; kept while its view is away.
    pub agent_drafts: HashMap<String, Input>,
    /// How far each agent's view is scrolled up, kept the same way.
    pub agent_scrolls: HashMap<String, usize>,
    /// The agents' strip and the views' line on the last drawn frame.
    pub view_hits: Vec<super::ViewHit>,
    /// Finished subagents `/agents clear` put away; the team's roster does not bring them
    /// back until they work again.
    pub cleared_agents: std::collections::HashSet<String>,
    /// The agent's task board in the open thread.
    pub tasks: Vec<Task>,
    /// A newer release the core found in the background, such as `v0.66.5`.
    pub update_available: Option<String>,
    /// The open thread's standing goal.
    pub goal: Option<Goal>,
    pub goal_hits: Vec<GoalHit>,
    /// The MCP servers of the config, as the core last reported them.
    pub mcp: Vec<McpStatus>,
    pub turn_started_at: Option<i64>,
    pub last_turn_duration_ms: Option<i64>,
    /// What the running turn has used so far, as the core counted it.
    pub turn_spend: Option<dusk_protocol::thread::TurnSpend>,
    /// What the last turn that ended used, for the sidebar's "last turn" line.
    pub last_turn_spend: Option<dusk_protocol::thread::TurnSpend>,
    /// What the core last said about itself: model, settings, MCP, updates.
    pub status: Status,
    pub turn_running: bool,
    pub compacting: bool,
    pub sent: Vec<String>,
    pub sent_ids: HashSet<String>,
    pub recall: Option<usize>,
    pub recall_draft: Option<Input>,
    pub output_samples: VecDeque<(Instant, usize)>,
}

impl App {
    /// Another thread is shown: its plan and team are read anew.
    pub fn forget_overview(&mut self) {
        self.plan = None;
        self.team = None;
        self.overview_stale = true;
    }

    /// A transcript line as drawn on the last frame, as plain text.
    pub fn drawn_text(&self, line: usize) -> Option<&str> {
        let earlier = self
            .layout
            .as_ref()
            .map_or(&[][..], |layout| &layout.text[..]);
        match earlier.get(line) {
            Some(text) => Some(text),
            None => self.tail_text.get(line - earlier.len()).map(String::as_str),
        }
    }

    pub fn new(status: Status) -> Self {
        let limit = status.input_limit;
        Self {
            provider_available: status.model.is_some(),
            model: status.model.clone().unwrap_or_else(|| "no model".into()),
            effort: None,
            mode: String::new(),
            local_unsent: Vec::new(),
            plugins: Vec::new(),
            thread_id: None,
            temporary_next: false,
            temporary: false,
            access_next: None,
            title: None,
            pins: Vec::new(),
            transcript: Transcript::default(),
            input: Input::default(),
            drafts: HashMap::new(),
            tabs: vec![Tab::default()],
            tab: 0,
            tab_hits: Vec::new(),
            pulls_mark: None,
            closing: None,
            stopping_team: None,
            focus: Focus::Input,
            panel: None,
            activity: Activity::Idle,
            tokens: ThreadTokens::default(),
            limit,
            scroll: 0,
            max_scroll: 0,
            drawn_size: (0, 0),
            viewport: 0,
            transcript_area: None,
            frame: 0,
            screensaver: None,
            update_checked: None,
            pressed: None,
            folder: std::env::current_dir()
                .ok()
                .and_then(|dir| {
                    dir.file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                })
                .unwrap_or_default(),
            chat_dir: None,
            git_stale: false,
            sidebar_visible: true,
            sidebar_overlay_open: false,
            compact_layout: false,
            compact: false,
            keys_open: false,
            help_row: 0,
            sidebar_overlay: None,
            sidebar_area: None,
            agent_area: None,
            mcp_area: None,
            connectors_open: false,
            task_hits: Vec::new(),
            unfolded_tasks: Vec::new(),
            agent_scroll: 0,
            mcp_scroll: 0,
            agent_max_scroll: 0,
            mcp_max_scroll: 0,
            transcript_hits: Vec::new(),
            button_hits: Vec::new(),
            input_chips: Vec::new(),
            input_rows: Vec::new(),
            input_area: None,
            input_dragging: false,
            editor_hits: Vec::new(),
            queued: Vec::new(),
            queue_hits: Vec::new(),
            goal: None,
            update_available: None,
            undone: None,
            own_model: None,
            paths: None,
            goal_hits: Vec::new(),
            poll: None,
            suggestion: Default::default(),
            questions: Default::default(),
            approvals: Vec::new(),
            approval_hits: Vec::new(),
            forked: None,
            task_area: None,
            task_scroll: 0,
            task_max_scroll: 0,
            hover: None,
            selection: None,
            layout: None,
            tail_text: Vec::new(),
            drawn_top: 0,
            entry_lines: Vec::new(),
            flash: None,
            settings_query: None,
            focused: None,
            git: None,
            branch: None,
            pulls: Vec::new(),
            quit_armed: None,
            mode_armed: false,
            command_popup: None,
            jobs: Vec::new(),
            jobs_stale: false,
            jobs_read: Instant::now(),
            plan: None,
            team: None,
            overview_stale: false,
            overview_read: Instant::now(),
            previews: Vec::new(),
            pictures: Default::default(),
            subagents: Vec::new(),
            changes_stale: false,
            turn_to_sum: None,
            agent_drafts: HashMap::new(),
            agent_scrolls: HashMap::new(),
            view_hits: Vec::new(),
            cleared_agents: Default::default(),
            tasks: Vec::new(),
            mcp: Vec::new(),
            turn_started_at: None,
            last_turn_duration_ms: None,
            turn_spend: None,
            last_turn_spend: None,
            status,
            turn_running: false,
            compacting: false,
            sent: Vec::new(),
            sent_ids: HashSet::new(),
            recall: None,
            recall_draft: None,
            output_samples: VecDeque::new(),
        }
    }

    /// Shows another thread: its history, or nothing for a new one.
    pub fn open(&mut self, thread_id: Option<String>, title: Option<String>, history: &[Message]) {
        if self.thread_id != thread_id {
            // While an earlier message is recalled, the typed text waits in `recall_draft`.
            let typed = self.recall_draft.take();
            let typed = typed.unwrap_or_else(|| std::mem::take(&mut self.input));
            if !typed.is_empty() {
                self.drafts.insert(self.thread_id.take(), typed);
            }
            self.input = self.drafts.remove(&thread_id).unwrap_or_default();
        }
        self.temporary = false;
        self.access_next = None;
        self.chat_dir = None;
        self.git_stale = true;
        self.pins.clear();
        (self.sent_ids, self.sent) = history
            .iter()
            .filter(|message| {
                message.role == MessageRole::User
                    && message.from_thread_id.is_none()
                    && Some(message.thread_id.as_str()) == thread_id.as_deref()
            })
            .map(|message| (message.message_id.clone(), message.content.clone()))
            .unzip();
        self.recall = None;
        self.recall_draft = None;
        self.jobs.clear();
        self.jobs_stale = true;
        self.forget_overview();
        if self.thread_id != thread_id {
            self.own_model = None;
        }
        self.thread_id = thread_id;
        self.title = title;
        self.branch = None;
        self.pulls.clear();
        self.poll = None;
        self.questions.clear();
        self.local_unsent.clear();
        let images = std::mem::take(&mut self.transcript.images);
        self.transcript = Transcript::from_history(history);
        self.transcript.images = images;
        self.focus = Focus::Input;
        self.activity = Activity::Idle;
        self.tokens = ThreadTokens::default();
        self.scroll = 0;
        self.max_scroll = 0;
        self.drawn_size = (0, 0);
        self.transcript_area = None;
        self.transcript_hits.clear();
        self.button_hits.clear();
        self.hover = None;
        self.selection = None;
        self.command_popup = None;
        self.sidebar_overlay = None;
        self.sidebar_area = None;
        self.agent_area = None;
        self.mcp_area = None;
        self.task_hits.clear();
        self.unfolded_tasks.clear();
        self.agent_scroll = 0;
        self.mcp_scroll = 0;
        self.agent_max_scroll = 0;
        self.mcp_max_scroll = 0;
        self.subagents.clear();
        self.changes_stale = true;
        self.turn_to_sum = None;
        self.agent_drafts.clear();
        self.agent_scrolls.clear();
        self.view_hits.clear();
        self.cleared_agents.clear();
        self.tasks.clear();
        self.goal = None;
        self.turn_started_at = None;
        self.last_turn_duration_ms = None;
        self.turn_spend = None;
        self.last_turn_spend = None;
        self.output_samples.clear();
        self.turn_running = false;
        self.compacting = false;
    }

    pub fn is_busy(&self) -> bool {
        self.activity != Activity::Idle
    }

    pub fn tick(&mut self) {
        self.frame = self.frame.wrapping_add(1);
        self.trim_output_samples();
    }

    /// Recent visible output divided by four bytes per estimated token.
    /// Output of the agent and of the subagents at work, while anything works.
    pub fn approximate_tokens_per_second(&self) -> Option<f64> {
        if !self.is_busy() && !self.agents_at_work() {
            return None;
        }
        agents::rate(&self.output_samples)
    }

    /// What the agent does between its steps: with effort off the model does not
    /// think, it reads the context.
    pub fn thinking_label(&self) -> &'static str {
        if self.effort == Some(Effort::Off) {
            "reading"
        } else {
            "thinking"
        }
    }

    /// The model's pace while it writes, as ` · 42 tok/s`.
    pub fn rate_note(&self) -> String {
        self.approximate_tokens_per_second()
            .filter(|rate| *rate >= 0.5)
            .map(|rate| format!(" \u{00B7} {rate:.0} tok/s"))
            .unwrap_or_default()
    }

    /// What the turn the sidebar times used: the running one, else the last that ended.
    pub fn shown_turn_spend(&self) -> Option<dusk_protocol::thread::TurnSpend> {
        match self.turn_started_at {
            Some(_) => self.turn_spend,
            None => self.last_turn_spend,
        }
    }

    /// The shown chat's folder by name, else the one duskcode runs in.
    pub fn shown_folder(&self) -> String {
        self.chat_dir
            .as_deref()
            .and_then(std::path::Path::file_name)
            .map_or_else(
                || self.folder.clone(),
                |name| name.to_string_lossy().into_owned(),
            )
    }

    pub fn elapsed_ms(&self) -> Option<i64> {
        self.turn_started_at
            .map(|started| now_ms().saturating_sub(started).max(0))
            .or(self.last_turn_duration_ms)
    }

    pub fn record_output(&mut self, text: &str) {
        self.output_samples.push_back((Instant::now(), text.len()));
        self.trim_output_samples();
    }

    pub fn trim_output_samples(&mut self) {
        let now = Instant::now();
        while self
            .output_samples
            .front()
            .is_some_and(|(at, _)| now.duration_since(*at) > agents::RATE_WINDOW)
        {
            self.output_samples.pop_front();
        }
    }

    pub fn error(&mut self, text: impl Into<String>) {
        let text = text.into();
        tracing::warn!("{text}");
        self.transcript.notice(text, Tone::Error);
    }

    /// The thread stopped: clear activity and mark unobserved subagent work unavailable.
    pub fn stop_work(&mut self) {
        self.activity = Activity::Idle;
        self.turn_running = false;
        self.compacting = false;
        self.transcript.stopped();
        self.turn_started_at = None;
        self.turn_spend = None;
        self.transcript.stop_running_tools();
        let unavailable_at = now_ms();
        for agent in self.subagents.iter_mut().filter(|agent| agent.is_working()) {
            agent.unavailable_at = Some(unavailable_at);
        }
    }

    pub fn show_local_unsent(&mut self, message: LocalUnsent) {
        if self.local_unsent.iter().any(|item| item.id == message.id) {
            return;
        }
        self.transcript.local(
            Some(message.id.clone()),
            format!(
                "Saved locally \u{00B7} not sent \u{00B7} /resend\n{}",
                message.content
            ),
            Tone::Info,
        );
        self.local_unsent.push(message);
    }

    pub fn mark_local_sent(&mut self, id: &str) {
        self.local_unsent.retain(|item| item.id != id);
        self.transcript.change_locals(|local| {
            let mine = local.local_id.as_deref() == Some(id);
            if mine {
                local.text = local.text.replacen(
                    "Saved locally \u{00B7} not sent \u{00B7} /resend",
                    "Queued by explicit resend",
                    1,
                );
            }
            mine
        });
        if let Some(Panel::Unsent { selected }) = &mut self.panel {
            *selected = (*selected).min(self.local_unsent.len().saturating_sub(1));
        }
    }

    /// A message the core refused goes back into the box instead of looking sent.
    pub fn unsend(&mut self, text: String) {
        if let Some(Entry::User { text: shown, .. }) = self.transcript.entries.last()
            && *shown == text
        {
            self.transcript.remove(self.transcript.entries.len() - 1);
        }
        if self.input.is_empty() {
            self.input.set(text);
        }
    }
}

/// 1234 as "1.2k", 100000 as "100k", 1234567 as "1.2M", as every client says it.
pub use dusk_protocol::thread::short_count as compact_number;
