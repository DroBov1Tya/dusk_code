//! The pictures among the files agents made, for the artifacts gallery. The rule is the
//! one the core applies to previews: only files of the workspace, the artifact folder or a
//! saved project; and only pictures leave, so a text file is never served as data.

use super::cards::sniff;
use dusk_core::client::{Hub, Scope};
use dusk_protocol::client::Hello;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

const MAX_BYTES: u64 = 16 * 1024 * 1024;

/// The picture at `path`, if it is one inside an allowed folder.
pub async fn read_picture(hub: &Arc<Hub>, path: &str) -> Option<(Vec<u8>, &'static str)> {
    let bytes = read_output(hub, path).await?;
    let kind = sniff(&bytes);
    kind.starts_with("image/").then_some((bytes, kind))
}

/// The PDF at `path`, within the same roots as pictures.
#[allow(
    dead_code,
    reason = "the `pdf` host line of interface plugins reads documents with it"
)]
pub async fn read_pdf(hub: &Arc<Hub>, path: &str) -> Option<Vec<u8>> {
    let bytes = read_output(hub, path).await?;
    bytes.starts_with(b"%PDF-").then_some(bytes)
}

async fn read_output(hub: &Arc<Hub>, path: &str) -> Option<Vec<u8>> {
    use tokio::io::AsyncReadExt;
    let path = tokio::fs::canonicalize(path).await.ok()?;
    if !allowed(hub, &path).await {
        return None;
    }
    let mut options = tokio::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    options.custom_flags(nix::libc::O_NOFOLLOW | nix::libc::O_NONBLOCK);
    let file = options.open(path).await.ok()?;
    let meta = file.metadata().await.ok()?;
    if !meta.is_file() || meta.len() > MAX_BYTES {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .await
        .ok()?;
    (bytes.len() as u64 <= MAX_BYTES).then_some(bytes)
}

async fn allowed(hub: &Arc<Hub>, path: &Path) -> bool {
    let status = hub.status();
    let mut roots: Vec<PathBuf> = vec![status.workspace_dir, status.artifacts_dir];
    let hello = Hello::new("web");
    if let Ok(client) = hub.attach(hello, Scope::web())
        && let Ok(projects) = client.projects().list().await
    {
        roots.extend(projects.into_iter().map(|project| project.dir));
    }
    for root in roots {
        if let Ok(root) = tokio::fs::canonicalize(root).await
            && path.starts_with(root)
        {
            return true;
        }
    }
    false
}
