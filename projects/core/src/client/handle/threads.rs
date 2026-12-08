//! Opening, feeding and closing threads.

use super::super::{Client, unexpected};
use anyhow::Result;
use dusk_protocol::{
    catalog::SkillChange,
    client::{Request, Response, ThreadRequest},
    config::ApprovalPolicy,
    thread::{LocalUnsent, Message, Pin, ResolvedPath, Task, Thread},
    tools::Decision,
};
use std::path::PathBuf;

/// The calls on threads; events of an open thread arrive on `Client::events`.
pub struct Threads<'a>(pub(in crate::client) &'a Client);

impl Threads<'_> {
    /// A new thread in `cwd`; it is created now and opened for messages.
    pub async fn start(&self, cwd: PathBuf) -> Result<String> {
        self.start_with(cwd, None).await
    }

    /// A new thread with its own approval mode from the start; `None` keeps the default.
    pub async fn start_with(
        &self,
        cwd: PathBuf,
        approvals: Option<ApprovalPolicy>,
    ) -> Result<String> {
        self.opened(ThreadRequest::New { cwd, approvals }).await
    }

    /// A new chat that leaves nothing behind once the core stops.
    pub async fn start_temporary(
        &self,
        cwd: PathBuf,
        approvals: Option<ApprovalPolicy>,
    ) -> Result<String> {
        self.opened(ThreadRequest::NewTemporary { cwd, approvals })
            .await
    }

    pub async fn resume(&self, thread_id: &str, cwd: PathBuf) -> Result<String> {
        let thread_id = thread_id.to_owned();
        self.opened(ThreadRequest::Resume { thread_id, cwd }).await
    }

    pub async fn fork(&self, summary: &str, cwd: PathBuf) -> Result<String> {
        let summary = summary.to_owned();
        self.opened(ThreadRequest::Fork { summary, cwd }).await
    }

    /// A new chat holding `thread_id`'s history up to and including `message_id`.
    pub async fn fork_at(&self, thread_id: &str, message_id: &str, cwd: PathBuf) -> Result<String> {
        let (thread_id, message_id) = (thread_id.to_owned(), message_id.to_owned());
        self.opened(ThreadRequest::ForkAt {
            thread_id,
            message_id,
            cwd,
        })
        .await
    }

    /// Starts the session the agent proposed as `proposal_id` in `thread_id`; answers with
    /// the new chat.
    pub async fn start_proposal(&self, thread_id: &str, proposal_id: &str) -> Result<String> {
        self.opened(ThreadRequest::StartProposal {
            thread_id: thread_id.to_owned(),
            proposal_id: proposal_id.to_owned(),
        })
        .await
    }

    pub async fn dismiss_proposal(&self, thread_id: &str, proposal_id: &str) -> Result<()> {
        let request = ThreadRequest::DismissProposal {
            thread_id: thread_id.to_owned(),
            proposal_id: proposal_id.to_owned(),
        };
        self.done(request).await
    }

    pub async fn list(&self) -> Result<Vec<Thread>> {
        match self.call(ThreadRequest::List).await? {
            Response::Threads(threads) => Ok(threads),
            other => Err(unexpected(other)),
        }
    }

    pub async fn search(&self, text: &str) -> Result<Vec<dusk_protocol::thread::Found>> {
        let text = text.to_owned();
        match self.call(ThreadRequest::Search { text }).await? {
            Response::Found(found) => Ok(found),
            other => Err(unexpected(other)),
        }
    }

    pub async fn messages(&self, thread_id: &str) -> Result<Vec<Message>> {
        let thread_id = thread_id.to_owned();
        match self.call(ThreadRequest::Messages { thread_id }).await? {
            Response::Messages(messages) => Ok(messages),
            other => Err(unexpected(other)),
        }
    }

    pub async fn tasks(&self, thread_id: &str) -> Result<Vec<Task>> {
        let thread_id = thread_id.to_owned();
        match self.call(ThreadRequest::Tasks { thread_id }).await? {
            Response::Tasks(tasks) => Ok(tasks),
            other => Err(unexpected(other)),
        }
    }

    /// Deletes a task of the thread's board with its steps.
    pub async fn delete_task(&self, thread_id: &str, task_id: &str) -> Result<()> {
        let request = ThreadRequest::DeleteTask {
            thread_id: thread_id.to_owned(),
            task_id: task_id.to_owned(),
        };
        self.done(request).await
    }

    /// What the thread's agents changed in skills, oldest first.
    pub async fn skill_changes(&self, thread_id: &str) -> Result<Vec<SkillChange>> {
        let thread_id = thread_id.to_owned();
        match self.call(ThreadRequest::SkillChanges { thread_id }).await? {
            Response::SkillChanges(changes) => Ok(changes),
            other => Err(unexpected(other)),
        }
    }

    pub async fn local_unsent(&self, thread_id: &str) -> Result<Vec<LocalUnsent>> {
        let thread_id = thread_id.to_owned();
        match self.call(ThreadRequest::LocalUnsent { thread_id }).await? {
            Response::LocalUnsent(messages) => Ok(messages),
            other => Err(unexpected(other)),
        }
    }

    pub async fn resend_local_unsent(&self, thread_id: &str, id: &str) -> Result<()> {
        let (thread_id, id) = (thread_id.to_owned(), id.to_owned());
        self.done(ThreadRequest::ResendLocalUnsent { thread_id, id })
            .await
    }

    /// Queues `text`, or puts it before what is queued when `now`.
    pub async fn send(&self, thread_id: &str, text: String, now: bool) -> Result<()> {
        let thread_id = thread_id.to_owned();
        self.done(ThreadRequest::Send {
            thread_id,
            text,
            now,
        })
        .await
    }

    /// Takes back the newest message sent that the thread has not taken in yet.
    pub async fn unqueue(&self, thread_id: &str) -> Result<Option<String>> {
        let thread_id = thread_id.to_owned();
        match self.call(ThreadRequest::Unqueue { thread_id }).await? {
            Response::Unqueued(text) => Ok(text),
            other => Err(unexpected(other)),
        }
    }

    /// Sends the agent's running command of `call_id` to the background.
    pub async fn send_to_background(&self, thread_id: &str, call_id: &str) -> Result<()> {
        self.done(ThreadRequest::Background {
            thread_id: thread_id.to_owned(),
            call_id: call_id.to_owned(),
        })
        .await
    }

    /// Runs a command the user confirmed, in the chat's folder; returns its output.
    pub async fn run_command(&self, thread_id: &str, command: &str, run: u64) -> Result<String> {
        let request = ThreadRequest::RunCommand {
            thread_id: thread_id.to_owned(),
            command: command.to_owned(),
            run,
        };
        match self.call(request).await? {
            Response::Text(output) => Ok(output),
            other => Err(anyhow::anyhow!("unexpected answer: {other:?}")),
        }
    }

    /// Kills a command this client started with `run_command`.
    pub async fn stop_run(&self, thread_id: &str, run: u64) -> Result<()> {
        let thread_id = thread_id.to_owned();
        self.done(ThreadRequest::StopRun { thread_id, run }).await
    }

    pub async fn cancel(&self, thread_id: &str) -> Result<()> {
        let thread_id = thread_id.to_owned();
        self.done(ThreadRequest::Cancel { thread_id }).await
    }

    /// Stops the thread's turn and waits for its task to end.
    pub async fn close(&self, thread_id: &str) -> Result<()> {
        let thread_id = thread_id.to_owned();
        self.done(ThreadRequest::Close { thread_id }).await
    }

    pub async fn stop_agent(&self, thread_id: &str) -> Result<()> {
        let thread_id = thread_id.to_owned();
        self.done(ThreadRequest::StopAgent { thread_id }).await
    }

    pub async fn rename(&self, thread_id: &str, title: &str) -> Result<()> {
        let (thread_id, title) = (thread_id.to_owned(), title.to_owned());
        self.done(ThreadRequest::Rename { thread_id, title }).await
    }

    /// Puts the chat in the archive, or (`false`) brings it back.
    pub async fn archive(&self, thread_id: &str, archived: bool) -> Result<()> {
        let thread_id = thread_id.to_owned();
        self.done(match archived {
            true => ThreadRequest::Archive { thread_id },
            false => ThreadRequest::Unarchive { thread_id },
        })
        .await
    }

    /// What archiving the chat would stop: its turn, its team, its jobs.
    pub async fn archive_effect(
        &self,
        thread_id: &str,
    ) -> Result<dusk_protocol::project::ArchiveEffect> {
        let thread_id = thread_id.to_owned();
        let request = Request::Thread(ThreadRequest::ArchiveEffect { thread_id });
        match self.0.call(request).await? {
            Response::ArchiveEffect(effect) => Ok(effect),
            other => Err(unexpected(other)),
        }
    }

    /// Erases the chat for good: its records, its agents' threads and its folder.
    pub async fn delete(&self, thread_id: &str) -> Result<()> {
        let thread_id = thread_id.to_owned();
        self.done(ThreadRequest::Delete { thread_id }).await
    }

    /// Answers a tool's request; `false` when it no longer waits.
    pub async fn approve(&self, thread_id: &str, id: u64, decision: Decision) -> Result<bool> {
        let thread_id = thread_id.to_owned();
        let request = ThreadRequest::Approve {
            thread_id,
            id,
            decision,
        };
        match self.call(request).await? {
            Response::Waiting(waiting) => Ok(waiting),
            other => Err(unexpected(other)),
        }
    }

    /// The thread's own approval mode; `None` goes back to the default in settings.
    pub async fn set_approvals(
        &self,
        thread_id: &str,
        policy: Option<ApprovalPolicy>,
    ) -> Result<()> {
        let thread_id = thread_id.to_owned();
        self.done(ThreadRequest::SetApprovals { thread_id, policy })
            .await
    }

    /// The thread's own approval mode; `None` when it uses the default in settings.
    pub async fn approvals(&self, thread_id: &str) -> Result<Option<ApprovalPolicy>> {
        let thread_id = thread_id.to_owned();
        match self.call(ThreadRequest::GetApprovals { thread_id }).await? {
            Response::Approvals(policy) => Ok(policy),
            other => Err(unexpected(other)),
        }
    }

    /// The thread's pins, oldest message first.
    pub async fn pins(&self, thread_id: &str) -> Result<Vec<Pin>> {
        let thread_id = thread_id.to_owned();
        match self.call(ThreadRequest::Pins { thread_id }).await? {
            Response::Pins(pins) => Ok(pins),
            other => Err(unexpected(other)),
        }
    }

    /// A path written in the thread, such as `src/a.rs:42`, found in the folders its
    /// agents work in.
    pub async fn resolve_path(&self, thread_id: &str, path: &str) -> Result<ResolvedPath> {
        let request = ThreadRequest::ResolvePath {
            thread_id: thread_id.to_owned(),
            path: path.to_owned(),
        };
        match self.call(request).await? {
            Response::ResolvedPath(resolved) => Ok(resolved),
            other => Err(unexpected(other)),
        }
    }

    /// Pins or unpins a message of the thread; answers with its pins.
    pub async fn pin(&self, thread_id: &str, message_id: &str, pinned: bool) -> Result<Vec<Pin>> {
        let request = ThreadRequest::Pin {
            thread_id: thread_id.to_owned(),
            message_id: message_id.to_owned(),
            pinned,
        };
        match self.call(request).await? {
            Response::Pins(pins) => Ok(pins),
            other => Err(unexpected(other)),
        }
    }

    /// The chat is shown to the user: it is read.
    pub async fn seen(&self, thread_id: &str) -> Result<()> {
        let thread_id = thread_id.to_owned();
        self.done(ThreadRequest::Seen { thread_id }).await
    }

    /// Takes finished agents off the chat's agent list for good, until they work again.
    pub async fn clear_agents(&self, thread_id: &str, agents: Vec<String>) -> Result<()> {
        let thread_id = thread_id.to_owned();
        self.done(ThreadRequest::ClearAgents { thread_id, agents })
            .await
    }

    async fn opened(&self, request: ThreadRequest) -> Result<String> {
        match self.call(request).await? {
            Response::Opened { thread_id } => Ok(thread_id),
            other => Err(unexpected(other)),
        }
    }

    async fn call(&self, request: ThreadRequest) -> Result<Response> {
        self.0.call(Request::Thread(request)).await
    }

    async fn done(&self, request: ThreadRequest) -> Result<()> {
        self.0.done(Request::Thread(request)).await
    }
}
