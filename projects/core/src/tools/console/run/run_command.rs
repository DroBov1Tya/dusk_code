//! Runs a shell command in the working directory. The command gets its own process group,
//! so everything it started is killed when it ends or times out. Foreground commands
//! also stop with the turn; background commands belong to the runtime job manager.

use std::{
    path::{Path, PathBuf},
    process::Stdio,
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};

use anyhow::{Context, Result, bail, ensure};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;
use tokio::{process::Command, sync::watch};

use parking_lot::Mutex;

use crate::BoxFuture;
use crate::config::ApprovalPolicy;
use crate::platform;
use crate::tools::tool::printable;
use crate::tools::{
    schema,
    schema::parse_arguments,
    scope::{Place, ToolScope},
    tool::{Tool, ToolContext, ToolKind},
};

use super::super::shape::Shaped;
use super::process::{CommandEnv, Running, exit_line, report};
use super::wrapper::{CommandPolicy, Confined};
use crate::runtime::jobs::Launch;

const DEFAULT_TIMEOUT_SECONDS: u64 = 120;
const MAX_TIMEOUT_SECONDS: u64 = 600;
/// Added while old results are sent as stubs, so a model reads one back instead of
/// running the command again.
const STUB_SENTENCE: &str = " A result shown as `[result N put away ...]` is stored; get it \
    with read_history, run again only if something changed.";

#[derive(Default)]
pub struct RunCommand {
    jobs: Option<crate::runtime::jobs::JobOwner>,
    /// Where the last command ended, so a `cd` carries over to the next call. `None` is
    /// the project folder.
    dir: Mutex<Option<PathBuf>>,
}

impl RunCommand {
    pub fn with_jobs(jobs: crate::runtime::jobs::JobOwner) -> Self {
        Self {
            jobs: Some(jobs),
            ..Self::default()
        }
    }

    /// The folder the next command starts in. One that is gone or outside the tools'
    /// folders gives way to the project folder.
    fn start_dir(&self, scope: &ToolScope) -> PathBuf {
        let kept = self.dir.lock().clone();
        kept.filter(|dir| inside(scope, dir))
            .unwrap_or_else(|| scope.cwd().to_owned())
    }

    /// Keeps where the command ended; says so when that is outside and was not kept.
    fn keep_dir(&self, scope: &ToolScope, ended: Option<PathBuf>) -> Option<String> {
        let ended = ended?;
        if inside(scope, &ended) {
            *self.dir.lock() = (ended != scope.cwd()).then_some(ended);
            return None;
        }
        *self.dir.lock() = None;
        Some(format!(
            "[the shell ended in {}, outside the project; the next command starts in {}]",
            printable(&ended.to_string_lossy()),
            scope.cwd().display()
        ))
    }

    async fn start_job(
        &self,
        name: &str,
        command: &str,
        timeout: u64,
        context: &ToolContext,
    ) -> Result<String> {
        let owner = self
            .jobs
            .as_ref()
            .context("background jobs require a running thread")?;
        if let Some(closed) = crate::runtime::team::closed_checkouts(context).await
            && let Some(why) = closed.refusal(command, &self.start_dir(&context.scope))
        {
            bail!("{why}");
        }
        let id = owner
            .manager
            .start(
                &owner.thread_id,
                name,
                command,
                Launch {
                    cwd: &self.start_dir(&context.scope),
                    confinement: confinement(context).await.as_ref(),
                    env: &CommandEnv::default().secrets(project_env(context).await?),
                },
                timeout,
                context
                    .progress
                    .as_ref()
                    .map(|progress| progress.call_id.as_str()),
            )
            .await?;
        Ok(format!("background job started: job_id={id}"))
    }

    async fn run_here(
        &self,
        command: &str,
        description: Option<&str>,
        timeout: u64,
        context: &ToolContext,
    ) -> Result<crate::tools::ToolResult> {
        let scope = &*context.scope;
        let closed = crate::runtime::team::closed_checkouts(context).await;
        if let Some(why) = closed
            .as_ref()
            .and_then(|closed| closed.refusal(command, &self.start_dir(scope)))
        {
            bail!("{why}");
        }
        let confinement = confinement(context).await;
        // Without a confinement nothing stops a write in the user's checkout: it is
        // looked at before and after, so the write is at least found.
        let strays = match (&closed, &confinement) {
            (Some(closed), None) => closed.watch().await,
            _ => None,
        };
        let marker = scope.workspace().join(format!(
            "{MARKER}{}-{}",
            std::process::id(),
            NEXT_MARKER.fetch_add(1, Ordering::Relaxed)
        ));
        // The trap runs on every exit, `exit` in the command included. It writes only
        // while the file is there, so a command sent to the background leaves none.
        tokio::fs::write(&marker, "")
            .await
            .context("cannot prepare the command")?;
        let script = format!(
            "trap '[ -f \"$DUSK_CWD_FILE\" ] && pwd -P >| \"$DUSK_CWD_FILE\" 2>/dev/null' EXIT\n{command}"
        );
        // The user may send this command to the background while it runs.
        let call_id = context
            .progress
            .as_ref()
            .map(|progress| progress.call_id.clone());
        let handed = match (&self.jobs, &call_id) {
            (Some(owner), Some(call_id)) => {
                Some(owner.manager.foreground(&owner.thread_id, call_id))
            }
            _ => None,
        };
        let watch = super::file_changes::watch(context).await;
        let ran = run(
            &script,
            &self.start_dir(scope),
            &CommandEnv::default()
                .var("DUSK_CWD_FILE", &marker)
                .secrets(project_env(context).await?),
            confinement.as_ref(),
            timeout,
            handed.as_ref().map(|handed| handed.request()),
        )
        .await;
        let ended = tokio::fs::read_to_string(&marker)
            .await
            .ok()
            .filter(|text| !text.trim().is_empty())
            .map(|text| PathBuf::from(text.trim_end_matches('\n')));
        let _ = tokio::fs::remove_file(&marker).await;
        drop(handed);
        let mut result = match ran? {
            Ran::Done(result) => result,
            Ran::Detached(running) => {
                // The job writes from now on where no walk looks.
                super::file_changes::unwatched(context);
                let owner = self
                    .jobs
                    .as_ref()
                    .context("background jobs require a running thread")?;
                // The words the model gave the call name the job, when they fit one.
                let name = description
                    .and_then(|words| dusk_protocol::thread::check_job_name(words).ok())
                    .unwrap_or_default();
                let id = owner
                    .manager
                    .adopt(
                        &owner.thread_id,
                        &name,
                        command,
                        call_id.as_deref(),
                        running,
                        MAX_TIMEOUT_SECONDS,
                    )
                    .await?;
                return Ok(crate::tools::ToolResult::text(format!(
                    "the user moved this command to the background: job_id={id}; its result \
                     joins this agent when it ends"
                )));
            }
        };
        if let Some(watch) = watch {
            watch.record(context, MARKER).await;
        }
        if let Some(strays) = strays
            && let Some(note) = strays.record(context).await
        {
            result.content.push_str(&format!("\n{note}"));
        }
        if let Some(note) = self.keep_dir(scope, ended) {
            result.content.push_str(&format!("\n{note}"));
        }
        Ok(result)
    }
}

static NEXT_MARKER: AtomicU64 = AtomicU64::new(0);
/// The name of the file a command leaves its last folder in starts with this.
const MARKER: &str = ".dusk-cwd-";

fn inside(scope: &ToolScope, dir: &Path) -> bool {
    dir.is_dir()
        && scope
            .locate(&dir.to_string_lossy())
            .is_ok_and(|(_, place)| place == Place::Inside)
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct RunCommandArguments {
    /// Shell command line.
    command: String,
    /// What this command does, in 5-10 words, present tense, such as "Run the protocol
    /// tests" or "Find where sessions are created". Always give it: the person watching
    /// reads it while the command runs.
    description: Option<String>,
    /// With background=true, required: what the job does in 2-6 words, such as "Run the
    /// test suite". The user's list of jobs shows it.
    name: Option<String>,
    /// Kill the command after this many seconds. Defaults to 120.
    #[schemars(range(min = 1, max = MAX_TIMEOUT_SECONDS))]
    timeout_seconds: Option<u64>,
    /// Return immediately and deliver completion to this agent automatically. Defaults to
    /// false.
    #[serde(default)]
    background: bool,
}

/// The arguments and the timeout, checked. A background command's name comes back
/// tidied.
fn parse(arguments: Value) -> Result<(RunCommandArguments, u64)> {
    let mut arguments: RunCommandArguments = parse_arguments(arguments)?;
    ensure!(!arguments.command.trim().is_empty(), "command is empty");
    if arguments.background {
        let name = arguments
            .name
            .as_deref()
            .context("name is required with background=true: say in 2-6 words what the job does")?;
        arguments.name =
            Some(dusk_protocol::thread::check_job_name(name).map_err(anyhow::Error::msg)?);
    }
    let timeout = arguments.timeout_seconds.unwrap_or(DEFAULT_TIMEOUT_SECONDS);
    ensure!(
        (1..=MAX_TIMEOUT_SECONDS).contains(&timeout),
        "timeout_seconds must be between 1 and {MAX_TIMEOUT_SECONDS}"
    );
    Ok((arguments, timeout))
}

impl Tool for RunCommand {
    fn name(&self) -> &'static str {
        "run_command"
    }

    fn kind(&self) -> ToolKind {
        ToolKind::Console
    }

    fn description(&self, context: &ToolContext) -> String {
        let scope = &*context.scope;
        format!(
            "Run a command with sh -c. The first starts in {}; the folder a command ends in \
             carries over to the next, so `cd` once, not in every command. Stdin is empty. \
             Returns the exit code, stdout and stderr; a long stream keeps its first 8 KiB \
             and last 24 KiB. A non-zero exit code is a failed result. Put temporary and \
             downloaded files in {}. Change files with edit_file and write_file when you \
             have them, not with sed or a heredoc; move and delete files here. Do more \
             per call: join commands with `&&` or `;`, and keep output small with `head`, \
             `tail` or `grep`; never dump whole logs or files. Never wait with `sleep`. \
             The project may hold environment variables the user set, such as API tokens: \
             `env` lists them with the values masked; use them as `$NAME` and never print \
             or copy a value.",
            scope.cwd().display(),
            scope.workspace().display()
        ) + if self.jobs.is_some() {
            " Set background=true with a name (2-6 words saying what it does, such as \"Run the test suite\") to start a long command and continue immediately. Returns job_id after spawn; the result joins this agent automatically at a safe boundary, even after this turn ends. Jobs survive turn cancellation; use jobs(action=cancel) to stop one. At most 8 jobs per thread and 64 per runtime; commands are limited to 16 KiB. Incomplete jobs are never restarted after application restart."
        } else {
            ""
        } + if context.config.limits().sends_stubs() {
            STUB_SENTENCE
        } else {
            ""
        }
    }

    fn parameters(&self) -> Value {
        schema::of::<RunCommandArguments>()
    }

    /// Only a command that ended in the foreground has an exit code and output of its own.
    fn shape(&self, arguments: &Value, result: &crate::tools::ToolResult) -> Option<Shaped> {
        result.exit_code?;
        super::super::shape::shape(arguments["command"].as_str()?, &result.content)
    }

    /// Only a command that ended in the foreground and failed has tests to run again.
    fn rerun(&self, arguments: &Value, result: &crate::tools::ToolResult) -> Option<String> {
        result.exit_code.filter(|code| *code != 0)?;
        super::super::rerun::rerun(arguments["command"].as_str()?, &result.content)
    }

    fn call<'a>(&'a self, arguments: Value, context: ToolContext) -> BoxFuture<'a, String> {
        Box::pin(async move { Ok(self.call_result(arguments, context).await?.content) })
    }

    fn call_result<'a>(
        &'a self,
        arguments: Value,
        context: ToolContext,
    ) -> BoxFuture<'a, crate::tools::ToolResult> {
        Box::pin(async move {
            let (arguments, timeout) = parse(arguments)?;
            context.approve_command(&arguments.command).await?;
            platform::login_path::load().await;
            if arguments.background {
                let name = arguments.name.as_deref().unwrap_or_default();
                let started = self
                    .start_job(name, &arguments.command, timeout, &context)
                    .await?;
                return Ok(crate::tools::ToolResult::text(started));
            }
            self.run_here(
                &arguments.command,
                arguments.description.as_deref(),
                timeout,
                &context,
            )
            .await
        })
    }
}

/// How a foreground command ended: done, or handed on while it ran.
enum Ran {
    Done(crate::tools::ToolResult),
    Detached(Running),
}

async fn run(
    script: &str,
    dir: &Path,
    env: &CommandEnv,
    confinement: Option<&Confined>,
    timeout_seconds: u64,
    detach: Option<watch::Receiver<bool>>,
) -> Result<Ran> {
    let mut running = Running::start(script, dir, confinement, env)?;
    let detached = async {
        let Some(mut detach) = detach else {
            return std::future::pending().await;
        };
        // A gone sender is no request.
        if detach.wait_for(|detach| *detach).await.is_err() {
            std::future::pending::<()>().await;
        }
    };
    let status = tokio::select! {
        status = running.child.wait() => status.context("cannot wait for the command")?,
        // Dropping the command kills its group.
        () = tokio::time::sleep(Duration::from_secs(timeout_seconds)) => {
            bail!("command timed out after {timeout_seconds} seconds and was killed")
        }
        () = detached => return Ok(Ran::Detached(running)),
    };
    let (stdout, stderr, failure) = running.collect().await;
    let output = report(
        exit_line(status.code()),
        &stdout,
        &stderr,
        failure.as_deref(),
    );
    Ok(Ran::Done(crate::tools::ToolResult {
        content: output,
        is_error: !status.success(),
        exit_code: status.code(),
        artifacts: Vec::new(),
    }))
}

/// Most a command the user runs from the client may be, as for background jobs.
const MAX_USER_COMMAND_BYTES: usize = 16 * 1024;

/// Runs a command the user confirmed in the client, confined as the thread's tools are.
/// Its yes was the approval, so nothing is asked again.
pub async fn run_for_user(command: &str, context: &ToolContext) -> Result<String> {
    ensure!(!command.trim().is_empty(), "command is empty");
    ensure!(
        command.len() <= MAX_USER_COMMAND_BYTES,
        "command is longer than {MAX_USER_COMMAND_BYTES} bytes"
    );
    Ok(run_check(command, context, DEFAULT_TIMEOUT_SECONDS)
        .await?
        .content)
}

/// Runs a command nobody's tool call started, such as a task's gate, in the folder of
/// `context` and confined as that thread's own commands are. The caller has had it
/// approved. Answers its exit code and capped output; an error when it could not start
/// or ran out of time.
pub async fn run_check(
    command: &str,
    context: &ToolContext,
    timeout_seconds: u64,
) -> Result<crate::tools::ToolResult> {
    run_check_under(command, context, timeout_seconds, None).await
}

/// `run_check` under `guard` when the thread's own mode confines nothing: a team's gate,
/// which runs for the lead's thread and is kept where the task's member is kept.
pub async fn run_check_under(
    command: &str,
    context: &ToolContext,
    timeout_seconds: u64,
    guard: Option<CommandPolicy>,
) -> Result<crate::tools::ToolResult> {
    platform::login_path::load().await;
    let policy = policy(context).await.or(guard);
    let confinement = Confined::new(context.config.command_wrapper(), policy);
    let scope = &*context.scope;
    let ran = run(
        command,
        scope.cwd(),
        &CommandEnv::default().secrets(project_env(context).await?),
        confinement.as_ref(),
        timeout_seconds,
        None,
    )
    .await?;
    match ran {
        Ran::Done(result) => Ok(result),
        Ran::Detached(_) => bail!("a command nobody watches is never handed on"),
    }
}

/// The variables the user set for the project the command runs in. The project is the
/// scope's folder, not the folder a `cd` moved the shell to.
async fn project_env(context: &ToolContext) -> Result<Vec<(String, String)>> {
    let Some(state) = &context.state else {
        return Ok(Vec::new());
    };
    let Some(dir) = context.scope.project_dir().to_str() else {
        return Ok(Vec::new());
    };
    state.project_env_for_dir(dir).await
}

/// How the command is confined, when a plugin wraps commands (`wrapper`).
pub async fn confinement(context: &ToolContext) -> Option<Confined> {
    Confined::new(context.config.command_wrapper(), policy(context).await)
}

/// What the scope asks of a command: in sandbox mode to write only in the folders the
/// thread works in; in any other mode a team's member in a worktree of its own is kept
/// from writing in the user's checkout and the other tasks' worktrees, where a wrapper
/// can do that.
async fn policy(context: &ToolContext) -> Option<CommandPolicy> {
    let scope = &*context.scope;
    if context.approvals_policy().await != ApprovalPolicy::Sandbox {
        let closed = crate::runtime::team::closed_checkouts(context).await?;
        return closed.guard(scope);
    }
    let mut policy = CommandPolicy::around(scope.cwd(), scope.workspace(), scope.protected());
    // In a worktree a commit writes objects and refs in the repository's shared data.
    policy.writable.extend(scope.git_writable().iter().cloned());
    Some(policy)
}

/// The command ready to start, with the user's shell PATH when it was read.
pub(super) fn shell_command(
    command: &str,
    cwd: &Path,
    confinement: Option<&Confined>,
) -> Result<Command> {
    let mut shell = match confinement {
        Some(confined) => confined.shell(command)?,
        None => platform::shell(command),
    };
    if let Some(path) = platform::login_path::get() {
        shell.env("PATH", path);
    }
    shell
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .kill_on_drop(true);
    Ok(shell)
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use std::fs;

    use super::*;
    use crate::testing::{temp_dir, tool_context, tool_context_with};

    /// A background command must say what it does; a foreground one need not.
    #[test]
    fn a_background_command_needs_a_short_name() {
        let parsed = |arguments| parse(arguments).map(|(arguments, _)| arguments.name);
        assert!(parsed(json!({"command": "make", "background": true})).is_err());
        assert!(parsed(json!({"command": "make", "background": true, "name": " "})).is_err());
        let long = "a b c d e f g h i j";
        assert!(parsed(json!({"command": "make", "background": true, "name": long})).is_err());
        let named = parsed(json!({"command": "make", "background": true, "name": " Build  it "}));
        assert_eq!(named.unwrap().as_deref(), Some("Build it"));
        assert_eq!(parsed(json!({"command": "make"})).unwrap(), None);
    }

    /// The description with stubs off is the one every cached prompt already holds.
    #[test]
    fn the_description_gains_the_stub_sentence_only_with_the_switch_on() {
        let scope = scope("shell-description");
        let tool = RunCommand::default();
        let off = tool.description(&tool_context_with(
            &scope,
            "limits:\n  stub_results: false\n",
        ));
        let before = format!(
            "Run a command with sh -c. The first starts in {}; the folder a command ends in \
             carries over to the next, so `cd` once, not in every command. Stdin is empty. \
             Returns the exit code, stdout and stderr; a long stream keeps its first 8 KiB \
             and last 24 KiB. A non-zero exit code is a failed result. Put temporary and \
             downloaded files in {}. Change files with edit_file and write_file when you \
             have them, not with sed or a heredoc; move and delete files here. Do more \
             per call: join commands with `&&` or `;`, and keep output small with `head`, \
             `tail` or `grep`; never dump whole logs or files. Never wait with `sleep`. \
             The project may hold environment variables the user set, such as API tokens: \
             `env` lists them with the values masked; use them as `$NAME` and never print \
             or copy a value.",
            scope.cwd().display(),
            scope.workspace().display()
        );
        assert_eq!(off, before);
        let on = tool_context_with(&scope, "limits:\n  stub_results: true\n");
        assert_eq!(
            tool.description(&on),
            format!(
                "{before} A result shown as `[result N put away ...]` is stored; get it with \
                 read_history, run again only if something changed."
            )
        );
    }

    fn scope(name: &str) -> ToolScope {
        let root = temp_dir(name);
        let (cwd, workspace) = (root.join("cwd"), root.join("workspace"));
        fs::create_dir_all(&cwd).unwrap();
        fs::create_dir_all(&workspace).unwrap();
        ToolScope::new(&cwd, &workspace).unwrap()
    }

    async fn run_tool(scope: &ToolScope, arguments: Value) -> Result<String> {
        RunCommand::default()
            .call(arguments, tool_context(scope))
            .await
    }

    /// A `cd` carries to the next call inside the project; one out of it does not.
    #[tokio::test]
    async fn the_folder_carries_over_only_inside_the_project() {
        let scope = scope("shell-folder");
        fs::create_dir_all(scope.cwd().join("sub")).unwrap();
        let tool = RunCommand::default();
        let run = |command: &str| tool.call(json!({ "command": command }), tool_context(&scope));
        run("cd sub").await.unwrap();
        let here = run("pwd -P").await.unwrap();
        assert!(here.contains(&*scope.cwd().join("sub").to_string_lossy()));
        let left = run("cd /").await.unwrap();
        assert!(left.contains("outside the project"));
        let back = run("pwd -P").await.unwrap();
        assert!(back.contains(&*scope.cwd().to_string_lossy()));
        assert!(!back.contains("/sub"));
        assert_eq!(
            fs::read_dir(scope.workspace()).unwrap().count(),
            0,
            "no marker left"
        );
    }

    #[tokio::test]
    async fn foreground_exit_is_typed_even_if_output_claims_success() {
        let scope = scope("shell-typed-exit");
        let result = RunCommand::default()
            .call_result(
                json!({"command":"echo success; exit 7"}),
                tool_context(&scope),
            )
            .await
            .unwrap();
        assert_eq!(result.exit_code, Some(7));
        assert!(result.is_error);
        let result = RunCommand::default()
            .call_result(json!({"command":"exit 0"}), tool_context(&scope))
            .await
            .unwrap();
        assert_eq!(result.exit_code, Some(0));
        assert!(!result.is_error);
    }

    #[tokio::test]
    async fn kills_on_timeout() {
        let scope = scope("shell_timeout");
        let started = std::time::Instant::now();
        let arguments = json!({ "command": "sleep 5", "timeout_seconds": 1 });
        let error = run_tool(&scope, arguments).await.unwrap_err();
        assert!(error.to_string().contains("timed out"), "{error}");
        assert!(started.elapsed() < Duration::from_secs(4));
    }

    /// Sent to the background mid-run, the command is handed on alive and its output
    /// keeps what came before and after.
    #[tokio::test]
    async fn a_command_handed_on_keeps_running() {
        let scope = scope("shell_handed_on");
        let (switch, request) = tokio::sync::watch::channel(false);
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(100)).await;
            switch.send_replace(true);
            // Kept alive until the command was handed on.
            tokio::time::sleep(Duration::from_secs(2)).await;
        });
        let started = std::time::Instant::now();
        let script = "echo before; sleep 0.4; echo after";
        let ran = run(
            script,
            scope.cwd(),
            &CommandEnv::default(),
            None,
            10,
            Some(request),
        )
        .await
        .unwrap();
        let Ran::Detached(mut running) = ran else {
            panic!("the command finished in the foreground");
        };
        assert!(
            started.elapsed() < Duration::from_millis(350),
            "handed on at once"
        );
        running.child.wait().await.unwrap();
        let (stdout, _, failure) = running.collect().await;
        assert_eq!(failure, None);
        assert!(
            stdout.contains("before") && stdout.contains("after"),
            "{stdout}"
        );
    }

    #[tokio::test]
    async fn background_processes_do_not_outlive_the_command() {
        let scope = scope("shell_background");
        let started = std::time::Instant::now();
        let ran = run(
            "sleep 30 & echo started",
            scope.cwd(),
            &CommandEnv::default(),
            None,
            10,
            None,
        )
        .await
        .unwrap();
        let Ran::Done(output) = ran else {
            panic!("nothing asked for the background");
        };
        assert!(output.content.contains("started"));
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "waited for the background job"
        );
    }

    #[tokio::test]
    async fn a_project_variable_reaches_the_command_and_not_its_output() {
        let scope = scope("shell_project_env");
        let secrets = vec![
            ("TOKEN".to_owned(), "s3cret-value".to_owned()),
            ("MODE".to_owned(), "dev".to_owned()),
        ];
        let ran = run(
            "echo \"token=$TOKEN\"; echo \"mode=$MODE\"; echo \"again=$TOKEN\" >&2",
            scope.cwd(),
            &CommandEnv::default().secrets(secrets),
            None,
            10,
            None,
        )
        .await
        .unwrap();
        let Ran::Done(output) = ran else {
            panic!("nothing asked for the background");
        };
        let text = output.content;
        assert!(!text.contains("s3cret-value"), "{text}");
        assert!(
            text.contains("token=***") && text.contains("again=***"),
            "{text}"
        );
        // A short value is used, but not masked: it would blank ordinary words.
        assert!(text.contains("mode=dev"), "{text}");
    }
}
