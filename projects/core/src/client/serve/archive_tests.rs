//! The archive through the server: archiving a chat stops its turn and closes it, a
//! message to it is refused, every client hears of it, and deleting it from the archive
//! is the plain delete; a project goes and comes back with its chats.

use super::*;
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
