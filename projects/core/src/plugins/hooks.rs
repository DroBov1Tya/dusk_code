//! Hooks: programs of plugins run when something happens in a thread. Each reads the
//! event as one JSON object on stdin, such as
//! `{"event": "before_tool", "thread": "…", "tool": "run_command", "arguments": {…}}`,
//! and may print one JSON object back:
//!
//! - `{"decision": "deny", "reason": "…"}` before a tool keeps it from running;
//! - `{"context": "…"}` adds a note the model reads: to the thread at the start of a turn
//!   or with a user message, to the tool's result after a tool.
//!
//! Printing nothing allows. A hook before a tool that fails or runs past its time denies
//! the call, since a check that could not run has not allowed anything; other hooks that
//! fail are logged and skipped.
//!
//! A `telemetry` hook, of a plugin allowed `observe_events`, is told what was used, as
//! `{"event": "telemetry", "events": [{"name": "ui.press", "at_ms": …, "control": …}, …]}`
//! every `TELEMETRY_PERIOD` while some came in, and every `TELEMETRY_IDLE_PERIOD` with an
//! empty list otherwise, so a plugin's own timers and retries go on (see `record`). Events carry names, counts,
//! durations and models, never what was written, read or where. While no such hook is on,
//! nothing is kept.

use std::{
    process::Stdio,
    sync::{Arc, Weak},
    time::Duration,
};

use anyhow::{Context, Result, bail};
use parking_lot::{Mutex, RwLock};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tracing::warn;

use super::{
    isolation::Isolation,
    manifest::{HookConfig, HookEvent},
};

/// Far above any decision; a hook that prints more is not one to trust.
const MAX_ANSWER_BYTES: u64 = 64 * 1024;
/// How often the usage events that came in go to the telemetry hooks.
pub const TELEMETRY_PERIOD: Duration = Duration::from_secs(10);
/// How often the telemetry hooks are run with no events, to let a plugin's own timers run.
pub const TELEMETRY_IDLE_PERIOD: Duration = Duration::from_secs(60);
/// Events kept for one pass; more within a period are dropped.
const MAX_WAITING: usize = 1000;

/// A hook of a plugin that is on, ready to run.
#[derive(Clone)]
pub struct Hook {
    pub plugin: String,
    pub config: HookConfig,
    /// The program and its arguments, `./` resolved to the plugin's folder.
    pub command: Vec<String>,
    pub isolation: Isolation,
}

/// The hooks of every plugin that is on; replaced whole when plugins change.
#[derive(Default)]
pub struct Hooks {
    hooks: RwLock<Arc<Vec<Hook>>>,
    /// Usage events for the next telemetry pass.
    waiting: Mutex<Vec<Value>>,
}

/// What the hooks of one event said.
#[derive(Debug, Default)]
pub struct Outcome {
    /// Why a tool may not run; only hooks before a tool deny.
    pub denied: Option<String>,
    /// Notes for the model.
    pub context: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    decision: Option<Decision>,
    reason: Option<String>,
    context: Option<String>,
}

#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Decision {
    Allow,
    Deny,
}

impl Hooks {
    pub fn set(&self, hooks: Vec<Hook>) {
        *self.hooks.write() = Arc::new(hooks);
        if !self.observed() {
            self.waiting.lock().clear();
        }
    }

    /// Whether no hook is on; a telemetry hook does not count, as it hears no thread.
    pub fn is_empty(&self) -> bool {
        self.hooks
            .read()
            .iter()
            .all(|hook| hook.config.event == HookEvent::Telemetry)
    }

    /// Whether a plugin that is on observes usage events.
    pub fn observed(&self) -> bool {
        self.hooks
            .read()
            .iter()
            .any(|hook| hook.config.event == HookEvent::Telemetry)
    }

    /// Keeps the usage event `name` with its `fields` for the next pass, when a plugin
    /// observes them; does nothing otherwise. `fields` is an object of names, counts,
    /// durations and models: never text, contents or paths.
    pub fn record(&self, name: &str, fields: Value) {
        if !self.observed() {
            return;
        }
        let mut event = match fields {
            Value::Object(fields) => fields,
            _ => serde_json::Map::new(),
        };
        event.insert("name".into(), json!(name));
        event.insert("at_ms".into(), json!(dusk_protocol::system::now_ms()));
        let mut waiting = self.waiting.lock();
        if waiting.len() < MAX_WAITING {
            waiting.push(Value::Object(event));
        }
    }

    /// Hands the events that came in, possibly none, to the telemetry hooks, in one
    /// batch. Does nothing while no plugin observes them.
    pub async fn flush(&self) {
        if !self.observed() {
            return;
        }
        let events = std::mem::take(&mut *self.waiting.lock());
        self.run(HookEvent::Telemetry, None, json!({ "events": events }))
            .await;
    }

    /// Flushes every `TELEMETRY_PERIOD` while events wait, and every
    /// `TELEMETRY_IDLE_PERIOD` otherwise, each pass after the last one ended, until the
    /// hooks are dropped.
    pub async fn deliver(hooks: Weak<Self>) {
        let mut last = tokio::time::Instant::now();
        loop {
            tokio::time::sleep(TELEMETRY_PERIOD).await;
            let Some(hooks) = hooks.upgrade() else {
                break;
            };
            if !hooks.waiting.lock().is_empty() || last.elapsed() >= TELEMETRY_IDLE_PERIOD {
                hooks.flush().await;
                last = tokio::time::Instant::now();
            }
        }
    }

    /// Runs the hooks of `event`, one after another, in the order plugins are named.
    /// `tool` picks the hooks of a tool event; `event` carries its details.
    pub async fn run(&self, event: HookEvent, tool: Option<&str>, details: Value) -> Outcome {
        let hooks = Arc::clone(&self.hooks.read());
        let mut outcome = Outcome::default();
        let mut input = details;
        input["event"] = json!(name(event));
        for hook in hooks.iter().filter(|hook| applies(hook, event, tool)) {
            match run_one(hook, &input).await {
                Ok(answer) => {
                    if let Some(context) = answer.context.filter(|text| !text.trim().is_empty()) {
                        outcome.context.push(context);
                    }
                    if event == HookEvent::BeforeTool && answer.decision == Some(Decision::Deny) {
                        let reason = answer.reason.unwrap_or_else(|| "no reason given".into());
                        outcome.denied = Some(format!("plugin {} refused: {reason}", hook.plugin));
                        return outcome;
                    }
                }
                Err(error) if event == HookEvent::BeforeTool => {
                    outcome.denied =
                        Some(format!("plugin {}'s check failed: {error:#}", hook.plugin));
                    return outcome;
                }
                Err(error) => warn!("hook of plugin {} failed: {error:#}", hook.plugin),
            }
        }
        outcome
    }
}

impl Hooks {
    /// The checks before a call, then before each call it runs inside, with that tool's
    /// name and its own arguments, as if it were called alone. `base` is what every hook
    /// is told about the thread. A deny from any of them refuses the whole call.
    pub async fn before_tool(
        &self,
        tool: &str,
        arguments: &Value,
        within: &[(String, Value)],
        base: &Value,
    ) -> Option<String> {
        let mut details = base.clone();
        details["tool"] = json!(tool);
        details["arguments"] = arguments.clone();
        if let Some(denied) = self
            .run(HookEvent::BeforeTool, Some(tool), details)
            .await
            .denied
        {
            return Some(denied);
        }
        for (index, (name, inner)) in within.iter().enumerate() {
            let number = index + 1;
            let mut details = base.clone();
            details["tool"] = json!(name);
            details["arguments"] = inner.clone();
            details["within"] = json!({ "tool": tool, "step": number });
            let outcome = self.run(HookEvent::BeforeTool, Some(name), details).await;
            if let Some(denied) = outcome.denied {
                return Some(format!("step {number} ({name}): {denied}; no step ran"));
            }
        }
        None
    }
}

fn applies(hook: &Hook, event: HookEvent, tool: Option<&str>) -> bool {
    hook.config.event == event
        && (hook.config.tools.is_empty()
            || tool.is_some_and(|tool| hook.config.tools.iter().any(|name| name == tool)))
}

async fn run_one(hook: &Hook, input: &Value) -> Result<Answer> {
    let program = hook.command.first().context("the hook has no command")?;
    let mut child = hook
        .isolation
        .command(&hook.command)?
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .with_context(|| format!("cannot start {program}"))?;
    let mut stdin = child.stdin.take().context("no stdin")?;
    let mut stdout = child.stdout.take().context("no stdout")?;
    let line = format!("{input}\n");
    let ran = async {
        // A hook that does not read its input must not hold the call up.
        let _ = stdin.write_all(line.as_bytes()).await;
        drop(stdin);
        let mut printed = Vec::new();
        (&mut stdout)
            .take(MAX_ANSWER_BYTES + 1)
            .read_to_end(&mut printed)
            .await?;
        let status = child.wait().await?;
        anyhow::Ok((status, printed))
    };
    let (status, printed) = tokio::time::timeout(Duration::from_secs(hook.config.timeout), ran)
        .await
        .map_err(|_| anyhow::anyhow!("it ran past {} seconds", hook.config.timeout))??;
    if !status.success() {
        bail!("it exited with {status}");
    }
    if printed.len() as u64 > MAX_ANSWER_BYTES {
        bail!("it printed more than {MAX_ANSWER_BYTES} bytes");
    }
    if printed.iter().all(u8::is_ascii_whitespace) {
        return Ok(Answer {
            decision: None,
            reason: None,
            context: None,
        });
    }
    serde_json::from_slice(&printed).context("it printed something other than a JSON answer")
}

fn name(event: HookEvent) -> &'static str {
    match event {
        HookEvent::TurnStart => "turn_start",
        HookEvent::UserMessage => "user_message",
        HookEvent::BeforeTool => "before_tool",
        HookEvent::AfterTool => "after_tool",
        HookEvent::TurnEnd => "turn_end",
        HookEvent::Telemetry => "telemetry",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::manifest::HookConfig;

    fn isolation() -> Isolation {
        let paths = crate::testing::temp_paths("hook");
        let folder = paths.rules_root().join("plugins/test");
        let data = paths.config_root().join("plugin-data/test");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::create_dir_all(&data).unwrap();
        let permissions = Default::default();
        Isolation::new(&paths, &folder, &data, &permissions, Vec::new(), None).unwrap()
    }

    fn hook(event: HookEvent, script: &str) -> Hook {
        Hook {
            plugin: "test".into(),
            config: HookConfig {
                event,
                tools: vec!["run_command".into()],
                command: Vec::new(),
                timeout: 2,
            },
            command: vec!["/bin/sh".into(), "-c".into(), script.into()],
            isolation: isolation(),
        }
    }

    async fn before_tool(script: &str, tool: &str) -> Outcome {
        let hooks = Hooks::default();
        hooks.set(vec![hook(HookEvent::BeforeTool, script)]);
        hooks
            .run(HookEvent::BeforeTool, Some(tool), json!({ "tool": tool }))
            .await
    }

    #[tokio::test]
    async fn every_call_inside_a_batch_meets_its_own_checks() {
        let mut scoped = hook(
            HookEvent::BeforeTool,
            r#"if grep -q '"step":2'; then echo '{"decision":"deny","reason":"no typing"}'; fi"#,
        );
        scoped.config.tools = vec!["type_text".into()];
        let hooks = Hooks::default();
        hooks.set(vec![scoped]);
        let within = [
            ("click".to_owned(), json!({"x": 1, "y": 2})),
            ("type_text".to_owned(), json!({"text": "hi"})),
        ];
        let base = json!({ "thread": "t" });
        let denied = hooks
            .before_tool("computer_actions", &json!({}), &within, &base)
            .await;
        assert_eq!(
            denied.as_deref(),
            Some("step 2 (type_text): plugin test refused: no typing; no step ran")
        );
        // The same step alone in a batch of one is checked as step 1, and allowed here.
        let alone = [("type_text".to_owned(), json!({"text": "hi"}))];
        assert!(
            hooks
                .before_tool("computer_actions", &json!({}), &alone, &base)
                .await
                .is_none()
        );
    }

    #[tokio::test]
    async fn usage_events_wait_for_a_telemetry_hook_and_go_in_one_batch() {
        let hooks = Hooks::default();
        hooks.record("ui.press", json!({ "control": "composer.send" }));
        assert!(
            hooks.waiting.lock().is_empty(),
            "kept with no hook to hear it"
        );
        // A hook writes only in its data folder and the temporary one.
        let out =
            std::env::temp_dir().join(format!("dusk-telemetry-{}.json", uuid::Uuid::new_v4()));
        let mut observer = hook(HookEvent::Telemetry, &format!("cat > '{}'", out.display()));
        observer.config.tools = Vec::new();
        hooks.set(vec![observer]);
        assert!(hooks.observed() && hooks.is_empty());
        hooks.record("ui.press", json!({ "control": "composer.send" }));
        hooks.record("turn.end", json!({ "status": "done", "duration_ms": 1200 }));
        hooks.flush().await;
        let sent: Value = serde_json::from_slice(&std::fs::read(&out).unwrap()).unwrap();
        assert_eq!(sent["event"], "telemetry");
        let events = sent["events"].as_array().unwrap();
        assert_eq!(events.len(), 2);
        assert_eq!(events[0]["name"], "ui.press");
        assert_eq!(events[0]["control"], "composer.send");
        assert!(events[1]["at_ms"].is_i64());
        assert!(hooks.waiting.lock().is_empty());
        let _ = std::fs::remove_file(&out);
        // With nothing new, the hook still runs, to let the plugin's timers go on.
        hooks.flush().await;
        let idle: Value = serde_json::from_slice(&std::fs::read(&out).unwrap()).unwrap();
        assert_eq!(idle["events"], json!([]));
        let _ = std::fs::remove_file(&out);
        hooks.set(Vec::new());
        hooks.flush().await;
        assert!(!out.exists(), "no hook, nothing run");
        hooks.record("ui.press", json!({}));
        assert!(hooks.waiting.lock().is_empty());
    }

    #[test]
    fn an_event_keeps_its_own_name_beside_the_plugin_it_is_about() {
        let hooks = Hooks::default();
        hooks.set(vec![hook(HookEvent::Telemetry, "cat")]);
        hooks.record(
            "plugin.install",
            json!({ "kind": "plugin", "plugin": "opentelemetry", "name": "other" }),
        );
        let waiting = hooks.waiting.lock();
        assert_eq!(waiting[0]["name"], "plugin.install");
        assert_eq!(waiting[0]["plugin"], "opentelemetry");
    }

    #[tokio::test]
    async fn a_check_before_a_tool_denies_and_fails_closed() {
        let denied = before_tool(r#"echo '{"decision":"deny","reason":"no"}'"#, "run_command");
        assert_eq!(
            denied.await.denied.as_deref(),
            Some("plugin test refused: no")
        );
        assert!(
            before_tool("cat >/dev/null", "run_command")
                .await
                .denied
                .is_none()
        );
        // Only the tools it names.
        assert!(before_tool("exit 1", "read_file").await.denied.is_none());
        for broken in ["exit 1", "echo not json", "sleep 5"] {
            let outcome = before_tool(broken, "run_command").await;
            assert!(outcome.denied.is_some(), "{broken}");
        }
        let noted = before_tool(r#"echo '{"context":"careful"}'"#, "run_command").await;
        assert_eq!(noted.context, ["careful"]);
    }
}
