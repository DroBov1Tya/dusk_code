//! A plugin's desktop interface as a client of the core (`docs/plugins.md`, "Interfaces").
//! The desktop app calls `start`; the plugin's program is started confined, says hello on
//! its stdout, is attached with `Scope::interface(needs)` and then speaks the frames of the
//! shared-core socket over its pipes, with the same caps.
//!
//! - `program`: the process: its group, its stderr and how it ended;
//! - `pipe`: the lines of its stdout and stdin as `Frames`, the host lines taken out;
//! - `hello`: the handshake: the version range, the name, the welcome;
//! - `host`: the host lines: cards, pictures and PDFs answered here, the rest handed to
//!   the launcher.

mod hello;
mod host;
mod pipe;
mod program;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use anyhow::{Context, Result};
use dusk_core::client::{Hub, InterfaceSpec};
use dusk_protocol::{client::OwnerKind, plugin::PressContext};
use tokio::{
    process::{ChildStdin, ChildStdout},
    sync::{mpsc, watch},
    task::JoinHandle,
};
use tracing::{debug, info};

pub use host::{HostCall, HostOp};

use self::{
    host::Host,
    pipe::{Pipe, Writer},
    program::Program,
};
use crate::{
    local::handshake::MAX_HELLO,
    stream::{MAX_FRAME, pump},
};

/// The reason an interface is told and its launcher shown when its plugin is switched off
/// or removed while it runs.
const PLUGIN_GONE: &str = "the plugin was switched off or removed";

/// A plugin's interface that said hello and is attached. Dropping it stops the program.
pub struct Running {
    /// The plugin's name.
    pub plugin: String,
    /// The interface's title, for what the launcher shows about it.
    pub title: String,
    host: mpsc::UnboundedReceiver<HostCall>,
    stop: watch::Sender<bool>,
    serving: Option<JoinHandle<Ended>>,
    ended: Option<Ended>,
}

/// What an interface brings its launcher next.
#[derive(Debug)]
pub enum Happened {
    /// A host line only the launcher can answer; answer it with `HostCall::answer`.
    Host(HostCall),
    Ended(Ended),
}

/// How an interface ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ended {
    /// The program exited with status 0 by itself: its user closed the window or quit.
    Exited,
    /// The launcher stopped it.
    Stopped,
    /// Anything else, as one line for the launcher's notice: a failed exit, a signal, a
    /// line that is not a request, a program too slow to read, the plugin switched off.
    Failed(String),
}

/// Starts `plugin`'s interface and attaches it. Fails with one line saying why when the
/// plugin has no interface to start here, its program does not start, or its hello is
/// refused; the launcher then falls back to its own window.
///
/// `owner` is the app that runs the core, told to the program in the welcome.
pub async fn start(hub: &Arc<Hub>, plugin: &str, owner: OwnerKind) -> Result<Running> {
    let spec = hub.plugin_interface(plugin)?;
    let (again, name) = (Arc::clone(hub), plugin.to_owned());
    let spec_now = move || again.plugin_interface(&name);
    attach(hub, spec, owner, Box::new(spec_now)).await
}

/// Starts the window the button `button` of `plugin` opens (`action: {window: [...]}` in
/// its `plugin.yml`) and attaches it as `start` attaches an interface, with no needs:
/// the same wire, the same host lines, beside whatever window the app shows. `context`
/// is what the user was looking at, put into the command's words.
pub async fn start_window(
    hub: &Arc<Hub>,
    plugin: &str,
    button: &str,
    context: PressContext,
    owner: OwnerKind,
) -> Result<Running> {
    let spec = hub.plugin_window(plugin, button, &context)?;
    let (again, name, button) = (Arc::clone(hub), plugin.to_owned(), button.to_owned());
    let spec_now = move || again.plugin_window(&name, &button, &context);
    attach(hub, spec, owner, Box::new(spec_now)).await
}

/// Reads the spec again: an error, or another command, ends what runs.
type SpecNow = Box<dyn Fn() -> Result<InterfaceSpec> + Send + Sync>;

async fn attach(
    hub: &Arc<Hub>,
    spec: InterfaceSpec,
    owner: OwnerKind,
    spec_now: SpecNow,
) -> Result<Running> {
    let plugin = spec.plugin.as_str();
    let (mut program, stdout, stdin) = Program::spawn(&spec)?;
    let (forward, host) = mpsc::unbounded_channel();
    let writer = Writer::new(stdin);
    let host_lines = Host::new(Arc::clone(hub), writer.clone(), forward);
    let mut pipe = Pipe::new(stdout, writer, MAX_HELLO, host_lines);
    let admitted = match hello::admit(hub, &mut pipe, &spec.needs, owner).await {
        Ok(admitted) => admitted,
        Err(error) => {
            // Its pipes close, and it has a moment to read why it was refused and say so
            // in its stderr before its group is killed: killed at once, it never read it.
            drop(pipe);
            program.exited().await;
            return Err(error).with_context(|| format!("the program of {plugin} was not let in"));
        }
    };
    pipe.set_max_line(MAX_FRAME);
    info!(%plugin, client = admitted.id, transport = "interface", "attached");
    let (stop, stopped) = watch::channel(false);
    let serving = tokio::spawn(serve(
        spec_now,
        spec.plugin.clone(),
        spec.command.clone(),
        program,
        pipe,
        admitted,
        stopped,
    ));
    Ok(Running {
        plugin: spec.plugin,
        title: spec.title,
        host,
        stop,
        serving: Some(serving),
        ended: None,
    })
}

impl Running {
    /// The next host line for the launcher, or how the interface ended; after it ended,
    /// the same answer again.
    pub async fn next(&mut self) -> Happened {
        loop {
            if let Some(ended) = &self.ended {
                return Happened::Ended(ended.clone());
            }
            let Some(serving) = &mut self.serving else {
                return Happened::Ended(Ended::Stopped);
            };
            tokio::select! {
                biased;
                Some(call) = self.host.recv() => return Happened::Host(call),
                joined = serving => {
                    self.serving = None;
                    self.ended = Some(joined.unwrap_or_else(|error| {
                        Ended::Failed(format!("serving the interface failed: {error}"))
                    }));
                }
            }
        }
    }

    /// Stops the program and waits until it is gone.
    pub async fn stop(mut self) -> Ended {
        let _ = self.stop.send(true);
        loop {
            // A host line that arrives while stopping is dropped, so answered "unsupported".
            if let Happened::Ended(ended) = self.next().await {
                return ended;
            }
        }
    }
}

/// Carries the attached program until it leaves or is stopped, then sees it gone.
async fn serve(
    spec_now: SpecNow,
    plugin: String,
    command: Vec<String>,
    mut program: Program,
    mut pipe: Pipe<ChildStdout, ChildStdin>,
    admitted: hello::Admitted,
    mut stop: watch::Receiver<bool>,
) -> Ended {
    // Checked as often as a browser's session: the plugin still is here, on, and the same.
    let alive = || spec_now().is_ok_and(|now| now.command == command);
    let hello::Admitted { client, events, .. } = admitted;
    let pumped = pump(&mut pipe, client, events, &mut stop, &alive).await;
    let stopped = *stop.borrow() || stop.has_changed().is_err();
    let closed = pipe.closed().map(str::to_owned);
    let left = pipe.left();
    // Its stdin closes here, which a program takes as the word to exit.
    drop(pipe);
    let exit = match left {
        // It closed its stdout itself: it is exiting, and how it exits is the answer.
        true => program.exited().await,
        false => program.stop().await,
    };
    let ended = if stopped {
        Ended::Stopped
    } else if let Err(error) = pumped {
        Ended::Failed(format!("{error:#}"))
    } else if let Some(reason) = closed {
        Ended::Failed(reason)
    } else {
        match exit {
            Some(status) if status.success() => Ended::Exited,
            Some(status) => Ended::Failed(format!("its program ended with {status}")),
            None => Ended::Failed("its program did not exit".to_owned()),
        }
    };
    debug!(%plugin, ?exit, ?ended, stderr = ?program.last_stderr(), "the interface ended");
    ended
}
