//! Buttons: what plugins that are on add to the window's places, and what a press does.
//! The action is read from the plugin's manifest and stays here; a client names the
//! button and says what the user was looking at, so every client's press does the same.
//!
//! A `run` action starts the plugin's program for that one press, confined like its
//! hooks, with the context as its arguments and as one JSON object on stdin, such as
//! `{"button": "deploy", "project": "/Users/me/app", "thread": "…", "file": null}`. It may
//! print one JSON object back, `{"notice": "…"}`, a short note for the user; printing
//! nothing is fine. The other actions (a part, a prompt, a link) are checked here and
//! handed back for the client to carry out, since only it has the window. A `window`
//! action is the desktop app's too: it asks `window` here for what to start, and carries
//! the program as it carries an interface.

use std::{collections::BTreeMap, process::Stdio, sync::Arc, time::Duration};

use anyhow::{Context, Result, bail, ensure};
use dusk_protocol::plugin::{Button, MAX_CONTEXT, PressContext, Pressed};
use parking_lot::RwLock;
use serde::Deserialize;
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::{interface::InterfaceSpec, isolation::Isolation, manifest::ButtonAction};

/// Far above any note; a program that prints more is not answering a press.
const MAX_ANSWER_BYTES: u64 = 64 * 1024;
/// The longest note a press shows; the rest is cut.
const MAX_NOTICE: usize = 300;

/// A button of a plugin that is on, ready to press.
pub struct ButtonSpec {
    pub shown: Button,
    /// Whether it is offered on this system.
    pub offered: bool,
    /// The action, a `run`'s command with `./` resolved to the plugin's folder.
    pub action: ButtonAction,
    /// Seconds a `run` may take.
    pub timeout: u64,
    /// The confinement of the plugin's programs; none when it runs none.
    pub isolation: Option<Isolation>,
    /// Whether it is one of the window's buttons; an action of a plugin's settings tab is
    /// pressed the same way but listed nowhere.
    pub listed: bool,
}

/// The buttons of every plugin that is on; replaced whole when plugins change.
#[derive(Default)]
pub struct Buttons {
    specs: RwLock<BTreeMap<(String, String), Arc<ButtonSpec>>>,
    /// The offered buttons, made once per change: the status is read often, and a shared
    /// list compares by pointer instead of by every icon's text.
    offered: RwLock<Arc<Vec<Button>>>,
}

#[derive(Deserialize)]
struct Answer {
    notice: Option<String>,
}

impl Buttons {
    pub fn set(&self, specs: Vec<ButtonSpec>) {
        let offered: Vec<Button> = specs
            .iter()
            .filter(|spec| spec.offered && spec.listed)
            .map(|spec| spec.shown.clone())
            .collect();
        if **self.offered.read() != offered {
            *self.offered.write() = Arc::new(offered);
        }
        *self.specs.write() = specs
            .into_iter()
            .map(|spec| {
                let key = (spec.shown.plugin.clone(), spec.shown.id.clone());
                (key, Arc::new(spec))
            })
            .collect();
    }

    /// The buttons of the plugins that are on, as offered on this system.
    pub fn offered(&self) -> Arc<Vec<Button>> {
        Arc::clone(&self.offered.read())
    }

    /// Does what `button` of `plugin` says. A program is waited for; what only a client
    /// can do comes back for it to do.
    pub async fn press(
        &self,
        plugin: &str,
        button: &str,
        context: PressContext,
    ) -> Result<Pressed> {
        let key = (plugin.to_owned(), button.to_owned());
        let spec = self.specs.read().get(&key).cloned();
        let spec =
            spec.with_context(|| format!("no plugin {plugin} with a button {button} is on"))?;
        ensure!(
            spec.offered,
            "button {button} of {plugin} is not offered on this system"
        );
        check(&context)?;
        Ok(match &spec.action {
            ButtonAction::Run(command) => {
                let notice = run(&spec, command, &context)
                    .await
                    .with_context(|| format!("button {button} of plugin {plugin}"))?;
                Pressed::Ran { notice }
            }
            ButtonAction::Open(part) => Pressed::Open { part: part.clone() },
            ButtonAction::Prompt(text) => Pressed::Prompt { text: text.clone() },
            ButtonAction::Url(url) => Pressed::Link { url: url.clone() },
            ButtonAction::Window(_) => Pressed::Window,
        })
    }

    /// What starts the window `button` of `plugin` opens: its program with the context
    /// in its words, confined as the plugin's programs and told where the display is,
    /// attached as an interface with no needs.
    pub fn window(
        &self,
        plugin: &str,
        button: &str,
        context: &PressContext,
    ) -> Result<InterfaceSpec> {
        let key = (plugin.to_owned(), button.to_owned());
        let spec = self.specs.read().get(&key).cloned();
        let spec =
            spec.with_context(|| format!("no plugin {plugin} with a button {button} is on"))?;
        ensure!(
            spec.offered,
            "button {button} of {plugin} is not offered on this system"
        );
        check(context)?;
        let ButtonAction::Window(command) = &spec.action else {
            bail!("button {button} of {plugin} opens no window");
        };
        let isolation = spec.isolation.as_ref().context("it cannot start here")?;
        Ok(InterfaceSpec {
            plugin: plugin.to_owned(),
            title: spec.shown.title.clone(),
            command: arguments(command, context),
            isolation: isolation.for_interface(),
            needs: Vec::new(),
        })
    }
}

/// A client's context is text of its own: bounded, and nothing that is not a line.
fn check(context: &PressContext) -> Result<()> {
    for text in [&context.project, &context.thread, &context.file]
        .into_iter()
        .flatten()
    {
        ensure!(
            text.len() <= MAX_CONTEXT && !text.chars().any(char::is_control),
            "the press's context is over {MAX_CONTEXT} bytes or has control characters"
        );
    }
    Ok(())
}

/// `{project}`, `{thread}` and `{file}` in a word, replaced; empty for what is not given.
/// The first word, the program, is the manifest's own.
fn arguments(command: &[String], context: &PressContext) -> Vec<String> {
    let value = |text: &Option<String>| text.clone().unwrap_or_default();
    let fill = |word: &String| {
        word.replace("{project}", &value(&context.project))
            .replace("{thread}", &value(&context.thread))
            .replace("{file}", &value(&context.file))
    };
    let mut words = command.iter();
    let program = words.next().cloned();
    program.into_iter().chain(words.map(fill)).collect()
}

async fn run(
    spec: &ButtonSpec,
    command: &[String],
    context: &PressContext,
) -> Result<Option<String>> {
    let isolation = spec.isolation.as_ref().context("it cannot start here")?;
    let command = arguments(command, context);
    let program = command.first().context("it has no command")?;
    let mut child = isolation
        .command(&command)?
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .with_context(|| format!("cannot start {program}"))?;
    let mut stdin = child.stdin.take().context("no stdin")?;
    let mut stdout = child.stdout.take().context("no stdout")?;
    let input = json!({
        "button": spec.shown.id,
        "project": context.project,
        "thread": context.thread,
        "file": context.file,
    });
    let line = format!("{input}\n");
    let ran = async {
        // A program that does not read its input still runs.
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
    let (status, printed) = tokio::time::timeout(Duration::from_secs(spec.timeout), ran)
        .await
        .map_err(|_| anyhow::anyhow!("it ran past {} seconds", spec.timeout))??;
    if !status.success() {
        bail!("it exited with {status}");
    }
    if printed.len() as u64 > MAX_ANSWER_BYTES {
        bail!("it printed more than {MAX_ANSWER_BYTES} bytes");
    }
    if printed.iter().all(u8::is_ascii_whitespace) {
        return Ok(None);
    }
    let answer: Answer = serde_json::from_slice(&printed)
        .context("it printed something other than a JSON answer")?;
    Ok(answer.notice.map(|text| {
        text.chars()
            .filter(|c| !c.is_control())
            .take(MAX_NOTICE)
            .collect()
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use dusk_protocol::plugin::ButtonPlace;

    fn isolation() -> Isolation {
        let paths = crate::testing::temp_paths("button");
        let folder = paths.rules_root().join("plugins/test");
        let data = paths.config_root().join("plugin-data/test");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::create_dir_all(&data).unwrap();
        let permissions = Default::default();
        Isolation::new(&paths, &folder, &data, &permissions, Vec::new(), None).unwrap()
    }

    fn spec(id: &str, action: ButtonAction, offered: bool) -> ButtonSpec {
        ButtonSpec {
            shown: Button {
                plugin: "test".into(),
                id: id.into(),
                title: id.into(),
                tooltip: None,
                icon: None,
                place: ButtonPlace::Composer,
                clients: Vec::new(),
            },
            offered,
            action,
            timeout: 2,
            isolation: Some(isolation()),
            listed: true,
        }
    }

    fn script(text: &str) -> ButtonAction {
        ButtonAction::Run(vec![
            "/bin/sh".into(),
            "-c".into(),
            text.into(),
            "sh".into(),
            "{project}".into(),
            "--chat={thread}".into(),
            "{file}".into(),
        ])
    }

    #[tokio::test]
    async fn a_press_runs_the_program_with_the_context_and_bounds_its_answer() {
        let buttons = Buttons::default();
        buttons.set(vec![
            spec(
                "args",
                script(r#"printf '{"notice":"%s|%s|%s"}' "$1" "$2" "$3""#),
                true,
            ),
            spec(
                "stdin",
                script(r#"grep -q '"thread":"t1"' && echo '{"notice":"read\u0007 it"}'"#),
                true,
            ),
            spec("quiet", script("cat >/dev/null"), true),
            spec("fails", script("exit 3"), true),
            spec("chatty", script("echo not json"), true),
            spec("slow", script("sleep 5"), true),
            spec("away", script("true"), false),
            spec(
                "link",
                ButtonAction::Url("https://example.com".into()),
                true,
            ),
        ]);
        assert_eq!(buttons.offered().len(), 7);
        let context = PressContext {
            project: Some("/p/app; rm -rf".into()),
            thread: Some("t1".into()),
            file: None,
        };
        let press = |id: &'static str| buttons.press("test", id, context.clone());
        // Each word stays one argument: nothing of the context reaches a shell as code.
        assert_eq!(
            press("args").await.unwrap(),
            Pressed::Ran {
                notice: Some("/p/app; rm -rf|--chat=t1|".into())
            }
        );
        assert_eq!(
            press("stdin").await.unwrap(),
            Pressed::Ran {
                notice: Some("read it".into())
            }
        );
        assert_eq!(press("quiet").await.unwrap(), Pressed::Ran { notice: None });
        assert_eq!(
            press("link").await.unwrap(),
            Pressed::Link {
                url: "https://example.com".into()
            }
        );
        for (id, why) in [
            ("fails", "exited"),
            ("chatty", "JSON"),
            ("slow", "ran past 2 seconds"),
            ("away", "not offered"),
            ("none", "no plugin test with a button none"),
        ] {
            let error = format!("{:#}", press(id).await.unwrap_err());
            assert!(error.contains(why), "{id}: {error}");
        }
        let bad = PressContext {
            file: Some("a\nb".into()),
            ..Default::default()
        };
        assert!(buttons.press("test", "quiet", bad).await.is_err());
        // A plugin switched off takes its buttons with it.
        buttons.set(Vec::new());
        assert!(buttons.offered().is_empty());
        assert!(press("quiet").await.is_err());
    }
}
