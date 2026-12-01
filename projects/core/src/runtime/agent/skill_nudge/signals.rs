//! Reading the signals from the chat: what the user wrote and which skills were in use.
//! Plain word lists, in English and Russian: a miss costs one note, never a turn.

use crate::state::{Message, MessageRole};

/// Why a skill may need a fix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    /// The user said the agent got it wrong.
    Corrected,
    /// The user stated a rule to keep from now on.
    Remember,
    /// The same error came back this many times before a pass.
    RepeatedError(u32),
}

/// Only the start of a message is read: a correction comes first, a pasted log does not
/// count.
const READ_CHARS: usize = 600;

/// How a message that says "that was wrong" starts.
const CORRECTION_STARTS: &[&str] = &[
    "no,",
    "no.",
    "no!",
    "nope",
    "wrong",
    "not like that",
    "stop,",
    "нет,",
    "нет.",
    "нет!",
    "не так",
    "неправильно",
    "неверно",
];

/// Phrases that say it was wrong anywhere in the message.
const CORRECTIONS: &[&str] = &[
    "that's wrong",
    "that is wrong",
    "that's not right",
    "this is wrong",
    "not what i asked",
    "you should have",
    "you forgot",
    "you keep ",
    "i told you",
    "don't do that",
    "do not do that",
    "не так",
    "неправильно",
    "неверно",
    "ты забыл",
    "надо было",
    "нужно было",
    "я же говорил",
    "я же сказал",
    "опять ты",
];

/// Phrases that state a rule for later.
const REMEMBERS: &[&str] = &[
    "remember to",
    "remember that",
    "from now on",
    "next time",
    "in the future",
    "always use",
    "always do",
    "always run",
    "never use",
    "never do",
    "never run",
    "запомни",
    "впредь",
    "отныне",
    "с этого момента",
    "в следующий раз",
    "всегда ",
    "никогда не",
];

/// What the user's message signals, if anything. A rule for later wins over a plain
/// correction: it names what the skill should say.
pub fn correction(text: &str) -> Option<Signal> {
    let text: String = text
        .chars()
        .take(READ_CHARS)
        .collect::<String>()
        .to_lowercase();
    let text = text.trim_start();
    if REMEMBERS.iter().any(|phrase| text.contains(phrase)) {
        return Some(Signal::Remember);
    }
    let starts = CORRECTION_STARTS
        .iter()
        .any(|start| text.starts_with(start));
    (starts || CORRECTIONS.iter().any(|phrase| text.contains(phrase))).then_some(Signal::Corrected)
}

/// Whether a message is the user's own words, not another agent's or a job's.
fn from_user(message: &Message) -> bool {
    message.role == MessageRole::User
        && message.from_thread_id.is_none()
        && message.from_job_id.is_none()
}

/// The skills loaded by `load_skill` in `messages`, newest first, each once.
fn loaded<'a>(messages: impl Iterator<Item = &'a Message>) -> Vec<String> {
    let mut names = Vec::new();
    for message in messages {
        for call in message.tool_calls.iter().rev() {
            let name = (call.name == "load_skill")
                .then(|| call.arguments.get("name").and_then(|name| name.as_str()))
                .flatten();
            if let Some(name) = name
                && !names.iter().any(|known| known == name)
            {
                names.push(name.to_owned());
            }
        }
    }
    names
}

/// The skills loaded since the user's message before `newest_user`: the work the user
/// just answered, newest first. The messages are the chat's, in order.
pub fn recent_skills(messages: &[Message], newest_user: u64) -> Vec<String> {
    let earlier = messages
        .iter()
        .rev()
        .filter(|message| message.sequence < newest_user);
    loaded(earlier.take_while(|message| !from_user(message)))
}

/// Skills loaded anywhere in the chat whose name the user's text says outright.
pub fn named_skills(messages: &[Message], text: &str) -> Vec<String> {
    let text = text.to_lowercase();
    loaded(messages.iter().rev())
        .into_iter()
        .filter(|name| {
            let short = name.rsplit('/').next().unwrap_or(name);
            short.len() >= 3 && text.contains(&short.to_lowercase())
        })
        .collect()
}
