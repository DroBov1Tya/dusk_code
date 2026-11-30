//! Old tool outputs dropped when the user writes (`limits.drop_old_outputs`): the next
//! turn sends earlier turns' outputs as stubs and its own whole, every call keeps its
//! result, and undo still leaves a valid context.

use super::stubs::Command;
use super::*;
use crate::runtime::thread::Conversation;
use crate::state::Message;

const DROP: &str = "limits:\n  stub_results: false\n  drop_old_outputs: true\n";
const KEEP_2: &str =
    "limits:\n  stub_results: false\n  drop_old_outputs: true\n  drop_keep_turns: 2\n";
const OFF: &str = "limits:\n  stub_results: false\n  drop_old_outputs: false\n";

/// A step that runs `command` under call `id`, printing 40 lines of 80 bytes.
fn command(id: &str, command: &str) -> Vec<Step> {
    let arguments = json!({ "command": command, "lines": 40 });
    vec![Step::Named("run_command", id.into(), arguments), Step::Done]
}

fn text(text: &'static str) -> Vec<Step> {
    vec![Step::Text(text), Step::Done]
}

/// Two turns of the chat, each running one command, the title between them.
async fn two_turns(name: &str, settings: &str) -> (Arc<State>, Arc<FakeProvider>) {
    let state = thread_state(name).await;
    let config = Arc::new(temp_live_config_with(&format!("{name}_config"), settings));
    let provider = provider(vec![
        command("call_a", "make a"),
        text("first done"),
        text("A title"),
        command("call_b", "make b"),
        text("second done"),
    ]);
    let (runner, input, mut output) =
        runner_with(&state, &provider, &config, model(None), Box::new(Command));
    let client = async move {
        input.send("first question").await.unwrap();
        next_turn_finished(&mut output).await;
        while output.next_event().await.expect("thread is open") != ThreadEvent::Idle {}
        input.send("second question").await.unwrap();
        next_turn_finished(&mut output).await;
    };
    tokio::join!(runner.run(), client);
    (state, provider)
}

/// The requests of the second turn: those that carry the second question.
fn second_turn(provider: &FakeProvider) -> Vec<Vec<ChatMessage>> {
    let asked = |message: &ChatMessage| matches!(message, ChatMessage::User(text) if text.contains("second question"));
    let requests = provider.requests.lock().unwrap().clone();
    requests
        .into_iter()
        .filter(|request| request.iter().any(asked))
        .collect()
}

/// The tool results of a request as sent, by call id.
fn results(request: &[ChatMessage]) -> Vec<(String, String)> {
    request
        .iter()
        .filter_map(|message| match message {
            ChatMessage::Tool {
                call_id, content, ..
            } => Some((call_id.clone(), content.clone())),
            _ => None,
        })
        .collect()
}

/// Every result answers a call made right before it, and every call has its result.
fn paired(request: &[ChatMessage]) -> bool {
    let mut open: Vec<String> = Vec::new();
    for message in request {
        match message {
            ChatMessage::Assistant { tool_calls, .. } => {
                if !open.is_empty() {
                    return false;
                }
                open = tool_calls.iter().map(|call| call.id.clone()).collect();
            }
            ChatMessage::Tool { call_id, .. } => match open.iter().position(|id| id == call_id) {
                Some(at) => {
                    open.remove(at);
                }
                None => return false,
            },
            _ if !open.is_empty() => return false,
            _ => {}
        }
    }
    open.is_empty()
}

async fn stored(state: &State) -> Vec<Message> {
    let messages = state.list_messages("thread").await.unwrap();
    messages
        .into_iter()
        .filter(|message| message.role == MessageRole::Tool)
        .collect()
}

#[tokio::test]
async fn a_new_message_sends_earlier_outputs_as_stubs_and_its_own_whole() {
    let (state, provider) = two_turns("dropped_on", DROP).await;
    let whole = stored(&state).await;
    let requests = second_turn(&provider);
    assert_eq!(requests.len(), 2, "the call, then the answer");

    let first = results(&requests[0]);
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].0, "call_a");
    assert!(
        first[0].1.starts_with(&format!(
            "[result {} put away: run_command \"make a\" succeeded, 41 lines",
            whole[0].sequence
        )),
        "{}",
        first[0].1
    );
    assert!(first[0].1.contains("read_history"), "{}", first[0].1);
    let last = results(&requests[1]);
    assert_eq!(last[0], first[0], "the stub stays as it was");
    assert_eq!(last[1], ("call_b".to_owned(), whole[1].content.clone()));
    assert!(requests.iter().all(|request| paired(request)));
    // The chat keeps the output whole; only the model is sent the stub.
    assert!(whole[0].content.lines().count() == 41);
    // The context counts the stub, not the output.
    let sent = Conversation::load(&state, "thread", true).await.unwrap();
    let full = Conversation::load(&state, "thread", false).await.unwrap();
    assert!(sent.tokens(&[]) < full.tokens(&[]));
}

#[tokio::test]
async fn off_or_within_the_kept_turns_every_output_goes_whole() {
    for (name, settings) in [("dropped_off", OFF), ("dropped_keep_2", KEEP_2)] {
        let (state, provider) = two_turns(name, settings).await;
        let whole = stored(&state).await;
        let requests = second_turn(&provider);
        let last = results(&requests[1]);
        assert_eq!(
            last,
            [
                ("call_a".to_owned(), whole[0].content.clone()),
                ("call_b".to_owned(), whole[1].content.clone()),
            ],
            "{name}"
        );
        assert!(state.stubs("thread", 0).await.unwrap().is_empty(), "{name}");
    }
}

/// Undoing the message that dropped the outputs leaves a context whose calls all keep
/// their results.
#[tokio::test]
async fn undo_after_a_drop_leaves_a_valid_context() {
    let (state, _) = two_turns("dropped_undo", DROP).await;
    let points = state.undo_points("thread").await.unwrap();
    let second = points.last().unwrap().sequence;
    state.undo_from("thread", second).await.unwrap();

    let conversation = Conversation::load(&state, "thread", true).await.unwrap();
    let request = conversation.chat_messages();
    assert!(paired(&request));
    assert_eq!(results(&request).len(), 1);
    assert!(request.iter().any(
        |message| matches!(message, ChatMessage::Assistant { text, .. } if text == "first done")
    ));
}
