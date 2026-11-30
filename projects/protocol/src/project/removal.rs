//! What removing a project takes with it, for the question a client asks first.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// What goes when a project is removed: its chats, with everything they hold. A branch
/// with work on it is kept, with its worktree, and named here.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectRemoval {
    pub chats: u32,
    pub kept: Vec<KeptBranch>,
}

/// A worktree of a chat that is kept, since removing it would lose work.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeptBranch {
    pub branch: String,
    pub dir: PathBuf,
    /// Why it stays, such as "2 uncommitted files" or "3 commits not merged".
    pub why: String,
}

impl ProjectRemoval {
    /// The question every client asks before it removes the project.
    pub fn question(&self) -> String {
        let chats = match self.chats {
            0 => "the project".to_owned(),
            1 => "the project and its chat".to_owned(),
            n => format!("the project and its {n} chats"),
        };
        let mut text = format!("Delete {chats}? This cannot be undone.");
        if !self.kept.is_empty() {
            text.push_str("\nThese branches have work and are kept:");
            for kept in &self.kept {
                text.push_str(&format!(
                    "\n- {} in {} ({})",
                    kept.branch,
                    kept.dir.display(),
                    kept.why
                ));
            }
        }
        text.push_str("\nThe project folder and its repository stay as they are.");
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_question_counts_the_chats_and_names_kept_branches() {
        let mut removal = ProjectRemoval {
            chats: 12,
            kept: Vec::new(),
        };
        assert!(
            removal
                .question()
                .starts_with("Delete the project and its 12 chats? This cannot be undone.")
        );
        removal.chats = 1;
        removal.kept.push(KeptBranch {
            branch: "agent/a".into(),
            dir: "/w/a".into(),
            why: "1 uncommitted file".into(),
        });
        let question = removal.question();
        assert!(question.starts_with("Delete the project and its chat?"));
        assert!(question.contains("- agent/a in /w/a (1 uncommitted file)"));
    }
}
