//! Projects, and the git state and files of one.

use super::super::{Client, unexpected};
use anyhow::Result;
use dusk_protocol::{
    client::{GitRequest, ProjectRequest, Request, Response, Secret},
    project::{
        FileDiff, FileEntry, FileStamp, FileText, GitInfo, GitOutcome, OutputFile, Project,
        ProjectRemoval, PullStatus, PullSummary, RepositoryStatus, Schedule, ScheduleDraft,
    },
};
use std::path::PathBuf;

pub struct Projects<'a>(pub(in crate::client) &'a Client);

impl Projects<'_> {
    pub async fn list(&self) -> Result<Vec<Project>> {
        match self.0.call(Request::Project(ProjectRequest::List)).await? {
            Response::Projects(projects) => Ok(projects),
            other => Err(unexpected(other)),
        }
    }

    /// Saves a new project when `id` is `None`, or changes that one.
    pub async fn save(
        &self,
        id: Option<String>,
        name: String,
        description: String,
        dir: PathBuf,
    ) -> Result<Project> {
        let request = ProjectRequest::Save {
            id,
            name,
            description,
            dir,
        };
        match self.0.call(Request::Project(request)).await? {
            Response::Project(project) => Ok(project),
            other => Err(unexpected(other)),
        }
    }

    /// What removing the project would delete, to ask the user about first.
    pub async fn removal(&self, id: &str) -> Result<ProjectRemoval> {
        let id = id.to_owned();
        match self
            .0
            .call(Request::Project(ProjectRequest::Removal { id }))
            .await?
        {
            Response::ProjectRemoval(removal) => Ok(removal),
            other => Err(unexpected(other)),
        }
    }

    /// Deletes the project with its chats; its folder stays.
    pub async fn remove(&self, id: &str) -> Result<()> {
        let id = id.to_owned();
        self.0
            .done(Request::Project(ProjectRequest::Remove { id }))
            .await
    }

    /// Puts the project with its chats in the archive, or (`false`) brings it back.
    pub async fn archive(&self, id: &str, archived: bool) -> Result<()> {
        let id = id.to_owned();
        let request = match archived {
            true => ProjectRequest::Archive { id },
            false => ProjectRequest::Unarchive { id },
        };
        self.0.done(Request::Project(request)).await
    }

    /// What archiving the project would stop in its chats.
    pub async fn archive_effect(&self, id: &str) -> Result<dusk_protocol::project::ArchiveEffect> {
        let id = id.to_owned();
        match self
            .0
            .call(Request::Project(ProjectRequest::ArchiveEffect { id }))
            .await?
        {
            Response::ArchiveEffect(effect) => Ok(effect),
            other => Err(unexpected(other)),
        }
    }

    /// What is in the archive: projects and chats put away.
    pub async fn archived(&self) -> Result<dusk_protocol::project::Archive> {
        match self
            .0
            .call(Request::Project(ProjectRequest::Archived))
            .await?
        {
            Response::Archive(archive) => Ok(archive),
            other => Err(unexpected(other)),
        }
    }

    /// The names of the project's environment variables.
    pub async fn env(&self, id: &str) -> Result<Vec<String>> {
        let id = id.to_owned();
        self.names(ProjectRequest::Env { id }).await
    }

    /// Sets a variable for the commands that run in the project; answers with the names.
    pub async fn set_env(&self, id: &str, name: &str, value: &str) -> Result<Vec<String>> {
        let (id, name) = (id.to_owned(), name.to_owned());
        let value = Secret(value.to_owned());
        self.names(ProjectRequest::SetEnv { id, name, value }).await
    }

    pub async fn remove_env(&self, id: &str, name: &str) -> Result<Vec<String>> {
        let (id, name) = (id.to_owned(), name.to_owned());
        self.names(ProjectRequest::RemoveEnv { id, name }).await
    }

    async fn names(&self, request: ProjectRequest) -> Result<Vec<String>> {
        match self.0.call(Request::Project(request)).await? {
            Response::Names(names) => Ok(names),
            other => Err(unexpected(other)),
        }
    }

    pub async fn git(&self, id: &str) -> Result<GitInfo> {
        let id = id.to_owned();
        match self
            .0
            .call(Request::Project(ProjectRequest::Git { id }))
            .await?
        {
            Response::Git(info) => Ok(info),
            other => Err(unexpected(other)),
        }
    }

    /// Changes the project's repository; answers with what git said.
    pub async fn repository(&self, id: &str, request: GitRequest) -> Result<GitOutcome> {
        let id = id.to_owned();
        match self
            .0
            .call(Request::Project(ProjectRequest::Repository { id, request }))
            .await?
        {
            Response::GitDone(outcome) => Ok(outcome),
            other => Err(unexpected(other)),
        }
    }

    /// The work tree and pull requests at a glance; this client then watches the project
    /// and hears of changes as `Event::RepositoryStatus`.
    pub async fn repository_status(&self, id: &str) -> Result<RepositoryStatus> {
        let id = id.to_owned();
        let request = ProjectRequest::RepositoryStatus { id };
        match self.0.call(Request::Project(request)).await? {
            Response::RepositoryStatus(status) => Ok(*status),
            other => Err(unexpected(other)),
        }
    }

    /// Pull request `number` of the project's own GitHub repository, for a card; `None`
    /// when there is none such or GitHub cannot be asked.
    pub async fn pull_status(&self, id: &str, number: u64) -> Result<Option<PullStatus>> {
        let id = id.to_owned();
        let request = ProjectRequest::PullStatus { id, number };
        match self.0.call(Request::Project(request)).await? {
            Response::PullStatus(pull) => Ok(pull.map(|pull| *pull)),
            other => Err(unexpected(other)),
        }
    }

    /// A pull request from the project's current branch (pushed first), into `base` or
    /// the default branch; answers with it as the forge now has it. Made from chat
    /// `thread_id`, it is kept as one of that chat's.
    pub async fn create_pull(
        &self,
        id: &str,
        title: &str,
        body: &str,
        base: Option<&str>,
        thread_id: Option<&str>,
    ) -> Result<PullStatus> {
        let request = ProjectRequest::CreatePull {
            id: id.to_owned(),
            title: title.to_owned(),
            body: body.to_owned(),
            base: base.map(str::to_owned),
            thread_id: thread_id.map(str::to_owned),
        };
        match self.0.call(Request::Project(request)).await? {
            Response::PullStatus(Some(pull)) => Ok(*pull),
            other => Err(unexpected(other)),
        }
    }

    /// The pull requests of each project's current branch, as the core last read them.
    pub async fn pull_summaries(&self) -> Result<Vec<PullSummary>> {
        match self
            .0
            .call(Request::Project(ProjectRequest::PullSummaries))
            .await?
        {
            Response::PullSummaries(summaries) => Ok(summaries),
            other => Err(unexpected(other)),
        }
    }

    pub async fn switch_branch(&self, id: &str, branch: &str) -> Result<()> {
        let (id, branch) = (id.to_owned(), branch.to_owned());
        let request = ProjectRequest::SwitchBranch { id, branch };
        self.0.done(Request::Project(request)).await
    }

    /// The project's changes file by file, or one file's.
    pub async fn diff(&self, id: &str, path: Option<&str>) -> Result<Vec<FileDiff>> {
        let (id, path) = (id.to_owned(), path.map(str::to_owned));
        match self
            .0
            .call(Request::Project(ProjectRequest::Diff { id, path }))
            .await?
        {
            Response::Diff(files) => Ok(files),
            other => Err(unexpected(other)),
        }
    }

    /// The entries of `path`, a folder relative to the project's, `""` for its top.
    pub async fn files(&self, id: &str, path: &str) -> Result<Vec<FileEntry>> {
        let (id, path) = (id.to_owned(), path.to_owned());
        let request = ProjectRequest::Files { id, path };
        match self.0.call(Request::Project(request)).await? {
            Response::Files(files) => Ok(files),
            other => Err(unexpected(other)),
        }
    }
}

/// The project graph, as a client shows it.
impl Projects<'_> {
    /// The graph as a whole: the commit it was built from and every file's mark.
    pub async fn graph(&self, id: &str) -> Result<dusk_protocol::project::GraphOverview> {
        let request = ProjectRequest::Graph { id: id.to_owned() };
        match self.0.call(Request::Project(request)).await? {
            Response::Graph(overview) => Ok(*overview),
            other => Err(unexpected(other)),
        }
    }

    /// One file with its nodes and their edges; none when the graph does not list it.
    pub async fn graph_file(
        &self,
        id: &str,
        path: &str,
    ) -> Result<Option<dusk_protocol::project::GraphFile>> {
        let (id, path) = (id.to_owned(), path.to_owned());
        let request = ProjectRequest::GraphFile { id, path };
        match self.0.call(Request::Project(request)).await? {
            Response::GraphFile(file) => Ok(file.map(|file| *file)),
            other => Err(unexpected(other)),
        }
    }

    /// Who uses a node (`callers`), or what it uses, as a tree to `depth` levels.
    pub async fn graph_tree(
        &self,
        id: &str,
        path: &str,
        node: Option<&str>,
        callers: bool,
        depth: u8,
    ) -> Result<dusk_protocol::project::GraphTree> {
        let request = ProjectRequest::GraphTree {
            id: id.to_owned(),
            path: path.to_owned(),
            node: node.map(str::to_owned),
            callers,
            depth,
        };
        match self.0.call(Request::Project(request)).await? {
            Response::GraphTree(tree) => Ok(tree),
            other => Err(unexpected(other)),
        }
    }

    pub async fn graph_find(
        &self,
        id: &str,
        text: &str,
    ) -> Result<Vec<dusk_protocol::project::GraphHit>> {
        let (id, text) = (id.to_owned(), text.to_owned());
        let request = ProjectRequest::GraphFind { id, text };
        match self.0.call(Request::Project(request)).await? {
            Response::GraphFound(hits) => Ok(hits),
            other => Err(unexpected(other)),
        }
    }

    /// Writes the user's correction; answers with the file as it is now.
    pub async fn graph_fix(
        &self,
        id: &str,
        path: &str,
        fix: dusk_protocol::project::GraphFix,
    ) -> Result<dusk_protocol::project::GraphFile> {
        let (id, path) = (id.to_owned(), path.to_owned());
        let request = ProjectRequest::GraphFix { id, path, fix };
        match self.0.call(Request::Project(request)).await? {
            Response::GraphFile(Some(file)) => Ok(*file),
            other => Err(unexpected(other)),
        }
    }
}

impl Projects<'_> {
    pub async fn outputs(&self) -> Result<Vec<OutputFile>> {
        match self
            .0
            .call(Request::Project(ProjectRequest::Outputs))
            .await?
        {
            Response::Outputs(files) => Ok(files),
            other => Err(unexpected(other)),
        }
    }

    pub async fn delete_output(&self, path: PathBuf) -> Result<()> {
        self.0
            .done(Request::Project(ProjectRequest::DeleteOutput { path }))
            .await
    }

    pub async fn read_output(&self, path: PathBuf) -> Result<String> {
        self.0
            .text(Request::Project(ProjectRequest::ReadOutput { path }))
            .await
    }

    /// A text file for the editor, with the stamp a later `write_file` sends back.
    pub async fn read_file(&self, path: PathBuf) -> Result<FileText> {
        match self
            .0
            .call(Request::Project(ProjectRequest::ReadFile { path }))
            .await?
        {
            Response::File(file) => Ok(file),
            other => Err(unexpected(other)),
        }
    }

    /// Writes the whole file and answers with its new stamp. Refused when `seen` is given
    /// and the file on disk no longer has that stamp.
    pub async fn write_file(
        &self,
        path: PathBuf,
        text: String,
        seen: Option<FileStamp>,
    ) -> Result<FileStamp> {
        let request = ProjectRequest::WriteFile { path, text, seen };
        match self.0.call(Request::Project(request)).await? {
            Response::Stamp(stamp) => Ok(stamp),
            other => Err(unexpected(other)),
        }
    }

    /// Every scheduled task, soonest first.
    pub async fn schedules(&self) -> Result<Vec<Schedule>> {
        self.timetable(ProjectRequest::Schedules).await
    }

    pub async fn save_schedule(&self, draft: ScheduleDraft) -> Result<Vec<Schedule>> {
        self.timetable(ProjectRequest::SaveSchedule { draft }).await
    }

    pub async fn delete_schedule(&self, id: String) -> Result<Vec<Schedule>> {
        self.timetable(ProjectRequest::DeleteSchedule { id }).await
    }

    /// Runs the task now in a new chat; answers with the chat's id.
    pub async fn run_schedule(&self, id: String) -> Result<String> {
        match self
            .0
            .call(Request::Project(ProjectRequest::RunSchedule { id }))
            .await?
        {
            Response::Opened { thread_id } => Ok(thread_id),
            other => Err(unexpected(other)),
        }
    }

    async fn timetable(&self, request: ProjectRequest) -> Result<Vec<Schedule>> {
        match self.0.call(Request::Project(request)).await? {
            Response::Schedules(schedules) => Ok(schedules),
            other => Err(unexpected(other)),
        }
    }
}
