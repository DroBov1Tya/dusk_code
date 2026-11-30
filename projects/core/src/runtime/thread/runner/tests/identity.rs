//! Every step tells the model which model it runs on: its thread's own, so an agent on
//! another tier names that one, and a switch shows from the next turn.

use super::*;

fn on(provider_name: &str, provider: &Arc<FakeProvider>, id: &str) -> Choice {
    Choice {
        provider_name: provider_name.into(),
        provider: Arc::clone(provider) as Arc<dyn ModelProvider>,
        model: Model {
            id: id.into(),
            context_window: None,
            max_output: None,
        },
    }
}

/// The lines of a request that say which model answers.
fn named(request: &[ChatMessage]) -> Vec<&str> {
    request
        .iter()
        .filter_map(|message| match message {
            ChatMessage::System(text) if text.contains("You run on the model") => {
                Some(text.as_str())
            }
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn the_prompt_names_the_chats_model_and_follows_a_switch() {
    let state = thread_state("identity_switch").await;
    let config = live_config("identity_switch");
    let provider = provider(vec![
        vec![Step::Text("one"), Step::Done],
        vec![Step::Text("two"), Step::Done],
    ]);
    let (runner, input, _output) = runner(&state, &provider, &config, model(None));
    let choice = Arc::clone(&runner.agent.model);
    input.send("first").await.unwrap();
    let running = tokio::spawn(runner.run());
    while provider.requests.lock().unwrap().is_empty() {
        tokio::task::yield_now().await;
    }
    choice.set(on("other", &provider, "bigger"));
    input.send("second").await.unwrap();
    drop(input);
    running.await.unwrap();

    let requests = provider.requests.lock().unwrap();
    let first = &requests[0];
    assert_eq!(
        named(first),
        [
            "You are the Dusk Code agent. You run on the model fake served by fake. Do not \
          claim to be another model or to come from another vendor. When asked which \
          model you are, answer from this line."
        ]
    );
    // After the mode prompt, before the chat: the cached prefix stays as it was.
    assert_eq!(first[0], ChatMessage::System(MAIN_PROMPT.into()));
    assert!(matches!(&first[1], ChatMessage::System(text) if text.contains("model fake")));
    let last = requests.last().unwrap();
    let said = named(last);
    assert_eq!(said.len(), 1, "one line, never the old one beside it");
    assert!(said[0].contains("the model bigger served by other"));
}

#[tokio::test]
async fn an_agent_on_another_model_names_its_own() {
    let state = thread_state("identity_agent").await;
    let config = live_config("identity_agent");
    let provider = provider(vec![vec![Step::Text("done"), Step::Done]]);
    let weak = Model {
        id: "small".into(),
        context_window: None,
        max_output: None,
    };
    let (mut runner, input, _output) = runner(&state, &provider, &config, weak);
    runner.agent.depth = 1;
    input.send("task").await.unwrap();
    drop(input);
    runner.run().await;

    let requests = provider.requests.lock().unwrap();
    let said = named(&requests[0]);
    assert_eq!(said.len(), 1);
    assert!(said[0].contains("the model small served by fake"));
}
