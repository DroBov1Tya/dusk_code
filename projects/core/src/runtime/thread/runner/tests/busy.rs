//! Another app holds the database when a turn ends: the chat stays open and nothing of
//! the turn is lost.

use super::*;

/// The lock is held for longer than the end of the turn is tried. The user is told to
/// send again, the next message is answered, and the first answer is in the history.
#[tokio::test]
async fn a_turn_the_busy_database_refuses_is_kept_and_the_thread_goes_on() {
    let path = temp_dir("busy_finish").join("state.db");
    let waiting = Duration::from_millis(50);
    let state = Arc::new(State::open_waiting(&path, waiting).await.unwrap());
    state.create_thread("thread", "test").await.unwrap();
    state
        .add_system_message("thread", MAIN_PROMPT)
        .await
        .unwrap();
    // The other app, with a pool of its own on the same file.
    let other = State::open(&path).await.unwrap();
    let config = live_config("busy_finish_config");
    let gate = Arc::new(tokio::sync::Notify::new());
    let provider = provider(vec![
        vec![
            Step::Text("first answer"),
            Step::Wait(Arc::clone(&gate)),
            Step::Done,
        ],
        vec![Step::Text("second answer"), Step::Done],
    ]);
    let (runner, input, mut output) = runner(&state, &provider, &config, model(None));
    let client = async move {
        input.send("question").await.unwrap();
        while !matches!(
            output.next_event().await.expect("thread is open"),
            ThreadEvent::TurnStarted(_)
        ) {}
        // Taken once the turn has started, let go only after its end was refused.
        let held = other.begin().await.unwrap();
        gate.notify_one();
        let failure = loop {
            match output.next_event().await.expect("thread is open") {
                ThreadEvent::TurnFailed(failure) => break failure,
                ThreadEvent::Failed(error) => panic!("the thread ended: {error}"),
                _ => {}
            }
        };
        assert!(
            failure.error.contains("database was busy") && failure.error.contains("Send again"),
            "{}",
            failure.error
        );
        assert_eq!(
            next_turn_finished(&mut output).await.status,
            TurnStatus::Failed
        );
        held.rollback().await.unwrap();
        while output.next_event().await.expect("thread is open") != ThreadEvent::Idle {}
        // "Send again": the thread is open and answers.
        input.send("question").await.unwrap();
        assert_eq!(
            next_turn_finished(&mut output).await.status,
            TurnStatus::Completed
        );
    };
    tokio::join!(runner.run(), client);

    assert_eq!(
        transcript(&state).await,
        [
            (MessageRole::User, "question".to_owned()),
            (MessageRole::Assistant, "first answer".to_owned()),
            (MessageRole::User, "question".to_owned()),
            (MessageRole::Assistant, "second answer".to_owned()),
        ]
    );
    assert_eq!(state.count_turns("thread").await.unwrap(), 2);
    assert!(state.unfinished_turn("thread").await.unwrap().is_none());
}
