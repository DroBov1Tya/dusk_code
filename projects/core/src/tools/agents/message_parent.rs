//! `message_parent`: an agent writes to the thread that asked it while it works; the
//! message waits in the database until the asker's next step.

use std::path::Path;

use anyhow::{Context, Result, ensure};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use crate::{
    BoxFuture,
    runtime::Launcher,
    tools::{Tool, ToolContext, ToolKind, schema},
};

pub struct MessageParent {
    launcher: Launcher,
    thread_id: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct MessageParentArguments {
    /// The message.
    text: String,
}

impl MessageParent {
    pub fn new(launcher: Launcher, thread_id: String) -> Self {
        Self {
            launcher,
            thread_id,
        }
    }

    async fn send(&self, text: &str, cwd: &Path) -> Result<String> {
        ensure!(!text.trim().is_empty(), "text is empty");
        let thread = self.launcher.state.load_thread(&self.thread_id).await?;
        let parent = thread
            .and_then(|thread| thread.parent_thread_id)
            .context("this thread has no thread above it")?;
        self.launcher
            .deliver(&parent, &self.thread_id, text, cwd)
            .await?;
        Ok("sent".into())
    }
}

impl Tool for MessageParent {
    /// Keeps the chat's own records or speaks to someone: no project file changes.
    fn writes_project(&self, _arguments: &Value) -> bool {
        false
    }

    fn name(&self) -> &'static str {
        "message_parent"
    }

    fn kind(&self) -> ToolKind {
        ToolKind::Agents
    }

    fn description(&self, _context: &ToolContext) -> String {
        "Write to the agent that gave you your task, while you work. Use it only when a \
         missing decision or resource blocks all progress. It reads the message between its \
         steps. Your final answer reaches it on its own, so do not send that too."
            .into()
    }

    fn parameters(&self) -> Value {
        schema::of::<MessageParentArguments>()
    }

    fn call<'a>(&'a self, arguments: Value, context: ToolContext) -> BoxFuture<'a, String> {
        let cwd = context.scope.cwd().to_owned();
        Box::pin(async move {
            let arguments: MessageParentArguments =
                serde_json::from_value(arguments).context("invalid arguments")?;
            self.send(&arguments.text, &cwd).await
        })
    }
}
