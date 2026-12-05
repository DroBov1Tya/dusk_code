//! `edit_file`: replaces one exact piece of a text file. The piece must be in the file
//! exactly once, or every occurrence is replaced when the call says so; the file must be
//! one the thread read and that did not change since.

use anyhow::{Context, bail, ensure};
use dusk_protocol::tools::EDIT_FILE;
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
struct EditArguments {
    /// The file.
    path: String,
    #[allow(dead_code)]
    description: Option<schema::CallDescription>,
    /// The text to replace, exactly as it is in the file, indentation included.
    old: String,
    /// The text to put in its place.
    new: String,
    /// Replace every occurrence of `old`. Defaults to false.
    #[serde(default)]
    replace_all: bool,
}

pub struct EditFile;

impl Tool for EditFile {
    fn name(&self) -> &'static str {
        EDIT_FILE
    }

    fn kind(&self) -> ToolKind {
        ToolKind::Files
    }

    fn description(&self, context: &ToolContext) -> String {
        format!(
            "Change a text file by replacing `old` with `new`. Read the file with read_file \
             first. `old` must match the file exactly, spaces and indentation included, and \
             must be in it once: when it is there more often, add lines around it until it \
             is unique, or set replace_all to change every occurrence, such as a renamed \
             variable. Keep `old` short: the lines that change and what makes them unique. \
             Use this for every change to an existing file; write_file is for a new file \
             or a whole rewrite. Example: {{\"path\": \"src/app.py\", \"old\": \"timeout = \
             30\", \"new\": \"timeout = 60\"}}. Relative paths resolve against {}.",
            context.scope.cwd().display()
        )
    }

    fn parameters(&self) -> Value {
        schema::of::<EditArguments>()
    }

    fn call<'a>(&'a self, arguments: Value, context: ToolContext) -> BoxFuture<'a, String> {
        Box::pin(async move {
            let arguments: EditArguments = parse_arguments(arguments)?;
            ensure!(
                !arguments.old.is_empty(),
                "old is empty; to create a file use write_file"
            );
            ensure!(
                arguments.old != arguments.new,
                "old and new are the same; nothing to change"
            );
            let target = locate(&context, &arguments.path).await?;
            let file = load(&target)
                .await?
                .context("no such file; to create it use write_file")?;
            file.check_seen(&context, &target)?;
            let (body, bom) = file.text()?;
            let old = with_endings(&arguments.old, body);
            let new = with_endings(&arguments.new, body);
            let found = body.matches(&*old).count();
            let changed = match (found, arguments.replace_all) {
                (0, _) => bail!("old was not found in {}", target.shown),
                (1, _) => body.replacen(&*old, &new, 1),
                (_, true) => body.replace(&*old, &new),
                (count, false) => bail!(
                    "old was found {count} times in {}; add context to make it unique or \
                     set replace_all",
                    target.shown
                ),
            };
            let place = match found {
                1 => {
                    let at = body.find(&*old).unwrap_or(0);
                    let first = body[..at].matches('\n').count() + 1;
                    let last = first + new.trim_end_matches('\n').matches('\n').count();
                    match first == last {
                        true => format!("line {first}"),
                        false => format!("lines {first}-{last}"),
                    }
                }
                count => format!("{count} replacements"),
            };
            let written = apply(&context, &target, Some(&file), encode(&changed, bom)).await?;
            Ok(format!(
                "edited {}: {place} ({})",
                target.shown,
                counts(&written)
            ))
        })
    }
}
