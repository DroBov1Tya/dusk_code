//! The chat's sources reach the model with the user's messages only: one sent once goes
//! with the message it came with and then stays only as part of it; a pinned one goes
//! with each of the user's messages, and a request carries it once.

use super::*;
use crate::message::sources::ThreadSources;
use dusk_protocol::thread::wrap;

const ONCE: &str = "ONCE BODY";
const PINNED: &str = "PINNED BODY";

/// How often `text` stands in what one request sent.
fn times(request: &[ChatMessage], text: &str) -> usize {
    request
        .iter()
        .map(|message| match message {
            ChatMessage::User(said) | ChatMessage::UserWithPictures { text: said, .. } => {
                said.matches(text).count()
            }
            ChatMessage::System(said) => said.matches(text).count(),
            ChatMessage::Assistant { text: said, .. } => said.matches(text).count(),
            ChatMessage::Tool { content, .. } => content.matches(text).count(),
        })
        .sum()
}

/// The user's message in `request` that starts with `start`.
fn user<'a>(request: &'a [ChatMessage], start: &str) -> &'a str {
    request
        .iter()
        .find_map(|message| match message {
            ChatMessage::User(said) if said.starts_with(start) => Some(said.as_str()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no message {start:?} in {request:?}"))
}

fn runner_in(
    state: &Arc<State>,
    provider: &Arc<FakeProvider>,
    config: &Arc<LiveConfig>,
    root: &std::path::Path,
) -> (ThreadRunner, ThreadInput, ThreadOutput) {
    let artifacts = ArtifactStore::new(root.join("artifacts"));
    let tools: Vec<Box<dyn Tool>> = vec![Box::new(Echo)];
    let root = root.to_owned();
    runner_seeing(
        state,
        provider,
        config,
        model(None),
        tools,
        root,
        artifacts,
        false,
    )
}

/// Counts what the provider received across a turn of two steps, a second message of
/// the user, a turn another agent started, a compaction and a message after it.
#[tokio::test]
async fn sources_go_with_the_users_messages_only() {
    let state = thread_state("sources_sent").await;
    let child = state.create_agent_thread("child", "thread", "general", "Ember-0c");
    child.await.unwrap();
    let config = live_config("sources_sent_config");
    let root = temp_dir("sources_sent_root");
    std::fs::create_dir_all(&root).unwrap();
    let provider = provider(vec![
        vec![Step::Call("ping"), Step::Done],
        vec![Step::Text("seen"), Step::Done],
        // The thread's title, asked for after its first turn.
        vec![Step::Text("Title"), Step::Done],
        vec![Step::Text("ok"), Step::Done],
    ]);

    // A turn of two steps, then a second message.
    let (runner, input, mut output) = runner_in(&state, &provider, &config, &root);
    let sources = ThreadSources {
        state: &state,
        workspace: &root,
        thread_id: "thread",
    };
    let store = ArtifactStore::new(root.join("artifacts"));
    let once = sources.keep_pastes(&wrap(ONCE), &store).await.unwrap();
    let pinned = sources.keep_pasted_blocks(&wrap(PINNED)).await.unwrap();
    let id = state.sources("thread").await.unwrap()[1].source_id.clone();
    state.pin_source("thread", &id, true).await.unwrap();
    let first = format!("look {once} {pinned}");
    let client = async move {
        input.send(first).await.unwrap();
        next_turn_finished(&mut output).await;
        while output.next_event().await.expect("thread is open") != ThreadEvent::Idle {}
        input.send("again").await.unwrap();
        next_turn_finished(&mut output).await;
    };
    tokio::join!(runner.run(), client);
    {
        let requests = provider.requests.lock().unwrap();
        assert_eq!(requests.len(), 4);
        for step in [&requests[0], &requests[1]] {
            assert_eq!(
                times(step, ONCE),
                1,
                "each step of the turn: once, in its message"
            );
            assert_eq!(times(step, PINNED), 1);
            assert!(user(step, "look").contains(ONCE));
            assert!(matches!(
                step.last(),
                Some(ChatMessage::Tool { .. } | ChatMessage::User(_))
            ));
        }
        assert!(
            !matches!(requests[1].last(), Some(ChatMessage::User(said)) if said.contains(ONCE)),
            "nothing is added at the end"
        );
        let second = &requests[3];
        assert_eq!(
            times(second, ONCE),
            1,
            "still part of the first message only"
        );
        assert_eq!(
            times(second, PINNED),
            1,
            "a request carries a pinned one once"
        );
        assert!(
            user(second, "again").contains(PINNED),
            "with the newest message"
        );
        assert!(user(second, "look").contains("sent again with a later message"));
    }
    // The report counts them on their own line: the once source and one pinned copy.
    let report = commands::context_report(
        &state,
        Some("thread"),
        "main",
        None,
        &[],
        50_000,
        &commands::ContextDetail::default(),
    )
    .await
    .unwrap();
    let (name, tokens) = report
        .sections
        .iter()
        .flat_map(|section| &section.items)
        .find(|(name, _)| name.starts_with("sources sent with your messages"))
        .expect("a line for the sources")
        .clone();
    assert_eq!(name, "sources sent with your messages \u{00D7}2");
    assert!(tokens > 0);

    // A turn another agent started takes nothing more; a compaction and a message after it.
    state
        .add_pending_from("thread", "from the child", Some("child"))
        .await
        .unwrap();
    provider.scripts.lock().unwrap().extend([
        vec![Step::Text("noted"), Step::Done],
        vec![Step::Text("so far"), Step::Done],
        vec![Step::Text("fine"), Step::Done],
    ]);
    let (runner, input, mut output) = runner_in(&state, &provider, &config, &root);
    let client = async move {
        next_turn_finished(&mut output).await;
        input.send("/compact").await.unwrap();
        loop {
            match output.next_event().await.expect("thread is open") {
                ThreadEvent::CompactionFinished(_) => break,
                ThreadEvent::CompactionFailed { .. } => panic!("the compaction failed"),
                _ => {}
            }
        }
        input.send("after").await.unwrap();
        next_turn_finished(&mut output).await;
    };
    tokio::join!(runner.run(), client);
    let requests = provider.requests.lock().unwrap();
    assert_eq!(requests.len(), 7);
    let agent = &requests[4];
    assert_eq!((times(agent, ONCE), times(agent, PINNED)), (1, 1));
    assert!(!user(agent, "[message from").contains("[attached"));
    assert_eq!(
        times(&requests[5], PINNED),
        1,
        "the summary reads what the steps sent"
    );
    let after = &requests[6];
    assert_eq!(times(after, ONCE), 0, "summed up with the rest");
    assert_eq!(
        times(after, PINNED),
        1,
        "the next message of the user takes it again"
    );
    assert!(user(after, "after").contains(PINNED));
}
