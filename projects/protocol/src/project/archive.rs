//! The archive: chats and projects the user put away. They are hidden from every list,
//! nothing in them runs, and each can be restored or deleted for good.

use serde::{Deserialize, Serialize};

use super::Project;

/// What is in the archive, the most recently archived first.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Archive {
    pub projects: Vec<ArchivedProject>,
    /// Chats archived one by one. Those of an archived project are under it instead.
    pub chats: Vec<ArchivedChat>,
}

/// An archived project: hidden with all its chats, which come back with it.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchivedProject {
    pub project: Project,
    /// Unix milliseconds.
    pub archived_at: i64,
    /// The ids of the chats hidden with it, without those archived one by one before.
    pub chats: Vec<String>,
    /// Its scheduled tasks, which do not run while it is archived.
    pub schedules: u32,
}

/// A chat archived on its own.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchivedChat {
    pub id: String,
    pub title: Option<String>,
    /// The folder it was started in, and the saved project there, when there is one.
    pub dir: Option<String>,
    pub project_id: Option<String>,
    pub project_name: Option<String>,
    /// Unix milliseconds.
    pub archived_at: i64,
    pub messages: u32,
}

impl Archive {
    /// Every chat it hides, one by one or with its project.
    pub fn hides(&self, thread_id: &str) -> bool {
        self.chats.iter().any(|chat| chat.id == thread_id)
            || self
                .projects
                .iter()
                .any(|project| project.chats.iter().any(|id| id == thread_id))
    }

    /// How many entries it holds, for the count beside its entry.
    pub fn len(&self) -> usize {
        self.projects.len() + self.chats.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
