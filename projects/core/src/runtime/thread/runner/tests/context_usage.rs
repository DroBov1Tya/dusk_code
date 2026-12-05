//! How full a chat's context is reaches its clients by one event, `Tokens`, sent again
//! whenever the figure can change, so the ring and the Overview never wait for a turn's end.

use super::*;
use crate::{init::paths::Paths, runtime::Runtime};

#[tokio::test]
async fn a_chat_counts_its_context_after_each_model_call_and_tool_result() {
    let state = thread_state("context_usage_steps").await;
    let config = live_config("context_usage_config");
    let provider = provider(vec![
        vec![Step::Call("x"), Step::Usage(1_000, 10, 0), Step::Done],
        vec![Step::Text("ok"), Step::Usage(1_200, 5, 0), Step::Done],
    ]);
    let (runner, input, mut output) = runner(&state, &provider, &config, model(Some(50_000)));
    input.send("hello").await.unwrap();
    drop(input);
    runner.run().await;

    // Each event that changes the context must be followed by a count before the next
    // one comes, and the thread's start is counted before anything else.
    let mut owed: Option<&str> = Some("the start");
    let mut counts = 0;
    for event in drain(&mut output).await {
        let changed = match &event {
            ThreadEvent::Tokens { limit, .. } => {
                assert_eq!(*limit, 50_000);
                counts += 1;
                owed = None;
                continue;
            }
            ThreadEvent::TurnProgress { .. } => "a model call",
            ThreadEvent::ToolFinished { .. } => "a tool result",
            ThreadEvent::TurnFinished(_) => "the turn's end",
            _ => continue,
        };
        assert_eq!(
            owed, None,
            "{changed} came before the last change was counted"
        );
        owed = Some(changed);
    }
    assert_eq!(owed, None, "the last change was not counted");
    // The start, two model calls, one tool result and the turn's end.
    assert_eq!(counts, 5);
}

#[tokio::test]
async fn switching_a_chat_to_a_larger_window_counts_its_context_in_it() {
    let root = temp_dir("context_usage_switch");
    let cwd = root.join("project");
    std::fs::create_dir_all(&cwd).unwrap();
    let paths = Paths::new(root.join("config"), root.join("work"));
    let runtime = Runtime::start(paths, Some(root.join("state.db")))
        .await
        .unwrap();
    let choice = |window| Choice {
        provider_name: "own".into(),
        provider: provider(Vec::new()) as Arc<dyn ModelProvider>,
        model: model(Some(window)),
    };
    runtime.launcher.model.set(choice(50_000));
    let mut chat = runtime.new_thread("test", &cwd).await.unwrap();
    let tokens = async |output: &mut ThreadOutput| loop {
        match output.next_event().await.expect("the thread ended") {
            ThreadEvent::Tokens { limit, .. } => return limit,
            _ => continue,
        }
    };
    assert_eq!(tokens(&mut chat.output).await, 50_000);

    runtime
        .set_model(Some(&chat.thread_id), choice(200_000))
        .await
        .unwrap();
    assert_eq!(tokens(&mut chat.output).await, 200_000);
    // A client that joins now is told the same count.
    let joined = runtime.tokens_event(&chat.thread_id).await.unwrap();
    assert!(
        matches!(joined, Some(ThreadEvent::Tokens { limit: 200_000, .. })),
        "{joined:?}"
    );
}
