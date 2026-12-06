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
    // The start; per step its request, the first streamed delta and the model call; one
    // tool result; and the turn's end.
    assert_eq!(counts, 1 + 2 * 3 + 1 + 1);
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

/// The ring moves with a long answer: the request is counted when it is sent, and what
/// streams is added as an estimate about once a second, not once per delta, until the
/// provider's count replaces it.
#[tokio::test]
async fn a_long_answer_is_counted_while_it_streams() {
    let state = thread_state("context_usage_streaming").await;
    let config = live_config("context_usage_streaming_config");
    let mut script = Vec::new();
    // On the real clock: the store's waits would move a paused one.
    for at in 0..25 {
        // Each delta its own, or the answer would read as going round.
        let delta: &'static str = Box::leak(format!("part {at} of a long answer, ").into());
        script.push(Step::Text(delta));
        script.push(Step::Pause(Duration::from_millis(100)));
    }
    script.extend([Step::Usage(1_000, 300, 0), Step::Done]);
    let provider = provider(vec![script]);
    let (runner, input, mut output) = runner(&state, &provider, &config, model(Some(50_000)));
    input.send("hello").await.unwrap();
    drop(input);
    runner.run().await;

    let events = drain(&mut output).await;
    let started = events
        .iter()
        .position(|event| matches!(event, ThreadEvent::TurnStarted(_)))
        .expect("no turn");
    let streams = events
        .iter()
        .position(|event| matches!(event, ThreadEvent::Model(ModelEvent::Text(_))))
        .expect("no answer");
    let called = events
        .iter()
        .position(|event| matches!(event, ThreadEvent::TurnProgress { .. }))
        .expect("no model call");
    let context = |event: &ThreadEvent| match event {
        ThreadEvent::Tokens { tokens, .. } => Some(tokens.context),
        _ => None,
    };
    let sent = events[started..streams].iter().rev().find_map(context);
    let sent = sent.expect("the request was not counted when it was sent");
    let streamed: Vec<u64> = events[streams..called].iter().filter_map(context).collect();
    // About two and a half seconds of deltas, 25 of them: one estimate a second.
    assert!((2..=4).contains(&streamed.len()), "{streamed:?}");
    assert!(sent < streamed[0], "the estimate adds to the request");
    assert!(
        streamed.windows(2).all(|pair| pair[0] < pair[1]),
        "{streamed:?}"
    );
    let after = events[called..].iter().find_map(|event| match event {
        ThreadEvent::Tokens { tokens, .. } => Some(*tokens),
        _ => None,
    });
    let after = after.expect("the call was not counted");
    assert_eq!(
        after.spent.prompt_tokens, 1_000,
        "the provider's count stands"
    );
}
