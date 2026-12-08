//! Requests about one thread: opening, sending, pinning, closing.

use super::super::publish::{publish, send_to};
use super::super::{CLOSE_TIMEOUT, OpenThread, Running, Server};
use super::super::{ClientId, Shown};
use super::super::{thread_pulls, unread};
use crate::runtime::ThreadHandle;
use anyhow::{Context, Result, bail, ensure};
use dusk_protocol::client::{Event, Response, ThreadRequest};
use dusk_protocol::config::ApprovalPolicy;
use dusk_protocol::thread::{ProposalState, ThreadEvent, TurnWait};
use parking_lot::Mutex;
use std::{
    collections::HashSet,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use tracing::warn;

/// For a client bound to chats that asks to open one with no folder stored.
const NO_FOLDER: &str = "this chat cannot be opened from this client";

/// What a chat's event does to the suggestion kept for a client that joins: a new one,
/// none any more, or (`None`) nothing. A subagent's event comes wrapped and changes
/// nothing: only the chat has a user.
pub(in crate::client::serve) fn suggestion_after(event: &ThreadEvent) -> Option<Option<String>> {
    match event {
        ThreadEvent::NextSuggested { text } => Some(Some(text.clone())),
        event if event.ends_suggestion() => Some(None),
        _ => None,
    }
}

impl Server {
    pub(in crate::client::serve) async fn thread(
        &mut self,
        request: ThreadRequest,
    ) -> Result<Response> {
        let runtime = Arc::clone(&self.runtime);
        Ok(match request {
            ThreadRequest::New { cwd, approvals } => {
                let handle = runtime.new_thread(self.source(), &cwd).await?;
                self.open_with(handle, approvals).await?
            }
            ThreadRequest::NewTemporary { cwd, approvals } => {
                let handle = runtime.new_temporary_thread(self.source(), &cwd).await?;
                self.open_with(handle, approvals).await?
            }
            ThreadRequest::Resume { thread_id, cwd } => {
                // A thread another client keeps open runs on; this one just joins it.
                if self
                    .threads
                    .get(&thread_id)
                    .is_some_and(|open| !open.forward.is_finished())
                {
                    // Read before the lock, which no wait may hold.
                    let failure = runtime.last_failure(&thread_id).await?;
                    let agents = runtime.agents_at_work(&thread_id).await?;
                    let goal = runtime.goal(&thread_id).await?;
                    let model = runtime.chat_model_event(&thread_id).await?;
                    let tokens = runtime.tokens_event(&thread_id).await?;
                    let cleared = runtime.cleared_agents_event(&thread_id).await?;
                    let approvals = runtime.waiting_approvals(&thread_id).await;
                    let Some(open) = self.threads.get_mut(&thread_id) else {
                        anyhow::bail!("thread has ended");
                    };
                    open.clients.insert(self.caller);
                    open.orphaned = None;
                    // This client missed the turn's start; it learns the turn runs
                    // without a fold boundary, or waits, with the question it waits on.
                    // The lock keeps it before the end. With no turn running, it sees why
                    // the newest one failed, as the others did.
                    // In the forwarding task's order: the suggestion, then the turn.
                    let suggested = open.suggested.lock();
                    let running = open.running.lock();
                    let events = match (running.clone(), failure) {
                        (Some(Running { turn, question }), _) if turn.waiting.is_some() => {
                            let question = question.map(ThreadEvent::Question);
                            [Some(ThreadEvent::TurnWaiting(turn)), question]
                        }
                        (Some(Running { turn, .. }), _) => {
                            [Some(ThreadEvent::TurnRunning(turn)), None]
                        }
                        (None, Some(failure)) => [Some(ThreadEvent::TurnFailed(failure)), None],
                        (None, None) => [None, None],
                    };
                    let agents = agents.then_some(ThreadEvent::AgentsWorking(true));
                    // The thread told its goal when it opened, before this client came.
                    let goal = goal.map(|goal| ThreadEvent::Goal {
                        goal: Some(goal),
                        note: String::new(),
                        started: None,
                    });
                    let suggestion = suggested
                        .clone()
                        .map(|text| ThreadEvent::NextSuggested { text });
                    // The requests asked before it came, the agents' among them, wait
                    // for an answer it can give.
                    for event in [model, cleared]
                        .into_iter()
                        .chain(events)
                        .chain([tokens, goal, agents, suggestion])
                        .flatten()
                        .chain(approvals)
                    {
                        send_to(
                            &self.subscribers,
                            self.caller,
                            Event::Thread {
                                thread_id: thread_id.clone(),
                                event: Box::new(event),
                            },
                        );
                    }
                    return Ok(Response::Opened { thread_id });
                }
                let cwd = self.resume_folder(&thread_id, cwd).await?;
                self.reopen(&thread_id, &cwd).await?
            }
            ThreadRequest::Fork { summary, cwd } => {
                let handle = runtime.fork_thread(self.source(), &summary, &cwd).await?;
                self.open(handle)
            }
            ThreadRequest::ForkAt {
                thread_id,
                message_id,
                cwd,
            } => {
                let handle = runtime
                    .fork_thread_at(self.source(), &thread_id, &message_id, &cwd)
                    .await?;
                self.open(handle)
            }
            ThreadRequest::List => Response::Threads(runtime.list_threads().await?),
            ThreadRequest::Search { text } => {
                let within = self.bound();
                Response::Found(runtime.search_chats(&text, within.as_deref()).await?)
            }
            ThreadRequest::Messages { thread_id } => {
                Response::Messages(runtime.thread_messages(&thread_id).await?)
            }
            ThreadRequest::Tasks { thread_id } => {
                Response::Tasks(runtime.thread_tasks(&thread_id).await?)
            }
            ThreadRequest::DeleteTask { thread_id, task_id } => {
                let state = runtime.state_of(&thread_id).await;
                state.delete_task(&thread_id, &task_id).await?;
                let tasks = state.thread_tasks(&thread_id).await?;
                let event = Box::new(ThreadEvent::Tasks(tasks));
                publish(&self.subscribers, Event::Thread { thread_id, event });
                Response::Done
            }
            ThreadRequest::LocalUnsent { thread_id } => {
                Response::LocalUnsent(runtime.local_unsent(&thread_id).await?)
            }
            ThreadRequest::ResendLocalUnsent { thread_id, id } => {
                runtime.resend_local_unsent(&thread_id, &id).await?;
                Response::Done
            }
            ThreadRequest::Send {
                thread_id,
                text,
                now,
            } => {
                // Before the pastes are kept: nothing is stored for an archived chat.
                runtime.ensure_not_archived(&thread_id).await?;
                // An agent's thread is not opened by a client: its chat runs it. What the
                // user writes to it goes to its mail and is read at its next step; `now`
                // does not stop its turn, which its chat waits for.
                if !self.threads.contains_key(&thread_id)
                    && runtime.is_agent_thread(&thread_id).await?
                {
                    let folder = std::env::current_dir().context("no current folder")?;
                    runtime.message_agent(&thread_id, &text, &folder).await?;
                    return Ok(Response::Done);
                }
                // A thread whose runner ended, as on a database error, is still on the
                // user's screen: what they send there starts it again, never "ended".
                if self.open_thread(&thread_id)?.input.has_ended() {
                    let cwd = self.stored_folder(&thread_id).await?;
                    self.reopen(&thread_id, &cwd).await?;
                }
                let open = self.open_thread(&thread_id)?;
                let text = runtime
                    .keep_pastes(&thread_id, &text, self.host_files())
                    .await
                    .context("cannot keep the paste")?;
                match now {
                    true => open.input.send_now(text).await?,
                    false => open.input.send(text).await?,
                }
                Response::Done
            }
            ThreadRequest::Unqueue { thread_id } => {
                let state = runtime.state_of(&thread_id).await;
                Response::Unqueued(state.take_back_pending(&thread_id).await?)
            }
            ThreadRequest::Background { thread_id, call_id } => {
                runtime.send_to_background(&thread_id, &call_id).await?;
                Response::Done
            }
            // Answered beside the loop, by the server.
            ThreadRequest::RunCommand { .. } | ThreadRequest::StopRun { .. } => {
                bail!("a command the user runs is answered beside the loop")
            }
            ThreadRequest::Cancel { thread_id } => {
                self.open_thread(&thread_id)?.input.cancel().await?;
                Response::Done
            }
            ThreadRequest::Close { thread_id } => {
                self.leave(&thread_id).await;
                Response::Done
            }
            ThreadRequest::StopAgent { thread_id } => {
                runtime.stop_agent(&thread_id).await?;
                Response::Done
            }
            ThreadRequest::Rename { thread_id, title } => {
                let title = title.trim();
                ensure!(
                    title.chars().count() <= 200,
                    "a title is at most 200 characters"
                );
                runtime
                    .state_of(&thread_id)
                    .await
                    .set_title(&thread_id, title)
                    .await?;
                Response::Done
            }
            ThreadRequest::Archive { thread_id } => self.archive_thread(thread_id).await?,
            ThreadRequest::Unarchive { thread_id } => self.unarchive_thread(thread_id).await?,
            ThreadRequest::ArchiveEffect { thread_id } => {
                Response::ArchiveEffect(runtime.thread_archive_effect(&thread_id).await?)
            }
            ThreadRequest::Delete { thread_id } => {
                let archived = runtime.thread_archived(&thread_id).await?;
                self.erase(&thread_id).await?;
                if archived {
                    self.archive_changed_thread(thread_id);
                }
                Response::Done
            }
            ThreadRequest::Approve {
                thread_id,
                id,
                decision,
            } => Response::Waiting(runtime.answer_approval(&thread_id, id, decision).await),
            ThreadRequest::SetApprovals { thread_id, policy } => {
                runtime
                    .state_of(&thread_id)
                    .await
                    .set_thread_approvals(&thread_id, policy)
                    .await?;
                Response::Done
            }
            ThreadRequest::GetApprovals { thread_id } => {
                let state = runtime.state_of(&thread_id).await;
                Response::Approvals(state.thread_approvals(&thread_id).await?)
            }
            ThreadRequest::Pin {
                thread_id,
                message_id,
                pinned,
            } => {
                let pins = runtime.set_pinned(&thread_id, &message_id, pinned).await?;
                // Every client showing the chat redraws its bar.
                publish(
                    &self.subscribers,
                    Event::Thread {
                        thread_id,
                        event: Box::new(ThreadEvent::Pins(pins.clone())),
                    },
                );
                Response::Pins(pins)
            }
            ThreadRequest::SkillChanges { thread_id } => {
                Response::SkillChanges(runtime.skill_changes(&thread_id).await?)
            }
            ThreadRequest::Pins { thread_id } => Response::Pins(runtime.pins(&thread_id).await?),
            ThreadRequest::ResolvePath { thread_id, path } => {
                Response::ResolvedPath(runtime.resolve_path(&thread_id, &path).await?)
            }
            ThreadRequest::ClearAgents { thread_id, agents } => {
                let chat = runtime.clear_agents(&thread_id, &agents).await?;
                // Every client showing the chat takes them off its list.
                publish(
                    &self.subscribers,
                    Event::Thread {
                        thread_id: chat,
                        event: Box::new(ThreadEvent::AgentsCleared(agents)),
                    },
                );
                Response::Done
            }
            ThreadRequest::Seen { thread_id } => {
                unread::set(&runtime, &self.subscribers, &thread_id, false).await;
                Response::Done
            }
            ThreadRequest::StartProposal {
                thread_id,
                proposal_id,
            } => {
                runtime.ensure_not_archived(&thread_id).await?;
                let started = runtime.start_proposal(self.source(), &thread_id, &proposal_id);
                let (handle, proposal, _answering) = started.await?;
                let new_id = handle.thread_id.clone();
                let opened = self.open(handle);
                let brief = proposal.first_message(&thread_id);
                let sent = match self.open_thread(&new_id) {
                    Ok(open) => open.input.send(brief).await,
                    Err(error) => Err(error),
                };
                // The card is settled only once the brief went: a chat with no brief is
                // taken away again and the card waits to be started once more.
                if let Err(error) = sent {
                    if let Err(error) = self.erase(&new_id).await {
                        warn!("cannot remove the chat whose brief failed to send: {error:#}");
                    }
                    return Err(error.context("cannot send the proposal's brief"));
                }
                runtime
                    .proposal_started(&thread_id, &proposal, &new_id)
                    .await?;
                let state = ProposalState::Started { thread_id: new_id };
                self.proposal_settled(thread_id, proposal_id, state);
                opened
            }
            ThreadRequest::DismissProposal {
                thread_id,
                proposal_id,
            } => {
                let state = ProposalState::Dismissed;
                let settled = runtime.settle_proposal(&thread_id, &proposal_id, &state);
                ensure!(settled.await?, "this proposal was answered already");
                self.proposal_settled(thread_id, proposal_id, state);
                Response::Done
            }
        })
    }

    /// Deletes the chat `thread_id` and the folders it made, ending everything that runs
    /// in it first: its turn, its agents and team, its background jobs and the commands
    /// the user runs from it. All of them are told to stop at once, and only their stop
    /// is waited for, so nothing writes to what is being erased.
    async fn erase(&mut self, thread_id: &str) -> Result<()> {
        let runtime = Arc::clone(&self.runtime);
        let (stopped, ()) = tokio::join!(runtime.stop_deleted(thread_id), self.close(thread_id));
        let threads = stopped.unwrap_or_else(|error| {
            warn!("cannot stop everything of a chat being deleted: {error:#}");
            vec![thread_id.to_owned()]
        });
        self.user_runs.stop_threads(&threads);
        // An agent's thread a client keeps open ends with its chat.
        for thread in &threads {
            self.close(thread).await;
        }
        let (state, paths) = self.runtime.places_of(thread_id).await;
        for folder in state.delete_thread(thread_id).await? {
            // Only plain names under the workspace root are taken.
            let path = paths.workspace_folder(&folder)?;
            match tokio::fs::remove_dir_all(&path).await {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => warn!("cannot remove a deleted chat's folder: {error}"),
            }
        }
        Ok(())
    }

    /// Every client showing the chat redraws the proposal's card.
    fn proposal_settled(&self, thread_id: String, proposal_id: String, state: ProposalState) {
        let event = ThreadEvent::ProposalSettled { proposal_id, state };
        publish(
            &self.subscribers,
            Event::Thread {
                thread_id,
                event: Box::new(event),
            },
        );
    }

    /// Opens a new chat with its own approval mode, stored before the client can send
    /// to it, so its first turn already runs under that mode.
    async fn open_with(
        &mut self,
        handle: ThreadHandle,
        approvals: Option<ApprovalPolicy>,
    ) -> Result<Response> {
        if approvals.is_some() {
            let state = self.runtime.state_of(&handle.thread_id).await;
            state
                .set_thread_approvals(&handle.thread_id, approvals)
                .await?;
        }
        Ok(self.open(handle))
    }

    /// Keeps the thread's input and forwards its events until its task ends.
    pub(in crate::client::serve) fn open(&mut self, handle: ThreadHandle) -> Response {
        let ThreadHandle {
            thread_id,
            input,
            mut output,
        } = handle;
        let subscribers = Arc::clone(&self.subscribers);
        let id = thread_id.clone();
        let done = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&done);
        let running: Arc<Mutex<Option<Running>>> = Arc::new(Mutex::new(None));
        let current = Arc::clone(&running);
        let suggested: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
        let suggestion = Arc::clone(&suggested);
        let runtime = Arc::clone(&self.runtime);
        let (tracker, syncs) = (self.pulls.clone(), self.chat_pulls.clone());
        let forward = tokio::spawn(async move {
            // A thread may say it is idle as it opens; it is done only once it has worked.
            let mut worked = false;
            while let Some(event) = output.next_event().await {
                if matches!(event, ThreadEvent::Idle) {
                    flag.store(worked, Ordering::Relaxed);
                } else {
                    worked = true;
                    flag.store(false, Ordering::Relaxed);
                }
                unread::heard(&runtime, &subscribers, &id, &event).await;
                // A message of the user or an answer may link a pull request.
                if matches!(
                    event,
                    ThreadEvent::UserMessage(_) | ThreadEvent::TurnFinished(_)
                ) {
                    let (runtime, tracker) = (Arc::clone(&runtime), tracker.clone());
                    let (subscribers, id) = (Arc::clone(&subscribers), id.clone());
                    let syncs = syncs.clone();
                    tokio::spawn(async move {
                        thread_pulls::chat_spoke(&runtime, &tracker, &subscribers, &syncs, &id)
                            .await;
                    });
                }
                // The start, the waits and the end of a turn are kept and sent under the
                // lock a joining client takes, so it hears of a running turn before its
                // end. A question is kept while the turn waits for the user's decision:
                // one the model asks is read back from the history instead.
                let turn = match &event {
                    ThreadEvent::TurnStarted(turn)
                    | ThreadEvent::TurnRunning(turn)
                    | ThreadEvent::TurnWaiting(turn) => Some(Some(Running {
                        turn: turn.clone(),
                        question: None,
                    })),
                    ThreadEvent::Question(question) => {
                        let running = current.lock().clone();
                        running
                            .filter(|running| {
                                matches!(running.turn.waiting, Some(TurnWait::Decision { .. }))
                            })
                            .map(|running| {
                                Some(Running {
                                    question: Some(question.clone()),
                                    ..running
                                })
                            })
                    }
                    // A joining client is told the totals so far with the turn.
                    ThreadEvent::TurnProgress {
                        turn_id,
                        steps,
                        tokens,
                        cost_micro_usd,
                    } => {
                        let running = current.lock().clone();
                        running
                            .filter(|running| running.turn.turn_id == *turn_id)
                            .map(|mut running| {
                                running.turn.steps = *steps;
                                running.turn.tokens = *tokens;
                                running.turn.cost_micro_usd = *cost_micro_usd;
                                Some(running)
                            })
                    }
                    ThreadEvent::TurnFinished(_) | ThreadEvent::Failed(_) | ThreadEvent::Idle => {
                        Some(None)
                    }
                    _ => None,
                };
                // Kept under the lock a joining client takes, as the turn is.
                let _suggested = suggestion_after(&event).map(|text| {
                    let mut kept = suggestion.lock();
                    *kept = text;
                    kept
                });
                let event = Event::Thread {
                    thread_id: id.clone(),
                    event: Box::new(event),
                };
                match turn {
                    Some(turn) => {
                        let mut running = current.lock();
                        *running = turn;
                        publish(&subscribers, event);
                    }
                    None => publish(&subscribers, event),
                }
            }
            // The thread is over: a client that joins while the task is finishing must
            // hear of no turn after the end.
            {
                let mut running = current.lock();
                *running = None;
                publish(&subscribers, Event::Ended { thread_id: id });
            }
        });
        let clients = HashSet::from([self.caller]);
        self.threads.insert(
            thread_id.clone(),
            OpenThread {
                input,
                forward,
                clients,
                orphaned: None,
                unattended: false,
                done,
                running,
                suggested,
            },
        );
        Response::Opened { thread_id }
    }

    /// Starts an ended thread again in `cwd` and tells the caller what waits in it.
    /// Whoever kept it open keeps it.
    async fn reopen(&mut self, thread_id: &str, cwd: &std::path::Path) -> Result<Response> {
        let runtime = Arc::clone(&self.runtime);
        let members = self
            .threads
            .get(thread_id)
            .map(|open| open.clients.clone())
            .unwrap_or_default();
        self.close(thread_id).await;
        let handle = runtime.resume_thread(thread_id, cwd).await?;
        let opened = self.open(handle);
        if let Some(open) = self.threads.get_mut(thread_id) {
            open.clients.extend(members);
        }
        // The agents the user put away stay away. Agents below the chat, such as
        // a team's members, may still wait on a request asked while it was closed.
        let cleared = runtime.cleared_agents_event(thread_id).await?;
        let approvals = runtime.waiting_approvals(thread_id).await;
        for event in cleared.into_iter().chain(approvals) {
            send_to(
                &self.subscribers,
                self.caller,
                Event::Thread {
                    thread_id: thread_id.to_owned(),
                    event: Box::new(event),
                },
            );
        }
        Ok(opened)
    }

    /// The folder an ended thread goes on in when a message, which names none, starts it
    /// again: the one stored for the chat, or this process's own.
    async fn stored_folder(&self, thread_id: &str) -> Result<PathBuf> {
        let state = self.runtime.state_of(thread_id).await;
        let stored = state.load_thread(thread_id).await?;
        match stored.and_then(|thread| thread.project) {
            Some(project) => Ok(PathBuf::from(project)),
            None => std::env::current_dir().context("no current folder"),
        }
    }

    /// Where the tools of a thread that is picked up again work. A client bound to chats
    /// does not choose: the agent goes on in the folder stored for the chat, and a chat
    /// without one is not opened in a folder such a client names.
    pub(in crate::client::serve) async fn resume_folder(
        &self,
        thread_id: &str,
        cwd: PathBuf,
    ) -> Result<PathBuf> {
        if self.bound().is_none() {
            return Ok(cwd);
        }
        let state = self.runtime.state_of(thread_id).await;
        // Whatever the reason, the client learns only that it cannot be opened.
        let stored = state.load_thread(thread_id).await.ok().flatten();
        stored
            .and_then(|thread| thread.project)
            .map(PathBuf::from)
            .ok_or_else(|| Shown::new(NO_FOLDER).into())
    }

    pub(in crate::client::serve) fn open_thread(&self, thread_id: &str) -> Result<&OpenThread> {
        self.threads
            .get(thread_id)
            .with_context(|| format!("thread {thread_id} is not open"))
    }

    /// Stops the thread's turn and waits for its task to end, so it can be opened again.
    pub(in crate::client::serve) async fn close(&mut self, thread_id: &str) {
        self.end_thread(thread_id, false).await;
    }

    /// The core stops: the thread's turn is left for the next start, which goes on with
    /// it or asks the user, as after a stopped process. Quitting is not the user's stop.
    pub(in crate::client::serve) async fn close_for_exit(&mut self, thread_id: &str) {
        self.end_thread(thread_id, true).await;
    }

    async fn end_thread(&mut self, thread_id: &str, app_closes: bool) {
        let Some(OpenThread {
            input, mut forward, ..
        }) = self.threads.remove(thread_id)
        else {
            return;
        };
        if forward.is_finished() {
            return;
        }
        // Stopping a thread that already ended has nothing to stop: only its last events
        // are still on their way.
        if !input.has_ended() {
            let _ = match app_closes {
                true => input.close(),
                false => input.cancel().await,
            };
        }
        drop(input);
        // A task that does not finish is cut, so it cannot go on beside a new one.
        if tokio::time::timeout(CLOSE_TIMEOUT, &mut forward)
            .await
            .is_err()
        {
            forward.abort();
        }
    }
}

impl Server {
    /// The caller stops using the thread; it closes when no other client keeps it open.
    async fn leave(&mut self, thread_id: &str) {
        let caller = self.caller;
        self.release(thread_id, caller).await;
    }

    /// A client went away: it leaves every thread, and the ones nobody keeps close.
    pub(in crate::client::serve) async fn detach(&mut self, client: ClientId) {
        self.clients.remove(&client);
        if self.owner == Some(client) {
            self.owner = None;
            self.terminals.set_app(None);
        }
        self.pulls.forget(client);
        self.user_runs.stop_client(client);
        self.subscribers
            .lock()
            .retain(|subscriber| subscriber.client != client);
        // A shell never outlives the client that opened it.
        self.terminals.close_client(client);
        // Nor does a part of a plugin's window.
        self.runtime.plugin_ui().close_client(client);
        let ids: Vec<String> = self.threads.keys().cloned().collect();
        // A client that is gone, unlike one that closes a thread, may be a browser that
        // reloads: its threads run on for a while before they are stopped.
        for thread_id in ids {
            if let Some(open) = self.threads.get_mut(&thread_id)
                && open.clients.remove(&client)
                && open.clients.is_empty()
                && !open.unattended
            {
                open.orphaned = Some(std::time::Instant::now());
            }
        }
    }

    /// A client that asked to close the thread: it ends now if nobody else keeps it.
    async fn release(&mut self, thread_id: &str, client: ClientId) {
        let Some(open) = self.threads.get_mut(thread_id) else {
            return;
        };
        open.clients.remove(&client);
        // A scheduled run someone looked at goes on to the end of its turn.
        let running_alone = open.unattended && !open.done.load(Ordering::Relaxed);
        if open.clients.is_empty() && !running_alone {
            self.close(thread_id).await;
        }
    }

    /// Stops the threads nobody has kept open for longer than the grace.
    pub(in crate::client::serve) async fn close_orphans(&mut self) {
        let stale: Vec<String> = self
            .threads
            .iter()
            .filter(|(_, open)| {
                let finished =
                    open.unattended && open.clients.is_empty() && open.done.load(Ordering::Relaxed);
                finished
                    || open
                        .orphaned
                        .is_some_and(|at| at.elapsed() > super::super::ORPHAN_GRACE)
            })
            .map(|(id, _)| id.clone())
            .collect();
        for thread_id in stale {
            self.close(&thread_id).await;
        }
    }
}
