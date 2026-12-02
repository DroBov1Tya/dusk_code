//! The commit a record is written against: the head of the work tree the agent read
//! the file in, and whether the file had changes that were not committed. Read with
//! git and no shell; outside a repository, or before its first commit, there is none.

use std::path::Path;

use crate::{
    project::git::{LOCAL, run},
    state::graph::Stamp,
};

/// The head commit of the repository `dir` is in, stamped for the file `path`
/// (relative to `dir`).
pub async fn stamp(dir: &Path, path: &str) -> Option<Stamp> {
    let head = run(dir, &["log", "-1", "--format=%H %ct", "HEAD"], LOCAL)
        .await
        .ok()
        .filter(|output| output.success)?;
    let (sha, seconds) = head.stdout.trim().split_once(' ')?;
    let seconds: i64 = seconds.parse().ok()?;
    if !(7..=64).contains(&sha.len()) || !sha.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    // Anything git lists for the file is a change against the commit: modified, staged
    // or not tracked yet. `:(literal)` keeps a name from being read as a pattern.
    let literal = format!(":(literal){path}");
    let status = run(
        dir,
        &["status", "--porcelain=v1", "--", literal.as_str()],
        LOCAL,
    )
    .await
    .ok()
    .filter(|output| output.success)?;
    Some(Stamp {
        sha: sha.to_owned(),
        time_ms: seconds.saturating_mul(1000),
        dirty: !status.stdout.trim().is_empty(),
    })
}
