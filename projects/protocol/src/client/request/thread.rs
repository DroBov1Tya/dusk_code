//! Opening, feeding and closing threads.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::config::ApprovalPolicy;
use crate::tools::Decision;
/// Opening, feeding and closing threads. Events of an open thread arrive as
/// `Event::Thread` until `Event::Ended`.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThreadRequest {
    /// `approvals` is the chat's own approval mode from its start, as `SetApprovals`
    /// sets it later; none keeps the default in settings.
    New {
        cwd: PathBuf,
        #[serde(default)]
        approvals: Option<ApprovalPolicy>,
    },
    /// A new chat that is never written to disk: its messages stay in memory and its
    /// files in the system's temporary folder, and all of it goes when the core stops.
    NewTemporary {
        cwd: PathBuf,
        #[serde(default)]
        approvals: Option<ApprovalPolicy>,
    },
    Resume {
        thread_id: String,
        cwd: PathBuf,
    },
    /// A new thread that starts from a /fork summary.
    Fork {
        summary: String,
        cwd: PathBuf,
    },
    /// A new thread that holds another's history up to and including one message; from
    /// the latest compaction before it when there is one.
    ForkAt {
        thread_id: String,
        message_id: String,
        cwd: PathBuf,
    },
    List,
    /// Searches what was said in every chat; at least three characters.
    Search {
        text: String,
    },
    Messages {
        thread_id: String,
    },
    Tasks {
        thread_id: String,
    },
    /// Deletes a task of the thread's board with its steps; one the team gave out is
    /// refused. Every client showing the thread gets its tasks again as
    /// `ThreadEvent::Tasks`.
    DeleteTask {
        thread_id: String,
        task_id: String,
    },
    LocalUnsent {
        thread_id: String,
    },
    ResendLocalUnsent {
        thread_id: String,
        id: String,
    },
    /// Keeps long pastes and named pictures among the thread's sources, then queues the
    /// message; `now` asks for it before what is queued.
    Send {
        thread_id: String,
        text: String,
        now: bool,
    },
    /// Takes back the newest message the user sent that the thread has not taken in yet,
    /// so the user can edit it; answers `Response::Unqueued` with its text, or none when
    /// every message was taken in already.
    Unqueue {
        thread_id: String,
    },
    Cancel {
        thread_id: String,
    },
    /// Sends a command the agent runs in the foreground, by its tool call, to the
    /// background: the agent goes on and gets the result when it ends.
    Background {
        thread_id: String,
        call_id: String,
    },
    /// Runs a command the user confirmed, in the chat's folder; answers with its output.
    /// `run` is the client's number for it, so `StopRun` can name it.
    RunCommand {
        thread_id: String,
        command: String,
        #[serde(default)]
        run: u64,
    },
    /// Kills a command the same client started with `RunCommand`, with everything it
    /// started; its `RunCommand` then answers with an error.
    StopRun {
        thread_id: String,
        run: u64,
    },
    /// Stops the thread's turn and waits for it to end, so it can be opened again.
    Close {
        thread_id: String,
    },
    StopAgent {
        thread_id: String,
    },
    Rename {
        thread_id: String,
        title: String,
    },
    /// Hides the chat from every list and stops its turn, jobs and team; its worktree,
    /// messages, sources and plans stay. What the user sent that no turn took in is kept
    /// as unsent messages. It is read but not sent to until it is restored; a temporary
    /// chat is refused. Every client listing it hears `Event::ArchiveChanged`.
    Archive {
        thread_id: String,
    },
    /// Answers with `Response::ArchiveEffect`: what archiving the chat would stop.
    ArchiveEffect {
        thread_id: String,
    },
    /// Brings an archived chat back to its place in the lists.
    Unarchive {
        thread_id: String,
    },
    /// Erases the chat, its agents' threads and its files folder for good.
    Delete {
        thread_id: String,
    },
    /// Answers a tool's request for a yes; `false` when it no longer waits or was not
    /// asked in this chat or an agent thread below it.
    Approve {
        thread_id: String,
        id: u64,
        decision: Decision,
    },
    /// The thread's own approval mode; `None` goes back to the default in settings.
    SetApprovals {
        thread_id: String,
        policy: Option<ApprovalPolicy>,
    },
    /// Answers with the thread's own approval mode, or none when it uses the default.
    GetApprovals {
        thread_id: String,
    },
    /// Pins or unpins one of the thread's messages, at most `MAX_PINS`; answers with
    /// `Response::Pins` and tells the thread's clients `ThreadEvent::Pins`.
    Pin {
        thread_id: String,
        message_id: String,
        pinned: bool,
    },
    /// Answers with `Response::SkillChanges`: what the thread's agents changed in skills,
    /// oldest first.
    SkillChanges {
        thread_id: String,
    },
    /// Answers with `Response::Pins`: the thread's pins, oldest message first.
    Pins {
        thread_id: String,
    },
    /// Takes finished agents, threads below the chat, off its agent list for good: they
    /// come back when they work again. The chat's clients hear `ThreadEvent::AgentsCleared`.
    ClearAgents {
        thread_id: String,
        agents: Vec<String>,
    },
    /// A client shows the chat to the user: it is read. Clients listing it hear
    /// `ThreadEvent::Unread(false)` when it was unread.
    Seen {
        thread_id: String,
    },
    /// Starts the session the agent proposed in the chat as `proposal_id`: a new
    /// chat with the proposal's brief as its first message; answers `Opened`. The chat
    /// hears `ThreadEvent::ProposalSettled`, its agent the outcome on its next turn. A
    /// proposal answered already starts nothing again.
    StartProposal {
        thread_id: String,
        proposal_id: String,
    },
    /// Drops that proposal; the agent hears so on its next turn.
    DismissProposal {
        thread_id: String,
        proposal_id: String,
    },
    /// Finds a path written in the thread, such as `src/a.rs:42`, in the folders its
    /// agents work in; answers with `Response::ResolvedPath`.
    ResolvePath {
        thread_id: String,
        path: String,
    },
}
