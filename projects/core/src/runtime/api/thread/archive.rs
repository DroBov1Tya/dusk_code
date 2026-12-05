//! Putting chats and projects in the archive and bringing them back. Nothing archived
//! runs. The mark comes first, so nothing starts from then on (`ThreadInput::deliver`,
//! `Agent::start_turn`, `Launcher::resume_thread`, `Launcher::wake` and the team's
//! `may_lead` all read it); then what runs is stopped and what waits is cleared.

use crate::{
    client::Shown,
    project,
    runtime::{Launcher, Runtime, agent::Input},
    state::{TeamError, TurnStatus},
};
use anyhow::{Result, bail};
use dusk_protocol::{
    project::{Archive, ArchiveEffect},
    thread::TeamStatus,
};
use tracing::warn;

/// A temporary chat lives in memory until the core stops; the archive is for what stays.
const TEMPORARY: &str = "a temporary chat cannot be archived; it goes when duskcode stops";

impl Runtime {
    /// Marks the chat archived; `false` when it was already. Refused for an agent's
    /// thread and for a temporary chat. The caller closes the chat it keeps open and
    /// then calls `stop_archived`.
    pub async fn archive_thread(&self, thread_id: &str) -> Result<bool> {
        let launcher = self.of(thread_id).await;
        if launcher.temporary {
            bail!(Shown::new(TEMPORARY));
        }
        launcher.state.archive_thread(thread_id).await
    }

    /// Stops what runs in the archived `chats`, each with its agents, and clears what
    /// waits for them; see `stop_chats`.
    pub async fn stop_archived(&self, chats: &[String]) -> Result<()> {
        stop_chats(&self.launcher, chats).await
    }

    /// Stops what runs in the chat about to be deleted and under it: its team, its
    /// agents' turns and every background job (see `stop_work`). Answers with the chat
    /// and every thread under it.
    pub async fn stop_deleted(&self, chat: &str) -> Result<Vec<String>> {
        stop_work(self.of(chat).await, &[chat.to_owned()]).await
    }

    /// Brings the chat back. What reached it while it was archived, such as the last
    /// words of a job that outlived its stop, is cleared first: a restored chat starts
    /// nothing by itself.
    pub async fn unarchive_thread(&self, thread_id: &str) -> Result<bool> {
        let state = self.state_of(thread_id).await;
        state.ensure_chat(thread_id).await?;
        let mut family = vec![thread_id.to_owned()];
        family.extend(state.descendant_threads(thread_id).await?);
        state.park_pending(&family).await?;
        state.unarchive_thread(thread_id).await
    }

    /// Marks the project archived with its chats; `false` when it was already. The
    /// caller closes the chats it keeps open and then calls `stop_archived` with them.
    pub async fn archive_project(&self, id: &str) -> Result<bool> {
        let state = &self.launcher.state;
        project::find(state, id).await?;
        state.archive_project(id).await
    }

    pub async fn unarchive_project(&self, id: &str) -> Result<bool> {
        let state = &self.launcher.state;
        state
            .park_pending(&state.project_threads_all(id).await?)
            .await?;
        state.unarchive_project(id).await
    }

    pub async fn archive(&self) -> Result<Archive> {
        self.launcher.state.archive().await
    }

    /// Whether the chat of `thread_id`, or its project, is archived; temporary chats
    /// are never.
    pub async fn thread_archived(&self, thread_id: &str) -> Result<bool> {
        self.state_of(thread_id)
            .await
            .thread_archived(thread_id)
            .await
    }

    /// Refuses in the words every such refusal uses when the thread's chat is archived.
    pub async fn ensure_not_archived(&self, thread_id: &str) -> Result<()> {
        self.state_of(thread_id)
            .await
            .ensure_not_archived(thread_id)
            .await
    }

    /// What archiving the chat would stop.
    pub async fn thread_archive_effect(&self, thread_id: &str) -> Result<ArchiveEffect> {
        let launcher = self.of(thread_id).await;
        launcher.state.ensure_chat(thread_id).await?;
        effect(launcher, &[thread_id.to_owned()]).await
    }

    /// What archiving the project would stop in its chats.
    pub async fn project_archive_effect(&self, id: &str) -> Result<ArchiveEffect> {
        let launcher = &self.launcher;
        project::find(&launcher.state, id).await?;
        effect(launcher, &launcher.state.project_chats(id).await?).await
    }
}

/// The turns, teams and jobs that run in `chats` and under them.
async fn effect(launcher: &Launcher, chats: &[String]) -> Result<ArchiveEffect> {
    let state = &launcher.state;
    let mut found = ArchiveEffect::default();
    let mut threads = Vec::new();
    for chat in chats {
        if let Some(run) = state.team_run(chat).await?
            && run.status == TeamStatus::Running
        {
            found.teams += 1;
        }
        threads.push(chat.clone());
        threads.extend(state.descendant_threads(chat).await?);
    }
    for thread in &threads {
        // Only a turn a runner of this process works on: one a stopped core left
        // marked running stops nothing when its chat is archived.
        let live = launcher.mailboxes.get(thread).await;
        if live.is_some_and(|mailbox| mailbox.is_live())
            && let Some(turn) = state.last_turn(thread).await?
            && turn.status == TurnStatus::Running
        {
            found.turns += 1;
        }
    }
    let jobs = launcher.jobs.count_owned(&threads).await;
    found.jobs = u32::try_from(jobs).unwrap_or(u32::MAX);
    Ok(found)
}

/// Stops what runs in `chats` (see `stop_work`), then clears what waits for any of them
/// (`State::park_pending`): the stopped jobs' and agents' last words would start a turn
/// the moment the chat is back. The chats are marked archived already, so nothing new
/// starts meanwhile.
async fn stop_chats(launcher: &Launcher, chats: &[String]) -> Result<()> {
    let threads = stop_work(launcher, chats).await?;
    let kept = launcher.state.park_pending(&threads).await?;
    if kept > 0 {
        tracing::info!("{kept} message(s) the user queued are kept unsent in archived chats");
    }
    Ok(())
}

/// Ends the chats' teams at once, cancels the turns of the chats and their agents, and
/// stops their jobs. Answers with the chats and every thread under them.
async fn stop_work(launcher: &Launcher, chats: &[String]) -> Result<Vec<String>> {
    let state = &launcher.state;
    let mut threads = Vec::new();
    for chat in chats {
        match launcher.team_cancel(chat).await {
            Ok(_) | Err(TeamError::NoTeam | TeamError::Ended(_)) => {}
            Err(error) => warn!("thread {chat}: cannot stop its team: {error}"),
        }
        threads.push(chat.clone());
        threads.extend(state.descendant_threads(chat).await?);
    }
    for thread in &threads {
        if let Some(mailbox) = launcher.mailboxes.get(thread).await {
            mailbox.send(Input::Cancel);
        }
    }
    launcher.jobs.stop_owned(&threads).await;
    Ok(threads)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use crate::{
        init::paths::Paths,
        runtime::{Runtime, jobs::Launch},
        testing::temp_dir,
        tools::console::process::CommandEnv,
    };

    async fn runtime(name: &str) -> Runtime {
        let root = temp_dir(name);
        let paths = Paths::new(root.join("config"), root.join("work"));
        Runtime::start(paths, Some(root.join("state.db")))
            .await
            .unwrap()
    }

    /// A job of the chat and one of its agent run when the chat is archived: both stop,
    /// the user is told beforehand what stops, and neither leaves a row that would start
    /// a turn in the agent now or in the chat once it is back.
    #[tokio::test]
    async fn a_running_job_stops_and_leaves_nothing_that_fires_on_restore() {
        let runtime = runtime("archive_jobs").await;
        let state = runtime.state();
        state.create_thread("chat", "test").await.unwrap();
        state
            .create_agent_thread("agent", "chat", "general", "agent")
            .await
            .unwrap();
        let env = CommandEnv::default();
        let jobs = &runtime.launcher.jobs;
        for owner in ["chat", "agent"] {
            let launch = Launch {
                cwd: Path::new("."),
                confinement: None,
                env: &env,
            };
            jobs.start(owner, "Wait", "sleep 30", launch, 60, None)
                .await
                .unwrap();
        }
        // What the user queued and no turn took in is not lost with the rest.
        state
            .add_user_pending("chat", "and then this")
            .await
            .unwrap();
        let effect = runtime.thread_archive_effect("chat").await.unwrap();
        assert_eq!((effect.turns, effect.teams, effect.jobs), (0, 0, 2));

        assert!(runtime.archive_thread("chat").await.unwrap());
        runtime.stop_archived(&["chat".to_owned()]).await.unwrap();

        let chat = ["chat".to_owned(), "agent".to_owned()];
        assert_eq!(jobs.count_owned(&chat).await, 0);
        for thread in ["chat", "agent"] {
            assert!(!state.has_pending(thread).await.unwrap(), "{thread}");
            let job = &state.jobs(thread).await.unwrap()[0];
            assert_eq!(job.status, "cancelled", "{thread}");
        }
        // No agent was started on the stopped job's words.
        assert!(runtime.launcher.mailboxes.get("agent").await.is_none());
        assert!(state.last_turn("agent").await.unwrap().is_none());
        let unsent = state.local_unsent("chat").await.unwrap();
        assert_eq!(unsent.len(), 1);
        assert_eq!(unsent[0].content, "and then this");

        // Back, nothing waits: opening the chat starts no turn by itself.
        assert!(runtime.unarchive_thread("chat").await.unwrap());
        assert!(state.threads_with_pending().await.unwrap().is_empty());
        assert!(!runtime.thread_archived("chat").await.unwrap());
    }

    /// A chat being deleted ends its jobs and its agent's at once, before its records go,
    /// and its agent's thread is named for the caller to close.
    #[tokio::test]
    async fn a_deleted_chat_stops_every_job_under_it() {
        let runtime = runtime("delete_jobs").await;
        let state = runtime.state();
        state.create_thread("chat", "test").await.unwrap();
        state
            .create_agent_thread("agent", "chat", "general", "agent")
            .await
            .unwrap();
        let env = CommandEnv::default();
        let jobs = &runtime.launcher.jobs;
        for owner in ["chat", "agent"] {
            let launch = Launch {
                cwd: Path::new("."),
                confinement: None,
                env: &env,
            };
            jobs.start(owner, "Wait", "sleep 30", launch, 60, None)
                .await
                .unwrap();
        }
        let started = std::time::Instant::now();
        let mut threads = runtime.stop_deleted("chat").await.unwrap();
        threads.sort();
        assert_eq!(threads, ["agent", "chat"]);
        assert_eq!(jobs.count_owned(&threads).await, 0);
        assert!(started.elapsed() < std::time::Duration::from_secs(3));
        state.delete_thread("chat").await.unwrap();
        assert!(state.load_thread("agent").await.unwrap().is_none());
    }

    /// An agent's thread is never archived alone, and asking stops nothing of it.
    #[tokio::test]
    async fn an_agent_thread_is_refused_before_anything_stops() {
        let runtime = runtime("archive_agent").await;
        let state = runtime.state();
        state.create_thread("chat", "test").await.unwrap();
        state
            .create_agent_thread("agent", "chat", "general", "agent")
            .await
            .unwrap();
        let env = CommandEnv::default();
        let launch = Launch {
            cwd: Path::new("."),
            confinement: None,
            env: &env,
        };
        let jobs = &runtime.launcher.jobs;
        jobs.start("agent", "Wait", "sleep 30", launch, 60, None)
            .await
            .unwrap();
        assert!(runtime.archive_thread("agent").await.is_err());
        assert_eq!(jobs.count_owned(&["agent".to_owned()]).await, 1);
        assert!(!runtime.thread_archived("chat").await.unwrap());
        jobs.shutdown().await;
    }

    #[tokio::test]
    async fn a_temporary_chat_is_not_archived() {
        let runtime = runtime("archive_temporary").await;
        let cwd = temp_dir("archive_temporary_cwd");
        std::fs::create_dir_all(&cwd).unwrap();
        let handle = runtime.new_temporary_thread("test", &cwd).await.unwrap();
        let refused = runtime.archive_thread(&handle.thread_id).await.unwrap_err();
        assert!(refused.to_string().contains("temporary"), "{refused:#}");
        // Still listed, as before.
        let listed = runtime.list_threads().await.unwrap();
        assert!(listed.iter().any(|thread| thread.id == handle.thread_id));
    }
}
