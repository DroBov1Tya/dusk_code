//! Two apps on one database file: each process has a pool of its own, and a write of
//! one must wait for the other's instead of failing with "database is locked".

use std::sync::Arc;

use crate::{
    state::{State, TurnAnswer, TurnOutcome},
    testing::temp_dir,
};

fn answer(text: &str) -> TurnOutcome {
    TurnOutcome::Completed(TurnAnswer {
        content: text.into(),
        reasoning: None,
    })
}

/// Runs `turns` turns of `thread`, each a message, a tool-less answer and its end.
async fn run_turns(state: Arc<State>, thread: &'static str, turns: usize) -> anyhow::Result<()> {
    for turn in 0..turns {
        let uid = format!("{thread}-{turn}");
        state.add_user_message(thread, &uid, "question").await?;
        let turn = state.start_turn(thread).await?.expect("a turn starts");
        state.finish_turn(&turn.turn_id, answer("answer")).await?;
    }
    Ok(())
}

/// The TUI and the GUI: two processes, so two pools, finishing turns at once.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn two_pools_finish_turns_at_once() {
    let path = temp_dir("two_pools").join("state.db");
    let first = Arc::new(State::open(&path).await.unwrap());
    let second = Arc::new(State::open(&path).await.unwrap());
    first.create_thread("original", "test").await.unwrap();
    second.create_thread("fork", "test").await.unwrap();
    let one = tokio::spawn(run_turns(Arc::clone(&first), "original", 40));
    let two = tokio::spawn(run_turns(Arc::clone(&second), "fork", 40));
    one.await.unwrap().unwrap();
    two.await.unwrap().unwrap();
    assert_eq!(first.count_turns("fork").await.unwrap(), 40);
    assert_eq!(second.count_turns("original").await.unwrap(), 40);
}

/// A fork and its original in one app: one pool, two chats finishing at once.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn two_chats_of_one_pool_finish_turns_at_once() {
    let path = temp_dir("two_chats").join("state.db");
    let state = Arc::new(State::open(&path).await.unwrap());
    state.create_thread("original", "test").await.unwrap();
    state.create_thread("fork", "test").await.unwrap();
    let one = tokio::spawn(run_turns(Arc::clone(&state), "original", 40));
    let two = tokio::spawn(run_turns(Arc::clone(&state), "fork", 40));
    one.await.unwrap().unwrap();
    two.await.unwrap().unwrap();
    assert_eq!(state.count_turns("original").await.unwrap(), 40);
    assert_eq!(state.count_turns("fork").await.unwrap(), 40);
}

/// Two apps started at once on a database neither has set up yet.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn two_pools_open_a_new_database_at_once() {
    let path = temp_dir("two_opens").join("state.db");
    let (first, second) = tokio::join!(
        tokio::spawn(State::open(path.clone())),
        tokio::spawn(State::open(path.clone()))
    );
    first.unwrap().unwrap();
    second.unwrap().unwrap();
}
