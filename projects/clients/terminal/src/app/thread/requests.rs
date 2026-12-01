//! What the chats list, the transcript's entries and the first-run pages ask the core
//! for. One `Action::Chats` carries them; `session::actions::chats` does each.

use dusk_protocol::config::ApprovalPolicy;

pub enum ChatAction {
    /// The chats list: the messages that hold these words, in every chat.
    Search(String),
    Rename {
        thread_id: String,
        title: String,
    },
    /// Erases the chat for good, after `y`.
    Delete(String),
    /// Pins a chat to the top of the list, or unpins it; kept in the terminal's file.
    Pin {
        thread_id: String,
        pinned: bool,
    },
    /// Lists every project's chats (`true`) or this folder's.
    List {
        all: bool,
    },
    /// A new chat with the shown one's history up to and including this message.
    ForkAt(String),
    /// Runs a shell block of an answer in the chat's folder, as run `run` of this tab.
    Run {
        run: u64,
        command: String,
    },
    /// Stops run `run` of the shown chat.
    StopRun(u64),
    /// Opens the diff of a skill change.
    SkillDiff(i64),
    /// Puts the skill back as it was before the change.
    UndoSkill(i64),
    /// Takes back the newest message the core holds while it compacts.
    Unqueue,
    /// The welcome's Access page: the default approval mode for new chats.
    DefaultAccess(ApprovalPolicy),
    /// The welcome was finished or skipped; it does not come back.
    WelcomeDone,
    /// Puts away, restores or deletes from the archive; see `panels::archive`.
    Archive(crate::app::panels::archive::ArchiveAction),
}
