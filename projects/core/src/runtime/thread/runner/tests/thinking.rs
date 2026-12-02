//! A call that thinks in a loop without answering is cut, tried again once a level
//! lower, and then the turn fails with why; thinking that ends in an answer is left be.

use super::*;
use crate::config::Effort;

/// One sentence of reasoning said again and again, and never an answer.
fn going_round() -> Vec<Step> {
    let mut steps = vec![Step::Reasoning("Let me look at the parser first.\n")];
    steps.extend(
        (0..40).map(|_| Step::Reasoning("Wait, I should check the parser for the error again. ")),
    );
    steps.push(Step::Done);
    steps
}

async fn run(name: &str, scripts: Vec<Vec<Step>>) -> (Arc<FakeProvider>, Vec<ThreadEvent>) {
    let state = thread_state(name).await;
    let config = Arc::new(temp_live_config_with(
        &format!("{name}_config"),
        "effort: high\nlimits:\n  wait_for_provider: false\n",
    ));
    let provider = provider(scripts);
    let (runner, input, mut output) = runner(&state, &provider, &config, model(None));
    input.send("why does the parser fail?").await.unwrap();
    drop(input);
    runner.run().await;
    let events = drain(&mut output).await;
    (provider, events)
}

fn retries(events: &[ThreadEvent]) -> Vec<String> {
    events
        .iter()
        .filter_map(|event| match event {
            ThreadEvent::Retrying { error, .. } => Some(error.clone()),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn thinking_in_a_loop_is_tried_again_once_lower_then_the_turn_fails() {
    // A third loop stands ready, for a retry that must not come.
    let scripts = vec![going_round(), going_round(), going_round()];
    let (provider, events) = run("thinking_loop", scripts).await;
    let failed: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            ThreadEvent::TurnFailed(failure) => Some(failure.error.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(failed.len(), 1, "{events:?}");
    assert!(
        failed[0].contains("the model repeated itself while thinking"),
        "{}",
        failed[0]
    );
    let retried = retries(&events);
    assert_eq!(retried.len(), 1, "tried again once: {retried:?}");
    assert!(retried[0].contains("repeated itself while thinking"));
    assert_eq!(
        *provider.efforts.lock().unwrap(),
        [Some(Effort::High), Some(Effort::Medium)],
        "two agent calls, the second a level lower"
    );
}

#[tokio::test]
async fn thinking_that_comes_to_an_answer_on_the_second_try_completes() {
    let answered = vec![
        Step::Reasoning("The format string is wrong."),
        Step::Text("The date format."),
        Step::Done,
    ];
    let (_, events) = run("thinking_retry", vec![going_round(), answered]).await;
    let finished = events
        .iter()
        .find_map(|event| match event {
            ThreadEvent::TurnFinished(turn) => Some(turn.status),
            _ => None,
        })
        .expect("a finished turn");
    assert_eq!(finished, TurnStatus::Completed);
    assert_eq!(retries(&events).len(), 1);
}
