//! `write_file`: writes a whole text file, new or in place of one the thread read.

use dusk_protocol::tools::WRITE_FILE;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use super::change::{apply, counts, encode, load, locate, with_endings};
use crate::{
    BoxFuture,
    tools::{
        schema,
        schema::parse_arguments,
        tool::{Tool, ToolContext, ToolKind},
    },
};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct WriteArguments {
    /// The file.
    path: String,
    #[allow(dead_code)]
    description: Option<schema::CallDescription>,
    /// The whole text of the file.
    content: String,
}

pub struct WriteFile;

impl Tool for WriteFile {
    fn name(&self) -> &'static str {
        WRITE_FILE
    }

    fn kind(&self) -> ToolKind {
        ToolKind::Files
    }

    fn description(&self, context: &ToolContext) -> String {
        format!(
            "Write a whole text file: `content` becomes the file. Use it for a new file, \
             or to rewrite one completely; missing folders are made. A file that exists \
             must be read with read_file first, and everything in it is replaced, so for \
             a change to part of a file use edit_file instead. Example: {{\"path\": \
             \"notes/todo.md\", \"content\": \"# Todo\\n\\n- first\\n\"}}. Relative paths \
             resolve against {}.",
            context.scope.cwd().display()
        )
    }

    fn parameters(&self) -> Value {
        schema::of::<WriteArguments>()
    }

    fn call<'a>(&'a self, arguments: Value, context: ToolContext) -> BoxFuture<'a, String> {
        Box::pin(async move {
            let arguments: WriteArguments = parse_arguments(arguments)?;
            let target = locate(&context, &arguments.path).await?;
            let Some(file) = load(&target).await? else {
                let lines = arguments.content.lines().count();
                apply(&context, &target, None, arguments.content.into_bytes()).await?;
                return Ok(format!("created {}: {lines} lines", target.shown));
            };
            file.check_seen(&context, &target)?;
            // The file keeps its byte-order mark, its line endings and its last newline.
            let (body, bom) = file.text()?;
            let mut content = with_endings(&arguments.content, body).into_owned();
            let ending = if body.contains("\r\n") { "\r\n" } else { "\n" };
            if body.ends_with('\n') && !content.is_empty() && !content.ends_with('\n') {
                content.push_str(ending);
            }
            if content == body {
                return Ok(format!(
                    "unchanged {}: it already has this text",
                    target.shown
                ));
            }
            let written = apply(&context, &target, Some(&file), encode(&content, bom)).await?;
            Ok(format!("wrote {} ({})", target.shown, counts(&written)))
        })
    }
}
