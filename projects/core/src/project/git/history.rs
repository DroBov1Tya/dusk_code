//! A repository's recent commits, stashes and remotes, and the patch of one commit.

use anyhow::{Context, Result, ensure};
use dusk_protocol::project::{CommitPatch, GitCommit, GitHistory, Project};

use super::run::{LOCAL, git, run};

const PATCH_BYTES: usize = 400_000;

pub async fn history(project: &Project) -> Result<GitHistory> {
    let dir = &project.dir;
    let repo = super::repository(dir)
        .await
        .context("open a Git repository first")?;
    let head = run(dir, &["rev-parse", "--verify", "--quiet", "HEAD"], LOCAL).await?;
    ensure!(matches!(head.code, Some(0 | 1)), "git: {}", head.message());
    let mut commits = Vec::new();
    if head.success {
        let mut args = vec![
            "log",
            "-30",
            "--no-show-signature",
            "--format=%H%x00%an%x00%ar%x00%s",
            "--",
        ];
        if !repo.prefix.is_empty() {
            args.push(".");
        }
        let log = git(dir, &args).await?;
        for row in log.lines() {
            let mut fields = row.splitn(4, '\0');
            if let (Some(id), Some(author), Some(date), Some(subject)) =
                (fields.next(), fields.next(), fields.next(), fields.next())
            {
                commits.push(GitCommit {
                    id: id.into(),
                    author: author.into(),
                    date: date.into(),
                    subject: subject.into(),
                });
            }
        }
    }
    let stashes = git(dir, &["stash", "list", "-100", "--format=%gd: %gs"]).await?;
    let remotes = git(dir, &["remote"]).await?;
    let upstream = run(
        dir,
        &[
            "rev-parse",
            "--abbrev-ref",
            "--symbolic-full-name",
            "@{upstream}",
        ],
        LOCAL,
    )
    .await?;
    Ok(GitHistory {
        commits,
        stashes: stashes.lines().map(str::to_owned).collect(),
        remotes: remotes.lines().map(str::to_owned).collect(),
        upstream: upstream.success.then(|| upstream.stdout.trim().to_owned()),
        checkout_root: repo.prefix.is_empty(),
    })
}

pub async fn commit_patch(project: &Project, id: &str) -> Result<CommitPatch> {
    ensure!(
        matches!(id.len(), 40 | 64) && id.bytes().all(|c| c.is_ascii_hexdigit()),
        "choose a commit from the history"
    );
    let revision = format!("{id}^{{commit}}");
    let mut patch = git(
        &project.dir,
        &[
            "show",
            "--no-ext-diff",
            "--no-textconv",
            "--no-show-signature",
            "--no-color",
            "--format=medium",
            "--end-of-options",
            &revision,
            "--",
            ".",
        ],
    )
    .await?;
    let cut = patch.len() > PATCH_BYTES;
    if cut {
        patch.truncate(patch.floor_char_boundary(PATCH_BYTES));
    }
    Ok(CommitPatch { patch, cut })
}
