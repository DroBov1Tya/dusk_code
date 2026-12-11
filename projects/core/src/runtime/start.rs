//! The core's runtime: what a client starts once and asks for threads. It owns the
//! database, the live config and the model, checks the config file in the background
//! and gives each active thread its own task.

use super::{
    Launcher, ThreadInput, ThreadOutput,
    model_choice::{Choice, ModelChoice},
};
use crate::platform::Platform;
use crate::runtime::agent::{Input, Mailboxes};
use crate::runtime::jobs::JobManager;
use crate::{
    catalog::agents::Agents, config::live::LiveConfig, init, init::paths::Paths, mcp::McpServers,
    release::watch::UpdateWatch, state::State,
};
use anyhow::Result;
use serde_json::json;
use std::{
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::task::JoinHandle;
use tracing::{info, warn};

/// Hand edits to config.yml are picked up within this time.
const CONFIG_CHECK_PERIOD: Duration = Duration::from_secs(60);

/// How long shutdown waits for stopped subagents to end.
const AGENTS_STOP_WAIT: Duration = Duration::from_secs(5);
/// How long the last usage events may take to reach the plugins that observe them.
const QUIT_FLUSH_WAIT: Duration = Duration::from_secs(5);
/// The sizes of the models providers listed, kept beside the state.
const MODEL_SIZES: &str = "model-sizes.json";

pub struct Runtime {
    pub(super) launcher: Launcher,
    /// Starts the chats that leave nothing behind: its database is in memory and its
    /// folders are under `temporary_root`.
    pub(super) temporary: Launcher,
    pub(super) config_check: JoinHandle<()>,
    pub(super) agents_check: JoinHandle<()>,
    pub(super) plugins: Arc<crate::plugins::Plugins>,
    pub(super) plugins_check: JoinHandle<()>,
    pub(super) platforms: Arc<crate::plugins::Platforms>,
    pub(super) update_check: JoinHandle<()>,
    pub(super) updates: Arc<UpdateWatch>,
    pub(super) model_discovery: Option<JoinHandle<()>>,
    /// The dispatcher's look at the running teams, every 30 s.
    pub(super) team_tick: JoinHandle<()>,
    /// Shipped files the user changed, kept at the start, with the new version beside.
    pub(super) updated_builtin: Vec<String>,
    /// What this start has to tell the user once (`notices`).
    pub(super) notices: Vec<String>,
    /// The latest sounds made by reading aloud, by what was asked, so asking again plays the
    /// same card and the artifact folder does not fill; the oldest goes when it is full.
    pub(super) speech:
        parking_lot::Mutex<std::collections::VecDeque<(String, dusk_protocol::tools::Card)>>,
    /// Speech models installed on this machine, and the servers that run them.
    pub(super) local_voice: Arc<crate::voice::LocalVoice>,
    pub(super) state_db: PathBuf,
    /// How the sign-ins to plugins' kinds of provider stand, by kind: one waits for the
    /// browser, how the last one failed, or who signed in during this run.
    pub(super) sign_ins:
        Arc<parking_lot::Mutex<std::collections::BTreeMap<String, dusk_protocol::client::SignIn>>>,
    // After the launchers, so the folder goes once nothing writes to it.
    pub(super) _temporary_root: super::temporary::TemporaryRoot,
    // Declared last so coordination is released after the other owned runtime fields.
    pub(super) _restore_guard: Option<crate::backup::archive::RestoreGuard>,
}

/// A running thread, as its client sees it.
pub struct ThreadHandle {
    /// What `resume_thread` takes to pick the thread up later.
    pub thread_id: String,
    pub input: ThreadInput,
    pub output: ThreadOutput,
}

impl Runtime {
    /// Sets up missing files, opens the database and the config, and picks the first
    /// saved model without a network request. `state_db` replaces the default database
    /// path. First start and unavailable providers still leave local history accessible.
    pub async fn start(paths: Paths, state_db: Option<PathBuf>) -> Result<Self> {
        let state_db = crate::backup::archive::resolve_state_db(
            &state_db.unwrap_or_else(|| paths.state_db()),
        )?;
        let restore_guard = crate::backup::archive::RestoreGuard::startup(&paths, Some(&state_db))?;
        // A client that shows the restore calls this first; then it is not tried again.
        let version = crate::release::update::VERSION;
        match crate::release::complete::ensure_installed(&|_| {}).await {
            Ok(None) => {}
            Ok(Some(fetched)) => {
                info!("resources for {version} restored from GitHub, {fetched} files")
            }
            Err(error) => warn!("cannot restore the resources for {version}: {error:#}"),
        }
        let initialized = init::initialize(&paths)?;
        let state = Arc::new(State::open(&state_db).await?);
        // A goal outlives the restart; its turns, time and spend count from now.
        state.restore_goals().await?;
        let mailboxes = Arc::new(Mailboxes::default());
        let jobs = JobManager::new(Arc::clone(&state), Arc::clone(&mailboxes), &state_db).await?;
        let config = Arc::new(LiveConfig::load_with(
            paths.config_file(),
            crate::secrets::open(&paths),
        )?);
        super::api::keep_renewed(Arc::clone(&config));
        let choice = match Choice::configured(&config.current()) {
            Ok(choice) => choice,
            Err(error) => {
                warn!("configured provider is unavailable: {error:#}");
                None
            }
        };
        if let Some(choice) = &choice {
            info!("model {}", choice.name());
            // Chats from before each kept its own ran on the saved model: they keep it.
            let effort = config.current().effort();
            if let Err(error) = state.keep_chat_models(&choice.name(), effort).await {
                warn!("cannot keep the chats' models: {error:#}");
            }
        } else {
            info!("no model selected; local history is available");
        }
        let local_voice = Arc::new(crate::voice::LocalVoice::new(
            paths.voice_root(),
            Arc::clone(&config),
        ));
        tokio::spawn({
            let local_voice = Arc::clone(&local_voice);
            async move { local_voice.autostart().await }
        });
        let config_check = tokio::spawn(Arc::clone(&config).watch(CONFIG_CHECK_PERIOD));
        let agents = Agents::new(paths.agents_dir(), Arc::clone(&state));
        if let Err(error) = agents.scan().await {
            warn!("cannot read the agents: {error:#}");
        }
        let agents_check = tokio::spawn(Arc::clone(&agents).watch(CONFIG_CHECK_PERIOD));
        let updates = Arc::new(UpdateWatch::default());
        let update_check = tokio::spawn(Arc::clone(&updates).run(Arc::clone(&config)));
        let mcp = McpServers::start(&config.current(), paths.mcp_tokens_dir());
        let platform = Platform::detect();
        info!("platform: {:?}, screen: {}", platform.os, platform.gui);
        let hooks = Arc::new(crate::plugins::Hooks::default());
        let platforms = Arc::new(crate::plugins::Platforms::default());
        let launcher = Launcher {
            threads: Arc::default(),
            hooks: Arc::clone(&hooks),
            health: Arc::default(),
            skill_watch: Arc::new(crate::catalog::history::Watch::new(Some(
                paths.skills_dir(),
            ))),
            skill_state: Arc::clone(&state),
            state,
            model: Arc::new(choice.map_or_else(ModelChoice::offline, ModelChoice::new)),
            config: Arc::clone(&config),
            paths,
            mailboxes,
            jobs,
            approvals: Arc::default(),
            platform,
            mcp,
            agents,
            team: Arc::default(),
            temporary: false,
            terminals: Arc::new(crate::terminal::Terminals::new(
                crate::terminal::login_shell(),
            )),
        };
        launcher
            .model
            .keep_sizes_in(launcher.paths.records_dir().join(MODEL_SIZES));
        launcher.approvals.set_hooks(Arc::clone(&hooks));
        launcher
            .approvals
            .set_judge(Arc::new(super::arbiter::Arbiter::new(
                Arc::clone(&launcher.state),
                Arc::clone(&launcher.model),
                Arc::clone(&launcher.config),
            )));
        let temporary_root = super::temporary::TemporaryRoot::make()?;
        let temporary = {
            let memory = Arc::new(State::in_memory().await?);
            // Its own approvals: an arbiter keeps what it was asked, and that must stay
            // in memory too. The numbers start far from the others'.
            let approvals = Arc::new(crate::tools::Approvals::starting_at(1 << 40));
            approvals.set_hooks(Arc::clone(&launcher.hooks));
            approvals.set_judge(Arc::new(super::arbiter::Arbiter::new(
                Arc::clone(&memory),
                Arc::clone(&launcher.model),
                Arc::clone(&launcher.config),
            )));
            Launcher {
                jobs: JobManager::new(
                    Arc::clone(&memory),
                    Arc::clone(&launcher.mailboxes),
                    &temporary_root.mark(),
                )
                .await?,
                state: memory,
                paths: launcher.paths.temporary(&temporary_root.path),
                approvals,
                temporary: true,
                ..launcher.clone()
            }
        };
        let team_tick = super::team::ticker(vec![launcher.clone(), temporary.clone()]);
        platforms.attach(launcher.clone());
        // Read before model discovery, so a plugin's provider can be the first that answers.
        let plugins = crate::plugins::Plugins::new(
            launcher.paths.clone(),
            Arc::clone(&config),
            Arc::clone(&launcher.mcp),
            hooks,
            Arc::clone(&platforms),
        );
        // The probe starts a program: asked here off the runtime's threads, so the scan
        // below and later ones find it answered.
        #[cfg(target_os = "linux")]
        let _ = tokio::task::spawn_blocking(crate::platform::netns::available).await;
        plugins.scan();
        tokio::spawn(crate::plugins::Hooks::deliver(Arc::downgrade(
            &launcher.hooks,
        )));
        launcher.hooks.record(
            "app.start",
            json!({ "version": env!("CARGO_PKG_VERSION"), "os": std::env::consts::OS }),
        );
        let notices = super::notices::at_start(&launcher.paths, &config.current());
        let plugins_check = tokio::spawn(Arc::clone(&plugins).watch(CONFIG_CHECK_PERIOD));
        let model_discovery = if !config.current().all_providers().is_empty() {
            let launcher = launcher.clone();
            Some(tokio::spawn(async move {
                if launcher.model.current().is_none() {
                    return pick_if_empty(&launcher).await;
                }
                match refresh_saved(&launcher.model).await {
                    Ok(Some(_)) => launcher.announce_models().await,
                    Ok(None) => {}
                    Err(error) => warn!("model discovery is unavailable: {error:#}"),
                }
            }))
        } else {
            None
        };
        Ok(Self {
            _restore_guard: restore_guard,
            launcher,
            temporary,
            _temporary_root: temporary_root,
            config_check,
            agents_check,
            plugins,
            plugins_check,
            platforms,
            update_check,
            updates,
            model_discovery,
            team_tick,
            updated_builtin: initialized.builtin.updated,
            notices,
            speech: Default::default(),
            local_voice,
            state_db,
            sign_ins: Default::default(),
        })
    }

    pub fn config(&self) -> &Arc<LiveConfig> {
        &self.launcher.config
    }

    /// Lets every chat finish its queue, stops the agents still at work, stops the
    /// config check and closes the database.
    pub async fn shutdown(self) {
        // What was used to the end goes before the plugins' programs stop.
        self.launcher.hooks.record("app.quit", json!({}));
        let _ = tokio::time::timeout(QUIT_FLUSH_WAIT, self.launcher.hooks.flush()).await;
        // A platform would keep its thread open, so it goes before the threads end.
        self.platforms.stop_all();
        self.plugins.ui().stop_all();
        let mut threads = std::mem::take(&mut *self.launcher.threads.lock());
        while threads.join_next().await.is_some() {}
        // No agent starts from here on; those at work are stopped until none is left,
        // since one may have started a moment before the stop.
        let mailboxes = &self.launcher.mailboxes;
        mailboxes.close();
        self.launcher.jobs.shutdown().await;
        self.temporary.jobs.shutdown().await;
        let started = Instant::now();
        while started.elapsed() < AGENTS_STOP_WAIT {
            let live = mailboxes.lock().await;
            if live.is_empty() {
                break;
            }
            // Left for the restart as the chats are, not stopped as if by the user.
            for mailbox in live.values() {
                mailbox.send(Input::Close);
            }
            drop(live);
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        self.config_check.abort();
        self.agents_check.abort();
        self.plugins_check.abort();
        self.update_check.abort();
        self.team_tick.abort();
        if let Some(discovery) = self.model_discovery {
            discovery.abort();
        }
        self.launcher.state.close().await;
        self.temporary.state.close().await;
    }
}

/// Chooses the first model that answers when none is chosen, and tells every chat that
/// had none. A model the user chooses meanwhile is kept: the revision guard drops this
/// pick.
pub(super) async fn pick_if_empty(launcher: &Launcher) {
    let model = &launcher.model;
    let revision = model.revision();
    if model.current().is_some() {
        return;
    }
    match Choice::pick(&launcher.config.current(), None).await {
        Ok(choice) => {
            if model.set_if_empty_at_revision(choice.clone(), &revision) {
                model.fill_empty(&choice);
                launcher.announce_models().await;
            }
        }
        Err(error) => warn!("model discovery is unavailable: {error:#}"),
    }
}

/// Asks the saved model's provider for its sizes. A provider that is down or still
/// waiting for its key at the start is asked again, or the model would stay at the
/// unknown window until it is chosen anew.
async fn refresh_saved(model: &ModelChoice) -> anyhow::Result<Option<Choice>> {
    const TRIES: u32 = 5;
    const PAUSE: std::time::Duration = std::time::Duration::from_secs(20);
    let mut tries = 0;
    loop {
        let Some(saved) = model.current() else {
            return Ok(None);
        };
        tries += 1;
        match saved.refresh().await {
            Ok(metadata) => return Ok(model.refresh_model(&saved, metadata)),
            Err(error) if tries == TRIES => return Err(error),
            Err(_) => tokio::time::sleep(PAUSE).await,
        }
    }
}
