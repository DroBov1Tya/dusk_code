use serde_json::json;

use super::*;
use crate::providers::ToolCall;
use crate::state::{Message, MessageRole};

fn message(sequence: u64, role: MessageRole, content: &str, loads: &[&str]) -> Message {
    Message {
        message_id: format!("m{sequence}"),
        thread_id: "t".into(),
        sequence,
        role,
        content: content.into(),
        reasoning: None,
        tool_calls: loads
            .iter()
            .map(|name| ToolCall {
                id: format!("c{sequence}{name}"),
                name: "load_skill".into(),
                arguments: json!({ "name": name }),
            })
            .collect(),
        tool_call_id: None,
        artifacts: Vec::new(),
        from_thread_id: None,
        from_job_id: None,
        content_tokens: 0,
        tool_calls_tokens: 0,
        reasoning_tokens: 0,
        created_at: 0,
    }
}

#[test]
fn corrections_and_rules_are_read() {
    for text in [
        "No, use pnpm here",
        "nope",
        "That's wrong: the tag goes first",
        "you forgot to run the linter",
        "Нет, не так",
        "неправильно, надо было через rebase",
    ] {
        assert_eq!(correction(text), Some(Signal::Corrected), "{text}");
    }
    for text in [
        "Remember to sign the tag",
        "from now on run cargo fmt first",
        "Запомни: всегда через --ff-only",
        "в следующий раз сначала тесты",
    ] {
        assert_eq!(correction(text), Some(Signal::Remember), "{text}");
    }
}

#[test]
fn plain_requests_are_not_corrections() {
    for text in [
        "Now add a test for the parser",
        "Nothing else, thanks",
        "Notes: the release is on Friday",
        "Сделай релиз",
        "",
    ] {
        assert_eq!(correction(text), None, "{text}");
    }
    // A correction deep in a pasted log does not count.
    let pasted = format!("Look at this log:\n{}\nthat's wrong", "x".repeat(800));
    assert_eq!(correction(&pasted), None);
}

#[test]
fn recent_skills_are_those_of_the_work_just_answered() {
    let messages = vec![
        message(1, MessageRole::User, "first", &[]),
        message(2, MessageRole::Assistant, "", &["old"]),
        message(3, MessageRole::Assistant, "done", &[]),
        message(4, MessageRole::User, "release it", &[]),
        message(5, MessageRole::Assistant, "", &["git-release", "notes"]),
        message(6, MessageRole::Assistant, "", &["git-release"]),
        message(7, MessageRole::Assistant, "released", &[]),
        message(8, MessageRole::User, "no, sign the tag", &[]),
    ];
    assert_eq!(recent_skills(&messages, 8), ["git-release", "notes"]);
    // Named outright, an older skill counts too; a short or unnamed one does not.
    assert_eq!(named_skills(&messages, "the OLD skill is stale"), ["old"]);
    assert!(named_skills(&messages, "no").is_empty());
}

#[test]
fn one_note_per_skill_per_chat() {
    let mut nudges = Nudges::default();
    assert!(nudges.raise("t1", "mine", Signal::Corrected, Editable::Own));
    let note = nudges.note("t1").unwrap();
    assert!(
        note.contains("skill mine") && note.contains(EVOLVE),
        "{note}"
    );
    assert!(note.contains("Not now"), "{note}");
    // One at a time in a turn, and never twice for a skill.
    assert!(!nudges.raise("t1", "other", Signal::Corrected, Editable::Own));
    nudges.begin("t2", vec!["mine".into()]);
    assert_eq!(nudges.note("t2"), None);
    assert!(!nudges.raise("t2", "mine", Signal::Remember, Editable::Own));
    assert!(nudges.raise("t2", "other", Signal::RepeatedError(3), Editable::Own));
    assert_eq!(nudges.due_skill("t2"), Some("other"));
    // Taken up: nothing more is said in the turn.
    nudges.settle();
    assert_eq!(nudges.note("t2"), None);
    // A skill the chat changed already, and the editing skills, never get one.
    nudges.mark_given("changed");
    assert!(!nudges.may_raise("changed"));
    assert!(!nudges.may_raise(EVOLVE) && !nudges.may_raise("skill-creator"));
}

#[test]
fn a_replaced_skill_is_never_edited() {
    let mut nudges = Nudges::default();
    nudges.raise("t", "duskcode", Signal::Corrected, Editable::Replaced);
    let note = nudges.note("t").unwrap();
    assert!(note.contains("do not edit it"), "{note}");
    assert!(!note.contains(EVOLVE), "{note}");
}

#[test]
fn skills_in_use_are_newest_first() {
    let mut nudges = Nudges::default();
    nudges.begin("t", vec!["a".into(), "b".into()]);
    nudges.use_skill("b");
    assert_eq!(nudges.in_use(), ["b", "a"]);
}
