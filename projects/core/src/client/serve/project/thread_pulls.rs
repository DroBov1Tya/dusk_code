//! The pull requests of each chat, kept up to date beside the loop. A project's chats and
//! their agents are looked through for new links when its repository status was read and
//! when one of them got a message, and the pull requests of the branches they work on are
//! kept for them; each kept pull request takes what that status says of it, or is read
//! once from the forge until it is merged or closed. No reads of their own: they ride on
//! the tracker's. Before a forge answered, links to a github.com remote are still kept,
//! their state unknown until it does.

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use anyhow::Result;
use dusk_protocol::{client::Event, project::PullStatus, thread::ThreadEvent};
use parking_lot::Mutex;
use tracing::debug;

use super::super::{Subscribers, publish::publish, pulls::fetch};
use crate::{
    project::{self, forge},
    runtime::Runtime,
    state::slim_pull as slim,
};

/// Reads of pull requests no status lists, at most, each time the chats are brought up
/// to date; the rest, tried least lately first, wait for the next time.
const MAX_READS: usize = 8;

/// The projects whose chats are being brought up to date, each with whether it was asked
/// again meanwhile: one pass at a time per project, and one more after it when asked.
#[derive(Clone, Default)]
pub(in crate::client::serve) struct Syncs(Arc<Mutex<HashMap<String, bool>>>);

impl Syncs {
    /// True when the caller is to make the pass; else the one under way makes another.
    fn begin(&self, id: &str) -> bool {
        let mut passes = self.0.lock();
        match passes.get_mut(id) {
            Some(again) => {
                *again = true;
                false
            }
            None => {
                passes.insert(id.to_owned(), false);
                true
            }
        }
    }

    /// True when another pass was asked for while this one ran.
    fn again(&self, id: &str) -> bool {
        let mut passes = self.0.lock();
        if passes.get(id) == Some(&true) {
            passes.insert(id.to_owned(), false);
            return true;
        }
        passes.remove(id);
        false
    }
}

/// Brings the pull requests of project `id`'s chats up to date and tells the clients of
/// each chat whose list changed. A failure is logged: the next status tries again.
pub(in crate::client::serve) async fn sync(
    runtime: &Runtime,
    tracker: &forge::Tracker,
    subscribers: &Subscribers,
    syncs: &Syncs,
    id: &str,
) {
    if !syncs.begin(id) {
        return;
    }
    loop {
        if let Err(error) = try_sync(runtime, tracker, subscribers, id).await {
            debug!("pull requests of the chats of {id} not brought up to date: {error:#}");
        }
        if !syncs.again(id) {
            break;
        }
    }
}

async fn try_sync(
    runtime: &Runtime,
    tracker: &forge::Tracker,
    subscribers: &Subscribers,
    id: &str,
) -> Result<()> {
    let project = project::find(runtime.state(), id).await?;
    let dir = project.dir.to_string_lossy().into_owned();
    let served = tracker.served(id);
    let (repository, prefix) = match &served {
        Some(served) => (served.repository.clone(), served.pull_prefix.clone()),
        // No forge answered yet, or none can be asked: links are kept all the same, and
        // read once one answers.
        None => match forge::Remote::of(&project.dir).await {
            Some(remote) => match remote.known_pull_prefix() {
                Some(prefix) => (remote.path, prefix),
                None => return Ok(()),
            },
            None => return Ok(()),
        },
    };
    let (repository, prefix) = (&repository, &prefix);
    let listed: &[PullStatus] = served.as_ref().map_or(&[], |served| &served.pulls);
    // What each number came to in this pass, and whether the forge answered it has none.
    let mut read: HashMap<u64, (Option<PullStatus>, bool)> = HashMap::new();
    let mut reads = 0;
    for state in runtime.states() {
        let linked = state.find_pull_links(&dir, repository, prefix).await?;
        let mut changed: HashSet<String> = linked.into_iter().collect();
        changed.extend(state.link_branch_pulls(&dir, repository, listed).await?);
        for kept in state.folder_pulls(&dir, repository).await? {
            let known = listed.iter().find(|pull| pull.number == kept.number);
            let now = match known {
                Some(pull) => Some(pull.clone()),
                // Nothing to read with before a forge answered.
                None if kept.settled() || served.is_none() => None,
                None => {
                    let (pull, missed) = match read.get(&kept.number) {
                        Some(answer) => answer.clone(),
                        // A look-up may start a read, which must then be made: it is
                        // not begun once the reads of this pass are spent.
                        None if reads >= MAX_READS => continue,
                        None => {
                            let look = tracker.look_up(id, kept.number);
                            let forge_read = matches!(look, forge::Look::Read);
                            reads += usize::from(forge_read);
                            let fetched = fetch(look, runtime, tracker, id, kept.number, prefix);
                            // Only the forge saying there is none is a miss: a read that
                            // failed (signed out, rate limited, offline) says nothing.
                            let answer = match fetched.await {
                                Ok(pull) => {
                                    let missed = forge_read && pull.is_none();
                                    (pull, missed)
                                }
                                Err(error) => {
                                    debug!("{error:#}");
                                    (None, false)
                                }
                            };
                            read.insert(kept.number, answer.clone());
                            answer
                        }
                    };
                    state
                        .tried_thread_pull(&kept.thread_id, repository, kept.number, missed)
                        .await?;
                    pull
                }
            };
            if let Some(pull) = now.map(slim)
                && kept.pull.as_ref() != Some(&pull)
            {
                state
                    .set_thread_pull(&kept.thread_id, repository, &pull)
                    .await?;
                changed.insert(kept.thread_id);
            }
        }
        for thread_id in changed {
            let pulls = state.thread_pulls(&thread_id).await?;
            tell(subscribers, thread_id, pulls);
        }
    }
    Ok(())
}

/// A chat, or an agent under it, got a message: its project's chats are looked through,
/// and its status is read where the forge has not named the prefix of its pulls yet.
pub(in crate::client::serve) async fn chat_spoke(
    runtime: &Runtime,
    tracker: &forge::Tracker,
    subscribers: &Subscribers,
    syncs: &Syncs,
    thread_id: &str,
) {
    let state = runtime.state_of(thread_id).await;
    let Ok(chat) = state.root_thread(thread_id).await else {
        return;
    };
    let Ok(Some(thread)) = state.load_thread(&chat).await else {
        return;
    };
    let Some(dir) = thread.project else {
        return;
    };
    let projects = match runtime.state().list_projects().await {
        Ok(projects) => projects,
        Err(error) => {
            debug!("projects not read for the pulls of {thread_id}: {error:#}");
            return;
        }
    };
    let Some(project) = projects
        .into_iter()
        .find(|project| project.dir.to_string_lossy() == dir)
    else {
        return;
    };
    if tracker.served(&project.id).is_none() {
        tracker.changed(&project.id);
    }
    sync(runtime, tracker, subscribers, syncs, &project.id).await;
}

/// Tells every client listing the chat its pull requests now.
pub(in crate::client::serve) fn tell(
    subscribers: &Subscribers,
    thread_id: String,
    pulls: Vec<dusk_protocol::project::ThreadPull>,
) {
    let event = Event::Thread {
        thread_id,
        event: Box::new(ThreadEvent::Pulls(pulls)),
    };
    publish(subscribers, event);
}
