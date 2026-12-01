//! Shell blocks the user runs from answers. A command runs as long as it runs, so it is
//! not awaited in the loop: a client of its own, attached to the same core, asks for it
//! on a task, and the output comes back to the loop when it ends. The core knows a run
//! by the client that started it, so the same client stops it.

use std::sync::{Arc, OnceLock};

use dusk_core::client::{Client, Scope};
use dusk_protocol::client::Hello;
use tokio::sync::mpsc;

use crate::app::App;

/// A run that ended: its chat, its number, and its output or what went wrong.
pub struct Done {
    pub thread_id: String,
    pub run: u64,
    pub result: Result<String, String>,
}

struct Runner {
    client: Arc<Client>,
    done: mpsc::UnboundedSender<Done>,
}

static RUNNER: OnceLock<Runner> = OnceLock::new();

/// Attaches the runs' client; the loop reads what ends from the receiver. Without a core
/// in this process there is no runner, and a run says so.
pub fn start(client: &Client) -> mpsc::UnboundedReceiver<Done> {
    let (done, ended) = mpsc::unbounded_channel();
    let Some(hub) = client.hub() else {
        return ended;
    };
    match hub.attach(Hello::new(super::THREAD_SOURCE), Scope::full()) {
        Ok(own) => {
            let runner = Runner {
                client: Arc::new(own),
                done,
            };
            if RUNNER.set(runner).is_err() {
                tracing::warn!("the runs' client was attached already");
            }
            crate::app::allow_runs();
        }
        Err(error) => tracing::warn!("no client for runs: {error:#}"),
    }
    ended
}

/// Runs `command` in the chat's folder as run `run`; its end comes as a `Done`.
pub fn run(thread_id: String, command: String, run: u64) -> Result<(), String> {
    let runner = RUNNER.get().ok_or("commands cannot run from here")?;
    let (client, done) = (Arc::clone(&runner.client), runner.done.clone());
    tokio::spawn(async move {
        let result = client
            .threads()
            .run_command(&thread_id, &command, run)
            .await
            .map_err(|error| format!("{error:#}"));
        let _ = done.send(Done {
            thread_id,
            run,
            result,
        });
    });
    Ok(())
}

/// Stops run `run`; it ends as a `Done` with what stopped it.
pub fn stop(thread_id: String, run: u64) {
    let Some(runner) = RUNNER.get() else {
        return;
    };
    let client = Arc::clone(&runner.client);
    tokio::spawn(async move {
        // It may have ended on its own meanwhile; its row says how.
        if let Err(error) = client.threads().stop_run(&thread_id, run).await {
            tracing::debug!("run {run} was not stopped: {error:#}");
        }
    });
}

/// Shows a run's end in its chat, in whichever tab holds it.
pub fn finish(app: &mut App, done: Done) {
    if app.thread_id.as_deref() == Some(done.thread_id.as_str()) {
        app.transcript.finish_run(done.run, done.result);
    } else if let Some(tab) = app.tab_of(&done.thread_id) {
        app.in_tab(tab, |app| app.transcript.finish_run(done.run, done.result));
    }
}
