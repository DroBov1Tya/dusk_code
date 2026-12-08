//! What the core answers to a request.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::catalog::{NodeText, SkillChange, SkillDiff, SkillPack};
use crate::client::{Answer, AttachedClient};
use crate::config::{ApprovalPolicy, McpInfo, Profile, SecretsInfo, Snippet, VoiceSettings};
use crate::project::{
    Archive, ArchiveEffect, Change, FileChange, FileDiff, FileEntry, FileStamp, FileText, GitInfo,
    GitOutcome, OutputFile, Project, ProjectRemoval, PullStatus, PullSummary, RepositoryStatus,
    Schedule,
};
use crate::system::SystemReport;
use crate::thread::{
    Found, JobInfo, LocalUnsent, LogEntry, Message, Overview, Pin, PlanPage, ResolvedPath, Task,
    Team, Thread,
};
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Response {
    Done,
    /// The clients attached to the core.
    Clients(Vec<AttachedClient>),
    Opened {
        thread_id: String,
    },
    Waiting(bool),
    Text(String),
    Name(Option<String>),
    Number(u64),
    Path(PathBuf),
    /// What an update installed, app by app.
    Installed(crate::release::Installed),
    Threads(Vec<Thread>),
    Messages(Vec<Message>),
    /// Messages of any chat that contain the searched text.
    Found(Vec<Found>),
    Tasks(Vec<Task>),
    /// A page of a root thread's plan.
    PlanPage(PlanPage),
    /// The team running a root thread's plan, or none before one ran.
    Team(Option<Team>),
    /// How a thread's work stands.
    Overview(Overview),
    /// A page of a thread's event log, newest first.
    Events(Vec<LogEntry>),
    /// A thread's pins, oldest message first.
    Pins(Vec<Pin>),
    /// A path written in a thread, as found on disk.
    ResolvedPath(ResolvedPath),
    LocalUnsent(Vec<LocalUnsent>),
    /// The text of a message taken back before the thread took it in.
    Unqueued(Option<String>),
    Jobs(Vec<JobInfo>),
    Node(NodeText),
    Mcp(Vec<McpInfo>),
    Snippets(Vec<Snippet>),
    SkillPacks(Vec<SkillPack>),
    SkillChanges(Vec<SkillChange>),
    SkillDiff(SkillDiff),
    /// Names, sorted: a project's environment variables.
    Names(Vec<String>),
    /// The pinned plan, or none before one was written.
    Plan(Option<String>),
    /// A chat's plans, newest written first.
    Plans(Vec<crate::thread::PlanFile>),
    Profile(Profile),
    Secrets(SecretsInfo),
    Voice(VoiceSettings),
    VoiceModels(crate::config::VoiceModels),
    /// What a check of a provider found.
    Provider(crate::model::ProviderStatus),
    /// A PNG or JPEG of a thread's sources.
    Picture(Vec<u8>),
    /// A part of a thread's source, for a client to read.
    SourceText(crate::thread::SourceChunk),
    /// A sound or picture card the core made.
    Card(crate::tools::Card),
    /// A thread's own approval mode, or none when it uses the default in settings.
    Approvals(Option<ApprovalPolicy>),
    Projects(Vec<Project>),
    Schedules(Vec<Schedule>),
    Project(Project),
    ProjectRemoval(ProjectRemoval),
    /// What is in the archive.
    Archive(Archive),
    /// What archiving a chat or a project would stop.
    ArchiveEffect(ArchiveEffect),
    GitHistory(crate::project::GitHistory),
    CommitPatch(crate::project::CommitPatch),
    Git(GitInfo),
    /// What a change of a repository left.
    GitDone(GitOutcome),
    RepositoryStatus(Box<RepositoryStatus>),
    /// `None` when the repository has no such pull request or the forge cannot be asked.
    PullStatus(Option<Box<PullStatus>>),
    PullSummaries(Vec<PullSummary>),
    Diff(Vec<FileDiff>),
    Files(Vec<FileEntry>),
    /// The project graph as a whole.
    Graph(Box<crate::project::GraphOverview>),
    /// One file of the graph; none when the graph does not list it.
    GraphFile(Option<Box<crate::project::GraphFile>>),
    GraphTree(crate::project::GraphTree),
    GraphFound(Vec<crate::project::GraphHit>),
    GraphEdges(crate::project::GraphEdges),
    /// A project's describe run; none when there was none since the core started.
    GraphRun(Option<Box<crate::project::GraphRun>>),
    Changes(Vec<Change>),
    /// A thread's change ledger, newest first.
    FileChanges(Vec<FileChange>),
    Outputs(Vec<OutputFile>),
    ChatChanges(crate::project::ChatChanges),
    /// A file read for the editor.
    File(FileText),
    /// What a file is on disk after a write.
    Stamp(FileStamp),
    System(SystemReport),
    Permissions(crate::system::PermissionsReport),
    UsageReport(Vec<crate::system::UsageBucket>),
    /// A web page's title and description; none when it has neither, cannot be read or
    /// previews are off.
    LinkPreview(Option<crate::system::LinkPreview>),
    Answer(Box<Answer>),
    /// The answer to `PluginRequest::Press`.
    Pressed(crate::plugin::Pressed),
    Store(crate::plugin::StoreList),
    StoreUpdates(crate::plugin::UpdateReport),
    /// The files of a store listing.
    StoreContents(crate::plugin::Contents),
    /// The answer to `StoreRequest::Review`.
    StoreReview(crate::plugin::Review),
    /// One text file of a store listing.
    StoreFile(crate::plugin::FilePreview),
    /// What a repository's list holds, read without saving it.
    StoreProbe(crate::plugin::Probe),
    /// The repositories the user added, with their state.
    StoreSources(Vec<crate::plugin::SourceRow>),
    /// A store picture (a cover or a screenshot), checked against its list: its bytes in
    /// base64, and their type.
    Media {
        base64: String,
        mime: String,
    },
    /// The request failed; the text says why in full.
    Error(String),
}
