//! Requests about projects, their git state and files.

use super::{super::Server, graph_runs};
use crate::project::{self, graph::shown as graph};
use anyhow::Result;
use dusk_protocol::client::{ProjectRequest, Response};
use std::path::PathBuf;

impl Server {
    pub(in crate::client::serve) async fn project(
        &mut self,
        request: ProjectRequest,
    ) -> Result<Response> {
        let state = self.runtime.state();
        Ok(match request {
            ProjectRequest::List => Response::Projects(state.shown_projects().await?),
            ProjectRequest::Archive { id } => self.archive_project(id).await?,
            ProjectRequest::Unarchive { id } => self.unarchive_project(id).await?,
            ProjectRequest::Archived => Response::Archive(self.runtime.archive().await?),
            ProjectRequest::ArchiveEffect { id } => {
                Response::ArchiveEffect(self.runtime.project_archive_effect(&id).await?)
            }
            ProjectRequest::Save {
                id,
                name,
                description,
                dir,
            } => Response::Project(project::save(state, id, &name, &description, &dir).await?),
            ProjectRequest::Env { id } => Response::Names(project::env::names(state, &id).await?),
            ProjectRequest::SetEnv { id, name, value } => {
                Response::Names(project::env::set(state, &id, &name, &value.0).await?)
            }
            ProjectRequest::RemoveEnv { id, name } => {
                Response::Names(project::env::remove(state, &id, &name).await?)
            }
            ProjectRequest::Removal { id } => {
                Response::ProjectRemoval(self.runtime.project_removal(&id).await?)
            }
            ProjectRequest::Remove { id } => {
                // Their turns end first, so nothing writes to what is being deleted.
                let threads = state.project_threads_all(&id).await?;
                // Its chats archived one by one go with it: the archive lists them no more.
                let archived =
                    state.project_archived(&id).await? || state.project_holds_archived(&id).await?;
                for thread in &threads {
                    self.close(thread).await;
                }
                self.user_runs.stop_threads(&threads);
                self.runtime.remove_project(&id).await?;
                if archived {
                    super::super::publish::archive_changed(&self.subscribers, &id);
                }
                Response::Done
            }
            ProjectRequest::Git { id } => {
                Response::Git(project::git(&project::find(state, &id).await?).await?)
            }
            ProjectRequest::GitHistory { id } => Response::GitHistory(
                project::git::history(&project::find(state, &id).await?).await?,
            ),
            ProjectRequest::CommitPatch { id, commit } => Response::CommitPatch(
                project::git::commit_patch(&project::find(state, &id).await?, &commit).await?,
            ),
            ProjectRequest::Diff { id, path } => Response::Diff(
                project::diff(&project::find(state, &id).await?.dir, path.as_deref()).await?,
            ),
            ProjectRequest::SwitchBranch { id, branch } => {
                project::switch_branch(&project::find(state, &id).await?, &branch).await?;
                super::super::publish::git_changed(&self.subscribers, &id);
                self.pulls.changed(&id);
                Response::Done
            }
            ProjectRequest::Repository { .. }
            | ProjectRequest::RepositoryStatus { .. }
            | ProjectRequest::PullStatus { .. }
            | ProjectRequest::CreatePull { .. } => {
                anyhow::bail!("repository requests are answered beside the loop")
            }
            ProjectRequest::PullSummaries => self.pull_summaries().await?,
            ProjectRequest::Files { id, path } => {
                Response::Files(project::files(&project::find(state, &id).await?, &path).await?)
            }
            ProjectRequest::Graph { id } => {
                let project = project::find(state, &id).await?;
                Response::Graph(Box::new(graph::overview(state, &project).await?))
            }
            ProjectRequest::GraphFile { id, path } => {
                let project = project::find(state, &id).await?;
                Response::GraphFile(graph::file(state, &project, &path).await?.map(Box::new))
            }
            ProjectRequest::GraphTree {
                id,
                path,
                node,
                callers,
                depth,
            } => {
                let project = project::find(state, &id).await?;
                Response::GraphTree(
                    graph::tree(state, &project, &path, node.as_deref(), callers, depth).await?,
                )
            }
            ProjectRequest::GraphEdges { id, after, limit } => {
                Response::GraphEdges(self.graph_edges(&id, after.as_deref(), limit).await?)
            }
            ProjectRequest::GraphDescribe {
                id,
                argument,
                model,
            } => {
                let run = self
                    .graph_describe(&id, argument.as_deref(), model.as_deref())
                    .await?;
                graph_runs::answer(Some(run))
            }
            ProjectRequest::GraphRun { id } => graph_runs::answer(self.graph_run(&id).await?),
            ProjectRequest::GraphStop { id } => graph_runs::answer(self.graph_stop(&id).await?),
            ProjectRequest::GraphFind { id, text } => {
                let project = project::find(state, &id).await?;
                Response::GraphFound(graph::find(state, &project, &text).await?)
            }
            ProjectRequest::GraphFix { id, path, fix } => {
                let project = project::find(state, &id).await?;
                let file = graph::fix(state, &project, &path, fix).await?;
                Response::GraphFile(Some(Box::new(file)))
            }
            ProjectRequest::Outputs => Response::Outputs(
                project::outputs(self.output_roots(), self.runtime.paths().artifacts_dir()).await?,
            ),
            ProjectRequest::DeleteOutput { path } => {
                project::delete_output(&path, &self.output_roots()).await?;
                Response::Done
            }
            ProjectRequest::ReadOutput { path } => {
                let mut roots = self.output_roots();
                roots.extend(state.list_projects().await?.into_iter().map(|p| p.dir));
                Response::Text(project::read_output(&path, &roots).await?)
            }
            ProjectRequest::ReadFile { path } => {
                Response::File(project::read_file(&path, &self.file_roots().await?).await?)
            }
            ProjectRequest::WriteFile { path, text, seen } => Response::Stamp(
                project::write_file(&path, text, seen, &self.file_roots().await?).await?,
            ),
            ProjectRequest::Schedules
            | ProjectRequest::SaveSchedule { .. }
            | ProjectRequest::DeleteSchedule { .. }
            | ProjectRequest::RunSchedule { .. } => {
                anyhow::bail!("scheduled tasks are answered by the timetable")
            }
        })
    }

    /// Where a file may be opened and saved: the chat folders and every saved project.
    async fn file_roots(&self) -> Result<Vec<PathBuf>> {
        let mut roots = self.output_roots();
        let projects = self.runtime.state().list_projects().await?;
        roots.extend(projects.into_iter().map(|project| project.dir));
        Ok(roots)
    }

    pub(in crate::client::serve) fn output_roots(&self) -> Vec<PathBuf> {
        let paths = self.runtime.paths();
        vec![paths.workspace_root().to_path_buf(), paths.artifacts_dir()]
    }
}
