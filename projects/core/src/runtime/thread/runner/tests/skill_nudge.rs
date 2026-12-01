//! A correction right after a skill was used asks the model, once, to propose a fix to
//! that skill once the task is done.

use super::*;

const NOTE: &str = "[skill check]";

/// Stands in for `load_skill`: the chat only needs the call.
struct Loader;

impl Tool for Loader {
    fn name(&self) -> &'static str {
        "load_skill"
    }

    fn description(&self, _context: &ToolContext) -> String {
        "Loads a skill.".into()
    }

    fn parameters(&self) -> Value {
        json!({ "type": "object" })
    }

    fn read_only(&self, _arguments: &Value) -> bool {
        true
    }

    fn call<'a>(&'a self, _arguments: Value, _context: ToolContext) -> BoxFuture<'a, String> {
        Box::pin(async { Ok("Steps.".to_owned()) })
    }
}

/// Runs the chat `messages`, one turn each, after a turn that loaded the skill `mine`;
/// returns, for each agent request, whether it held the note and its last user message.
async fn chat(name: &str, config: &str, messages: &[&'static str]) -> Vec<(bool, String)> {
    let root = temp_dir(name);
    for skill in ["mine", "skill-evolve"] {
        let folder = root.join("skills").join(skill);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(
            folder.join("SKILL.md"),
            "---\ndescription: Releases.\n---\nTag, then push.\n",
        )
        .unwrap();
    }
    let state = thread_state(name).await;
    let config = Arc::new(temp_live_config_with(&format!("{name}_config"), config));
    let mut scripts = vec![
        vec![
            Step::Named("load_skill", "c1".into(), json!({ "name": "mine" })),
            Step::Done,
        ],
        vec![Step::Text("released"), Step::Done],
        // The thread's title, asked for after its first turn.
        vec![Step::Text("Title"), Step::Done],
    ];
    for _ in messages {
        scripts.push(vec![Step::Text("ok"), Step::Done]);
    }
    let provider = provider(scripts);
    let artifacts = ArtifactStore::new(root.join("artifacts"));
    let (runner, input, mut output) = runner_seeing(
        &state,
        &provider,
        &config,
        model(None),
        vec![Box::new(Loader)],
        root,
        artifacts,
        false,
    );
    let said = messages.to_vec();
    let client = async move {
        for text in std::iter::once("release it").chain(said) {
            input.send(text).await.unwrap();
            next_turn_finished(&mut output).await;
            while output.next_event().await.expect("thread is open") != ThreadEvent::Idle {}
        }
    };
    tokio::join!(runner.run(), client);
    let requests = provider.requests.lock().unwrap();
    requests
        .iter()
        .map(|request| {
            let noted = request
                .iter()
                .any(|message| matches!(message, ChatMessage::System(text) if text.contains(NOTE)));
            let last_user = request
                .iter()
                .rev()
                .find_map(|message| match message {
                    ChatMessage::User(text) => Some(text.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            (noted, last_user)
        })
        .collect()
}

#[tokio::test]
async fn a_correction_leads_to_exactly_one_note() {
    let seen = chat(
        "skill_nudge_once",
        "",
        &[
            "no, sign the tag first",
            "thanks",
            "wrong again, the mine skill should sign it",
        ],
    )
    .await;
    let noted: Vec<&String> = seen
        .iter()
        .filter(|(noted, _)| *noted)
        .map(|(_, user)| user)
        .collect();
    assert_eq!(noted.len(), 1, "{seen:?}");
    assert!(noted[0].contains("no, sign the tag first"), "{seen:?}");
}

#[tokio::test]
async fn no_note_when_switched_off() {
    let seen = chat(
        "skill_nudge_off",
        "limits:\n  skill_nudges: false\n",
        &["no, sign the tag first"],
    )
    .await;
    assert!(seen.iter().all(|(noted, _)| !noted), "{seen:?}");
}
