//! Describe runs: the agent writing a project's graph in the background. A run is a
//! thread of its own in the project's folder, as a scheduled task's is, sent the
//! instruction of `/graph`; unlike that one it is in no list of chats (its source hides
//! it), no client is told of its messages, and it is erased when its turn is over. So
//! nothing of it reaches a chat, and no chat's history reaches it.
//!
//! One run a project at a time, kept in memory: the last one is read until the next
//! starts or the core stops, and a core that stops ends the run with it. Nobody is there
//! to answer the run, so a step that needs a yes (a command, a path outside the project)
//! fails it; reading the project and `project_graph` need none in any approval mode.

use std::{collections::HashMap, sync::Arc};

use anyhow::{Context, Result, bail, ensure};
use dusk_protocol::{
    client::{Answer, Response},
    project::{GraphAsk, GraphEdges, GraphProgress, GraphRun, GraphRunState, Project},
    system::now_ms,
    thread::{ThreadEvent, TurnStatus},
};
use parking_lot::Mutex;
use tracing::{info, warn};

use super::super::{Server, Subscribers, publish};
use crate::{
    message::commands::graph_instruction as instruction,
    project::{self, graph::shown},
    runtime::{Runtime, ThreadInput, ThreadOutput},
    state::State,
};

/// The source of a run's thread: what keeps it out of every list of chats.
pub const SOURCE: &str = "graph";

/// The last run of each project, by the project's id.
#[derive(Clone, Default)]
pub struct Runs(Arc<Mutex<HashMap<String, Kept>>>);

struct Kept {
    run: GraphRun,
    /// The way to stop it, while it runs.
    input: Option<ThreadInput>,
}

impl Runs {
    fn get(&self, project_id: &str) -> Option<GraphRun> {
        self.0.lock().get(project_id).map(|kept| kept.run.clone())
    }

    /// Ends the run when it still runs; the first end stands. Answers with the run
    /// when this call ended it.
    fn end(&self, project_id: &str, state: GraphRunState) -> Option<GraphRun> {
        let mut runs = self.0.lock();
        let kept = runs.get_mut(project_id)?;
        if !kept.run.running() {
            return None;
        }
        kept.run.state = state;
        kept.run.ended_at = Some(now_ms());
        kept.input = None;
        Some(kept.run.clone())
    }
}

impl Server {
    /// Starts a describe run of the project `id`; refused while one is under way.
    pub(in crate::client::serve) async fn graph_describe(
        &mut self,
        id: &str,
        argument: Option<&str>,
        model: Option<&str>,
    ) -> Result<GraphRun> {
        let runtime = Arc::clone(&self.runtime);
        let state = runtime.state();
        let project = project::find(state, id).await?;
        let ask = GraphAsk::parse(argument).map_err(|error| anyhow::anyhow!("/graph: {error}"))?;
        let message = instruction(&ask)?;
        ensure!(
            !self.graph_runs.get(id).is_some_and(|run| run.running()),
            "the project is being described already; stop that run first"
        );
        let before = progress(state, &project).await;
        let handle = match model {
            Some(model) => {
                runtime
                    .new_thread_with_model(SOURCE, &project.dir, model)
                    .await?
            }
            None => runtime.new_thread(SOURCE, &project.dir).await?,
        };
        let thread_id = handle.thread_id.clone();
        let run = GraphRun {
            project_id: id.to_owned(),
            argument: ask.argument(),
            model: runtime.model_of(Some(&thread_id)).await.ok().flatten(),
            state: GraphRunState::Running,
            started_at: now_ms(),
            ended_at: None,
            before,
            now: before,
        };
        let kept = Kept {
            run: run.clone(),
            input: Some(handle.input.clone()),
        };
        self.graph_runs.0.lock().insert(id.to_owned(), kept);
        let sent = handle.input.send(message).await;
        let carried = Carried {
            runs: self.graph_runs.clone(),
            subscribers: Arc::clone(&self.subscribers),
            runtime,
            project_id: id.to_owned(),
            thread_id: thread_id.clone(),
        };
        if let Err(error) = &sent {
            carried.runs.end(id, failed(format!("{error:#}")));
        }
        info!("describe run of project {id} started thread {thread_id}");
        publish::graph_run(&self.subscribers, &run);
        tokio::spawn(carried.carry(handle.input, handle.output));
        sent?;
        Ok(run)
    }

    /// The project's run with the counts as they stand now.
    pub(in crate::client::serve) async fn graph_run(&self, id: &str) -> Result<Option<GraphRun>> {
        let Some(mut run) = self.graph_runs.get(id) else {
            return Ok(None);
        };
        let state = self.runtime.state();
        if let Ok(project) = project::find(state, id).await {
            run.now = progress(state, &project).await;
        }
        Ok(Some(run))
    }

    /// Stops the project's run: its turn is told to stop, and the run reads as stopped
    /// from now on.
    pub(in crate::client::serve) async fn graph_stop(&self, id: &str) -> Result<Option<GraphRun>> {
        let input = (self.graph_runs.0.lock().get(id)).and_then(|kept| kept.input.clone());
        if let Some(run) = self.graph_runs.end(id, GraphRunState::Stopped) {
            publish::graph_run(&self.subscribers, &run);
        }
        if let Some(input) = input {
            // The thread may have ended by itself just now.
            let _ = input.cancel().await;
        }
        self.graph_run(id).await
    }

    /// `/graph`: a run of the project of the chat `thread_id`, on that chat's model.
    pub(in crate::client::serve) async fn graph_command(
        &mut self,
        argument: Option<&str>,
        thread_id: Option<&str>,
    ) -> Result<Answer> {
        let runtime = Arc::clone(&self.runtime);
        let thread_id = thread_id.context("/graph needs a chat of a project: open one first")?;
        let thread = (runtime.state_of(thread_id).await)
            .load_thread(thread_id)
            .await?
            .context("no such chat")?;
        let dir = thread
            .project
            .context("this chat is in no project's folder")?;
        let projects = runtime.state().shown_projects().await?;
        let Some(project) = projects
            .iter()
            .find(|project| project.dir.to_str() == Some(&dir))
        else {
            bail!("this chat's folder is not a saved project; save it as one first")
        };
        let model = runtime.model_of(Some(thread_id)).await.ok().flatten();
        let run = self
            .graph_describe(&project.id, argument, model.as_deref())
            .await?;
        Ok(Answer::GraphRun(Box::new(run)))
    }

    pub(in crate::client::serve) async fn graph_edges(
        &self,
        id: &str,
        after: Option<&str>,
        limit: Option<u32>,
    ) -> Result<GraphEdges> {
        let state = self.runtime.state();
        shown::edges(state, &project::find(state, id).await?, after, limit).await
    }
}

/// The answers of the run requests.
pub(in crate::client::serve) fn answer(run: Option<GraphRun>) -> Response {
    Response::GraphRun(run.map(Box::new))
}

fn failed(error: String) -> GraphRunState {
    GraphRunState::Failed { error }
}

/// How much of the project is described now; zeros when it cannot be read.
async fn progress(state: &State, project: &Project) -> GraphProgress {
    match shown::counts(state, project).await {
        Ok(counts) => counts,
        Err(error) => {
            warn!("cannot count the graph of {}: {error:#}", project.id);
            GraphProgress::default()
        }
    }
}

/// What the task that carries a run holds.
struct Carried {
    runs: Runs,
    subscribers: Subscribers,
    runtime: Arc<Runtime>,
    project_id: String,
    thread_id: String,
}

impl Carried {
    /// Hears the run's thread to the end of its turn, then lets the thread end and
    /// erases it: the graph holds what it wrote, and its messages are for nobody.
    async fn carry(self, input: ThreadInput, mut output: ThreadOutput) {
        while let Some(event) = output.next_event().await {
            let Some(state) = ended(&event) else {
                continue;
            };
            // A step that waits for a yes would wait for good: the turn is stopped.
            if matches!(event, ThreadEvent::Approval(_) | ThreadEvent::Question(_)) {
                let _ = input.cancel().await;
            }
            self.end(state);
            // A stopped run still says how its turn ended; the first end stood.
            if !matches!(event, ThreadEvent::Approval(_) | ThreadEvent::Question(_)) {
                break;
            }
        }
        self.end(failed("the run ended before its turn did".to_owned()));
        // The runner ends once nobody can send to it; only then is its thread erased.
        drop(input);
        while output.next_event().await.is_some() {}
        if let Err(error) = self.erase().await {
            warn!("cannot erase the thread of a describe run: {error:#}");
        }
    }

    fn end(&self, state: GraphRunState) {
        if let Some(run) = self.runs.end(&self.project_id, state) {
            info!(
                "describe run of project {} ended: {:?}",
                run.project_id, run.state
            );
            publish::graph_run(&self.subscribers, &run);
        }
    }

    async fn erase(&self) -> Result<()> {
        let (state, paths) = self.runtime.places_of(&self.thread_id).await;
        for folder in state.delete_thread(&self.thread_id).await? {
            let path = paths.workspace_folder(&folder)?;
            match tokio::fs::remove_dir_all(&path).await {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => warn!("cannot remove the folder of a describe run: {error}"),
            }
        }
        Ok(())
    }
}

/// How the run ended, when `event` ends it.
fn ended(event: &ThreadEvent) -> Option<GraphRunState> {
    Some(match event {
        ThreadEvent::TurnFinished(turn) => match turn.status {
            TurnStatus::Completed => GraphRunState::Done,
            TurnStatus::Interrupted => GraphRunState::Stopped,
            TurnStatus::Failed => failed(
                turn.error_message
                    .clone()
                    .unwrap_or_else(|| "the turn failed".to_owned()),
            ),
            TurnStatus::Running => return None,
        },
        ThreadEvent::TurnFailed(failure) => failed(failure.text()),
        ThreadEvent::Failed(error) => failed(error.clone()),
        ThreadEvent::Rejected { reason } => failed(reason.clone()),
        ThreadEvent::NoModel => failed("no model is chosen; choose one in a chat first".to_owned()),
        ThreadEvent::Approval(request) => failed(format!(
            "it asked for {}, and nobody answers a background run; describing needs only \
             reading the project",
            request.request.what()
        )),
        ThreadEvent::Question(_) => {
            failed("it asked a question, and nobody answers a background run".to_owned())
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run() -> GraphRun {
        GraphRun {
            project_id: "p".into(),
            argument: "update".into(),
            model: None,
            state: GraphRunState::Running,
            started_at: 1,
            ended_at: None,
            before: GraphProgress::default(),
            now: GraphProgress::default(),
        }
    }

    #[test]
    fn the_first_end_of_a_run_stands() {
        let runs = Runs::default();
        assert!(runs.end("p", GraphRunState::Done).is_none());
        runs.0.lock().insert(
            "p".into(),
            Kept {
                run: run(),
                input: None,
            },
        );
        let stopped = runs.end("p", GraphRunState::Stopped).unwrap();
        assert_eq!(stopped.state, GraphRunState::Stopped);
        assert!(stopped.ended_at.is_some());
        // The stopped turn then says it was interrupted, or failed: the run stays stopped.
        assert!(runs.end("p", failed("late".into())).is_none());
        assert_eq!(runs.get("p").unwrap().state, GraphRunState::Stopped);
        assert_eq!(runs.get("p").unwrap().title(), "Updating stale files");
    }

    #[test]
    fn a_turn_s_end_a_failure_and_a_wait_for_a_yes_end_the_run() {
        assert_eq!(ended(&ThreadEvent::Idle), None);
        assert_eq!(
            ended(&ThreadEvent::Failed("no key".into())),
            Some(failed("no key".into()))
        );
        let rejected = ThreadEvent::Rejected {
            reason: "archived".into(),
        };
        assert_eq!(ended(&rejected), Some(failed("archived".into())));
        assert!(matches!(
            ended(&ThreadEvent::NoModel),
            Some(GraphRunState::Failed { .. })
        ));
    }
}
