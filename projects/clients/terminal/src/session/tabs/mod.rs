//! The threads of the tabs not on screen. Each stays open in the core with its turn
//! running; the core sends every client the events of every open thread, and each event
//! goes to the tab of its thread. Closing a tab stops nothing: a thread still at work is
//! closed in the core once its work ends.
//!
//! Which tabs were open at the last exit, to open again, is kept by `saved`.

mod saved;

pub use saved::SavedTabs;

use std::collections::{HashMap, HashSet};

use dusk_core::client::Client;
use dusk_protocol::{
    client::Event as CoreEvent,
    thread::{ThreadEvent, TurnStatus},
};

use super::thread::{OpenThread, close, send};
use crate::app::{Action, App, ChatAction, MAX_TABS, TabMove, archive::ArchiveAction};
use saved::Tabs;

/// The open threads of the tabs not on screen, by thread id; the shown one is `open`.
pub type Held = HashMap<String, OpenThread>;

/// Does what a tab action asks, and shows an already open thread in its tab; any other
/// action is handed back.
pub async fn take(
    client: &Client,
    app: &mut App,
    open: &mut Option<OpenThread>,
    held: &mut Held,
    action: Action,
) -> Action {
    match action {
        Action::Tab(TabMove::Close) => close_shown(client, app, open, held).await,
        Action::Tab(TabMove::CloseAt(place)) => close_at(client, app, open, held, place).await,
        Action::Tab(step) => switch(app, open, held, |app| match step {
            TabMove::New => {
                app.new_tab();
            }
            TabMove::Next => app.step_tab(true),
            TabMove::Previous => app.step_tab(false),
            TabMove::Go(place) => app.go_tab(place),
            TabMove::Close | TabMove::CloseAt(_) => {}
        }),
        Action::OpenInTab(thread_id) if app.thread_id.as_deref() == Some(&thread_id) => {}
        Action::OpenInTab(thread_id) => match app.tab_of(&thread_id) {
            Some(index) if app.tabs[index].closed && !app.room_for_tab() => {}
            Some(index) => switch(app, open, held, |app| {
                app.tabs[index].closed = false;
                app.select_tab(index);
            }),
            None if !app.room_for_tab() => {}
            None => {
                switch(app, open, held, |app| {
                    app.new_tab();
                });
                return Action::OpenThread(thread_id);
            }
        },
        Action::OpenThread(thread_id) if app.thread_id.as_deref() != Some(&thread_id) => {
            match app.tab_of(&thread_id) {
                Some(index) if app.tabs[index].closed && !app.room_for_tab() => {}
                Some(index) => switch(app, open, held, |app| {
                    app.tabs[index].closed = false;
                    app.select_tab(index);
                }),
                None => return Action::OpenThread(thread_id),
            }
        }
        // A chat another tab holds is archived too: that tab lets go of it and starts a
        // new chat, so the archive below finds it in no tab. Its thread is not closed
        // here, which would stop its turn as the user's stop: the archive closes it
        // and says what it stopped.
        Action::Chats(ChatAction::Archive(ArchiveAction::Chat(thread_id)))
            if app.thread_id.as_deref() != Some(&thread_id) && app.tab_of(&thread_id).is_some() =>
        {
            if let Some(index) = app.tab_of(&thread_id) {
                held.remove(&thread_id);
                app.empty_tab(index, ARCHIVED_IN_TAB);
            }
            return Action::Chats(ChatAction::Archive(ArchiveAction::Chat(thread_id)));
        }
        other => return other,
    }
    Action::None
}

/// What a tab says when its chat was archived from another tab's chats list.
const ARCHIVED_IN_TAB: &str =
    "The chat of this tab was archived; restore it from the archive (Ctrl+L, A) to write there";

/// Gives an event to the tab of its thread; those of threads in no tab are dropped.
pub fn route(app: &mut App, open: &mut Option<OpenThread>, held: &mut Held, event: CoreEvent) {
    let (thread_id, event) = match event {
        CoreEvent::Thread { thread_id, event } => (thread_id, Some(*event)),
        CoreEvent::Ended { thread_id } => (thread_id, None),
        // Another client archived the chat on screen: the core closed it, and said so
        // before this. A message to it would only be refused.
        CoreEvent::ArchiveChanged {
            thread_id: Some(thread_id),
        } => {
            if open
                .as_ref()
                .is_some_and(|thread| thread.thread_id == thread_id && thread.ended)
            {
                app.flash = Some(
                    "This chat was archived; restore it from the archive (Ctrl+L, A) to write here"
                        .into(),
                );
            }
            return;
        }
        _ => return,
    };
    if let Some(thread) = open.as_mut().filter(|thread| thread.thread_id == thread_id) {
        return show(app, thread, event);
    }
    let (Some(index), Some(thread)) = (app.tab_of(&thread_id), held.get_mut(&thread_id)) else {
        return;
    };
    let finished = matches!(
        event,
        None | Some(ThreadEvent::TurnFinished(_) | ThreadEvent::Failed(_))
    );
    let failed = match &event {
        Some(ThreadEvent::Failed(_)) => true,
        Some(ThreadEvent::TurnFinished(turn)) => turn.status == TurnStatus::Failed,
        _ => false,
    };
    let asks = matches!(
        event,
        Some(ThreadEvent::Approval(_) | ThreadEvent::Question(_))
    );
    app.in_tab(index, |app| show(app, thread, event));
    let room = app.strip().len() < MAX_TABS;
    let tab = &mut app.tabs[index];
    tab.unseen |= finished;
    tab.failed |= failed;
    // Its agent cannot go on without the user: the closed tab comes back, when it fits.
    if asks && tab.closed {
        tab.closed = !room;
        let title = tab.title.as_deref().unwrap_or("a closed tab");
        let note = match room {
            true => format!("{title} asks you something; its tab is back"),
            false => format!("{title} asks you something; close a tab to see it"),
        };
        app.flash = Some(note);
    }
}

/// Sends what waits in the background tabs once their agent is free, and closes the
/// threads of closed tabs whose work has ended.
pub async fn tend(client: &Client, app: &mut App, held: &mut Held) {
    for index in 0..app.tabs.len() {
        let tab = &app.tabs[index];
        if index == app.tab || tab.closed || tab.working() || tab.queued.is_empty() {
            continue;
        }
        let Some(thread) = tab.thread_id.as_ref().and_then(|id| held.remove(id)) else {
            continue;
        };
        let mut thread = Some(thread);
        app.trade_tab(index);
        if let Some(text) = app.release_queue() {
            send(client, app, &mut thread, text, false).await;
        }
        app.trade_tab(index);
        if let Some(thread) = thread {
            held.insert(thread.thread_id.clone(), thread);
        }
    }
    for thread_id in app.forget_closed() {
        close(client, held.remove(&thread_id)).await;
    }
}

/// Opens the tabs of the last run again, each thread in its own tab, and shows the one
/// shown then. Threads deleted since are skipped; one that cannot be opened leaves its
/// tab to the next.
pub async fn restore(
    client: &Client,
    app: &mut App,
    open: &mut Option<OpenThread>,
    held: &mut Held,
    (threads, shown): Tabs,
) {
    if threads.is_empty() {
        return;
    }
    let known: HashSet<String> = match client.threads().list().await {
        Ok(listed) => listed.into_iter().map(|thread| thread.id).collect(),
        Err(error) => {
            tracing::warn!("cannot list the chats to open the last tabs: {error:#}");
            return;
        }
    };
    let mut shown_place = 0;
    for (place, thread_id) in threads.iter().enumerate() {
        if !known.contains(thread_id) {
            continue;
        }
        if app.thread_id.is_some() {
            let mut added = false;
            switch(app, open, held, |app| added = app.new_tab());
            if !added {
                break;
            }
        }
        match OpenThread::resume(client, app, thread_id).await {
            Ok(thread) => {
                *open = Some(thread);
                if place == shown {
                    shown_place = app.shown_place();
                }
            }
            Err(error) => tracing::warn!("cannot open a tab of the last run: {error:#}"),
        }
    }
    switch(app, open, held, |app| app.go_tab(shown_place));
    app.flash = None;
}

/// Shows the thread the client was started for: in its tab when one holds it, else in a
/// new tab, or in the shown one when no other fits.
pub async fn open_asked(
    client: &Client,
    app: &mut App,
    open: &mut Option<OpenThread>,
    held: &mut Held,
    thread_id: String,
) -> anyhow::Result<()> {
    if let Some(index) = app.tab_of(&thread_id) {
        switch(app, open, held, |app| app.select_tab(index));
    }
    if app.thread_id.as_deref() == Some(&thread_id) {
        return Ok(());
    }
    if app.thread_id.is_some() {
        switch(app, open, held, |app| {
            app.new_tab();
        });
        app.flash = None;
    }
    close(client, open.take()).await;
    *open = Some(OpenThread::resume(client, app, &thread_id).await?);
    Ok(())
}

fn show(app: &mut App, thread: &mut OpenThread, event: Option<ThreadEvent>) {
    match event {
        Some(event) => thread.apply(app, event),
        None => {
            thread.ended = true;
            app.error("the thread stopped; the next message opens it again");
            app.stop_work();
        }
    }
}

/// Moves to another tab with `step`, keeping the open thread of the one left.
fn switch(
    app: &mut App,
    open: &mut Option<OpenThread>,
    held: &mut Held,
    step: impl FnOnce(&mut App),
) {
    if let Some(thread) = open.take() {
        held.insert(thread.thread_id.clone(), thread);
    }
    step(app);
    *open = app.thread_id.as_ref().and_then(|id| held.remove(id));
}

/// Closes the tab at `place` on the strip; another than the shown one is brought in to
/// be closed, then the one shown before comes back.
async fn close_at(
    client: &Client,
    app: &mut App,
    open: &mut Option<OpenThread>,
    held: &mut Held,
    place: usize,
) {
    let Some(&index) = app.strip().get(place) else {
        return;
    };
    let shown = app.tab;
    if index == shown {
        return close_shown(client, app, open, held).await;
    }
    switch(app, open, held, |app| app.select_tab(index));
    let tabs = app.tabs.len();
    close_shown(client, app, open, held).await;
    let back = match app.tabs.len() < tabs && shown > index {
        true => shown - 1,
        false => shown,
    };
    switch(app, open, held, |app| app.select_tab(back));
}

/// Closes the shown tab. A thread at work stays open, off the strip, until its work
/// ends; what waits to be sent goes to the core's own queue first.
async fn close_shown(
    client: &Client,
    app: &mut App,
    open: &mut Option<OpenThread>,
    held: &mut Held,
) {
    let keep = app.working();
    if keep && let Some(text) = app.release_queue() {
        send(client, app, open, text, false).await;
    }
    let leaving = open.take();
    if !app.close_tab(keep) {
        *open = leaving;
        return;
    }
    match leaving {
        Some(thread) if keep => {
            held.insert(thread.thread_id.clone(), thread);
        }
        thread => close(client, thread).await,
    }
    *open = app.thread_id.as_ref().and_then(|id| held.remove(id));
}
