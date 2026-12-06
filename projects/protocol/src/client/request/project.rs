//! Projects, and the git state and files of one.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::client::{GitRequest, Secret};
use crate::project::{FileStamp, GraphFix, ScheduleDraft};
/// Projects, and the git state and files of one. Git and files are read only inside
/// a saved project's folder.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProjectRequest {
    List,
    /// Saves a new project, or changes the one with `id`; answers with the project.
    Save {
        id: Option<String>,
        name: String,
        description: String,
        dir: PathBuf,
    },
    /// What removing the project would delete, for the client to ask about first.
    Removal {
        id: String,
    },
    /// Deletes the project with its chats and everything they hold; a branch with work
    /// on it is kept. The project's folder and repository are not touched.
    Remove {
        id: String,
    },
    /// Hides the project with all its chats: their turns, jobs and teams stop first,
    /// and its schedules do not run. Its folder and the chats' worktrees stay. Every
    /// client hears `Event::ArchiveChanged`.
    Archive {
        id: String,
    },
    /// Answers with `Response::ArchiveEffect`: what archiving the project would stop.
    ArchiveEffect {
        id: String,
    },
    /// Brings an archived project back with the chats it hid.
    Unarchive {
        id: String,
    },
    /// Answers with `Response::Archive`: the archived projects and chats.
    Archived,
    Git {
        id: String,
    },
    /// The latest commits, stashes and configured remote names, for the Git panel.
    GitHistory {
        id: String,
    },
    /// A single commit as a patch, restricted to the saved project's folder.
    CommitPatch {
        id: String,
        commit: String,
    },
    /// The changes against the last commit, file by file with their hunks; one file
    /// when `path` is given. Untracked files show as all added.
    Diff {
        id: String,
        path: Option<String>,
    },
    /// Refused while the work tree has changes, so nothing is lost.
    SwitchBranch {
        id: String,
        branch: String,
    },
    /// Changes the repository. Answered beside the loop, since a push may take a
    /// while; a change is followed by
    /// `Event::GitChanged`.
    Repository {
        id: String,
        request: GitRequest,
    },
    /// The work tree's changes and the pull requests of the repository, answered beside
    /// the loop. The asking client then watches the project, in place of the one it
    /// watched before: while it stays attached the core reads it again, often while
    /// checks run and seldom otherwise, and sends `Event::RepositoryStatus` on a change.
    RepositoryStatus {
        id: String,
    },
    /// One pull request of the project's own forge repository, for a card where a chat
    /// links it; answered beside the loop from what the core knows or read lately, and
    /// read from the forge at most once at a time and every few minutes per pull request.
    PullStatus {
        id: String,
        number: u64,
    },
    /// A pull request from the project's current branch (never a detached head), which
    /// must be pushed first, into `base` or the repository's default branch; answered
    /// beside the loop with `Response::PullStatus(Some(_))` as the forge now has it.
    /// Made from chat `thread_id`, it is one of that chat's pull requests
    /// (`Thread::pulls`).
    CreatePull {
        id: String,
        title: String,
        body: String,
        base: Option<String>,
        #[serde(default)]
        thread_id: Option<String>,
    },
    /// The pull requests of each saved project's current branch, from what the core
    /// last read; a project not read yet is read in the background.
    PullSummaries,
    /// The entries of `path`, a folder relative to the project's, `""` for its top.
    Files {
        id: String,
        path: String,
    },
    /// The project graph as a whole: the commit it was built from and every file with
    /// its mark. The core measures the project's files first, within a short budget.
    Graph {
        id: String,
    },
    /// One file of the graph with its nodes and their edges, resolved; answers with
    /// `Response::GraphFile(None)` for a file the graph does not list.
    GraphFile {
        id: String,
        path: String,
    },
    /// What uses the node `node` of `path` (`callers`), or what it uses, level by
    /// level to `depth` (at most `project::graph::MAX_TREE_DEPTH`); the file itself for
    /// no node.
    GraphTree {
        id: String,
        path: String,
        node: Option<String>,
        callers: bool,
        depth: u8,
    },
    /// Files and nodes whose path, name or summary holds `text`.
    GraphFind {
        id: String,
        text: String,
    },
    /// A correction by the user to the record of `path`; answers with the file as it
    /// is now.
    GraphFix {
        id: String,
        path: String,
        fix: GraphFix,
    },
    /// The graph's edges with where each leads resolved, a page at a time in the order
    /// of the files they start in: `after` is the `next` of the page before, none for
    /// the first; `limit` is at most `project::graph::MAX_EDGES_PAGE`, which it also is
    /// when left out. Answers with `Response::GraphEdges`.
    GraphEdges {
        id: String,
        #[serde(default)]
        after: Option<String>,
        #[serde(default)]
        limit: Option<u32>,
    },
    /// Has the agent describe the project into its graph, in the background: a thread of
    /// its own that no list of chats shows, with no chat's history. `argument` is what
    /// follows `/graph`: nothing for every file with no record, `update` for the stale
    /// ones, else a file or a folder. `model` is `provider/model`; the model new chats
    /// start with when left out. Refused while a run of the project is under way.
    /// Answers with `Response::GraphRun`.
    GraphDescribe {
        id: String,
        #[serde(default)]
        argument: Option<String>,
        #[serde(default)]
        model: Option<String>,
    },
    /// The project's describe run: the one under way, else the last one since the core
    /// started; `Response::GraphRun(None)` when there was none.
    GraphRun {
        id: String,
    },
    /// Stops the project's describe run; answers with it as it then stands.
    GraphStop {
        id: String,
    },
    /// The files under the workspace and the pictures folder, newest first.
    Outputs,
    /// The names of the project's environment variables. Values are never sent back.
    Env {
        id: String,
    },
    /// Sets one variable for the project's commands; answers with the names.
    SetEnv {
        id: String,
        name: String,
        value: Secret,
    },
    /// Removes one; answers with the names left.
    RemoveEnv {
        id: String,
        name: String,
    },
    /// A text file for a preview, read only under the workspace, the pictures folder or
    /// a saved project, and only up to `MAX_PREVIEW_BYTES`.
    ReadOutput {
        path: PathBuf,
    },
    /// A text file for the editor, read where `ReadOutput` reads and up to
    /// `MAX_EDIT_BYTES`; answers with the text and the file's stamp.
    ReadFile {
        path: PathBuf,
    },
    /// Writes the whole file, only where `ReadFile` reads; a new file is made when its
    /// folder is there. `seen` is the stamp the client read with: the write is refused
    /// when the file on disk no longer has it. Answers with the new stamp.
    WriteFile {
        path: PathBuf,
        text: String,
        seen: Option<FileStamp>,
    },
    /// Removes a file under the workspace or the pictures folder, never a project's.
    DeleteOutput {
        path: PathBuf,
    },
    /// Every scheduled task, soonest first.
    Schedules,
    /// Saves a new scheduled task, or changes the one with the draft's id; answers with
    /// every scheduled task.
    SaveSchedule {
        draft: ScheduleDraft,
    },
    DeleteSchedule {
        id: String,
    },
    /// Runs it now, in a new chat, without changing when it runs next; answers with
    /// the chat's id.
    RunSchedule {
        id: String,
    },
}
