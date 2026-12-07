//! The process of an interface: started through the plugin's confinement in a process
//! group of its own, its stderr kept for the debug log, and killed with its whole group
//! when it is stopped or dropped, so no helper it started outlives it.

use std::{collections::VecDeque, process::ExitStatus, process::Stdio, sync::Arc, time::Duration};

use anyhow::{Context, Result};
use dusk_core::client::InterfaceSpec;
use nix::{
    sys::signal::{Signal, killpg},
    unistd::Pid,
};
use parking_lot::Mutex;
use tokio::{
    io::AsyncReadExt,
    process::{Child, ChildStderr, ChildStdin, ChildStdout},
};
use tracing::debug;

/// How long a program has to exit once its pipes are closed, before it is killed.
const EXIT_WAIT: Duration = Duration::from_secs(3);

/// How much of a program's stderr reaches the debug log in one run.
const MAX_STDERR_LOGGED: usize = 64 * 1024;

/// The last lines of stderr kept to say with how it ended, and the longest of them.
const LAST_LINES: usize = 20;
const MAX_STDERR_LINE: usize = 400;

pub(super) struct Program {
    child: Child,
    /// Its process group, until it is known to be gone.
    group: Option<Pid>,
    last_stderr: Arc<Mutex<VecDeque<String>>>,
}

impl Program {
    /// Starts the program of `spec`, confined as every program of its plugin.
    pub(super) fn spawn(spec: &InterfaceSpec) -> Result<(Self, ChildStdout, ChildStdin)> {
        let name = spec.command.first().context("no command")?;
        let mut child = spec
            .isolation
            .command(&spec.command)?
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0)
            .kill_on_drop(true)
            .spawn()
            .with_context(|| format!("cannot start {name}"))?;
        let group = child
            .id()
            .and_then(|id| i32::try_from(id).ok())
            .map(Pid::from_raw);
        let stdout = child.stdout.take().context("no stdout")?;
        let stdin = child.stdin.take().context("no stdin")?;
        let last_stderr = Arc::new(Mutex::new(VecDeque::new()));
        if let Some(stderr) = child.stderr.take() {
            tokio::spawn(log_stderr(
                spec.plugin.clone(),
                stderr,
                Arc::clone(&last_stderr),
            ));
        }
        let program = Self {
            child,
            group,
            last_stderr,
        };
        Ok((program, stdout, stdin))
    }

    /// How it exited, given `EXIT_WAIT` to do so; killed after that.
    pub(super) async fn exited(&mut self) -> Option<ExitStatus> {
        let waited = tokio::time::timeout(EXIT_WAIT, self.child.wait()).await;
        let status = match waited {
            Ok(status) => status.ok(),
            Err(_) => None,
        };
        // Whatever it left in its group goes with it.
        self.kill_group();
        match status {
            Some(status) => Some(status),
            None => self.child.wait().await.ok(),
        }
    }

    /// Kills it and its group now, and waits until it is reaped.
    pub(super) async fn stop(&mut self) -> Option<ExitStatus> {
        self.kill_group();
        let _ = self.child.start_kill();
        self.child.wait().await.ok()
    }

    /// The last lines it wrote to stderr.
    pub(super) fn last_stderr(&self) -> Vec<String> {
        self.last_stderr.lock().iter().cloned().collect()
    }

    fn kill_group(&mut self) {
        if let Some(group) = self.group.take() {
            let _ = killpg(group, Signal::SIGKILL);
        }
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        self.kill_group();
    }
}

/// Reads stderr to its end so the program never blocks on it: each line to the debug
/// log until the cap, the last ones kept.
async fn log_stderr(plugin: String, mut stderr: ChildStderr, last: Arc<Mutex<VecDeque<String>>>) {
    let mut logged = 0;
    let mut line = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        let read = match stderr.read(&mut chunk).await {
            Ok(0) | Err(_) => break,
            Ok(read) => read,
        };
        for byte in &chunk[..read] {
            match byte {
                b'\n' => note(&plugin, &mut line, &mut logged, &last),
                // The rest of a line over the cap is dropped.
                _ if line.len() < MAX_STDERR_LINE => line.push(*byte),
                _ => {}
            }
        }
    }
    if !line.is_empty() {
        note(&plugin, &mut line, &mut logged, &last);
    }
}

fn note(plugin: &str, line: &mut Vec<u8>, logged: &mut usize, last: &Mutex<VecDeque<String>>) {
    let text = String::from_utf8_lossy(line).trim_end().to_owned();
    line.clear();
    if text.is_empty() {
        return;
    }
    if *logged < MAX_STDERR_LOGGED {
        *logged += text.len();
        debug!(%plugin, "interface stderr: {text}");
        if *logged >= MAX_STDERR_LOGGED {
            debug!(%plugin, "the rest of the interface's stderr is not logged");
        }
    }
    let mut last = last.lock();
    if last.len() == LAST_LINES {
        last.pop_front();
    }
    last.push_back(text);
}
