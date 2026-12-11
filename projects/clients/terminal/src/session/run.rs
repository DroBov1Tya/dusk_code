//! The loop that joins the screen and the core: keys, thread events and the spinner's
//! clock go in, the app changes, the screen is drawn again. A new thread is created only
//! when its first message is sent, so an opened and closed client leaves nothing behind.

use std::{
    env,
    future::Future,
    path::PathBuf,
    pin::Pin,
    time::{Duration, Instant},
};

use anyhow::Result;
use crossterm::event::{Event, EventStream, MouseEventKind};
use dusk_core::{app::ArtifactStore, client::Client};
use dusk_protocol::client::Event as CoreEvent;
use futures::StreamExt;
use ratatui::DefaultTerminal;

use super::{
    actions::{Flow, apply, set_update_note},
    answers::{
        jobs_wanted, refresh_changes, refresh_jobs, refresh_overview, refresh_system, system_open,
    },
    tabs::{self, Held},
    thread::{OpenThread, close, send, show_skill_changes},
};
use crate::{
    app::{Action, App, ChatAction, PRESS, Panel, SettingCategory, Tone, archive::ArchiveAction},
    screensaver, ui,
};

pub const THREAD_SOURCE: &str = "tui";
pub const FRAME: Duration = Duration::from_millis(80);
/// How often the git line is read again; edits made outside show within it.
pub const GIT_PERIOD: Duration = Duration::from_secs(5);
/// How often the process's memory is written to the log, to see a slow growth.
pub const MEMORY_LOG_PERIOD: Duration = Duration::from_secs(10 * 60);
/// How often the system tab reads its numbers again.
pub const SYSTEM_PERIOD: Duration = Duration::from_secs(2);
/// How often the jobs are read again while one runs or their window is open.
pub const JOBS_PERIOD: Duration = Duration::from_secs(1);
/// The plan, the team and the open Overview are read at most this often.
pub const OVERVIEW_PERIOD: Duration = Duration::from_secs(1);
pub const MAX_EVENTS_PER_FRAME: usize = 512;

pub struct InstallingUpdate {
    pub tag: String,
    pub result: Pin<Box<dyn Future<Output = Result<dusk_protocol::release::Installed>> + Send>>,
}

pub async fn run(
    client: &mut Client,
    mut terminal: DefaultTerminal,
    thread: Option<String>,
    tabs_file: PathBuf,
    compact: bool,
) -> Result<()> {
    let status = client.status.borrow_and_update().clone();
    let mut app = App::new(status.clone());
    app.compact = compact;
    app.transcript
        .set_artifact_store(ArtifactStore::new(status.artifacts_dir.clone()));
    let mut open = None;
    let mut held = Held::new();
    let mut seen = super::thread::Seen::default();
    let mut saved_tabs = super::tabs::SavedTabs::new(tabs_file.clone());
    tabs::restore(client, &mut app, &mut open, &mut held, saved_tabs.read()).await;
    super::schedules::away(client, &mut app, tabs_file.with_file_name("schedules-seen")).await;
    if let Some(thread_id) = thread {
        tabs::open_asked(client, &mut app, &mut open, &mut held, thread_id).await?;
    }
    // Shipped files follow the build; a local edit to one is replaced, so say which.
    let updated = &status.updated_builtin;
    if !updated.is_empty() {
        let mut names = updated
            .iter()
            .take(5)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");
        if updated.len() > 5 {
            names.push_str(&format!(" and {} more", updated.len() - 5));
        }
        app.transcript.notice(
            format!(
                "shipped files brought to this version: {names}. Your own agents and \
                 skills belong beside them under another name"
            ),
            Tone::Info,
        );
    }
    // What this start of the core has to say once.
    for notice in &status.notices {
        app.transcript.notice(notice.clone(), Tone::Info);
    }
    let mut greeting = super::welcome::Greeting::start(client, &mut app).await;
    let mut runs_ended = super::runs::start(client);
    let mut keys = EventStream::new();
    // An event read while a resize settled, handled on the next turn of the loop.
    let mut held_event: Option<Event> = None;
    let mut clock = tokio::time::interval(FRAME);
    // The clock sleeps while idle; missed frames must not play back in a burst.
    clock.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let mut git_clock = tokio::time::interval(GIT_PERIOD);
    let mut system_clock = tokio::time::interval(SYSTEM_PERIOD);
    let mut jobs_clock = tokio::time::interval(JOBS_PERIOD);
    let mut memory_clock = tokio::time::interval_at(
        tokio::time::Instant::now() + MEMORY_LOG_PERIOD,
        MEMORY_LOG_PERIOD,
    );
    let cwd = env::current_dir()?;
    let mut shown_title = String::new();
    let mut terminal_status = crate::host::terminal::TerminalStatus::new();
    let title_turns = !crate::host::terminal::embedded();
    let mut known_model = status.model.clone();
    let mut known_sign_ins = sign_ins(&status);
    let mut update: Option<InstallingUpdate> = None;
    let mut idle_since = Instant::now();
    loop {
        let status = client.status.borrow_and_update().clone();
        if update.is_some()
            && let Some(Panel::Update { progress, .. }) = &mut app.panel
        {
            *progress = status.install;
        }
        if let Some(name) = &status.model {
            // A saved model is not proof the provider answers, but one the core picked
            // after start was found over the network. No thread may exist yet to say so.
            if known_model.as_ref() != Some(name) {
                app.provider_available = true;
                known_model = Some(name.clone());
            }
            app.model = name.clone();
            app.limit = status.input_limit;
        }
        // The open chat answers on its own model; the status names the one new chats
        // start with.
        app.effort = status.effort;
        if let Some(own) = &app.own_model {
            app.model = own.name.clone();
            app.limit = own.limit;
            app.effort = own.effort;
        }
        // A sign-in ends in the browser; say here how it went.
        let now_sign_ins = sign_ins(&status);
        for (title, sign_in) in &now_sign_ins {
            let before = known_sign_ins.iter().find(|(known, _)| known == title);
            // A kind that just came is not a sign-in that just ended.
            if before.is_none_or(|(_, known)| known == sign_in) {
                continue;
            }
            use dusk_protocol::client::SignIn;
            match sign_in {
                SignIn::SignedIn { account } => {
                    let who = match account.is_empty() {
                        true => String::new(),
                        false => format!(" as {account}"),
                    };
                    app.transcript.notice(
                        format!("Signed in with {title}{who}; /model lists its models"),
                        Tone::Success,
                    )
                }
                SignIn::Failed(error) => app
                    .transcript
                    .notice(format!("Sign-in with {title} failed: {error}"), Tone::Error),
                SignIn::SignedOut | SignIn::Waiting => {}
            }
        }
        known_sign_ins = now_sign_ins;
        app.mode = status.mode.clone();
        if let Some(Panel::Settings(view)) = &mut app.panel {
            view.selected_model = status.model.clone();
            view.context_policy = status.context_policy;
            view.effective_limit = status.input_limit;
            // What new chats start with, not the open chat's own.
            view.effort = status.effort;
            view.approvals = status.approvals;
            view.idle_screen_minutes = status.idle_screen_minutes;
            view.theme = status.theme.clone();
            view.notifications = status.notifications;
            view.sound_notifications = status.sound_notifications;
            view.hide_keys = status.hide_keys;
        }
        let mcp_starting = status.mcp_starting;
        app.mcp = status.mcp.clone();
        if matches!(app.panel, Some(Panel::Plugins { .. })) {
            app.plugins = status
                .plugins
                .iter()
                .filter(|plugin| plugin.supports(dusk_protocol::plugin::Client::Tui))
                .cloned()
                .map(|plugin| crate::app::PluginRow {
                    label: plugin.label().to_owned(),
                    name: plugin.name,
                    version: plugin.version,
                    duskcode_version: plugin.duskcode_version,
                    description: plugin.description,
                    enabled: plugin.enabled,
                    parts: plugin.parts,
                    note: plugin.problem,
                    secrets: plugin.secrets,
                    fields: plugin
                        .fields
                        .into_iter()
                        .map(|field| (field.key, field.value))
                        .collect(),
                })
                .collect();
        }
        // Servers start in the background; the settings show them as they settle.
        if let Some(Panel::Settings(view)) = &mut app.panel
            && view.category == Some(SettingCategory::Mcp)
            && let Ok(servers) = client.catalog().mcp_servers().await
        {
            view.mcp = servers;
            if let Some(editor) = &mut view.editor {
                editor.update_mcp(&view.mcp);
            }
        }
        app.status = status;
        // /undo changed the history: it is read again, and the message goes back to the box.
        if let Some(text) = app.undone.take()
            && let Some(thread_id) = app.thread_id.clone()
        {
            match client.threads().messages(&thread_id).await {
                Ok(history) => {
                    let (title, goal) = (app.title.take(), app.goal.take());
                    let (tasks, tokens) = (std::mem::take(&mut app.tasks), app.tokens);
                    app.open(Some(thread_id.clone()), title, &history);
                    show_skill_changes(client, &mut app, &thread_id).await;
                    (app.goal, app.tasks, app.tokens) = (goal, tasks, tokens);
                    app.input.set(text);
                    app.flash = Some("went back; the message is in the box".into());
                }
                Err(error) => app.error(format!("cannot read the thread again: {error:#}")),
            }
        }
        // A fork summary opens its new thread; this one stays as it was.
        if let Some(summary) = app.forked.take() {
            close(client, open.take()).await;
            // /projects may have moved the session to another folder.
            let here = env::current_dir().unwrap_or_else(|_| cwd.clone());
            match client.threads().fork(&summary, here).await {
                Ok(thread_id) => {
                    app.open(Some(thread_id.clone()), None, &[]);
                    app.transcript.notice(
                        "forked: this thread goes on from a summary of the last one",
                        Tone::Info,
                    );
                    app.transcript.add_summary(&summary);
                    open = Some(OpenThread::new(thread_id));
                }
                Err(error) => app.error(format!("cannot fork: {error:#}")),
            }
        }
        // What waited for the turn goes once the agent is free.
        if !app.is_busy()
            && let Some(text) = app.release_queue()
        {
            send(client, &mut app, &mut open, text, false).await;
        }
        greeting.resume(&mut app);
        tabs::tend(client, &mut app, &mut held).await;
        saved_tabs.keep(app.saved_tabs());
        seen.mark(client, app.thread_id.as_deref()).await;
        let working = app.is_busy() || app.agents_at_work() || app.tabs_working();
        terminal_status.update(working);
        // Work is activity too, and so is what waits for the user: the idle screen waits
        // for all of it to stop.
        if working || app.holds_the_screen() || update.is_some() {
            idle_since = Instant::now();
        }
        app.refresh_paths();
        app.update_available = app.status.available_update.clone();
        refresh_system(client, &mut app).await;
        super::actions::load_wanted(client, &mut app).await;
        refresh_jobs(client, &mut app).await;
        refresh_overview(client, &mut app).await;
        refresh_changes(client, &mut app).await;
        if std::mem::take(&mut app.git_stale) {
            git_clock.reset_immediately();
        }
        terminal.draw(|frame| ui::draw(frame, &mut app))?;
        let title = ui::tab_title(&app, title_turns);
        if title != shown_title {
            crate::host::terminal::set_title(&title);
            shown_title = title;
        }
        let idle_after = Duration::from_secs(60 * u64::from(app.status.idle_screen_minutes));
        let action = tokio::select! {
            result = async {
                match &mut update {
                    Some(update) => update.result.as_mut().await,
                    None => std::future::pending().await,
                }
            } => {
                if let Some(update) = update.take() {
                    let success = result.is_ok();
                    let note = match result {
                        Ok(installed) => {
                            let mut lines = installed.lines;
                            lines.extend(installed.left);
                            lines.push(format!("start duskcode again to use {}", update.tag));
                            lines.join("\n")
                        }
                        Err(error) => format!("not updated: {error:#}"),
                    };
                    if let Some(Panel::Update { progress, .. }) = &mut app.panel {
                        *progress = success.then(|| client.status.borrow().install).flatten();
                    }
                    set_update_note(&mut app, note);
                }
                Action::None
            }
            key = async {
                match held_event.take() {
                    Some(event) => Some(Ok(event)),
                    None => keys.next().await,
                }
            } => match key {
                Some(event) => {
                    let event = event?;
                    // A window dragged to a new size sends a storm of sizes: only the
                    // last one is drawn.
                    if matches!(event, Event::Resize(..)) {
                        held_event = settle(&mut keys).await?;
                    }
                    let woke = wakes(&event);
                    if woke {
                        idle_since = Instant::now();
                    }
                    // The touch that ends the idle screen does nothing else.
                    if woke && app.screensaver.take().is_some() {
                        Action::None
                    } else {
                        app.handle(event)
                    }
                }
                None => Action::Quit,
            },
            _ = tokio::time::sleep_until((idle_since + idle_after).into()),
                if app.screensaver.is_none() && idle_after > Duration::ZERO => {
                app.screensaver = screensaver::Playing::random();
                // Without frames built in, look again after another idle spell.
                idle_since = Instant::now();
                Action::None
            }
            // The pressed shade is drawn away once its moment is over.
            _ = tokio::time::sleep(
                app.pressed.as_ref().map_or(PRESS, |pressed| PRESS.saturating_sub(pressed.at.elapsed())),
            ), if app.pressed.is_some() => Action::None,
            _ = tokio::time::sleep(app.screensaver.as_ref().map_or(FRAME, |playing| playing.frame_period())),
                if app.screensaver.is_some() => Action::None,
            Some(event) = client.events.recv() => {
                // Everything that has arrived meanwhile is drawn in one frame, so fast
                // streams do not cost a frame per token.
                let mut event = Some(event);
                let mut archive_changed = false;
                for _ in 0..MAX_EVENTS_PER_FRAME {
                    let Some(next) = event else {
                        break;
                    };
                    seen.hear(&next);
                    archive_changed |= matches!(next, CoreEvent::ArchiveChanged { .. });
                    tabs::route(&mut app, &mut open, &mut held, next);
                    event = client.events.try_recv().ok();
                }
                // Another client put something into the archive or took it out: the
                // chats list on screen, or its archive, is read again.
                match &app.panel {
                    Some(Panel::Threads(list)) if archive_changed => {
                        match list.view.archive.is_some() {
                            true => Action::Chats(ChatAction::Archive(ArchiveAction::Refresh)),
                            false => Action::Chats(ChatAction::List { all: list.view.all }),
                        }
                    }
                    _ => Action::None,
                }
            }
            Some(done) = runs_ended.recv() => {
                super::runs::finish(&mut app, done);
                Action::None
            }
            // The core changed something the screen shows, such as a model it found.
            Ok(()) = client.status.changed() => Action::None,
            // While the core looks for a model, the clock redraws what it finds.
            _ = system_clock.tick(), if system_open(&app) => Action::None,
            // The jobs' clock also wakes an Overview that waits for its second.
            _ = jobs_clock.tick(), if jobs_wanted(&app) || app.overview_stale => Action::None,
            _ = memory_clock.tick() => {
                if let Ok(Some(usage)) = tokio::task::spawn_blocking(dusk_core::app::process_usage).await {
                    tracing::info!(
                        "memory {} MB, {} transcript entries",
                        usage.resident_bytes / (1024 * 1024),
                        app.transcript.entries.len()
                    );
                }
                Action::None
            }
            _ = git_clock.tick() => {
                // A thread on a branch of its own works in its worktree: that is shown;
                // else the shown chat's own folder, else the one duskcode runs in.
                let dir = match (&app.branch, &app.chat_dir) {
                    (Some(own), _) => own.dir.clone(),
                    (None, Some(dir)) => dir.clone(),
                    (None, None) => env::current_dir().unwrap_or_else(|_| cwd.clone()),
                };
                app.git = dusk_core::app::git_summary(&dir).await;
                Action::None
            }
            _ = clock.tick(), if app.is_busy()
                || app.agents_at_work()
                || app.tabs_working()
                || app.task_timers_run()
                || app.status.discovering_model
                || update.is_some()
                || mcp_starting => {
                app.tick();
                Action::None
            }
        };
        let action = tabs::take(client, &mut app, &mut open, &mut held, action).await;
        match apply(
            client,
            &mut app,
            &mut open,
            &mut terminal,
            &mut update,
            action,
        )
        .await?
        {
            Flow::Go => {}
            Flow::Quit => break,
        }
    }
    // The tabs' threads are not closed one by one: a close stops a running turn as the
    // user's stop would. The core's shutdown after this leaves each turn for the next
    // start, which goes on with it or asks, as after a stopped process.
    Ok(())
}

/// How long a resize waits for the next size before the screen is drawn again.
const RESIZE_SETTLE: Duration = Duration::from_millis(12);

/// Reads on while sizes keep coming, each within [`RESIZE_SETTLE`] of the last, so a
/// dragged window is drawn once it rests and not once a size. Answers the first other
/// event read meanwhile, for the loop to handle next.
async fn settle(keys: &mut EventStream) -> Result<Option<Event>> {
    loop {
        match tokio::time::timeout(RESIZE_SETTLE, keys.next()).await {
            Ok(Some(Ok(Event::Resize(..)))) => {}
            Ok(Some(Ok(event))) => return Ok(Some(event)),
            Ok(Some(Err(error))) => return Err(error.into()),
            Ok(None) | Err(_) => return Ok(None),
        }
    }
}

/// A key, a click, a scroll or a paste counts as the user being back; a moving pointer
/// or a resize does not.
pub fn wakes(event: &Event) -> bool {
    match event {
        Event::Key(_) | Event::Paste(_) => true,
        Event::Mouse(mouse) => !matches!(mouse.kind, MouseEventKind::Moved),
        _ => false,
    }
}

/// How the sign-in of each kind plugins bring stands, by the kind's title.
fn sign_ins(
    status: &dusk_protocol::client::Status,
) -> Vec<(String, dusk_protocol::client::SignIn)> {
    status
        .plugin_kinds
        .iter()
        .map(|kind| (kind.spec.title.clone(), kind.sign_in.clone()))
        .collect()
}
