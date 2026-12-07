//! Keeping a member in its own checkout. A member whose task has a branch of its own
//! works in that worktree; the checkout the team was started in is the user's, and the
//! other worktrees are other tasks' or the merge queue's. A command of the member may
//! read them and must not write there:
//!
//! - where a plugin confines commands and can deny a folder inside an open one (macOS),
//!   every command of the member runs under a guard that does (`CommandPolicy::guard`),
//!   whatever the chat's approval mode: enforced;
//! - a command that changes directory into one of them is refused before it runs: a
//!   reading of its text, which a shell can get around;
//! - where no guard runs, the user's checkout is walked around each command and what
//!   changed in it is kept in the change ledger under that checkout's folder, so the
//!   hand-in holds the task for the lead with the paths (`outside`). Found after the
//!   fact; the file is never moved or removed by the core.
//!
//! The command gate of such a task is the lead's text run by the core in that worktree:
//! it runs under the same guard and the same reading of its text (`closed_to_gate`), so
//! a gate cannot do in the user's checkout what the member may not.

use std::path::{Component, Path, PathBuf};

use tracing::warn;

use crate::runtime::team::members::member::is_member;
use crate::{
    project::ledger::{self, Snapshot},
    state::State,
    tools::console::wrapper::CommandPolicy,
    tools::{ToolContext, ToolScope},
};

/// Paths named in a note to the member.
const SHOWN: usize = 6;

/// The checkouts a member's commands may not write in.
pub(crate) struct Closed {
    /// The top of the member's own worktree.
    own: PathBuf,
    /// The top of the checkout the team's project is in: the user's.
    main: PathBuf,
    /// The worktrees of other tasks and of the merge queue.
    others: Vec<PathBuf>,
}

/// What is closed to the thread of `context`: `None` unless it is a team's member whose
/// tools act in a worktree, which only an isolated task's member and its reviewer do.
pub(crate) async fn closed(context: &ToolContext) -> Option<Closed> {
    let state = context.state.as_ref()?;
    let scope = &*context.scope;
    if scope.project_dir() == scope.cwd() {
        return None;
    }
    let thread = match state.load_thread(&context.thread_id).await {
        Ok(thread) => thread?,
        Err(error) => {
            warn!("thread {}: cannot read it: {error:#}", context.thread_id);
            return None;
        }
    };
    if !is_member(&thread) {
        return None;
    }
    around(state, scope, thread.parent_thread_id.as_deref()).await
}

/// What is closed to the command gate of a task of the chat `lead` that runs in `scope`:
/// what is closed to the task's member. `None` for a task that works in the user's
/// checkout, where its member writes too.
pub(in crate::runtime::team) async fn closed_to_gate(
    state: &State,
    scope: &ToolScope,
    lead: &str,
) -> Option<Closed> {
    if scope.project_dir() == scope.cwd() {
        return None;
    }
    around(state, scope, Some(lead)).await
}

/// The checkouts closed to whoever works in the worktree `scope` acts in, for the team
/// of `lead`.
async fn around(state: &State, scope: &ToolScope, lead: Option<&str>) -> Option<Closed> {
    let own = top_of(scope.cwd());
    let main = top_of(&resolved(scope.project_dir()));
    if own == main {
        return None;
    }
    let mut others: Vec<PathBuf> = match state.thread_worktrees().await {
        Ok(worktrees) => worktrees
            .iter()
            .map(|worktree| top_of(&resolved(Path::new(&worktree.dir))))
            .collect(),
        Err(error) => {
            warn!("cannot read the worktrees of the threads: {error:#}");
            Vec::new()
        }
    };
    if let Some(lead) = lead
        && let Ok(Some(run)) = state.team_run(lead).await
        && let Some(dir) = run.branch.and_then(|branch| branch.dir)
    {
        others.push(top_of(&resolved(Path::new(&dir))));
    }
    others.retain(|other| !own.starts_with(other) && *other != main);
    others.sort();
    others.dedup();
    Some(Closed { own, main, others })
}

impl Closed {
    /// The closed checkout `path` is in, if any. The member's own worktree is open even
    /// inside one.
    fn holding(&self, path: &Path) -> Option<&Path> {
        if path.starts_with(&self.own) {
            return None;
        }
        std::iter::once(&self.main)
            .chain(&self.others)
            .find(|closed| path.starts_with(closed))
            .map(PathBuf::as_path)
    }

    /// Why the file at `path`, resolved, is not written: it lies in a closed checkout.
    pub(crate) fn write_refusal(&self, path: &Path) -> Option<String> {
        let closed = self.holding(path)?;
        let whose = match closed == self.main {
            true => "the user's checkout",
            false => "another task's worktree",
        };
        Some(format!(
            "not written: {} is in {whose}, which you may read and not change. Your folder \
             is {}: write there, with paths relative to it.",
            path.display(),
            self.own.display()
        ))
    }

    /// Why `command`, started in `start`, is not run: it changes directory into a closed
    /// checkout (`cd`, `pushd`, `git -C`). Words the shell would expand are not followed.
    pub(crate) fn refusal(&self, command: &str, start: &Path) -> Option<String> {
        let mut here = start.to_owned();
        let words: Vec<&str> = command
            .split(|c: char| c.is_whitespace() || matches!(c, ';' | '&' | '|' | '(' | ')'))
            .filter(|word| !word.is_empty())
            .collect();
        for (at, word) in words.iter().enumerate() {
            let moves = match *word {
                "cd" | "pushd" => true,
                "-C" if words[..at].contains(&"git") => false,
                _ => continue,
            };
            // Options of `cd` stand before its folder.
            let target = words[at + 1..]
                .iter()
                .find(|next| !moves || !next.starts_with('-'));
            let Some(target) = target.and_then(|target| folder(&here, target)) else {
                continue;
            };
            if let Some(closed) = self.holding(&target) {
                let whose = match closed == self.main {
                    true => "the user's checkout",
                    false => "another task's worktree",
                };
                return Some(format!(
                    "not run: this command goes to {}, {whose}, which you may read and not \
                     change. Your folder is {}: run the command there, with paths relative \
                     to it.",
                    target.display(),
                    self.own.display()
                ));
            }
            if moves {
                here = target;
            }
        }
        None
    }

    /// The guard every command of the member runs under where the system has one: no
    /// write in a closed checkout; its own worktree and the git data a commit there
    /// writes stay open.
    pub(crate) fn guard(&self, scope: &ToolScope) -> Option<CommandPolicy> {
        let mut closed = vec![self.main.clone()];
        closed.extend(self.others.iter().cloned());
        let mut open = vec![self.own.clone()];
        open.extend(scope.git_writable().iter().cloned());
        // The thread's own scratch folder, should it lie in the project.
        open.push(scope.workspace().to_owned());
        CommandPolicy::guard(closed, open)
    }

    /// The user's checkout as it is before a command that runs without a guard. `None`
    /// when it is past the walk's caps.
    pub(crate) async fn watch(&self) -> Option<Watch> {
        let main = self.main.clone();
        let mut skip = vec![self.own.clone()];
        skip.extend(self.others.iter().cloned());
        skip.retain(|folder| folder.starts_with(&main));
        let (walked, skipped) = (main.clone(), skip.clone());
        let before = tokio::task::spawn_blocking(move || ledger::take(&walked, &skipped))
            .await
            .ok()??;
        Some(Watch {
            head: head(&main),
            own: self.own.clone(),
            main,
            skip,
            before,
        })
    }
}

/// The user's checkout before a member's command.
pub(crate) struct Watch {
    own: PathBuf,
    main: PathBuf,
    skip: Vec<PathBuf>,
    before: Snapshot,
    head: Option<String>,
}

impl Watch {
    /// Walks the user's checkout again; what changed there while the command ran is
    /// kept in the ledger under that checkout's folder, and the member is told at once.
    /// The user may have changed a file meanwhile: the lead judges, nothing is undone.
    pub(crate) async fn record(self, context: &ToolContext) -> Option<String> {
        let state = context.state.as_ref()?;
        let Self {
            own,
            main,
            skip,
            before,
            head: head_before,
        } = self;
        let walked = main.clone();
        let edits = tokio::task::spawn_blocking(move || {
            let after = ledger::take(&walked, &skip)?;
            ledger::compare(&walked, &before, &after)
        })
        .await
        .ok()??;
        let moved = head(&main) != head_before;
        if edits.is_empty() && !moved {
            return None;
        }
        let call_id = context.progress.as_ref().map(|p| p.call_id.as_str());
        if let Err(error) = state
            .record_changes(&context.thread_id, call_id, &main.to_string_lossy(), &edits)
            .await
        {
            warn!("cannot record what a member's command changed outside: {error:#}");
        }
        let mut paths: Vec<&str> = edits
            .iter()
            .take(SHOWN)
            .map(|edit| edit.path.as_str())
            .collect();
        if moved {
            paths.push("its git HEAD");
        }
        let more = match edits.len().saturating_sub(SHOWN) {
            0 => String::new(),
            left => format!(" and {left} more"),
        };
        Some(format!(
            "[from the core: while this command ran, {}{more} changed in {}, the user's \
             checkout, not your worktree. Nothing there is yours to change or to undo: \
             leave it as it is and say so under Open. Do the work again in {}, your \
             folder; the task is held for the lead until then.]",
            paths.join(", "),
            main.display(),
            own.display()
        ))
    }
}

/// The top of the checkout the folder `project` is in, as the ledger names it for what
/// a member changed there.
pub(in crate::runtime::team) fn checkout_of(project: &Path) -> PathBuf {
    top_of(&resolved(project))
}

/// The folder a `cd` to `word` from `here` leads to, when the word says so plainly:
/// quotes are taken off, `..` is followed, and a word the shell would expand gives none.
fn folder(here: &Path, word: &str) -> Option<PathBuf> {
    let word = word.trim_matches(|c| c == '"' || c == '\'');
    if word.is_empty() || word == "-" || word.contains(['$', '`', '*', '?', '~', '\\']) {
        return None;
    }
    let mut folder = PathBuf::new();
    for part in here.join(word).components() {
        match part {
            Component::ParentDir => {
                folder.pop();
            }
            Component::CurDir => {}
            part => folder.push(part),
        }
    }
    Some(resolved(&folder))
}

/// `path` with its links followed, or as it is when it is not there.
fn resolved(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_owned())
}

/// The top of the checkout `dir` is in: the nearest folder with a `.git` entry, else
/// `dir` itself.
fn top_of(dir: &Path) -> PathBuf {
    dir.ancestors()
        .find(|folder| folder.join(".git").exists())
        .unwrap_or(dir)
        .to_owned()
}

/// Where the checkout's HEAD is: the file, and the branch's own ref when it has one.
/// Two reads that differ say a commit or a switch was made there.
fn head(top: &Path) -> Option<String> {
    let head = std::fs::read_to_string(top.join(".git/HEAD")).ok()?;
    let branch = head
        .trim()
        .strip_prefix("ref: ")
        .and_then(|name| std::fs::read_to_string(top.join(".git").join(name)).ok())
        .unwrap_or_default();
    Some(format!("{head}{branch}"))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    fn closed() -> Closed {
        Closed {
            own: PathBuf::from("/w/repo-worktrees/agent/team-1"),
            main: PathBuf::from("/w/repo"),
            others: vec![PathBuf::from("/w/repo-worktrees/agent/team-2")],
        }
    }

    /// The command of the live run, and the ways around a plain `cd` that a text can
    /// show; reading the user's checkout and moving inside the worktree stay allowed.
    #[test]
    fn a_command_that_goes_to_another_checkout_is_refused() {
        let closed = closed();
        let own = Path::new("/w/repo-worktrees/agent/team-1");
        for refused in [
            "cd /w/repo && printf 'alpha\\n' > a.txt",
            "ls; cd '/w/repo/src' ; touch x",
            "cd ../../../repo && git status",
            "cd src && cd ../../team-2 && ls",
            "pushd /w/repo-worktrees/agent/team-2",
            "git -C /w/repo commit -am x",
            "(cd -P /w/repo && make)",
        ] {
            let why = closed.refusal(refused, own);
            assert!(why.is_some(), "{refused}");
            assert!(why.unwrap().contains("/w/repo-worktrees/agent/team-1"));
        }
        for run in [
            "cd src && ls",
            "cat /w/repo/README.md",
            "git diff && cd /tmp && ls",
            "cd /w/repo-worktrees/agent/team-1/src",
            "echo cd /w/repository",
            "cd \"$HOME\" && ls",
        ] {
            assert_eq!(closed.refusal(run, own), None, "{run}");
        }
    }

    /// An edit tool writes in the member's own worktree and in no other checkout.
    #[test]
    fn a_file_in_another_checkout_is_not_written() {
        let closed = closed();
        for refused in ["/w/repo/src/a.rs", "/w/repo-worktrees/agent/team-2/a.rs"] {
            let why = closed.write_refusal(Path::new(refused)).expect(refused);
            assert!(why.contains("/w/repo-worktrees/agent/team-1"), "{why}");
        }
        for written in ["/w/repo-worktrees/agent/team-1/src/a.rs", "/tmp/scratch"] {
            assert_eq!(closed.write_refusal(Path::new(written)), None, "{written}");
        }
    }

    /// Where no guard runs: a file a command wrote into the user's checkout is found by
    /// the walk around it, kept in the ledger under that checkout, told to the member,
    /// and left exactly as it is. A command that wrote nothing there says nothing.
    #[tokio::test]
    async fn a_write_in_the_users_checkout_is_found_recorded_and_left() {
        let root = crate::testing::temp_dir("team_contain_watch");
        let (main, own) = (root.join("repo"), root.join("worktrees/team-1"));
        for folder in [main.join(".git"), main.join("src"), own.clone()] {
            std::fs::create_dir_all(folder).unwrap();
        }
        std::fs::write(main.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
        std::fs::write(main.join("src/kept.rs"), "the user's\n").unwrap();
        let (main, own) = (main.canonicalize().unwrap(), own.canonicalize().unwrap());
        let state = Arc::new(crate::testing::temp_state("team_contain_watch").await);
        state.create_thread("member", "test").await.unwrap();
        let scope = ToolScope::new(&own, &own).unwrap();
        let context = ToolContext {
            state: Some(Arc::clone(&state)),
            thread_id: "member".into(),
            ..crate::testing::tool_context(&scope)
        };
        let closed = Closed {
            own: own.clone(),
            main: main.clone(),
            others: Vec::new(),
        };

        let quiet = closed.watch().await.unwrap();
        std::fs::write(own.join("mine.rs"), "in the worktree\n").unwrap();
        assert_eq!(quiet.record(&context).await, None);

        let watch = closed.watch().await.unwrap();
        std::fs::write(main.join("src/alpha.rs"), "alpha\n").unwrap();
        let note = watch.record(&context).await.unwrap();
        assert!(note.contains("src/alpha.rs"), "{note}");
        assert!(note.contains(&own.display().to_string()), "{note}");
        let kept: Vec<(String, String)> =
            sqlx::query_as("SELECT project, path FROM changes WHERE thread_id = 'member'")
                .fetch_all(&state.pool)
                .await
                .unwrap();
        assert_eq!(
            kept,
            [(
                main.to_string_lossy().into_owned(),
                "src/alpha.rs".to_owned()
            )]
        );
        assert_eq!(
            std::fs::read_to_string(main.join("src/alpha.rs")).unwrap(),
            "alpha\n"
        );
        assert_eq!(
            std::fs::read_to_string(main.join("src/kept.rs")).unwrap(),
            "the user's\n"
        );
    }

    /// A worktree inside the user's checkout is still the member's own.
    #[test]
    fn a_worktree_inside_the_checkout_stays_open() {
        let closed = Closed {
            own: PathBuf::from("/w/repo/.worktrees/team-1"),
            main: PathBuf::from("/w/repo"),
            others: Vec::new(),
        };
        let own = Path::new("/w/repo/.worktrees/team-1");
        assert_eq!(
            closed.refusal("cd /w/repo/.worktrees/team-1/src", own),
            None
        );
        assert!(closed.refusal("cd ../..", own).is_some());
    }
}
