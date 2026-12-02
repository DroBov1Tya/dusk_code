//! Nothing archived runs: an archived chat takes nothing in, starts no turn and is sent
//! nothing, and archiving one at work with a message queued behind its turn runs no
//! second turn and keeps the message.

use super::*;

#[tokio::test]
async fn an_archived_chat_takes_nothing_in_and_starts_no_turn() {
    let state = thread_state("archived_idle").await;
    let config = live_config("archived_idle_config");
    let provider = provider(vec![vec![Step::Text("never"), Step::Done]]);
    state.add_user_pending("thread", "go").await.unwrap();
    assert!(state.archive_thread("thread").await.unwrap());
    let (runner, input, mut output) = runner(&state, &provider, &config, model(None));
    let client = async move {
        while output.next_event().await.expect("thread is open") != ThreadEvent::Idle {}
        // A message is refused where every sender ends, in the words a client shows.
        let refused = input.send("more").await.unwrap_err();
        assert!(crate::state::refused_as_archived(&refused), "{refused:#}");
        drop(input);
    };
    tokio::join!(runner.run(), client);

    assert!(provider.requests.lock().unwrap().is_empty());
    assert!(state.last_turn("thread").await.unwrap().is_none());
    // What waited still waits, for the archive to keep.
    let waiting = state.pending_messages("thread").await.unwrap();
    assert_eq!(waiting.len(), 1);
    assert_eq!(waiting[0].content, "go");
    assert!(transcript(&state).await.is_empty());
}

/// The order the server archives in: the mark, then the stop, then the client lets go.
/// Without the mark the queued message would start a turn nobody could stop.
#[tokio::test]
async fn archiving_a_chat_at_work_runs_no_queued_turn_and_keeps_the_message() {
    let state = thread_state("archived_queued").await;
    let config = live_config("archived_queued_config");
    let provider = provider(vec![
        vec![Step::Hang],
        vec![Step::Text("second"), Step::Done],
    ]);
    let (runner, input, mut output) = runner(&state, &provider, &config, model(None));
    let marked = Arc::clone(&state);
    let asked = Arc::clone(&provider);
    let client = async move {
        input.send("first").await.unwrap();
        while !matches!(output.next_event().await, Some(ThreadEvent::TurnStarted(_))) {}
        // The archive lands while the model is asked, not before: a stop before the
        // call would make none, and the count below would depend on timing.
        while asked.requests.lock().unwrap().is_empty() {
            tokio::task::yield_now().await;
        }
        input.send("queued").await.unwrap();
        assert!(marked.archive_thread("thread").await.unwrap());
        input.cancel().await.unwrap();
        drop(input);
        while output.next_event().await.is_some() {}
    };
    tokio::join!(runner.run(), client);

    assert_eq!(provider.requests.lock().unwrap().len(), 1);
    let turn = state.last_turn("thread").await.unwrap().unwrap();
    assert_eq!(turn.status, TurnStatus::Interrupted);
    // The queued message was not taken in; the archive keeps it to send again by hand.
    assert_eq!(
        transcript(&state).await,
        [(MessageRole::User, "first".into())]
    );
    assert_eq!(state.park_pending(&["thread".into()]).await.unwrap(), 1);
    assert!(!state.has_pending("thread").await.unwrap());
    let unsent = state.local_unsent("thread").await.unwrap();
    assert_eq!(unsent.len(), 1);
    assert_eq!(unsent[0].content, "queued");

    // Restored, nothing fires by itself: the chat is idle until the user sends.
    assert!(state.unarchive_thread("thread").await.unwrap());
    let (runner, input, mut output) = super::runner(&state, &provider, &config, model(None));
    let client = async move {
        while output.next_event().await.expect("thread is open") != ThreadEvent::Idle {}
        drop(input);
    };
    tokio::join!(runner.run(), client);
    assert_eq!(provider.requests.lock().unwrap().len(), 1);
}
