//! The archive through the server: archiving a chat stops its turn and closes it, a
//! message to it is refused, every client hears of it, and deleting it from the archive
//! is the plain delete; a project goes and comes back with its chats.

use super::super::*;
use crate::{
    client::Scope, init::paths::Paths, providers::ToolCall, state::TurnAnswer, testing::temp_dir,
};
use dusk_protocol::client::ThreadRequest;
use tokio::sync::mpsc;

fn changed(queue: &mut mpsc::UnboundedReceiver<Event>) -> Vec<Option<String>> {
    let mut heard = Vec::new();
    while let Ok(event) = queue.try_recv() {
        if let Event::ArchiveChanged { thread_id } = event {
            heard.push(thread_id);
        }
    }
    heard
}

#[tokio::test]
async fn an_archived_chat_stops_hides_and_is_deleted_by_the_plain_delete() {
    let root = temp_dir("serve_archive");
    let cwd = root.join("project");
    std::fs::create_dir_all(&cwd).unwrap();
    let cwd = cwd.canonicalize().unwrap();
    let paths = Paths::new(root.join("config"), root.join("work"));
    let runtime = Runtime::start(paths, Some(root.join("state.db")))
        .await
        .unwrap();
    let state = runtime.state();
    let dir = cwd.to_str().unwrap();
    state.create_project("p", "P", "", dir).await.unwrap();
    for id in ["chat", "other"] {
        state.create_thread(id, "test").await.unwrap();
        state.set_thread_project(id, dir).await.unwrap();
        state.add_user_message(id, id, "go").await.unwrap();
    }
    // A turn that waits for the user: the chat is at work when it is archived.
    let turn = state.start_turn("chat").await.unwrap().unwrap();
    let call = ToolCall {
        id: "run".into(),
        name: "run_command".into(),
        arguments: serde_json::json!({ "command": "make" }),
    };
    let answer = TurnAnswer {
        content: String::new(),
        reasoning: None,
    };
    state
        .record_tool_calls(&turn.turn_id, answer, vec![call])
        .await
        .unwrap();

    let subscribers = Subscribers::default();
    let (queue, mut heard) = mpsc::unbounded_channel();
    subscribers.lock().push(Subscriber {
        client: 1,
        scope: Scope::full(),
        queue,
    });
    let (mut server, _) = Server::new(runtime, Arc::clone(&subscribers));
    let resume = ThreadRequest::Resume {
        thread_id: "chat".into(),
        cwd: cwd.clone(),
    };
    server.thread(resume).await.unwrap();
    assert!(server.threads.contains_key("chat"));

    let archive = ThreadRequest::Archive {
        thread_id: "chat".into(),
    };
    assert_eq!(server.thread(archive).await.unwrap(), Response::Done);
    // Its turn was stopped and the chat closed; it left the list.
    assert!(!server.threads.contains_key("chat"));
    assert_eq!(changed(&mut heard), [Some("chat".to_owned())]);
    let Response::Threads(listed) = server.thread(ThreadRequest::List).await.unwrap() else {
        panic!("threads");
    };
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, "other");
    let send = ThreadRequest::Send {
        thread_id: "chat".into(),
        text: "more".into(),
        now: false,
    };
    let refused = server.thread(send).await.unwrap_err();
    assert!(refused.to_string().contains("archived"), "{refused:#}");
    let Response::Archive(archive) = server.project(ProjectRequest::Archived).await.unwrap() else {
        panic!("archive");
    };
    assert_eq!(archive.chats[0].id, "chat");
    assert_eq!(archive.chats[0].project_name.as_deref(), Some("P"));

    // Deleted for good from the archive: the plain delete, and the clients hear of it.
    let delete = ThreadRequest::Delete {
        thread_id: "chat".into(),
    };
    assert_eq!(server.thread(delete).await.unwrap(), Response::Done);
    assert_eq!(changed(&mut heard), [Some("chat".to_owned())]);
    let state = server.runtime.state();
    assert!(state.load_thread("chat").await.unwrap().is_none());
    assert!(state.archive().await.unwrap().is_empty());

    // The project goes with its chat and comes back with it.
    let archive = ProjectRequest::Archive { id: "p".into() };
    server.project(archive).await.unwrap();
    assert_eq!(changed(&mut heard), [None]);
    let Response::Projects(projects) = server.project(ProjectRequest::List).await.unwrap() else {
        panic!("projects");
    };
    assert!(projects.is_empty());
    let Response::Threads(listed) = server.thread(ThreadRequest::List).await.unwrap() else {
        panic!("threads");
    };
    assert!(listed.is_empty());
    server
        .project(ProjectRequest::Unarchive { id: "p".into() })
        .await
        .unwrap();
    let Response::Threads(listed) = server.thread(ThreadRequest::List).await.unwrap() else {
        panic!("threads");
    };
    assert_eq!(listed.len(), 1);
}

/// Deleting a chat at work ends it there and then: its turn, open in a client, stops
/// without the wait for it to finish, and the chat goes with its agent's thread.
#[tokio::test]
async fn a_chat_at_work_is_deleted_at_once() {
    let (mut server, cwd) = served("serve_delete_now").await;
    let state = server.runtime.state();
    state
        .create_agent_thread("agent", "chat", "general", "agent")
        .await
        .unwrap();
    let turn = state.start_turn("chat").await.unwrap().unwrap();
    let call = ToolCall {
        id: "run".into(),
        name: "run_command".into(),
        arguments: serde_json::json!({ "command": "make" }),
    };
    let answer = TurnAnswer {
        content: String::new(),
        reasoning: None,
    };
    state
        .record_tool_calls(&turn.turn_id, answer, vec![call])
        .await
        .unwrap();
    let resume = ThreadRequest::Resume {
        thread_id: "chat".into(),
        cwd,
    };
    server.thread(resume).await.unwrap();
    assert!(server.threads.contains_key("chat"));

    let started = std::time::Instant::now();
    let delete = ThreadRequest::Delete {
        thread_id: "chat".into(),
    };
    assert_eq!(server.thread(delete).await.unwrap(), Response::Done);
    assert!(started.elapsed() < std::time::Duration::from_secs(3));
    assert!(!server.threads.contains_key("chat"));
    let state = server.runtime.state();
    assert!(state.load_thread("chat").await.unwrap().is_none());
    assert!(state.load_thread("agent").await.unwrap().is_none());
    assert!(state.load_thread("other").await.unwrap().is_some());
}

/// A core with the project `p` in its own folder and the chats `chat` and `other` in it,
/// seen by one client with full access.
async fn served(name: &str) -> (Server, std::path::PathBuf) {
    let root = temp_dir(name);
    let cwd = root.join("project");
    std::fs::create_dir_all(&cwd).unwrap();
    let cwd = cwd.canonicalize().unwrap();
    let paths = Paths::new(root.join("config"), root.join("work"));
    let runtime = Runtime::start(paths, Some(root.join("state.db")))
        .await
        .unwrap();
    let state = runtime.state();
    let dir = cwd.to_str().unwrap();
    state.create_project("p", "P", "", dir).await.unwrap();
    for id in ["chat", "other"] {
        state.create_thread(id, "test").await.unwrap();
        state.set_thread_project(id, dir).await.unwrap();
        state.add_user_message(id, id, "go").await.unwrap();
    }
    let (mut server, _) = Server::new(runtime, Subscribers::default());
    let source = "test".to_owned();
    server
        .clients
        .insert(1, Attached::new(source, Scope::full()));
    server.caller = 1;
    (server, cwd)
}

fn archived(error: &anyhow::Error) -> bool {
    crate::state::refused_as_archived(error)
}

/// Every request that would start work in an archived chat is refused in the same
/// words, and the chat stays closed with nothing queued.
#[tokio::test]
async fn nothing_is_started_in_an_archived_chat() {
    use dusk_protocol::client::WorkRequest;
    let (mut server, cwd) = served("serve_archive_refused").await;
    let id = || "chat".to_owned();
    let state = server.runtime.state();
    let unsent = state.add_local_unsent("chat", "later").await.unwrap();
    server
        .thread(ThreadRequest::Archive { thread_id: id() })
        .await
        .unwrap();

    let requests = [
        ThreadRequest::Resume {
            thread_id: id(),
            cwd: cwd.clone(),
        },
        ThreadRequest::Send {
            thread_id: id(),
            text: "more".into(),
            now: true,
        },
        ThreadRequest::ResendLocalUnsent {
            thread_id: id(),
            id: unsent.id.clone(),
        },
        ThreadRequest::StartProposal {
            thread_id: id(),
            proposal_id: "p1".into(),
        },
    ];
    for request in requests {
        let name = format!("{request:?}");
        let refused = server.thread(request).await.unwrap_err();
        assert!(archived(&refused), "{name}: {refused:#}");
    }
    let work = [
        WorkRequest::RetryTask {
            thread_id: id(),
            task_id: "t".into(),
        },
        WorkRequest::ConfirmTask {
            thread_id: id(),
            task_id: "t".into(),
        },
        WorkRequest::SetTeamAtOnce {
            thread_id: id(),
            at_once: 2,
        },
    ];
    for request in work {
        let name = format!("{request:?}");
        let refused = server.work(request).await.unwrap_err();
        assert!(archived(&refused), "{name}: {refused:#}");
    }
    // A command the user runs from a code block is answered beside the loop.
    let refused = server.runtime.run_for_user("chat", "true").await;
    assert!(archived(&refused.unwrap_err()));

    let state = server.runtime.state();
    assert!(!server.threads.contains_key("chat"));
    assert!(!state.has_pending("chat").await.unwrap());
    assert!(state.last_turn("chat").await.unwrap().is_none());
    // The unsent message is still there to send once the chat is back.
    assert_eq!(state.local_unsent("chat").await.unwrap().len(), 1);

    // Restored, it opens and takes a message again.
    server
        .thread(ThreadRequest::Unarchive { thread_id: id() })
        .await
        .unwrap();
    let resume = ThreadRequest::Resume {
        thread_id: id(),
        cwd,
    };
    server.thread(resume).await.unwrap();
    assert!(server.threads.contains_key("chat"));
}

/// No chat is made in an archived project's folder, by any of the ways one is made, and
/// its scheduled tasks neither run by hand nor show in the timetable.
#[tokio::test]
async fn an_archived_project_takes_no_new_chat() {
    use dusk_protocol::project::{Repeat, Schedule};
    let (mut server, cwd) = served("serve_archive_folder").await;
    let state = server.runtime.state();
    let task = Schedule {
        id: "s".into(),
        project_id: Some("p".into()),
        prompt: "look".into(),
        repeat: Repeat::Interval { minutes: 60 },
        enabled: true,
        model: None,
        next_run_at: Some(1),
        last_run_at: None,
        last_thread_id: None,
    };
    state.save_schedule(&task).await.unwrap();
    let message = state.list_messages("chat").await.unwrap()[0]
        .message_id
        .clone();
    server
        .project(ProjectRequest::Archive { id: "p".into() })
        .await
        .unwrap();
    let before = server.runtime.state().project_chats("p").await.unwrap();

    let in_archived = |error: anyhow::Error| {
        let text = format!("{error:#}");
        assert!(
            text.contains("archived") && text.contains("project P"),
            "{text}"
        );
    };
    let new = ThreadRequest::New {
        cwd: cwd.clone(),
        approvals: None,
    };
    in_archived(server.thread(new).await.unwrap_err());
    let fork = ThreadRequest::Fork {
        summary: "it went on".into(),
        cwd: cwd.clone(),
    };
    in_archived(server.thread(fork).await.unwrap_err());
    let fork_at = ThreadRequest::ForkAt {
        thread_id: "chat".into(),
        message_id: message,
        cwd: cwd.clone(),
    };
    in_archived(server.thread(fork_at).await.unwrap_err());
    let run = ProjectRequest::RunSchedule { id: "s".into() };
    in_archived(server.schedule(run).await.unwrap_err());
    let Response::Schedules(listed) = server.schedule(ProjectRequest::Schedules).await.unwrap()
    else {
        panic!("schedules");
    };
    assert!(listed.is_empty());
    // The timetable passes it over, however long ago it was due.
    server.run_due_schedules().await;
    let state = server.runtime.state();
    assert_eq!(state.project_chats("p").await.unwrap(), before);
    assert!(server.threads.is_empty());

    server
        .project(ProjectRequest::Unarchive { id: "p".into() })
        .await
        .unwrap();
    let Response::Schedules(listed) = server.schedule(ProjectRequest::Schedules).await.unwrap()
    else {
        panic!("schedules");
    };
    assert_eq!(listed.len(), 1);
    let new = ThreadRequest::New {
        cwd,
        approvals: None,
    };
    assert!(matches!(
        server.thread(new).await.unwrap(),
        Response::Opened { .. }
    ));
}
