//! Starting a thread: its workspace folder, its record and its system prompt, which is
//! the mode's for a chat, MAIN mode's for the general agent, and the agent's own text for
//! others.

pub use dusk_protocol::thread::{agent_name, fnv1a};
use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail};
use tracing::warn;
use uuid::Uuid;

use crate::{
    catalog::modes::Modes,
    init::create_private_dir,
    init::paths::Paths,
    message::sources::FOLDER as SOURCES,
    state::{State, Thread},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartedThread {
    pub thread_id: String,
    /// An agent's name; `None` for a chat.
    pub name: Option<String>,
    /// Where the agent keeps temporary and downloaded files for this thread.
    pub workspace: PathBuf,
}

/// Stands for a chat's prompt when its mode has none; never sent to the model.
pub const NO_PROMPT: &str = "(no prompt)";
/// Introduces a /fork summary to the model in the new thread; it also tells a summary
/// from a prompt among the system messages.
pub const FORK_INTRO: &str = "This thread goes on from an earlier one, described below. Its \
messages are not here; work from this description.\n\n";

/// Where an agent's folder sits inside its chat's.
const AGENTS_FOLDER: &str = "agents";

/// Where a thread's files are: the folder it was given, or, for a thread from before
/// folders were named by date, the one named by its ID.
pub async fn workspace(state: &State, paths: &Paths, thread_id: &str) -> Result<PathBuf> {
    match state.thread_folder(thread_id).await? {
        Some(folder) => paths.workspace_folder(&folder),
        None => paths.thread_workspace(thread_id),
    }
}

/// A new chat's folder, named by the day for people to find it: `03_11_2026`, then
/// `03_11_2026-1` and on for later chats that day. Made here, so two chats starting at
/// once cannot take the same name.
fn new_chat_folder(paths: &Paths) -> Result<(String, PathBuf)> {
    create_private_dir(paths.workspace_root())?;
    let day = chrono::Local::now().format("%d_%m_%Y").to_string();
    for number in 0..10_000 {
        let folder = match number {
            0 => day.clone(),
            number => format!("{day}-{number}"),
        };
        let path = paths.workspace_folder(&folder)?;
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        match builder.create(&path) {
            Ok(()) => return Ok((folder, path)),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            Err(_) => bail!("cannot create the chat's folder"),
        }
    }
    bail!("too many chats today for a folder of their own")
}

/// `cwd` as the one name a folder goes by, however it was reached.
pub fn project_dir(cwd: &Path) -> String {
    cwd.canonicalize()
        .unwrap_or_else(|_| cwd.to_owned())
        .to_string_lossy()
        .into_owned()
}

/// The folder is created first, so a failed write leaves an empty folder rather than a
/// thread without one. A chat's first message is the prompt of the mode it starts in.
pub async fn start_thread(
    state: &State,
    paths: &Paths,
    source: &str,
    mode: &str,
    cwd: &Path,
) -> Result<StartedThread> {
    // A chat in an archived project's folder would be hidden and refuse its first message.
    state.ensure_folder_not_archived(&project_dir(cwd)).await?;
    let prompt = Modes::new(&paths.modes_dir()).prompt(mode)?;
    let thread_id = Uuid::now_v7().to_string();
    let (folder, workspace) = new_chat_folder(paths)?;
    state.create_thread(&thread_id, source).await?;
    state.set_thread_folder(&thread_id, &folder).await?;
    state
        .set_thread_project(&thread_id, &project_dir(cwd))
        .await?;
    let prompt = prompt.as_deref().unwrap_or(NO_PROMPT);
    state.add_system_message(&thread_id, prompt).await?;
    Ok(StartedThread {
        thread_id,
        name: None,
        workspace,
    })
}

/// A chat that holds `from`'s history up to `message_id`, in its project and mode, with
/// its own folder and a copy of the attached files the copied messages name.
pub async fn start_fork(
    state: &State,
    paths: &Paths,
    source: &str,
    from: &str,
    message_id: &str,
) -> Result<StartedThread> {
    let original = state
        .load_thread(from)
        .await?
        .context("no such thread to fork")?;
    // A fork lands in its chat's folder: not while that folder's project is archived.
    if let Some(project) = &original.project {
        state.ensure_folder_not_archived(project).await?;
    }
    let thread_id = Uuid::now_v7().to_string();
    let (folder, workspace) = new_chat_folder(paths)?;
    state.create_thread(&thread_id, source).await?;
    state.set_thread_folder(&thread_id, &folder).await?;
    if let Some(project) = &original.project {
        state.set_thread_project(&thread_id, project).await?;
    }
    if let Some(mode) = state.chat_mode(from).await? {
        state.set_chat_mode(&thread_id, &mode).await?;
    }
    state.copy_history(from, &thread_id, message_id).await?;
    let title = original.title.as_deref().unwrap_or("Chat");
    state
        .set_title(&thread_id, &format!("{title} (fork)"))
        .await?;
    if let Some(from_folder) = state.thread_folder(from).await? {
        copy_sources(&paths.workspace_folder(&from_folder)?, &workspace);
    }
    Ok(StartedThread {
        thread_id,
        name: None,
        workspace,
    })
}

/// The attached files go along; one that cannot be copied is logged, not fatal, since
/// the history is already stored.
fn copy_sources(from: &Path, to: &Path) {
    let (from, to) = (from.join(SOURCES), to.join(SOURCES));
    let Ok(entries) = fs::read_dir(&from) else {
        return;
    };
    if let Err(error) = fs::create_dir_all(&to) {
        warn!("fork: cannot create the sources folder: {error}");
        return;
    }
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        // Plain files only: a link could reach outside the chat's folder.
        if kind.is_file()
            && let Err(error) = fs::copy(entry.path(), to.join(entry.file_name()))
        {
            warn!("fork: cannot copy a source: {error}");
        }
    }
}

/// A thread for `agent` under the thread that asks it, with `prompt` as its system prompt.
pub async fn start_agent_thread(
    state: &State,
    paths: &Paths,
    parent: &str,
    agent: &str,
    prompt: Option<String>,
) -> Result<StartedThread> {
    start_under(state, paths, parent, agent, prompt, false).await
}

/// A thread a team makes under its lead for one task, working as `role`: an agent's
/// thread in everything but who made it, which its record says.
pub async fn start_member_thread(
    state: &State,
    paths: &Paths,
    lead: &str,
    role: &str,
    prompt: Option<String>,
) -> Result<StartedThread> {
    start_under(state, paths, lead, role, prompt, true).await
}

async fn start_under(
    state: &State,
    paths: &Paths,
    parent: &str,
    agent: &str,
    prompt: Option<String>,
    member: bool,
) -> Result<StartedThread> {
    // The name comes from the ID, so a new ID gives a sibling's name a way out.
    let taken: Vec<String> = state
        .agent_threads(parent)
        .await?
        .into_iter()
        .map(|thread| display_name(&thread))
        .collect();
    let (thread_id, name) = loop {
        let thread_id = Uuid::now_v7().to_string();
        let name = agent_name(&thread_id);
        if !taken.contains(&name) {
            break (thread_id, name);
        }
    };
    // Inside the chat's folder, so a chat's agents stay with it on disk.
    let root = state.root_thread(parent).await?;
    let chat = match state.thread_folder(&root).await? {
        Some(folder) => folder,
        None => root,
    };
    let folder = format!("{chat}/{AGENTS_FOLDER}/{thread_id}");
    let workspace = paths.workspace_folder(&folder)?;
    create_private_dir(&workspace)?;
    match member {
        true => {
            state
                .create_member_thread(&thread_id, parent, agent, &name)
                .await?
        }
        false => {
            state
                .create_agent_thread(&thread_id, parent, agent, &name)
                .await?
        }
    };
    state.set_thread_folder(&thread_id, &folder).await?;
    if let Some(prompt) = prompt.filter(|prompt| !prompt.trim().is_empty()) {
        state.add_system_message(&thread_id, &prompt).await?;
    }
    Ok(StartedThread {
        thread_id,
        name: Some(name),
        workspace,
    })
}

/// What a thread goes by: its stored name, or for a thread older than names, the one its
/// ID gives.
pub fn display_name(thread: &Thread) -> String {
    thread
        .name
        .clone()
        .unwrap_or_else(|| agent_name(&thread.id))
}

/// Reads a prompt file such as MAIN.md; a missing or blank file means no prompt.
pub fn read_prompt(path: &Path) -> Result<Option<String>> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let prompt = match fs::read_to_string(path) {
        Ok(prompt) => prompt,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(_) => bail!("cannot read {name} as UTF-8 text"),
    };
    Ok(Some(prompt).filter(|prompt| !prompt.trim().is_empty()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{temp_paths, temp_state};

    #[tokio::test]
    async fn chats_are_filed_by_day_and_agents_inside_them() {
        let (state, paths) = (temp_state("folders").await, temp_paths("folders"));
        let cwd = std::env::temp_dir();
        let first = start_thread(&state, &paths, "test", "MAIN", &cwd)
            .await
            .unwrap();
        let second = start_thread(&state, &paths, "test", "MAIN", &cwd)
            .await
            .unwrap();
        let day = chrono::Local::now().format("%d_%m_%Y").to_string();
        assert_eq!(first.workspace, paths.workspace_root().join(&day));
        assert_eq!(
            second.workspace,
            paths.workspace_root().join(format!("{day}-1"))
        );
        let agent = start_agent_thread(&state, &paths, &second.thread_id, "general", None)
            .await
            .unwrap();
        let inside = second.workspace.join(AGENTS_FOLDER).join(&agent.thread_id);
        assert_eq!(agent.workspace, inside);
        assert!(inside.is_dir());
        let found = workspace(&state, &paths, &agent.thread_id).await.unwrap();
        assert_eq!(found, inside);
        // A thread from before dated folders keeps the one named by its ID.
        state.create_thread("older", "test").await.unwrap();
        let older = workspace(&state, &paths, "older").await.unwrap();
        assert_eq!(older, paths.workspace_root().join("older"));
    }

    /// A new chat starts read, and so does a fork of an unread one: nothing in it is new
    /// to the user who made it.
    #[tokio::test]
    async fn a_new_chat_and_a_fork_start_read() {
        let (state, paths) = (temp_state("start_read").await, temp_paths("start_read"));
        let cwd = std::env::temp_dir();
        let chat = start_thread(&state, &paths, "test", "MAIN", &cwd)
            .await
            .unwrap();
        let unread = |id: String| {
            let state = &state;
            async move { state.load_thread(&id).await.unwrap().unwrap().unread }
        };
        assert!(!unread(chat.thread_id.clone()).await);
        let message = state
            .add_user_message(&chat.thread_id, "go", "go")
            .await
            .unwrap();
        assert!(state.mark_unread(&chat.thread_id).await.unwrap());
        let fork = start_fork(&state, &paths, "test", &chat.thread_id, &message.message_id)
            .await
            .unwrap();
        assert!(!unread(fork.thread_id).await);
        assert!(unread(chat.thread_id).await, "the original keeps its mark");
    }
}
