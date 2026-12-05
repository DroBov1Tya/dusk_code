//! What `edit_file` and `write_file` share: where a file may be written, the file as it
//! is on disk, and the write itself, which asks first where the mode says so and leaves
//! a row in the change ledger. `edit` and `write` are the two tools.

mod edit;
#[cfg(test)]
mod tests;
mod write;

pub use edit::EditFile;
pub use write::WriteFile;

use std::{
    borrow::Cow,
    fs::Permissions,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail, ensure};
use dusk_protocol::{
    project::{Change, ChangeKind, EditKind},
    text::sha256_hex,
};

use super::known::{self, Seen};
use crate::{
    init::files::{read_regular, write_keeping},
    project::ledger::{self, Edit, Stamp},
    tools::{
        scope::Place,
        tool::{ToolContext, printable},
    },
};

/// A larger file is not edited here, as `read_file` does not read it either.
pub const MAX_BYTES: usize = 1024 * 1024;
const BOM: &str = "\u{FEFF}";

pub const UNREAD: &str = "read the file first";
pub const STALE: &str = "the file changed since you read it; read it again";

/// A file an edit tool may write.
pub struct Target {
    /// Resolved: no `..` and no link left in it.
    pub path: PathBuf,
    /// As the model named it, for results and errors.
    pub shown: String,
    place: Place,
}

/// Resolves the path the model gave through the tool scope. The config folder is
/// refused, and for a team's member so is every checkout but its own worktree.
pub async fn locate(context: &ToolContext, path: &str) -> Result<Target> {
    let (resolved, place) = context.scope.locate(path)?;
    if let Some(closed) = crate::runtime::team::closed_checkouts(context).await
        && let Some(why) = closed.write_refusal(&resolved)
    {
        bail!("{why}");
    }
    Ok(Target {
        path: resolved,
        shown: printable(path),
        place,
    })
}

/// A file as it is on disk.
pub struct OnDisk {
    pub bytes: Vec<u8>,
    permissions: Permissions,
}

/// The file at `target`; `None` when nothing is there.
pub async fn load(target: &Target) -> Result<Option<OnDisk>> {
    let path = target.path.clone();
    tokio::task::spawn_blocking(move || {
        let metadata = match std::fs::symlink_metadata(&path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(_) => bail!("path is not accessible"),
        };
        ensure!(!metadata.is_dir(), "path is a directory");
        ensure!(metadata.is_file(), "not a regular file");
        ensure!(
            metadata.len() <= MAX_BYTES as u64,
            "file is larger than 1 MiB; change it with a command"
        );
        let bytes = read_regular(&path, MAX_BYTES as u64)?;
        Ok(Some(OnDisk {
            bytes,
            permissions: metadata.permissions(),
        }))
    })
    .await
    .context("cannot read file")?
}

impl OnDisk {
    /// Refuses a file the thread did not read, or one that changed since it did.
    pub fn check_seen(&self, context: &ToolContext, target: &Target) -> Result<()> {
        match known::check(&context.thread_id, &target.path, &self.bytes) {
            Seen::Never => bail!("{UNREAD}"),
            Seen::Changed => bail!("{STALE}"),
            Seen::Same => Ok(()),
        }
    }

    /// The text, without its byte-order mark, and whether it had one.
    pub fn text(&self) -> Result<(&str, bool)> {
        let text = std::str::from_utf8(&self.bytes)
            .ok()
            .filter(|text| !text.contains('\0'))
            .context("file is not UTF-8 text; change it with a command")?;
        Ok(match text.strip_prefix(BOM) {
            Some(body) => (body, true),
            None => (text, false),
        })
    }
}

/// `text` with the line endings of a file whose lines end in CRLF: a model writes `\n`.
pub fn with_endings<'a>(text: &'a str, file: &str) -> Cow<'a, str> {
    match file.contains("\r\n") && !text.contains('\r') {
        true => Cow::Owned(text.replace('\n', "\r\n")),
        false => Cow::Borrowed(text),
    }
}

/// `body` as the bytes of a file, with the mark the file had.
pub fn encode(body: &str, bom: bool) -> Vec<u8> {
    match bom {
        true => format!("{BOM}{body}").into_bytes(),
        false => body.as_bytes().to_vec(),
    }
}

/// The lines a write added and removed.
pub struct Written {
    pub added: usize,
    pub removed: usize,
}

/// Writes `after` to `target`, which held `before`. Outside the tools' folders the user
/// is asked first and shown the diff; the file is then read again, and the write is
/// refused when it is no longer `before`, so a yes never applies to text the user did
/// not see. The permissions of a file that was there are kept. A file of the project
/// gets its row in the change ledger.
pub async fn apply(
    context: &ToolContext,
    target: &Target,
    before: Option<&OnDisk>,
    after: Vec<u8>,
) -> Result<Written> {
    ensure!(
        after.len() <= MAX_BYTES,
        "the new text is larger than 1 MiB; write it with a command"
    );
    let relative = project_path(context, &target.path);
    // A secret's text goes into no diff, shown or stored.
    let keep = relative.as_deref().is_none_or(ledger::may_keep_text);
    let old_text = match before {
        Some(file) => String::from_utf8_lossy(&file.bytes).into_owned(),
        None => String::new(),
    };
    let new_text = String::from_utf8_lossy(&after).into_owned();
    let (diff, added, removed) = ledger::counted(&old_text, &new_text);
    let diff = keep.then_some(diff);
    if target.place == Place::Outside {
        let shown = diff.as_ref().map(|diff| diff.text.clone());
        context.approve_write(&target.path, shown).await?;
        let now = load(target).await?;
        ensure!(
            now.as_ref().map(|file| &file.bytes) == before.map(|file| &file.bytes),
            "{STALE}"
        );
    }
    let (path, bytes) = (target.path.clone(), after.clone());
    let permissions = before.map(|file| file.permissions.clone());
    let stamp = tokio::task::spawn_blocking(move || {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).context("cannot create the folder")?;
        }
        write_keeping(&path, &bytes, permissions)?;
        Ok::<_, anyhow::Error>(Stamp::of(&path))
    })
    .await
    .context("cannot write file")??;
    known::note(&context.thread_id, &target.path, &after);
    if let Some(relative) = relative {
        match (keep, stamp) {
            (true, Some(stamp)) => ledger::seen::remember(&target.path, stamp, &new_text),
            _ => ledger::seen::forget(&target.path),
        }
        let edit = Edit {
            path: relative,
            kind: match before {
                Some(_) => EditKind::Modified,
                None => EditKind::Created,
            },
            size_before: before.map(|file| file.bytes.len() as u64),
            size_after: Some(after.len() as u64),
            hash_after: Some(sha256_hex(&after)),
            diff,
        };
        record(context, edit).await;
    }
    Ok(Written { added, removed })
}

/// The path of a project file relative to the project, as the ledger names it; `None`
/// for a file elsewhere, which the ledger does not hold.
fn project_path(context: &ToolContext, path: &Path) -> Option<String> {
    // The thread's own scratch folder is not the project's, as for a command.
    let skipped = crate::tools::console::skipped_folders(&context.scope);
    if skipped.iter().any(|folder| path.starts_with(folder)) {
        return None;
    }
    let relative = path.strip_prefix(context.scope.cwd()).ok()?.to_str()?;
    Some(relative.replace('\\', "/"))
}

/// Keeps the change in the ledger under the running call. A failure is logged and the
/// turn told the ledger missed a change: the write itself stands.
async fn record(context: &ToolContext, edit: Edit) {
    let Some(state) = &context.state else {
        return;
    };
    if !context.config.limits().record_changes {
        return;
    }
    let call_id = context.progress.as_ref().map(|p| p.call_id.as_str());
    let project = context.scope.cwd().to_string_lossy();
    let touched = Change {
        path: edit.path.clone(),
        kind: match edit.kind {
            EditKind::Created => ChangeKind::Added,
            EditKind::Modified => ChangeKind::Modified,
            EditKind::Deleted => ChangeKind::Deleted,
        },
        staged: false,
    };
    if let Err(error) = state
        .record_changes(&context.thread_id, call_id, &project, &[edit])
        .await
    {
        tracing::warn!("cannot record a file edit: {error:#}");
        crate::tools::console::unwatched(context);
    }
    if let Err(error) = state
        .note_thread_files(&context.thread_id, &[touched])
        .await
    {
        tracing::warn!("cannot note the file an edit changed: {error:#}");
    }
}

/// `+3 -1`, as a result line counts a change.
pub fn counts(written: &Written) -> String {
    format!("+{} -{}", written.added, written.removed)
}
