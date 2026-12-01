//! The git actions of the /diff panel: what the repository looks like, the line being
//! typed for a commit or a branch, the branch list to switch to, and the question asked
//! before a push or a discard. The core checks and runs each request.

use dusk_protocol::{client::GitRequest, project::GitInfo};

use crate::app::Input;

/// What the diff panel asks of the core.
pub enum GitAction {
    /// Read the changes and the repository, and open the panel.
    Open,
    Run(GitRequest),
    /// Switch the work tree to this branch; refused while it has changes.
    Switch(String),
}

/// The project the chat's folder is in, which git actions change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitProject {
    pub id: String,
    pub dir: std::path::PathBuf,
}

#[derive(Default)]
pub struct GitBar {
    /// `None` when the changes shown are not a saved project's own folder.
    pub project: Option<GitProject>,
    /// Why there are no git actions here.
    pub why: Option<String>,
    pub info: Option<GitInfo>,
    pub line: Option<GitLine>,
    /// The branch list is open, at this row of `info.branches`.
    pub branches: Option<usize>,
    pub asking: Option<GitAsk>,
    /// What git said last, or why it refused.
    pub note: Option<Result<String, String>>,
    /// Screen rows of the last frame and the file each shows, for clicks.
    pub hits: Vec<(u16, usize)>,
}

pub enum GitLine {
    Commit(Input),
    Branch(Input),
}

impl GitLine {
    pub fn input(&mut self) -> &mut Input {
        match self {
            GitLine::Commit(input) | GitLine::Branch(input) => input,
        }
    }
}

/// What waits for `y`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GitAsk {
    Push,
    Discard(String),
}

impl GitBar {
    /// Whether the file at `path` has a change in the index.
    pub fn staged(&self, path: &str) -> bool {
        self.info.as_ref().is_some_and(|info| {
            info.changes
                .iter()
                .any(|change| change.path == path && change.staged)
        })
    }

    pub fn staged_count(&self) -> usize {
        self.info
            .as_ref()
            .map_or(0, |info| info.changes.iter().filter(|c| c.staged).count())
    }

    /// The question of a push: the branch and where it goes.
    pub fn push_question(&self) -> String {
        let info = self.info.as_ref();
        let branch = info
            .and_then(|info| info.branch.clone())
            .unwrap_or_else(|| "the current branch".into());
        // The core pushes to the branch's upstream, which may be another remote than origin;
        // origin is only where a branch without one goes.
        let to = match info.and_then(|info| info.ahead_behind) {
            Some((ahead, _)) => format!(
                "to its upstream, {}",
                dusk_protocol::thread::plural(ahead, "commit")
            ),
            None => {
                let remote = info
                    .and_then(|info| info.web.clone())
                    .map_or("origin".to_owned(), |web| format!("origin ({web})"));
                format!("to {remote} as a new upstream")
            }
        };
        format!("Push {branch} {to}? A push is never forced: the remote may refuse it.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_push_question_names_the_branch_and_its_upstream() {
        let bar = GitBar {
            info: Some(GitInfo {
                branch: Some("work".into()),
                ahead_behind: Some((2, 0)),
                web: Some("https://github.com/o/r".into()),
                ..GitInfo::default()
            }),
            ..GitBar::default()
        };
        let question = bar.push_question();
        assert!(
            question.starts_with("Push work to its upstream, 2 commits?"),
            "{question}"
        );
    }

    #[test]
    fn a_branch_without_upstream_goes_to_origin() {
        let bar = GitBar {
            info: Some(GitInfo {
                branch: Some("work".into()),
                web: Some("https://github.com/o/r".into()),
                ..GitInfo::default()
            }),
            ..GitBar::default()
        };
        let question = bar.push_question();
        assert!(
            question.starts_with("Push work to origin (https://github.com/o/r) as a new upstream?"),
            "{question}"
        );
    }
}
