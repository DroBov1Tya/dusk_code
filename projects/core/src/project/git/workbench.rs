//! The Git workbench's history, checkout stashes and remote names.
use anyhow::{Context, Result, ensure};
use dusk_protocol::project::{CommitPatch, GitCommit, GitHistory, GitOutcome, Project};
use reqwest::Url;

use super::{
    check,
    run::{LOCAL, git, run},
    write::done,
};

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

pub async fn stash(project: &Project, pop: bool) -> Result<GitOutcome> {
    let repo = super::repository(&project.dir)
        .await
        .context("open a Git repository first")?;
    ensure!(
        repo.prefix.is_empty(),
        "open the root of the checkout before changing its stash"
    );
    if pop {
        done(project, &["stash", "pop"]).await
    } else {
        done(project, &["stash", "push", "--include-untracked"]).await
    }
}

pub async fn delete_merged_branch(project: &Project, branch: &str) -> Result<GitOutcome> {
    done(
        project,
        &[
            "branch",
            "--delete",
            "--end-of-options",
            check::branch(branch)?,
        ],
    )
    .await
}

fn remote_name(name: &str) -> Result<&str> {
    ensure!(
        name.bytes()
            .next()
            .is_some_and(|c| c.is_ascii_alphanumeric())
            && !name.contains('/'),
        "enter a valid Git remote name"
    );
    check::branch(name)
}

fn remote_url(url: &str) -> Result<&str> {
    ensure!(
        url.len() <= 2048
            && !url.contains(|c: char| c.is_control() || c.is_whitespace() || c == '\\'),
        "enter a Git HTTPS or SSH address"
    );
    if url.starts_with("https://") {
        let parsed = Url::parse(url).context("invalid Git HTTPS address")?;
        ensure!(
            parsed.host_str().is_some()
                && parsed.username().is_empty()
                && parsed.password().is_none()
                && parsed.query().is_none()
                && parsed.fragment().is_none()
                && parsed.path().len() > 1,
            "use an HTTPS repository URL without embedded credentials, query or fragment"
        );
    } else {
        let (user_host, path) = url
            .split_once(':')
            .context("use HTTPS or git@host:repository")?;
        let (user, host) = user_host
            .split_once('@')
            .context("use HTTPS or git@host:repository")?;
        for part in [user, host] {
            ensure!(
                part.bytes()
                    .next()
                    .is_some_and(|c| c.is_ascii_alphanumeric())
                    && part
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-')),
                "invalid SSH user or host"
            );
        }
        check::branch(path).context("invalid SSH repository path")?;
    }
    Ok(url)
}

pub async fn add_remote(project: &Project, name: &str, url: &str) -> Result<GitOutcome> {
    done(
        project,
        &["remote", "add", "--", remote_name(name)?, remote_url(url)?],
    )
    .await
}

pub async fn remove_remote(project: &Project, name: &str) -> Result<GitOutcome> {
    done(project, &["remote", "remove", "--", remote_name(name)?]).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_configuration_accepts_only_repository_addresses() {
        for address in [
            "https://git.example.test/team/repo.git",
            "git@git.example.test:team/repo.git",
        ] {
            assert!(remote_url(address).is_ok(), "{address}");
        }
        for address in [
            "file:///some/path",
            "/some/path",
            "ext::helper",
            "https://a:b@host/repo",
            "https://host/repo?token=value",
            "git@-host:name",
            "git@host:../elsewhere",
            "http://host/repo",
            "git@host:-option",
            "https://host\\path/repo",
        ] {
            assert!(remote_url(address).is_err(), "{address}");
        }
        for name in ["-origin", "group/a", "a..b", "+force", "a b"] {
            assert!(remote_name(name).is_err(), "{name}");
        }
    }
}
