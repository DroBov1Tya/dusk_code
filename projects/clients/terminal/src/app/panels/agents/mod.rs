//! Subagents as the client sees them: a card for each with its numbers, and a window
//! that shows one agent's thread live. Everything comes from the core's events; the
//! history a window starts from comes from the core as well.
//! Writing to an agent and going between its views is in `views`.

mod views;

pub use views::{ViewHit, ViewTarget};

use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use dusk_protocol::{
    agent::{AgentPhase, Doing},
    model::{Effort, ModelEvent},
    thread::{ARBITER_THREAD, AgentState, Note, ThreadEvent, ThreadTokens, note},
};
use ratatui::layout::{Position, Rect};

use crate::app::{Action, App, Panel, Selection, Tone, Transcript, TranscriptHit};
use dusk_protocol::system::now_ms;

/// Output older than this no longer counts toward tokens per second.
pub const RATE_WINDOW: Duration = Duration::from_secs(3);
/// Lines a window moves for PgUp, PgDn and the wheel.
const PAGE: usize = 10;
const WHEEL: usize = 3;

/// A subagent the open thread asked, directly or through another agent.
pub struct SubagentView {
    pub thread_id: String,
    /// The agent it works as, from `agents/`.
    pub agent: String,
    pub task: String,
    /// How hard it reasons; `None` is the provider's default.
    pub effort: Option<Effort>,
    /// The model it answers on, `provider/model`; none when not known.
    pub model: Option<String>,
    /// The thread that asked it.
    pub parent: Option<String>,
    /// The task of the plan it was given, when it is a team member.
    pub task_id: Option<String>,
    pub started_at: i64,
    pub finished_at: Option<i64>,
    /// When its event stream was lost, without an observed completion.
    pub unavailable_at: Option<i64>,
    pub tokens: ThreadTokens,
    /// How many times its context was compacted while this client watched.
    pub compactions: u32,
    /// Where it is in its work, with what it said about it.
    pub phase: Option<(AgentPhase, String)>,
    /// What it does this moment, from its events, as every client follows it.
    pub state: AgentState,
    /// The tools it runs now, by call ID and name.
    running: Vec<(String, String)>,
    /// Its largest request.
    pub limit: u64,
    /// Text that came in recently, with when, for tokens per second.
    output: VecDeque<(Instant, usize)>,
}

/// One agent's thread open in a window over the screen.
pub struct AgentWindow {
    pub thread_id: String,
    /// Its thread; messages of the thread that asked it show as the requests they are.
    pub transcript: Transcript,
    /// Lines scrolled up from the bottom; 0 follows new output.
    pub scroll: usize,
    pub max_scroll: usize,
    /// Body geometry and plain rendered lines from the last frame.
    pub body: Rect,
    pub drawn_top: usize,
    pub drawn_text: Vec<String>,
    pub selection: Option<Selection>,
    dragging: bool,
    /// Fold headers on the last drawn frame.
    pub hits: Vec<TranscriptHit>,
    /// The line each entry starts on, on the last drawn frame.
    pub starts: Vec<usize>,
    /// The window with its border on the last drawn frame; a click outside closes it.
    pub area: Rect,
    /// The stop button on the border while the agent works, as (row, left, right).
    pub stop: Option<(u16, u16, u16)>,
}

impl SubagentView {
    /// What it does this moment, in a word.
    pub fn doing(&self) -> &'static str {
        match &self.state {
            AgentState::Thinking => "thinking",
            AgentState::Writing => "writing",
            AgentState::Tool(name) => Doing::of_tool(name).label(),
            AgentState::Done => "done",
            AgentState::Failed => "failed",
        }
    }

    /// `42% context · 1 compaction`, as every client says it; none before its numbers.
    pub fn context_line(&self) -> Option<String> {
        let tokens = (self.limit > 0).then_some((self.tokens.context, self.limit));
        dusk_protocol::thread::context_line(tokens, self.compactions)
    }

    /// The core's report on its thread, asked when this client heard none of its numbers:
    /// live events heard since stand over it.
    pub fn context_report(&mut self, report: &dusk_protocol::thread::ContextReport) {
        if self.limit == 0 {
            self.tokens.context = report.total;
            self.limit = report.limit;
        }
        self.compactions = self.compactions.max(report.compactions);
    }

    pub fn is_working(&self) -> bool {
        self.finished_at.is_none() && self.unavailable_at.is_none()
    }

    pub fn tokens_per_second(&self) -> Option<f64> {
        if !self.is_working() {
            return None;
        }
        rate(&self.output)
    }

    /// How long work was observed, frozen on completion or loss of the stream.
    pub fn elapsed_ms(&self) -> i64 {
        let end = self
            .finished_at
            .or(self.unavailable_at)
            .unwrap_or_else(now_ms);
        end.saturating_sub(self.started_at).max(0)
    }

    fn record_output(&mut self, text: &str) {
        let now = Instant::now();
        self.output.push_back((now, text.len()));
        while self
            .output
            .front()
            .is_some_and(|(at, _)| now.duration_since(*at) > RATE_WINDOW)
        {
            self.output.pop_front();
        }
    }
}

impl AgentWindow {
    pub fn new(thread_id: String, parent: Option<String>, transcript: Transcript) -> Self {
        Self {
            thread_id,
            transcript: transcript.with_asker(parent),
            scroll: 0,
            max_scroll: 0,
            body: Rect::default(),
            drawn_top: 0,
            drawn_text: Vec::new(),
            selection: None,
            dragging: false,
            hits: Vec::new(),
            starts: Vec::new(),
            area: Rect::default(),
            stop: None,
        }
    }

    /// A click on a key in the text reveals or hides the keys of its message.
    fn key_click(&mut self, x: u16, y: u16) -> bool {
        if !self.body.contains(Position::new(x, y)) {
            return false;
        }
        let line = self.drawn_top + (y - self.body.y) as usize;
        let on_key = self
            .drawn_text
            .get(line)
            .is_some_and(|text| crate::app::mouse::key_at(text, (x - self.body.x) as usize));
        let index = self.starts.iter().rposition(|&start| start <= line);
        on_key && index.is_some_and(|index| self.transcript.toggle_keys(index))
    }

    fn scroll_by(&mut self, lines: usize, up: bool) {
        self.scroll = if up {
            self.scroll.saturating_add(lines).min(self.max_scroll)
        } else {
            self.scroll.saturating_sub(lines)
        };
    }

    pub fn selected_text(&self) -> Option<String> {
        let selection = self.selection?;
        if selection.anchor == selection.cursor {
            return None;
        }
        let text = super::super::mouse::selected_lines(selection, self.body.x, |line| {
            self.drawn_text.get(line).map(String::as_str)
        });
        (!text.trim().is_empty()).then_some(text)
    }

    fn drag(&mut self, x: u16, y: u16) {
        if !self.dragging || self.body.is_empty() {
            return;
        }
        let Some(mut selection) = self.selection else {
            return;
        };
        if y < self.body.y {
            self.scroll_by(1, true);
        } else if y >= self.body.bottom() {
            self.scroll_by(1, false);
        }
        let top = self
            .drawn_text
            .len()
            .saturating_sub(1)
            .saturating_sub(self.body.height as usize + self.scroll);
        let row = y.clamp(self.body.y, self.body.bottom() - 1);
        selection.cursor = (
            top + (row - self.body.y) as usize,
            x.clamp(self.body.x, self.body.right() - 1),
        );
        self.selection = Some(selection);
    }

    /// What the agent's thread does shows in the window as it happens.
    fn apply(&mut self, event: ThreadEvent) {
        self.transcript.apply(event);
    }
}

/// Recent output in tokens per second, at about four bytes a token.
pub fn rate(samples: &VecDeque<(Instant, usize)>) -> Option<f64> {
    let now = Instant::now();
    let first = samples.front()?.0;
    let bytes: usize = samples
        .iter()
        .filter(|(at, _)| now.duration_since(*at) <= RATE_WINDOW)
        .map(|(_, bytes)| *bytes)
        .sum();
    let seconds = now.duration_since(first).as_secs_f64().clamp(0.5, 3.0);
    Some(bytes as f64 / 4.0 / seconds)
}

impl App {
    /// An event of the agent thread `thread_id`: its card, its window if open, and the
    /// output rate of everything at work.
    pub fn apply_subagent(&mut self, thread_id: &str, event: ThreadEvent) {
        // A step of an agent ended: what it changed is read for its view.
        if matches!(event, ThreadEvent::ToolFinished { .. }) && self.shown_agent().is_some() {
            self.changes_stale = true;
        }
        match event {
            ThreadEvent::SubagentStarted {
                thread_id: child,
                agent,
                task,
                effort,
                model,
                task_id,
                ..
            } => {
                // Asked again, a cleared agent is back on the list.
                self.cleared_agents.remove(&child);
                self.start_subagent(
                    child,
                    agent,
                    task,
                    (effort, model),
                    Some(thread_id.to_owned()),
                    task_id,
                )
            }
            ThreadEvent::Subagent {
                thread_id: child,
                event,
            } => self.apply_subagent(&child, *event),
            ThreadEvent::Approval(request) => {
                // Named as the other clients name it: `Ember-0c (code-writer)`.
                let name = dusk_protocol::thread::agent_name(thread_id);
                let agent = self
                    .subagents
                    .iter()
                    .find(|view| view.thread_id == thread_id)
                    .map_or(name.clone(), |view| format!("{name} ({})", view.agent));
                self.ask_approval(request, Some((thread_id.to_owned(), agent)));
            }
            ThreadEvent::ApprovalClosed { id } => self.close_approval(id),
            ThreadEvent::ArbiterDecided {
                what,
                allow,
                reason,
            } => self.arbiter_decided(what, allow, reason, true),
            event => {
                self.update_card(thread_id, &event);
                if let Some(Panel::Agent(window)) = &mut self.panel
                    && window.thread_id == thread_id
                {
                    window.apply(event);
                }
            }
        }
    }

    /// The arbiter answered in the user's place: its card, which opens its thread of
    /// requests and verdicts, shows the latest. For an agent's request, `noted` puts the
    /// line the chat's own decisions leave there too.
    pub fn arbiter_decided(&mut self, what: String, allow: bool, reason: String, noted: bool) {
        let verdict = if allow { "allowed" } else { "denied" };
        if noted {
            let event = ThreadEvent::ArbiterDecided {
                what: what.clone(),
                allow,
                reason,
            };
            if let Some(Note::Notice(text) | Note::Error(text)) = note(&event) {
                self.transcript.notice(text, Tone::Info);
            }
        }
        self.start_subagent(
            ARBITER_THREAD.into(),
            "arbiter".into(),
            format!("{verdict} {what}"),
            (None, None),
            None,
            None,
        );
        if let Some(card) = self.subagents.last_mut() {
            card.finished_at = Some(now_ms());
        }
    }

    /// Asking the same thread again brings its card back to work.
    pub fn start_subagent(
        &mut self,
        thread_id: String,
        agent: String,
        task: String,
        (effort, model): (Option<Effort>, Option<String>),
        parent: Option<String>,
        task_id: Option<String>,
    ) {
        let earlier = self
            .subagents
            .iter()
            .position(|view| view.thread_id == thread_id)
            .map(|at| self.subagents.remove(at));
        let (tokens, limit, compactions) = earlier
            .map_or((ThreadTokens::default(), 0, 0), |view| {
                (view.tokens, view.limit, view.compactions)
            });
        self.subagents.push(SubagentView {
            thread_id,
            agent,
            task,
            effort,
            model,
            parent,
            task_id,
            started_at: now_ms(),
            finished_at: None,
            unavailable_at: None,
            tokens,
            compactions,
            limit,
            phase: None,
            state: AgentState::Thinking,
            running: Vec::new(),
            output: VecDeque::new(),
        });
    }

    /// The chat's team as the core told it: by its event, or, when `answer`, by a
    /// request that an event newer than it may have overtaken. Its members become cards
    /// by the rule every client shares (`Team::changes`), so a chat opened while its team
    /// runs or after lists them as the desktop and browser do, and an ended team stops
    /// its members whether its roster still names them or not.
    pub fn team_heard(&mut self, team: dusk_protocol::thread::Team, answer: bool) {
        use dusk_protocol::thread::{KnownAgent, TeamChange};
        let stale = |held: &dusk_protocol::thread::Team| match answer {
            true => !team.replaces(held),
            false => team.older_run_than(held),
        };
        if self.team.as_ref().is_some_and(stale) {
            return;
        }
        let known: Vec<KnownAgent<'_>> = self
            .subagents
            .iter()
            .map(|card| KnownAgent {
                thread_id: &card.thread_id,
                task_id: card.task_id.as_deref(),
                working: card.state.working(),
            })
            .collect();
        let changes = team.changes(&self.tasks, &known);
        let now = now_ms();
        for change in changes {
            match change {
                TeamChange::Stop(thread_id) => {
                    if let Some(card) = self.subagents.iter_mut().find(|c| c.thread_id == thread_id)
                    {
                        card.state = AgentState::Done;
                        card.running.clear();
                        card.finished_at.get_or_insert(now);
                    }
                }
                TeamChange::Join(member) => {
                    let thread_id = member.thread_id.clone();
                    // A member put away stays away until it works again.
                    if !member.state.working() && self.cleared_agents.contains(&thread_id) {
                        continue;
                    }
                    self.cleared_agents.remove(&thread_id);
                    let parent = Some(team.thread_id.clone());
                    let shown = (None, member.model);
                    let task_id = Some(member.task_id);
                    self.start_subagent(
                        thread_id,
                        member.role,
                        member.task,
                        shown,
                        parent,
                        task_id,
                    );
                    if !member.state.working()
                        && let Some(card) = self.subagents.last_mut()
                    {
                        card.state = member.state;
                        card.finished_at = Some(now);
                    }
                }
            }
        }
        // The answer to the team's question is said where it was asked: in the chat.
        if super::work::delivery_asked(self.team.as_ref())
            && let Some(delivery) = team.branch.as_ref().and_then(|b| b.delivery.as_ref())
        {
            use dusk_protocol::thread::DeliveryState;
            let said = match delivery.state {
                DeliveryState::PendingApproval => None,
                DeliveryState::Delivered => Some(("Team branch merged", Tone::Success)),
                DeliveryState::Kept => Some(("Team branch kept", Tone::Info)),
            };
            if let Some((head, tone)) = said {
                let note = delivery.note.replace(['\n', '\r'], " ");
                self.transcript
                    .notice(format!("{head}: {}", note.trim()), tone);
            }
        }
        self.team = Some(team);
    }

    /// Whether an unfolded task shows a step whose timer runs.
    pub fn task_timers_run(&self) -> bool {
        self.tasks.iter().any(|task| {
            !task.done
                && self.unfolded_tasks.contains(&task.task_id)
                && task
                    .items
                    .iter()
                    .any(|item| item.started_at.is_some() && !item.done)
        })
    }

    /// `/agents clear`: takes the finished subagents off the list, but not one a request
    /// of the user's waits on; gives the threads that went.
    pub fn clear_agents(&mut self) -> Vec<String> {
        let asked: Vec<String> = self
            .approvals
            .iter()
            .filter_map(|asked| asked.thread_id.clone())
            .collect();
        let gone: Vec<String> = self
            .subagents
            .iter()
            .filter(|view| !view.is_working() && !asked.contains(&view.thread_id))
            .map(|view| view.thread_id.clone())
            .collect();
        self.subagents
            .retain(|view| !gone.contains(&view.thread_id));
        self.cleared_agents.extend(gone.iter().cloned());
        gone
    }

    /// `x` in a finished agent's window: takes that one agent off the list, as
    /// `/agents clear` does all; not one at work or one a request of the user's waits on.
    pub fn clear_agent(&mut self, thread_id: &str) -> bool {
        let asked = self
            .approvals
            .iter()
            .any(|asked| asked.thread_id.as_deref() == Some(thread_id));
        let finished = self
            .subagents
            .iter()
            .any(|view| view.thread_id == thread_id && !view.is_working());
        if asked || !finished {
            return false;
        }
        self.subagents.retain(|view| view.thread_id != thread_id);
        self.cleared_agents.insert(thread_id.to_owned());
        true
    }

    /// Agents put away by another client, or before the chat was opened: they leave the
    /// list unless they work or a request of the user's waits on them.
    pub fn agents_cleared(&mut self, agents: Vec<String>) {
        let asked: Vec<String> = self
            .approvals
            .iter()
            .filter_map(|asked| asked.thread_id.clone())
            .collect();
        for thread_id in agents {
            let working = self
                .subagents
                .iter()
                .any(|view| view.thread_id == thread_id && view.is_working());
            if working || asked.contains(&thread_id) {
                continue;
            }
            self.subagents.retain(|view| view.thread_id != thread_id);
            self.cleared_agents.insert(thread_id);
        }
    }

    /// `Stop the team? y/n: 2 members at work (Beryl-36, Fable-97)` while the chat's team
    /// runs; `None` when no team runs, so Esc stops the chat as before.
    pub fn team_stop_question(&self) -> Option<String> {
        use dusk_protocol::thread::{TaskStatus, TeamStatus};
        let team = self.team.as_ref()?;
        if team.status != TeamStatus::Running || self.thread_id.is_none() {
            return None;
        }
        let at_work: Vec<&str> = team
            .members
            .iter()
            .filter(|member| matches!(member.status, TaskStatus::Claimed | TaskStatus::Running))
            .map(|member| member.name.as_str())
            .collect();
        let who = match at_work.len() {
            0 => "no member at work".to_owned(),
            1 => format!("1 member at work ({})", at_work[0]),
            count => {
                let names: Vec<&str> = at_work.iter().take(3).copied().collect();
                let more = if count > 3 { ", ..." } else { "" };
                format!("{count} members at work ({}{more})", names.join(", "))
            }
        };
        Some(format!("Stop the team? y/n: {who}"))
    }

    /// The chat's team runs and has work under way: a member at work or a task the
    /// merge queue lands now. Read from the team, not from the agents' cards, whose
    /// turns come and go between a member's rounds.
    pub fn team_at_work(&self) -> bool {
        use dusk_protocol::thread::{TaskStatus, TeamStatus};
        self.team.as_ref().is_some_and(|team| {
            team.status == TeamStatus::Running
                && (team.members.iter().any(|member| {
                    matches!(member.status, TaskStatus::Claimed | TaskStatus::Running)
                }) || team
                    .branch
                    .as_ref()
                    .is_some_and(|branch| branch.head().is_some()))
        })
    }

    pub fn agents_at_work(&self) -> bool {
        self.subagents.iter().any(SubagentView::is_working)
    }

    pub fn agent_window_key(&mut self, key: KeyEvent) -> Action {
        let Some(Panel::Agent(window)) = &mut self.panel else {
            return Action::None;
        };
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let thread_id = window.thread_id.clone();
        // The view's own keys carry Ctrl or are not typed: every plain key is the box's.
        match key.code {
            KeyCode::Esc if window.selection.take().is_some() => window.dragging = false,
            KeyCode::Esc => self.panel = None,
            KeyCode::Tab | KeyCode::F(3) => return self.hop_view(true),
            KeyCode::BackTab => return self.hop_view(false),
            KeyCode::Char('s') if ctrl && window.stop.is_some() => {
                return Action::StopAgent(thread_id);
            }
            KeyCode::Char('x') if ctrl => {
                if !self.clear_agent(&thread_id) {
                    self.flash = Some("Only a finished agent nothing waits on is cleared".into());
                    return Action::None;
                }
                self.panel = None;
                self.flash = Some("Cleared the agent off the list".into());
                return Action::ClearAgents(vec![thread_id]);
            }
            KeyCode::PageUp => window.scroll_by(PAGE, true),
            KeyCode::PageDown => window.scroll_by(PAGE, false),
            KeyCode::End if ctrl => window.scroll = 0,
            KeyCode::Char('r') if ctrl => {
                window.selection = None;
                window.transcript.toggle_reasoning()
            }
            _ => {
                if let Some(action) = self.agent_box_key(&thread_id, key) {
                    return action;
                }
            }
        }
        Action::None
    }

    pub fn agent_window_mouse(&mut self, mouse: MouseEvent) -> Action {
        if !matches!(self.panel, Some(Panel::Agent(_))) {
            return Action::None;
        }
        let (x, y) = (mouse.column, mouse.row);
        if mouse.kind == MouseEventKind::Down(MouseButton::Left)
            && let Some(action) = self.view_click(x, y)
        {
            return action;
        }
        let Some(Panel::Agent(window)) = &mut self.panel else {
            return Action::None;
        };
        match mouse.kind {
            MouseEventKind::ScrollUp => window.scroll_by(WHEEL, true),
            MouseEventKind::ScrollDown => window.scroll_by(WHEEL, false),
            MouseEventKind::Down(MouseButton::Left)
                if !window.area.contains(Position::new(x, y)) =>
            {
                self.panel = None;
            }
            MouseEventKind::Down(MouseButton::Left)
                if window
                    .stop
                    .is_some_and(|(row, left, right)| y == row && x >= left && x < right) =>
            {
                return Action::StopAgent(window.thread_id.clone());
            }
            MouseEventKind::Down(MouseButton::Left) => {
                window.selection = window.body.contains(Position::new(x, y)).then(|| {
                    let at = (window.drawn_top + (y - window.body.y) as usize, x);
                    Selection {
                        anchor: at,
                        cursor: at,
                    }
                });
                window.dragging = window.selection.is_some();
            }
            MouseEventKind::Drag(MouseButton::Left) => window.drag(x, y),
            MouseEventKind::Up(MouseButton::Left) if window.dragging => {
                window.dragging = false;
                if let Some(text) = window.selected_text() {
                    return Action::Copy(text);
                }
                let clicked = window
                    .selection
                    .is_some_and(|selection| selection.anchor == selection.cursor);
                window.selection = None;
                if clicked && window.key_click(x, y) {
                    return Action::None;
                }
                if clicked {
                    let hit = window
                        .hits
                        .iter()
                        .find(|hit| y == hit.row && x >= hit.left && x < hit.right)
                        .map(|hit| hit.index);
                    if let Some(index) = hit {
                        window.transcript.toggle(index);
                    }
                }
            }
            _ => {}
        }
        Action::None
    }

    fn update_card(&mut self, thread_id: &str, event: &ThreadEvent) {
        if let ThreadEvent::Model(ModelEvent::Reasoning(text) | ModelEvent::Text(text)) = event {
            self.record_output(text);
        }
        let Some(card) = self
            .subagents
            .iter_mut()
            .find(|view| view.thread_id == thread_id)
        else {
            return;
        };
        card.state.follow(&mut card.running, event);
        match event {
            ThreadEvent::Model(ModelEvent::Reasoning(text) | ModelEvent::Text(text)) => {
                card.record_output(text)
            }
            ThreadEvent::Tokens { tokens, limit } => {
                card.tokens = *tokens;
                card.limit = *limit;
            }
            ThreadEvent::CompactionFinished(_) => card.compactions += 1,
            ThreadEvent::AgentPhase { phase, note } => card.phase = Some((*phase, note.clone())),
            // A new turn on the thread, such as a member's rework, works again: its timer
            // times this turn, as the chat's own timer does.
            ThreadEvent::TurnStarted(_) if !card.is_working() => {
                card.started_at = now_ms();
                card.finished_at = None;
                card.unavailable_at = None;
            }
            ThreadEvent::TurnFinished(_) | ThreadEvent::Failed(_) if card.finished_at.is_none() => {
                card.finished_at = Some(now_ms());
            }
            _ => {}
        }
    }
}
