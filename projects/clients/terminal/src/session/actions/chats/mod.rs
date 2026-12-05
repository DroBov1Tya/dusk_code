//! The chats list's requests (search, rename, delete, pins, every project's chats), the
//! transcript's (fork from a message, run a shell block, a skill change's diff and undo,
//! a message taken back from the core) and the welcome's.
//! Putting a chat away and the archive's own view are in `archive`.

mod archive;

use std::env;

use dusk_core::client::Client;
use dusk_protocol::client::{Answer, Command, Switch};

use crate::app::{App, ChatAction, Panel, ThreadList, sheet::Sheet};
use crate::session::{
    answers::preview,
    prefs::Prefs,
    runs,
    thread::{self, OpenThread, close, show_skill_changes},
    welcome,
};

pub async fn apply(
    client: &Client,
    app: &mut App,
    open: &mut Option<OpenThread>,
    action: ChatAction,
) {
    match action {
        ChatAction::Search(words) => search(client, app, words).await,
        ChatAction::Rename { thread_id, title } => rename(client, app, thread_id, title).await,
        ChatAction::Delete(thread_id) => delete(client, app, open, thread_id).await,
        ChatAction::Pin { thread_id, pinned } => {
            let prefs = Prefs::change(|prefs| prefs.pin(&thread_id, pinned));
            if let Some(Panel::Threads(list)) = &mut app.panel {
                list.view.pinned = prefs.pinned;
                list.choose(Some(&thread_id));
            }
        }
        ChatAction::List { all } => list(client, app, all).await,
        ChatAction::ForkAt(message_id) => fork_at(client, app, open, message_id).await,
        ChatAction::Run { run, command } => {
            // A `!` line typed before the first message opens the chat as that would.
            if app.thread_id.is_none()
                && let Err(error) = thread::ensure_open(client, app, open).await
            {
                app.transcript
                    .finish_run(run, Err(format!("cannot open a chat: {error:#}")));
                return;
            }
            let Some(thread_id) = app.thread_id.clone() else {
                return;
            };
            if let Err(error) = runs::run(thread_id, command, run) {
                app.transcript.finish_run(run, Err(error));
            }
        }
        ChatAction::StopRun(run) => {
            if let Some(thread_id) = app.thread_id.clone() {
                runs::stop(thread_id, run);
            }
        }
        ChatAction::SkillDiff(id) => skill_diff(client, app, id).await,
        ChatAction::UndoSkill(id) => undo_skill(client, app, id).await,
        ChatAction::Unqueue => unqueue(client, app).await,
        ChatAction::DefaultAccess(policy) => {
            if let Err(error) = client
                .settings()
                .switch(Switch::Approvals(policy), true)
                .await
            {
                app.error(format!("cannot save the access mode: {error:#}"));
            }
        }
        ChatAction::Archive(action) => archive::apply(client, app, open, action).await,
        ChatAction::WelcomeDone => {
            welcome::closed();
            Prefs::change(|prefs| prefs.welcome_done = true);
        }
    }
}

/// The messages that hold `words`, kept only while the box still says them.
async fn search(client: &Client, app: &mut App, words: String) {
    match client.threads().search(&words).await {
        Ok(found) => {
            if let Some(Panel::Threads(list)) = &mut app.panel
                && list.view.query.as_deref().map(str::trim) == Some(words.as_str())
            {
                list.view.found = (words, found);
                list.clamp();
            }
        }
        Err(error) => app.error(format!("cannot search the chats: {error:#}")),
    }
}

async fn rename(client: &Client, app: &mut App, thread_id: String, title: String) {
    if let Err(error) = client.threads().rename(&thread_id, &title).await {
        app.flash = Some(format!("cannot rename the chat: {error:#}"));
        return;
    }
    if app.thread_id.as_deref() == Some(thread_id.as_str()) {
        app.title = Some(title.clone());
    }
    if let Some(Panel::Threads(list)) = &mut app.panel
        && let Some(thread) = list
            .threads
            .iter_mut()
            .find(|thread| thread.id == thread_id)
    {
        thread.title = Some(title);
    }
    app.flash = Some("Renamed".into());
}

/// Erases a chat. The one on screen closes first and a new chat takes its place; one
/// another tab holds is left to that tab.
async fn delete(client: &Client, app: &mut App, open: &mut Option<OpenThread>, thread_id: String) {
    if app.tab_of(&thread_id).is_some() {
        app.flash = Some("This chat is open in another tab; close that tab first".into());
        return;
    }
    let shown = app.thread_id.as_deref() == Some(thread_id.as_str());
    if shown {
        close(client, open.take()).await;
    }
    if let Err(error) = client.threads().delete(&thread_id).await {
        // The chat stays on screen; its next message opens it again.
        if shown {
            let mut kept = OpenThread::new(thread_id);
            kept.ended = true;
            *open = Some(kept);
        }
        app.flash = Some(format!("cannot delete the chat: {error:#}"));
        return;
    }
    let panel = app.panel.take();
    if shown {
        app.open(None, None, &[]);
    }
    app.panel = panel;
    Prefs::change(|prefs| prefs.pin(&thread_id, false));
    if let Some(Panel::Threads(list)) = &mut app.panel {
        list.threads.retain(|thread| thread.id != thread_id);
        list.view.pinned.retain(|id| *id != thread_id);
        list.view
            .found
            .1
            .retain(|found| found.thread_id != thread_id);
        list.clamp();
        if let Some(chosen) = list.chosen_thread().map(|thread| thread.id.clone()) {
            preview(client, app, chosen).await;
        }
    }
    app.flash = Some("Deleted".into());
}

/// This folder's chats, or every project's, most recent first; subagents' threads are
/// reached from their chat, not here.
async fn list(client: &Client, app: &mut App, all: bool) {
    let threads = match all {
        true => client.threads().list().await.map(|mut threads| {
            threads.retain(|thread| thread.parent_thread_id.is_none());
            threads.sort_by_key(|thread| std::cmp::Reverse(thread.active_at));
            threads
        }),
        false => {
            let cwd = env::current_dir().ok();
            match client.command(Command::Resume { cwd }).await {
                Ok(Answer::Threads(threads)) => Ok(threads),
                Ok(other) => Err(anyhow::anyhow!("the core answered {other:?}")),
                Err(error) => Err(error),
            }
        }
    };
    let threads = match threads {
        Ok(threads) => threads,
        Err(error) => return app.error(format!("cannot list the chats: {error:#}")),
    };
    // The list was closed meanwhile: nothing to show it in.
    if !matches!(app.panel, Some(Panel::Threads(_))) {
        return;
    }
    let Some(Panel::Threads(old)) = app.panel.take() else {
        return;
    };
    let mut list = ThreadList::new(threads, app.thread_id.as_deref(), old.view.pinned);
    list.view.all = all;
    list.view.query = old.view.query;
    list.view.found = old.view.found;
    list.clamp();
    let chosen = list.chosen_thread().map(|thread| thread.id.clone());
    app.panel = Some(Panel::Threads(list));
    if let Some(thread_id) = chosen {
        preview(client, app, thread_id).await;
    }
}

/// A new chat holding the shown one's history up to and including the message, shown
/// in place of it once the core made it.
async fn fork_at(
    client: &Client,
    app: &mut App,
    open: &mut Option<OpenThread>,
    message_id: String,
) {
    let Some(from) = app.thread_id.clone() else {
        return;
    };
    let threads = client.threads();
    // The fork works in the folder of the chat it came from, as the desktop's.
    let listed = threads.list().await.unwrap_or_default();
    let folder = listed
        .iter()
        .find(|thread| thread.id == from)
        .and_then(|thread| thread.project.clone());
    let cwd = match folder.map_or_else(env::current_dir, |folder| Ok(folder.into())) {
        Ok(cwd) => cwd,
        Err(error) => return app.error(format!("cannot fork: {error}")),
    };
    let thread_id = match threads.fork_at(&from, &message_id, cwd).await {
        Ok(thread_id) => thread_id,
        Err(error) => return app.error(format!("cannot fork: {error:#}")),
    };
    close(client, open.take()).await;
    let history = threads.messages(&thread_id).await.unwrap_or_default();
    let title = threads
        .list()
        .await
        .ok()
        .and_then(|list| list.into_iter().find(|thread| thread.id == thread_id))
        .and_then(|thread| thread.title);
    app.open(Some(thread_id.clone()), title, &history);
    show_skill_changes(client, app, &thread_id).await;
    *open = Some(OpenThread::new(thread_id));
    app.flash = Some("Forked: a new chat goes on from that message".into());
}

async fn skill_diff(client: &Client, app: &mut App, id: i64) {
    let Some(change) = app
        .transcript
        .skill_changes()
        .iter()
        .find(|change| change.id == id)
        .cloned()
    else {
        return;
    };
    let (diff, error) = match client.catalog().skill_diff(id).await {
        Ok(diff) => (Some(diff), None),
        // A viewer of a shared chat gets the row, not the diff.
        Err(error) => (None, Some(format!("{error:#}"))),
    };
    app.panel = Some(Panel::Sheet(Box::new(Sheet::SkillDiff {
        change,
        diff,
        error,
        row: 0,
    })));
}

async fn undo_skill(client: &Client, app: &mut App, id: i64) {
    match client.catalog().undo_skill_change(id).await {
        Ok(change) => {
            if let Some(Panel::Sheet(sheet)) = &mut app.panel
                && let Sheet::SkillDiff { change: shown, .. } = sheet.as_mut()
                && shown.id == change.id
            {
                *shown = change.clone();
            }
            app.transcript.skill_undone(change);
            app.flash = Some("The skill is back as it was before the change".into());
        }
        Err(error) => app.flash = Some(format!("cannot undo the change: {error:#}")),
    }
}

/// Up over the empty box: the newest message the core holds comes back into it.
async fn unqueue(client: &Client, app: &mut App) {
    let Some(thread_id) = app.thread_id.clone() else {
        return;
    };
    match client.threads().unqueue(&thread_id).await {
        Ok(Some(text)) => {
            app.transcript.unqueued(true);
            app.input.set(text);
        }
        // Taken in already: it shows in the chat.
        Ok(None) => app.transcript.unqueued(false),
        Err(error) => app.error(format!("cannot take the message back: {error:#}")),
    }
}
