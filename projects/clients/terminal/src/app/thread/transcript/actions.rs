//! What the entries offer beyond reading: the stored message a fork starts from, the
//! shell blocks of an answer to run and the runs with their output, the skill change an
//! entry shows, and the messages the core holds while it compacts, which Up takes back.

use dusk_protocol::{
    catalog::SkillChange,
    system::now_ms,
    thread::{ThreadEvent, transcript::Item},
};

use std::sync::atomic::{AtomicU64, Ordering};

use super::{Entry, Local, Tone, Transcript};
use crate::app::Button;

/// The number of the last run started in this process. The core knows a run by its
/// number in its chat, and a chat opened again starts a new transcript while an earlier
/// run of it may still go on: a count per transcript would hand out a number in use.
static LAST_RUN: AtomicU64 = AtomicU64::new(0);

/// The fence languages that run in a shell, as the desktop's.
pub const SHELLS: [&str; 6] = ["sh", "bash", "zsh", "shell", "console", "fish"];

/// A shell block the user ran: its command, and its output or error once it ended.
#[derive(Debug, Clone, PartialEq)]
pub struct CommandRun {
    pub id: u64,
    pub command: String,
    /// When it started, in ms since the epoch.
    pub started: i64,
    pub result: Option<Result<String, String>>,
}

/// The state of a chat this client keeps beside its log.
#[derive(Default)]
pub struct Own {
    /// An entry's key that waits for `y`: the entry, what it does, and the letter that
    /// asked, which goes to the box if the next key is not a yes.
    armed: Option<(usize, Button, char)>,
    /// Sent messages the core holds until its compaction is done, newest last.
    held: usize,
    compacting: bool,
    turn: bool,
}

impl Own {
    /// A message went to the core: while it compacts before a turn, the core holds it.
    pub(super) fn sent(&mut self) {
        if self.compacting && !self.turn {
            self.held += 1;
        }
    }

    /// What the core says of the turn, the compaction and the messages it held.
    pub(super) fn heard(&mut self, event: &ThreadEvent) {
        match event {
            ThreadEvent::TurnStarted(_) | ThreadEvent::TurnRunning(_) => self.turn = true,
            ThreadEvent::CompactionStarted => self.compacting = true,
            ThreadEvent::CompactionFinished(_) | ThreadEvent::CompactionFailed { .. } => {
                self.compacting = false;
            }
            // Taken in, or refused: the oldest held one is no longer held.
            ThreadEvent::UserMessage(_) | ThreadEvent::Rejected { .. } => {
                self.held = self.held.saturating_sub(1);
            }
            ThreadEvent::TurnFinished(_) | ThreadEvent::Idle | ThreadEvent::Failed(_) => {
                self.turn = false;
                self.held = 0;
            }
            _ => {}
        }
    }
}

impl Transcript {
    /// The core holds a message of this chat that Up can take back.
    pub fn holds(&self) -> bool {
        self.own.held > 0
    }

    /// The core gave the newest held message back: it leaves the chat. `None` from the
    /// core means it was taken in meanwhile, and nothing is held any more.
    pub fn unqueued(&mut self, given_back: bool) {
        if !given_back {
            self.own.held = 0;
            return;
        }
        self.own.held = self.own.held.saturating_sub(1);
        let echoed = self
            .log
            .items
            .iter()
            .rposition(|item| matches!(item, Item::User { sequence: None, .. }));
        if let Some(index) = echoed {
            self.log.remove(index);
            self.sync();
        }
    }

    /// The stored message the entry at `index` shows, which a fork goes up to.
    pub fn message_id(&self, index: usize) -> Option<&str> {
        self.log.message_id(*self.items.get(index)?)
    }

    /// The skill change the entry at `index` shows.
    pub fn skill_change(&self, index: usize) -> Option<&SkillChange> {
        let Some(Entry::Skill { id, .. }) = self.entries.get(index) else {
            return None;
        };
        self.log
            .skill_changes
            .iter()
            .find(|change| change.id == *id)
    }

    /// The skill changes the chat made, oldest first.
    pub fn skill_changes(&self) -> &[SkillChange] {
        &self.log.skill_changes
    }

    /// A change as it stands after an undo.
    pub fn skill_undone(&mut self, change: SkillChange) {
        self.log.skill_changed(change);
        self.sync();
    }

    /// The shell blocks of the answer at `index`, each as the commands it runs.
    pub fn shell_blocks(&self, index: usize) -> Vec<String> {
        match self.entries.get(index) {
            Some(Entry::Answer(text)) => shell_blocks(text),
            _ => Vec::new(),
        }
    }

    /// The run the entry at `index` shows, while it runs.
    pub fn running_at(&self, index: usize) -> Option<u64> {
        match self.entries.get(index) {
            Some(Entry::Command(run)) if run.result.is_none() => Some(run.id),
            _ => None,
        }
    }

    /// An entry Shift+Tab stops at for what it offers, though it does not fold.
    pub fn offers(&self, index: usize) -> bool {
        match self.entries.get(index) {
            Some(Entry::Answer(_)) => {
                self.message_id(index).is_some() || !self.shell_blocks(index).is_empty()
            }
            Some(Entry::User { .. }) => self.message_id(index).is_some(),
            Some(Entry::Skill { .. } | Entry::Command(_)) => true,
            _ => false,
        }
    }

    /// Starts a run of `command` at the chat's end; its number names it to the core.
    pub fn start_run(&mut self, command: String) -> u64 {
        let id = LAST_RUN.fetch_add(1, Ordering::Relaxed) + 1;
        let run = CommandRun {
            id,
            command,
            started: now_ms(),
            result: None,
        };
        let local = Local {
            local_id: None,
            text: String::new(),
            tone: Tone::Info,
            run: Some(run),
        };
        self.log.push(Item::Local(local), now_ms());
        self.sync();
        id
    }

    /// Keeps an entry's key until `y` confirms it.
    pub fn arm(&mut self, index: usize, button: Button, letter: char) {
        self.own.armed = Some((index, button, letter));
    }

    /// The entry's key that waited for `y`, if any; it waits no more.
    pub fn disarm(&mut self) -> Option<(usize, Button, char)> {
        self.own.armed.take()
    }

    /// Run `id` ended with this output, or failed or was stopped with this error.
    pub fn finish_run(&mut self, id: u64, result: Result<String, String>) {
        let at = self.log.items.iter().position(
            |item| matches!(item, Item::Local(Local { run: Some(run), .. }) if run.id == id),
        );
        if let Some(Item::Local(Local { run: Some(run), .. })) =
            at.and_then(|at| self.log.item_mut(at))
        {
            run.result = Some(result);
        }
        self.sync();
    }

    /// The newest run still under way, which Esc and Ctrl+C stop.
    pub fn newest_running(&self) -> Option<u64> {
        self.log.items.iter().rev().find_map(|item| match item {
            Item::Local(Local { run: Some(run), .. }) if run.result.is_none() => Some(run.id),
            _ => None,
        })
    }

    /// Whether a run of this command is under way, and its number.
    pub fn running(&self, command: &str) -> Option<u64> {
        self.log.items.iter().find_map(|item| match item {
            Item::Local(Local { run: Some(run), .. })
                if run.result.is_none() && run.command == command =>
            {
                Some(run.id)
            }
            _ => None,
        })
    }
}

/// The fenced blocks of `text` in a shell language, as the commands each runs.
pub fn shell_blocks(text: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let mut open: Option<(String, bool, Vec<&str>)> = None;
    for line in text.lines() {
        let trimmed = line.trim_start();
        match &mut open {
            Some((fence, shell, lines)) => {
                if trimmed.starts_with(fence.as_str()) && trimmed.trim_end() == fence.as_str() {
                    let commands = shell_lines(&lines.join("\n"));
                    if *shell && !commands.is_empty() {
                        blocks.push(commands);
                    }
                    open = None;
                } else {
                    lines.push(line);
                }
            }
            None => {
                let fence: String = trimmed.chars().take_while(|c| *c == '`').collect();
                if fence.len() >= 3 {
                    let lang = trimmed[fence.len()..].trim().to_lowercase();
                    let lang = lang.split_whitespace().next().unwrap_or_default();
                    open = Some((fence, SHELLS.contains(&lang), Vec::new()));
                }
            }
        }
    }
    blocks
}

/// The commands of a shell block: `$ ` prompts dropped, output lines of a console
/// transcript left out.
pub fn shell_lines(code: &str) -> String {
    let prompted = code.lines().any(|line| line.trim_start().starts_with("$ "));
    code.lines()
        .filter_map(|line| match prompted {
            true => line.trim_start().strip_prefix("$ "),
            false => Some(line),
        })
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only blocks fenced in a shell language run, and a console transcript keeps only
    /// its commands: model text never becomes a command the user did not see.
    #[test]
    fn shell_blocks_are_the_fenced_shell_commands() {
        let text = "Run this:\n```bash\n$ cargo build\nCompiling\n$ cargo test\n```\n\
                    and not this:\n```rust\nfn main() {}\n```\n```sh\nls -la\n```\n```\npwd\n```";
        assert_eq!(shell_blocks(text), ["cargo build\ncargo test", "ls -la"]);
        // An unclosed fence runs nothing.
        assert!(shell_blocks("```sh\nrm -rf target").is_empty());
    }

    /// A message sent while the core compacts before a turn is held until it is taken
    /// in; Up takes the newest back out of the chat.
    #[test]
    fn a_message_sent_while_compacting_is_held_until_taken_in() {
        let mut chat = Transcript::default();
        chat.add_user("before");
        assert!(!chat.holds());
        chat.apply(ThreadEvent::CompactionStarted);
        chat.add_user("held");
        assert!(chat.holds());
        chat.unqueued(true);
        assert!(!chat.holds());
        let users = chat
            .entries
            .iter()
            .filter(|entry| matches!(entry, Entry::User { .. }))
            .count();
        assert_eq!(users, 1);
        chat.add_user("again");
        chat.apply(ThreadEvent::Idle);
        assert!(!chat.holds());
    }

    #[test]
    fn a_run_shows_its_output_once_it_ends() {
        let mut chat = Transcript::default();
        let run = chat.start_run("ls".into());
        assert_eq!(chat.running("ls"), Some(run));
        chat.finish_run(run, Ok("file".into()));
        assert_eq!(chat.running("ls"), None);
        assert!(matches!(
            chat.entries.last(),
            Some(Entry::Command(CommandRun { result: Some(Ok(output)), .. })) if output == "file"
        ));
    }
}
