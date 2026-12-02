//! The core's requests as typed calls, so a view says what it wants and not which
//! response variant carries it. Every error is the core's own text.

use crate::link::request;
use dusk_protocol::{
    client::{ProjectRequest, Response, Secret},
    project::{
        FileDiff, FileEntry, GitInfo, GraphFile, GraphFix, GraphHit, GraphOverview, GraphTree,
        OutputFile, Project, ProjectRemoval, RepositoryStatus, Schedule, ScheduleDraft,
    },
};

use super::*;

pub async fn projects() -> Res<Vec<Project>> {
    ask!(project(ProjectRequest::List), Response::Projects(p) => p)
}

pub async fn save_project(
    id: Option<String>,
    name: String,
    description: String,
    dir: String,
) -> Res<Project> {
    let dir = dir.into();
    ask!(
        project(ProjectRequest::Save { id, name, description, dir }),
        Response::Project(p) => p
    )
}

/// What removing the project would delete, to ask about first.
pub async fn project_removal(id: &str) -> Res<ProjectRemoval> {
    let id = id.to_owned();
    ask!(project(ProjectRequest::Removal { id }), Response::ProjectRemoval(r) => r)
}

pub async fn remove_project(id: &str) -> Res<()> {
    done(project(ProjectRequest::Remove { id: id.to_owned() })).await
}

pub async fn git(id: &str) -> Res<GitInfo> {
    ask!(project(ProjectRequest::Git { id: id.to_owned() }), Response::Git(g) => g)
}

/// The work tree and pull requests; the core then keeps this page told of changes.
pub async fn repository_status(id: &str) -> Res<RepositoryStatus> {
    let id = id.to_owned();
    ask!(
        project(ProjectRequest::RepositoryStatus { id }),
        Response::RepositoryStatus(s) => *s
    )
}

pub async fn project_diff(id: &str, path: Option<String>) -> Res<Vec<FileDiff>> {
    let id = id.to_owned();
    ask!(project(ProjectRequest::Diff { id, path }), Response::Diff(d) => d)
}

pub async fn switch_branch(id: &str, branch: String) -> Res<()> {
    done(project(ProjectRequest::SwitchBranch {
        id: id.to_owned(),
        branch,
    }))
    .await
}

pub async fn files(id: &str, path: String) -> Res<Vec<FileEntry>> {
    let id = id.to_owned();
    ask!(project(ProjectRequest::Files { id, path }), Response::Files(f) => f)
}

pub async fn outputs() -> Res<Vec<OutputFile>> {
    ask!(project(ProjectRequest::Outputs), Response::Outputs(o) => o)
}

pub async fn read_output(path: String) -> Res<String> {
    let path = path.into();
    ask!(project(ProjectRequest::ReadOutput { path }), Response::Text(t) => t)
}

pub async fn delete_output(path: String) -> Res<()> {
    done(project(ProjectRequest::DeleteOutput { path: path.into() })).await
}

pub async fn env_names(id: &str) -> Res<Vec<String>> {
    ask!(project(ProjectRequest::Env { id: id.to_owned() }), Response::Names(n) => n)
}

pub async fn set_env(id: &str, name: String, value: String) -> Res<Vec<String>> {
    let id = id.to_owned();
    let value = Secret(value);
    ask!(project(ProjectRequest::SetEnv { id, name, value }), Response::Names(n) => n)
}

pub async fn remove_env(id: &str, name: String) -> Res<Vec<String>> {
    let id = id.to_owned();
    ask!(project(ProjectRequest::RemoveEnv { id, name }), Response::Names(n) => n)
}

pub async fn schedules() -> Res<Vec<Schedule>> {
    ask!(project(ProjectRequest::Schedules), Response::Schedules(s) => s)
}

pub async fn save_schedule(draft: ScheduleDraft) -> Res<Vec<Schedule>> {
    ask!(project(ProjectRequest::SaveSchedule { draft }), Response::Schedules(s) => s)
}

pub async fn delete_schedule(id: String) -> Res<Vec<Schedule>> {
    ask!(project(ProjectRequest::DeleteSchedule { id }), Response::Schedules(s) => s)
}

/// Runs the task now in a new chat; answers with the chat's id.
pub async fn run_schedule(id: String) -> Res<String> {
    ask!(project(ProjectRequest::RunSchedule { id }), Response::Opened { thread_id } => thread_id)
}

/// One pull request of the project's own GitHub repository, as the core knows it.
pub async fn pull_status(id: &str, number: u64) -> Res<Option<dusk_protocol::project::PullStatus>> {
    let id = id.to_owned();
    ask!(
        project(ProjectRequest::PullStatus { id, number }),
        Response::PullStatus(p) => p.map(|p| *p)
    )
}

/// The project graph: every file with its mark, and the commit it was built from.
pub async fn graph(id: &str) -> Res<GraphOverview> {
    ask!(project(ProjectRequest::Graph { id: id.to_owned() }), Response::Graph(g) => *g)
}

/// One file of the graph with its nodes and edges; none for a file the graph does not list.
pub async fn graph_file(id: &str, path: String) -> Res<Option<GraphFile>> {
    let id = id.to_owned();
    ask!(
        project(ProjectRequest::GraphFile { id, path }),
        Response::GraphFile(f) => f.map(|f| *f)
    )
}

/// What `node` of `path` uses, or what uses it (`callers`), to `depth` levels.
pub async fn graph_tree(
    id: &str,
    path: String,
    node: Option<String>,
    callers: bool,
    depth: u8,
) -> Res<GraphTree> {
    let id = id.to_owned();
    ask!(
        project(ProjectRequest::GraphTree { id, path, node, callers, depth }),
        Response::GraphTree(t) => t
    )
}

pub async fn graph_find(id: &str, text: String) -> Res<Vec<GraphHit>> {
    let id = id.to_owned();
    ask!(project(ProjectRequest::GraphFind { id, text }), Response::GraphFound(h) => h)
}

/// Corrects the record of `path`; answers with the file as it is now.
pub async fn graph_fix(id: &str, path: String, fix: GraphFix) -> Res<Option<GraphFile>> {
    let id = id.to_owned();
    ask!(
        project(ProjectRequest::GraphFix { id, path, fix }),
        Response::GraphFile(f) => f.map(|f| *f)
    )
}
